//! Arcade Empire: the world behind the canvas.
//!
//! The pure modules (`grid`, `plot`, `view`, …) hold the rules and know nothing of the engine's
//! world. This file and `scene` connect them to it: input goes in, sprites and the HUD come out.
pub mod arcade;
pub mod atlas;
pub mod build;
pub mod catalog;
pub mod crowd;
pub mod gesture;
pub mod grid;
pub mod hud;
pub mod iso;
pub mod manage;
pub mod objects;
pub mod path;
pub mod perks;
pub mod play;
pub mod plot;
pub mod save;
pub mod scene;
pub mod sim;
pub mod tuning;
pub mod ui;
pub mod view;

pub use arcade::Arcade;
use catalog::Catalog;
use exact_game::*;
use gesture::{Contact, Gesture, Lift, Tracking};
use perks::Perks;
use play::DragPhase;
use sim::{Clock, Event};
use tuning::Tuning;
use ui::{HudMessage, Ui};
use view::View;

#[derive(Default, Args)]
pub struct Options {
    pub seed: u64,
    #[live]
    pub paused: bool,
    #[restart]
    pub restart: bool,
}

/// The camera and the pointers that move it.
#[derive(Default, Resource)]
pub struct Lens {
    pub view: View,
    pub tracking: Tracking,
    /// The canvas size in points, once the host has reported one.
    pub viewport: Vec2,
}

/// The player's tool and selection.
#[derive(Default, Resource)]
pub struct Player {
    pub ui: Ui,
}

/// What the world knows about the host's clock and the last save it sent.
#[derive(Default, Resource)]
pub struct Session {
    /// The host answered `hello` with `start` or `load`.
    pub known: bool,
    /// The host's clock less the world's clock, in milliseconds.
    pub clock_offset_ms: f64,
    pub saved_tick: u64,
    pub saved_cash: i64,
    pub saved_revision: u32,
}

/// Wheel movement that doubles the zoom.
const WHEEL_PER_DOUBLING: f32 = 400.0;
/// Art pixels per second that the keyboard pans at zoom 1.
const KEY_PAN_SPEED: f32 = 480.0;

pub struct ArcadeEmpire;
impl Game for ArcadeEmpire {
    const ID: &'static str = "arcade-empire";
    const HZ: u32 = 60;
    const ASSETS: &'static [&'static str] = &[atlas::TEXTURE];
    const TABLES: &'static [asset::Table] = &[
        asset::Table::of::<atlas::Atlas>(atlas::TABLE),
        asset::Table::of::<Catalog>(catalog::TABLE),
        asset::Table::of::<Tuning>(tuning::TABLE),
        asset::Table::of::<Perks>(perks::TABLE),
    ];
    type Args = Options;

    fn actions() -> Actions {
        Actions::new()
            .stick("pan", Stick::wasd().or_arrows())
            .button("rotate", &["KeyR"])
            .button("undo", &["KeyZ"])
            .button("cancel", &["Escape"])
    }

    fn register(w: &mut World, _: &std::collections::BTreeMap<&str, Value>) {
        // These first appear after setup. A fresh process restores them only if registered.
        w.register::<scene::Walker>();
        w.register::<scene::Cursor>();
    }

    fn setup(w: &mut World, args: &Options) {
        w.reseed(args.seed);
        w.insert_resource(Environment {
            background: Some(Color::hex("#1b2a22")),
            fog: None,
            bloom: None,
            ..Environment::default()
        });
        let arcade = match w.table::<Tuning>(tuning::TABLE) {
            Ok(tuning) => Arcade::starter(tuning),
            Err(_) => Arcade::starter(&Tuning::default()),
        };
        let (a, b) = Arcade::START_ROOM;
        let centre = iso::to_world((a.x + b.x + 1) as f32 / 2.0, (a.y + b.y + 1) as f32 / 2.0);
        w.insert_resource(arcade);
        w.insert_resource(Player::default());
        w.insert_resource(Session::default());
        w.insert_resource(Lens {
            view: View { centre, zoom: 1.0 },
            ..Lens::default()
        });
        w.spawn_named(
            "camera",
            (
                Transform::at(centre.x, centre.y, scene::CAMERA_Z),
                Camera {
                    near: 1.0,
                    far: scene::CAMERA_Z * 2.0,
                    ..Camera::orthographic(scene::DEFAULT_VIEW_HEIGHT)
                },
            ),
        );
        scene::sync(w);
        publish(w);
    }

    fn paused(args: &Options) -> bool {
        args.paused
    }

    fn tick(w: &mut World, input: &Input, _: &Options) {
        let gestures = read_pointers(w, input);
        keep(w, input);
        play(w, input, &gestures);
        simulate(w);
        scene::sync(w);
        publish(w);
    }
}

/// Reads the pointers, the wheel and the pan keys. Moves the view, and returns the gestures
/// for the tools.
fn read_pointers(w: &mut World, input: &Input) -> Vec<Gesture> {
    let down: Vec<Contact> = input
        .pointers()
        .iter()
        .filter(|pointer| pointer.down)
        .map(|pointer| Contact {
            id: pointer.id,
            origin: pointer.press_origin,
            position: pointer.position,
        })
        .collect();
    let lifts: Vec<Lift> = input
        .pointers()
        .iter()
        .filter(|pointer| !pointer.down)
        .map(|pointer| Lift {
            id: pointer.id,
            origin: pointer.press_origin,
            at: pointer.position,
            cancelled: input
                .pointer_events()
                .iter()
                .any(|edge| edge.id == pointer.id && edge.phase == PointerPhase::Cancel),
        })
        .collect();
    let tool_drags = w.resource::<Player>().ui.tool.drags();
    let dt = w.dt();
    let mut lens = w.resource_mut::<Lens>();
    let viewport = input.viewport();
    if viewport.min_element() > 0.0 {
        if lens.viewport == Vec2::ZERO {
            lens.view.zoom = fitting_zoom(viewport);
        }
        lens.viewport = viewport;
    }
    let viewport = lens.viewport;
    let gestures = lens.tracking.step(&down, &lifts);
    for gesture in &gestures {
        match *gesture {
            Gesture::Drag { delta, .. } if !tool_drags => lens.view.pan(delta),
            Gesture::Pinch {
                centre,
                scale,
                delta,
            } => {
                lens.view.pan(delta);
                lens.view.zoom_about(viewport, centre, scale);
            }
            _ => {}
        }
    }
    let wheel = input.wheel().y;
    if wheel != 0.0 && viewport != Vec2::ZERO {
        let at = input.pointer().map_or(viewport / 2.0, |p| p.position);
        lens.view
            .zoom_about(viewport, at, math::exp2(-wheel / WHEEL_PER_DOUBLING));
    }
    let keys = input.stick("pan");
    if keys != Vec2::ZERO {
        let zoom = lens.view.zoom;
        lens.view.centre += Vec2::new(keys.x, keys.y) * KEY_PAN_SPEED * dt / zoom;
    }
    let size = Arcade::PLOT_SIZE as f32;
    let (west, east) = (iso::to_world(0.0, size).x, iso::to_world(size, 0.0).x);
    let south = iso::to_world(size, size).y;
    lens.view
        .clamp_centre(Vec2::new(west, south), Vec2::new(east, 0.0));
    gestures
}

/// Asks the host for its save and clock, loads the save it sends, and sends saves back.
fn keep(w: &mut World, input: &Input) {
    let (Ok(catalog), Ok(tuning), Ok(perks)) = (
        w.table::<Catalog>(catalog::TABLE),
        w.table::<Tuning>(tuning::TABLE),
        w.table::<Perks>(perks::TABLE),
    ) else {
        return;
    };
    let hz = u64::from(ArcadeEmpire::HZ);
    let tick = w.tick();
    let world_ms = tick as f64 * 1000.0 / hz as f64;
    let mut session = w.resource_mut::<Session>();
    let mut arcade = w.resource_mut::<Arcade>();
    let mut player = w.resource_mut::<Player>();
    for text in input.messages() {
        let (now_ms, loaded) = match HudMessage::parse(text) {
            Some(HudMessage::Start { now_ms }) => (now_ms, None),
            Some(HudMessage::Load { now_ms, text }) => (now_ms, Some(text)),
            _ => continue,
        };
        session.known = true;
        session.clock_offset_ms = now_ms - world_ms;
        session.saved_tick = tick;
        session.saved_cash = arcade.cash;
        session.saved_revision = arcade.revision;
        let Some(text) = loaded else {
            continue;
        };
        let restored = save::decode(&text).and_then(|saved| {
            let back = save::restore(&saved, catalog, perks)?;
            let away = save::away(&saved, now_ms, tuning, perks, &back.perks);
            Ok((back, away))
        });
        match restored {
            Ok((mut back, away)) => {
                back.cash += away.earned;
                back.revision = arcade.revision + 1;
                back.paths_revision = back.revision;
                *arcade = back;
                player.ui = Ui::default();
                if away.earned > 0 {
                    let welcome = format!(
                        "Welcome back! You earned ${} while you were away.",
                        away.earned
                    );
                    player.ui.say(welcome, tick);
                }
                session.saved_tick = tick;
                session.saved_cash = arcade.cash - away.earned;
                session.saved_revision = arcade.revision;
            }
            Err(_) => {
                w.emit("loadfailed");
                player.ui.say("The saved arcade could not be read.", tick);
            }
        }
    }
    if !session.known {
        if tick % hz == 1 {
            w.emit("hello");
        }
        return;
    }
    let rebuilt = arcade.revision != session.saved_revision;
    let changed = rebuilt || arcade.cash != session.saved_cash;
    let wait = if rebuilt {
        hz
    } else {
        u64::from(tuning.autosave_seconds) * hz
    };
    if changed && tick >= session.saved_tick + wait {
        let text = save::encode(&arcade, session.clock_offset_ms + world_ms);
        w.emit(format!("save {text}"));
        session.saved_tick = tick;
        session.saved_cash = arcade.cash;
        session.saved_revision = arcade.revision;
    }
}

/// Applies the HUD's messages, the shortcut keys and the pointer gestures to the arcade.
fn play(w: &mut World, input: &Input, gestures: &[Gesture]) {
    let (Ok(catalog), Ok(tuning), Ok(perks)) = (
        w.table::<Catalog>(catalog::TABLE),
        w.table::<Tuning>(tuning::TABLE),
        w.table::<Perks>(perks::TABLE),
    ) else {
        return;
    };
    let (view, viewport) = {
        let lens = w.resource::<Lens>();
        (lens.view, lens.viewport)
    };
    let floor = |screen: Vec2| iso::to_floor(view.to_world(viewport, screen));
    let mut arcade = w.resource_mut::<Arcade>();
    let mut player = w.resource_mut::<Player>();
    let mut table = play::Table {
        arcade: &mut arcade,
        ui: &mut player.ui,
        catalog,
        tuning,
        perks,
        tick: w.tick(),
    };
    for text in input.messages() {
        if let Some(message) = HudMessage::parse(text) {
            table.message(message);
        }
    }
    for (action, message) in [
        ("rotate", HudMessage::Rotate),
        ("undo", HudMessage::Undo),
        ("cancel", HudMessage::Deselect),
    ] {
        if input.pressed(action) {
            table.message(message);
        }
    }
    if viewport == Vec2::ZERO {
        return;
    }
    for gesture in gestures {
        match *gesture {
            Gesture::Tap { at } => table.tap(floor(at)),
            Gesture::DragStart { from } => table.drag(DragPhase::Start, floor(from), floor(from)),
            Gesture::Drag { from, to, .. } => table.drag(DragPhase::Move, floor(from), floor(to)),
            Gesture::DragEnd { from, to } => table.drag(DragPhase::End, floor(from), floor(to)),
            Gesture::Pinch { .. } => {}
        }
    }
    let hovering_mouse = input.pointer().filter(|_| input.pointers().is_empty());
    if let Some(pointer) = hovering_mouse {
        table.ui.hover = play::tile_of(floor(pointer.position));
        table.ui.hovering = true;
    }
}

/// Runs the arcade for one tick and tells the player what happened.
fn simulate(w: &mut World) {
    let (Ok(catalog), Ok(tuning), Ok(perks)) = (
        w.table::<Catalog>(catalog::TABLE),
        w.table::<Tuning>(tuning::TABLE),
        w.table::<Perks>(perks::TABLE),
    ) else {
        return;
    };
    let clock = Clock {
        tick: w.tick(),
        hz: ArcadeEmpire::HZ,
    };
    let mut arcade = w.resource_mut::<Arcade>();
    let mut dice = || w.rand(0.0f32..1.0);
    let events = arcade.step(catalog, tuning, perks, clock, &mut dice);
    let open = !arcade.crowd.customers.is_empty()
        || arcade.arrivals_per_minute(catalog, tuning, perks) > 0.0;
    drop(arcade);
    if open {
        w.busy("the arcade is open: customers come and go");
    }
    let mut player = w.resource_mut::<Player>();
    for event in events {
        let text = match event {
            Event::LevelUp { level } => format!("Level {level}! New items in the shop."),
            Event::Broke { name } => format!("The {name} broke down."),
        };
        player.ui.say(text, clock.tick);
    }
}

fn publish(w: &World) {
    let (Ok(catalog), Ok(tuning), Ok(perks)) = (
        w.table::<Catalog>(catalog::TABLE),
        w.table::<Tuning>(tuning::TABLE),
        w.table::<Perks>(perks::TABLE),
    ) else {
        return;
    };
    let hud = hud::snapshot(
        &w.resource::<Arcade>(),
        &w.resource::<Player>().ui,
        catalog,
        tuning,
        perks,
        w.tick(),
        ArcadeEmpire::HZ,
    );
    w.publish_record(&hud);
}

/// The largest half step of zoom that shows the starting land on a screen of this size.
fn fitting_zoom(viewport: Vec2) -> f32 {
    let fit = (viewport.x / 400.0).min(viewport.y / 320.0);
    ((fit * 2.0).floor() / 2.0).clamp(1.0, 3.0)
}
