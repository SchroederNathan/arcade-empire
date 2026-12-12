//! Arcade Empire: the world behind the canvas.
//!
//! The pure modules (`grid`, `plot`, `view`, …) hold the rules and know nothing of the engine's
//! world. This file and `scene` connect them to it: input goes in, sprites and the HUD come out.
pub mod arcade;
pub mod atlas;
pub mod blueprint;
pub mod build;
pub mod catalog;
pub mod combos;
pub mod crowd;
pub mod empire;
pub mod franchise;
pub mod gesture;
pub mod goals;
pub mod grid;
pub mod hud;
pub mod hype;
pub mod insights;
pub mod iso;
pub mod league;
pub mod ledger;
pub mod manage;
pub mod objects;
pub mod path;
pub mod perks;
pub mod pick;
pub mod play;
pub mod plot;
pub mod presets;
pub mod save;
pub mod scene;
pub mod sim;
pub mod staff;
pub mod themes;
pub mod tuning;
pub mod ui;
pub mod view;

pub use arcade::Arcade;
use catalog::Catalog;
use combos::Combos;
use exact_game::audio::{self, Synth};
use exact_game::*;
use gesture::{Contact, Gesture, Lift, Tracking};
use perks::Perks;
use play::{DragPhase, Feedback};
use sim::{Clock, Event};
use tuning::Tuning;
use ui::{HudMessage, Ui, Welcome};
use view::{PanMotion, View};

#[derive(Default, Args)]
pub struct Options {
    pub seed: u64,
    #[live]
    pub paused: bool,
    #[live]
    pub at_menu: bool,
    #[live]
    pub muted: bool,
    #[restart]
    pub restart: bool,
}

/// The camera and the pointers that move it.
#[derive(Default, Resource)]
pub struct Lens {
    pub view: View,
    pub tracking: Tracking,
    pub motion: PanMotion,
    /// The canvas size in points, once the host has reported one.
    pub viewport: Vec2,
    /// Where the pointer was at the last tick. A pointer that moved without a contact hovers.
    /// The pointer of a finger that lifted rests, and it does not hover.
    pub pointer_seen: Vec2,
}

/// The player's tool and selection.
#[derive(Default, Resource)]
pub struct Player {
    pub ui: Ui,
}

/// What the world knows about the host's clock and the last save it sent.
#[derive(Default, Resource)]
pub struct Session {
    plan: blueprint::Slot,
    demo_plan: blueprint::Slot,
    pub portfolio: empire::Portfolio,
    pub demo: empire::Portfolio,
    /// An in-memory checkpoint while exploring test worlds. Only career data can be persisted.
    pub career: Option<String>,
    /// The host answered `hello` with `start` or `load`.
    pub known: bool,
    /// The host's clock less the world's clock, in milliseconds.
    pub clock_offset_ms: f64,
    pub saved_tick: u64,
    pub saved_cash: i64,
    pub saved_revision: u32,
    pub saved_goal: u32,
    /// The arcade's count of management orders at the last save.
    pub saved_dirty: u32,
}

/// Ticks between two coin sounds, two ticket chimes and two pulses of the Fever.
pub const COIN_GAP_TICKS: u64 = 6;
pub const TICKET_GAP_TICKS: u64 = 12;
pub const PULSE_GAP_TICKS: u64 = 30;

/// The notes of a level, a new combo and a jackpot, as (sound, ticks after the first note).
pub const LEVEL_FANFARE: [(&str, u64); 4] =
    [("note_c5", 0), ("note_e5", 5), ("note_g5", 10), ("note_c6", 15)];
pub const COMBO_FANFARE: [(&str, u64); 3] = [("note_c5", 0), ("note_e5", 4), ("note_g5", 8)];
pub const JACKPOT_FANFARE: [(&str, u64); 3] = [("note_e5", 0), ("note_g5", 4), ("note_c6", 8)];

/// Keeps the sounds apart: frequent sounds wait for their turn, and the notes of a fanfare
/// play at their ticks.
#[derive(Default, Resource)]
pub struct AudioGate {
    pub next_coin_tick: u64,
    pub next_ticket_tick: u64,
    pub next_pulse_tick: u64,
    /// The notes still to play, as (tick, sound, pitch).
    pub queue: Vec<(u64, String, f32)>,
}

impl AudioGate {
    pub fn fanfare(&mut self, tick: u64, notes: &[(&str, u64)]) {
        for (sound, after) in notes {
            self.queue.push((tick + after, (*sound).to_owned(), 1.0));
        }
    }

    /// Takes the notes whose tick has come, in the order they were asked for.
    pub fn due(&mut self, tick: u64) -> Vec<(String, f32)> {
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.queue)
            .into_iter()
            .partition(|(at, _, _)| *at <= tick);
        self.queue = later;
        due.into_iter().map(|(_, sound, pitch)| (sound, pitch)).collect()
    }

    /// Whether a sound may play at this tick. A coin, a ticket and a pulse each wait for the
    /// gap since the last one. A coin also waits while a fanfare note plays.
    pub fn admits(&mut self, sound: &str, tick: u64, fanfare: bool) -> bool {
        let (next, gap) = match sound {
            "coin" if fanfare => return false,
            "coin" => (&mut self.next_coin_tick, COIN_GAP_TICKS),
            "ticket" => (&mut self.next_ticket_tick, TICKET_GAP_TICKS),
            "fever_pulse" => (&mut self.next_pulse_tick, PULSE_GAP_TICKS),
            _ => return true,
        };
        if tick < *next {
            return false;
        }
        *next = tick + gap;
        true
    }
}

/// What one tick gives the player to hear and to count.
#[derive(Default)]
struct Beat {
    cues: Vec<&'static str>,
    /// Money that came in during the tick.
    gain: i64,
}

/// Wheel movement that doubles the zoom.
const WHEEL_PER_DOUBLING: f32 = 400.0;
/// Art pixels per second that the keyboard pans at zoom 1.
const KEY_PAN_SPEED: f32 = 480.0;
/// A contact that carries an item this near to the border of the canvas scrolls the camera.
const EDGE_SCROLL_POINTS: f32 = 56.0;
/// Art pixels per second that the camera scrolls at zoom 1 when the contact is at the border.
const EDGE_SCROLL_SPEED: f32 = 320.0;

pub struct ArcadeEmpire;
impl Game for ArcadeEmpire {
    const ID: &'static str = "arcade-empire";
    const HZ: u32 = 60;
    const ASSETS: &'static [&'static str] = &[atlas::TEXTURE, atlas::TEXTURE2, atlas::GLOW_TEXTURE];
    const TABLES: &'static [asset::Table] = &[
        asset::Table::of::<atlas::Atlas>(atlas::TABLE),
        asset::Table::of::<Catalog>(catalog::TABLE),
        asset::Table::of::<Tuning>(tuning::TABLE),
        asset::Table::of::<Perks>(perks::TABLE),
        asset::Table::of::<Combos>(combos::TABLE),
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
        w.register::<scene::PopupSprite>();
        w.register::<scene::AlertBadge>();
        w.register::<scene::Exterior>();
        w.register::<scene::StaffWalker>();
        w.register::<scene::EmoteBadge>();
        w.register::<scene::GlowPool>();
        w.register::<scene::ContactShadow>();
        w.register::<scene::LevelPip>();
        w.register::<scene::ComboMark>();
        w.register::<scene::ProfitMark>();
        w.register::<scene::LitterSprite>();
        w.register::<scene::JackpotSprite>();
        w.register::<scene::Trouble>();
        w.register::<scene::Sparkler>();
        w.register::<scene::LayoutTile>();
        w.register::<scene::ObjectSprite>();
        w.register::<scene::TrafficCar>();
        w.register_resource::<AudioGate>();
    }

    fn setup(w: &mut World, args: &Options) {
        w.reseed(args.seed);
        register_sounds(w);
        w.insert_resource(Environment {
            background: Some(Color::hex("#141026")),
            fog: None,
            tone_mapping: ToneMapping::None,
            bloom: Some(Bloom {
                threshold: 1.0,
                intensity: 0.16,
                radius: 1.4,
            }),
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
        w.insert_resource(scene::Effects::default());
        w.insert_resource(AudioGate::default());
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
        scene::spawn_sparklers(w);
        scene::sync(w);
        publish(w);
    }

    fn paused(args: &Options) -> bool {
        args.paused
    }

    fn tick(w: &mut World, input: &Input, args: &Options) {
        let gestures = read_pointers(w, input);
        keep(w, input);
        let mut beat = Beat::default();
        play(w, input, &gestures, &mut beat);
        // Keep the save handshake and presentation live behind the start
        // menu without using the player's remaining tournament or Fever time.
        if !args.at_menu {
            simulate(w, &mut beat);
        }
        sound(w, beat, args.muted);
        scene::sync(w);
        audio::step(w);
        publish(w);
    }

    fn present(p: &mut Present<'_>, _: &Options) {
        scene::present(p);
    }
}

/// Names the game's sounds. Each one is a short chiptune voice.
fn register_sounds(w: &mut World) {
    let note = |hz: f32| {
        Synth::square(hz)
            .attack(0.002)
            .decay(0.11)
            .seconds(0.16)
            .lowpass_hz(5200.0)
            .gain(0.13)
            .layer(
                Synth::triangle(hz * 2.0)
                    .attack(0.002)
                    .decay(0.16)
                    .seconds(0.22)
                    .gain(0.12),
            )
    };
    w.sounds([
        (
            "place",
            Synth::triangle(260.0)
                .slide(28.0)
                .decay(0.09)
                .seconds(0.11)
                .gain(0.28)
                .layer(
                    Synth::square(130.0)
                        .decay(0.05)
                        .seconds(0.07)
                        .lowpass_hz(1800.0)
                        .gain(0.08),
                ),
        ),
        (
            "build",
            Synth::sine(520.0)
                .slide(18.0)
                .decay(0.06)
                .seconds(0.07)
                .gain(0.22),
        ),
        (
            "coin",
            Synth::square(988.0)
                .decay(0.05)
                .seconds(0.06)
                .lowpass_hz(6000.0)
                .gain(0.07)
                .layer(
                    Synth::sine(1319.0)
                        .attack(0.05)
                        .decay(0.14)
                        .seconds(0.20)
                        .gain(0.13),
                ),
        ),
        (
            "claim",
            Synth::triangle(523.0)
                .slide(24.0)
                .decay(0.24)
                .seconds(0.30)
                .gain(0.26)
                .layer(
                    Synth::sine(1046.0)
                        .attack(0.06)
                        .decay(0.24)
                        .seconds(0.32)
                        .gain(0.18),
                ),
        ),
        (
            "sell",
            Synth::sine(660.0)
                .slide(-12.0)
                .decay(0.12)
                .seconds(0.14)
                .gain(0.20),
        ),
        (
            "error",
            Synth::square(150.0)
                .slide(-10.0)
                .decay(0.08)
                .seconds(0.10)
                .lowpass_hz(900.0)
                .gain(0.14),
        ),
        (
            "ticket",
            Synth::triangle(1568.0)
                .decay(0.07)
                .seconds(0.09)
                .gain(0.16)
                .layer(
                    Synth::triangle(2093.0)
                        .attack(0.04)
                        .decay(0.10)
                        .seconds(0.16)
                        .gain(0.12),
                ),
        ),
        (
            "upgrade",
            Synth::square(392.0)
                .slide(48.0)
                .decay(0.20)
                .seconds(0.26)
                .lowpass_hz(4200.0)
                .gain(0.12)
                .layer(
                    Synth::sine(784.0)
                        .slide(48.0)
                        .attack(0.03)
                        .decay(0.24)
                        .seconds(0.30)
                        .gain(0.18),
                ),
        ),
        (
            "repair",
            Synth::noise()
                .highpass_hz(2400.0)
                .decay(0.04)
                .seconds(0.06)
                .gain(0.16)
                .layer(
                    Synth::square(330.0)
                        .slide(36.0)
                        .attack(0.03)
                        .decay(0.09)
                        .seconds(0.14)
                        .lowpass_hz(3000.0)
                        .gain(0.12),
                ),
        ),
        ("note_c5", note(523.25)),
        ("note_e5", note(659.25)),
        ("note_g5", note(783.99)),
        ("note_c6", note(1046.5)),
        (
            "fever_start",
            Synth::saw(220.0)
                .slide(30.0)
                .attack(0.02)
                .decay(0.5)
                .sustain(0.3)
                .seconds(0.6)
                .lowpass_hz(3600.0)
                .gain(0.14)
                .layer(
                    Synth::square(440.0)
                        .slide(30.0)
                        .attack(0.1)
                        .decay(0.4)
                        .seconds(0.6)
                        .lowpass_hz(5000.0)
                        .gain(0.08),
                ),
        ),
        (
            "fever_pulse",
            Synth::square(110.0)
                .decay(0.06)
                .seconds(0.08)
                .lowpass_hz(700.0)
                .gain(0.09),
        ),
        (
            "vip",
            Synth::triangle(1760.0)
                .vibrato_hz(9.0)
                .vibrato_depth(0.3)
                .decay(0.35)
                .seconds(0.45)
                .gain(0.14)
                .layer(
                    Synth::sine(2637.0)
                        .attack(0.08)
                        .decay(0.35)
                        .seconds(0.5)
                        .gain(0.10),
                ),
        ),
        (
            "tap",
            Synth::square(1200.0)
                .decay(0.015)
                .release(0.01)
                .seconds(0.03)
                .lowpass_hz(4000.0)
                .gain(0.08),
        ),
    ]);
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
    let wants_recenter = input
        .messages()
        .iter()
        .any(|text| matches!(HudMessage::parse(text), Some(HudMessage::Recenter)));
    let room_centre = wants_recenter.then(|| floor_centre(&w.resource::<Arcade>()));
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
    if input
        .pointer_events()
        .iter()
        .any(|edge| edge.phase == PointerPhase::Down)
    {
        lens.motion.stop();
    }
    for text in input.messages() {
        match HudMessage::parse(text) {
            Some(HudMessage::ZoomIn) => {
                let zoom = lens.view.zoom;
                lens.motion.zoom_by(zoom, viewport / 2.0, 1.35);
            }
            Some(HudMessage::ZoomOut) => {
                let zoom = lens.view.zoom;
                lens.motion.zoom_by(zoom, viewport / 2.0, 1.0 / 1.35);
            }
            Some(HudMessage::Recenter) => {
                if let Some(centre) = room_centre {
                    let target_zoom = if viewport.min_element() > 0.0 {
                        fitting_zoom(viewport)
                    } else {
                        1.0
                    };
                    lens.motion.focus(centre, target_zoom, viewport / 2.0);
                }
            }
            _ => {}
        }
    }
    let gestures = lens.tracking.step(&down, &lifts);
    let view_snapshot = lens.view;
    drop(lens);
    let mut ghost_drag = w.resource::<Player>().ui.ghost_dragging;
    if !tool_drags && viewport != Vec2::ZERO {
        if let (Ok(catalog), Ok(atlas)) = (
            w.table::<Catalog>(catalog::TABLE),
            w.table::<atlas::Atlas>(atlas::TABLE),
        ) {
            for gesture in &gestures {
                if let Gesture::DragStart { from } = *gesture {
                    let at = view_snapshot.to_world(viewport, from);
                    let arcade = w.resource::<Arcade>();
                    let mut player = w.resource_mut::<Player>();
                    if play::grab_ghost(&arcade, &mut player.ui, catalog, atlas, at) {
                        ghost_drag = true;
                    }
                }
            }
        }
    }
    let camera_can_pan = !tool_drags && !ghost_drag;
    let mut lens = w.resource_mut::<Lens>();
    let mut panned = false;
    for gesture in &gestures {
        match *gesture {
            Gesture::Drag { delta, .. } if camera_can_pan => {
                lens.view.pan(delta);
                lens.motion.feed(delta, dt);
                panned = true;
            }
            Gesture::DragEnd { .. } if camera_can_pan => {
                lens.motion.release();
            }
            Gesture::DragCancel if camera_can_pan => {
                lens.motion.stop();
            }
            Gesture::Pinch {
                centre,
                scale,
                delta,
            } => {
                lens.motion.stop();
                lens.view.pan(delta);
                lens.view.zoom_about(viewport, centre, scale);
            }
            _ => {}
        }
    }
    if camera_can_pan && !panned && matches!(lens.tracking, Tracking::Dragging { .. }) {
        lens.motion.hold(dt);
    }
    let mut edge_scrolling = false;
    if let ([contact], true) = (down.as_slice(), ghost_drag && viewport != Vec2::ZERO) {
        let push = view::edge_push(viewport, contact.position, EDGE_SCROLL_POINTS);
        if push != Vec2::ZERO {
            lens.motion.stop();
            let zoom = lens.view.zoom;
            lens.view.centre += Vec2::new(push.x, -push.y) * EDGE_SCROLL_SPEED * dt / zoom;
            edge_scrolling = true;
        }
    }
    let wheel = input.wheel().y;
    if wheel != 0.0 && viewport != Vec2::ZERO {
        lens.motion.target_zoom = None;
        let at = input.pointer().map_or(viewport / 2.0, |p| p.position);
        lens.view
            .zoom_about(viewport, at, math::exp2(-wheel / WHEEL_PER_DOUBLING));
    }
    let keys = input.stick("pan");
    if keys != Vec2::ZERO {
        lens.motion.stop();
        let zoom = lens.view.zoom;
        lens.view.centre += Vec2::new(keys.x, keys.y) * KEY_PAN_SPEED * dt / zoom;
    }
    let size = Arcade::PLOT_SIZE as f32;
    let (west, east) = (iso::to_world(0.0, size).x, iso::to_world(size, 0.0).x);
    let south = iso::to_world(size, size).y;
    let (min_bounds, max_bounds) = (Vec2::new(west, south), Vec2::new(east, 0.0));
    let mut view = lens.view;
    let camera_moving = lens
        .motion
        .step(&mut view, viewport, min_bounds, max_bounds, dt);
    view.clamp_centre(min_bounds, max_bounds);
    lens.view = view;
    drop(lens);
    if camera_moving {
        w.busy("camera gliding");
    }
    if edge_scrolling {
        w.busy("carrying an item at the border of the canvas");
    }
    gestures
}

/// The world centre of an arcade's floor, or of the starter room when no floor exists.
fn floor_centre(arcade: &Arcade) -> Vec2 {
    let mut count = 0.0f32;
    let mut sum = Vec2::ZERO;
    for tile in arcade.plot.tiles() {
        if arcade.plot.has_floor(tile) {
            sum += iso::to_world(tile.x as f32 + 0.5, tile.y as f32 + 0.5);
            count += 1.0;
        }
    }
    if count > 0.0 {
        sum / count
    } else {
        let (a, b) = Arcade::START_ROOM;
        iso::to_world((a.x + b.x + 1) as f32 / 2.0, (a.y + b.y + 1) as f32 / 2.0)
    }
}

/// Asks the host for its save and clock, loads the save it sends, and sends saves back.
fn keep(w: &mut World, input: &Input) {
    let (Ok(catalog), Ok(tuning), Ok(perks), Ok(combos)) = (
        w.table::<Catalog>(catalog::TABLE),
        w.table::<Tuning>(tuning::TABLE),
        w.table::<Perks>(perks::TABLE),
        w.table::<Combos>(combos::TABLE),
    ) else {
        return;
    };
    let hz = u64::from(ArcadeEmpire::HZ);
    let tick = w.tick();
    let world_ms = tick as f64 * 1000.0 / hz as f64;
    let mut framed_preset: Option<(presets::Preset, Vec2)> = None;
    {
        let mut session = w.resource_mut::<Session>();
        let mut arcade = w.resource_mut::<Arcade>();
        let mut player = w.resource_mut::<Player>();
        for text in input.messages() {
            if let Some(action) = text.strip_prefix("plan ") {
                let testing = session.career.is_some();
                let now = session.clock_offset_ms + world_ms;
                let known = session.known;
                let slot = if testing { &mut session.demo_plan } else { &mut session.plan };
                if let Some(record) = action.strip_prefix("load ") {
                    // Only extract the geometry. The saved balance and machine levels
                    // never cross into the branch that applies the blueprint.
                    match save::decode(record).and_then(|s| save::restore(&s, catalog, perks)) {
                        Ok(source) => slot.capture(&source),
                        Err(_) => player.ui.say("Could not load the blueprint.", tick),
                    }
                } else if action == "save" {
                    slot.capture(&arcade);
                    slot.preview(&arcade, catalog, tuning);
                    if known && !testing {
                        w.emit(format!("blueprint {}", save::encode(&arcade, now)));
                    }
                    player.ui.say("Blueprint saved.", tick);
                } else if action == "preview" {
                    slot.preview(&arcade, catalog, tuning);
                } else if let Some(price) = action.strip_prefix("apply ").and_then(|n| n.parse().ok()) {
                    match slot.build(&mut arcade, catalog, tuning, price) {
                        Ok(()) => {
                            player.ui = Ui { cheer: player.ui.cheer.counts_only(), ..Ui::default() };
                            player.ui.say(format!("Blueprint built for ${price}. Undo is available."), tick);
                            framed_preset = Some((presets::Preset::Starter, floor_centre(&arcade)));
                        }
                        Err(why) => player.ui.say(why, tick),
                    }
                }
                continue;
            }
            if let Some(archive) = text.strip_prefix("venue ") {
                if let Some((slot, record)) = archive.split_once(' ') {
                    if let Ok(slot) = slot.parse::<usize>() {
                        if session.portfolio.store(slot, record, catalog, perks).is_err() {
                            player.ui.say("Unable to load a saved branch.", tick);
                        }
                    }
                }
                continue;
            }
            let parsed = HudMessage::parse(text);
            let travel = match parsed {
                Some(HudMessage::Travel { slot, opening }) => Some((slot, opening)),
                Some(HudMessage::Franchise) => Some((1, true)),
                _ => None,
            };
            if let Some((slot, opening)) = travel {
                let now = session.clock_offset_ms + world_ms;
                let from = empire::district(arcade.location);
                let demo = session.career.is_some();
                let portfolio = if demo { &mut session.demo } else { &mut session.portfolio };
                match portfolio.travel(&mut arcade, slot, opening, now, catalog, tuning, perks) {
                    Ok((checkpoint, message)) => {
                        if !demo && session.known {
                            w.emit(format!("venue {from} {checkpoint}"));
                            w.emit(format!("save {}", save::encode(&arcade, now)));
                            session.saved_tick = tick;
                            session.saved_cash = arcade.cash;
                            session.saved_dirty = arcade.dirty;
                            session.saved_goal = arcade.board.claimed();
                            session.saved_revision = arcade.revision;
                        }
                        player.ui = Ui {
                            cheer: player.ui.cheer.counts_only(),
                            ..Ui::default()
                        };
                        player.ui.say(message, tick);
                        framed_preset = Some((presets::Preset::Starter, floor_centre(&arcade)));
                    }
                    Err(message) => player.ui.say(message, tick),
                }
                continue;
            }
            if let Some(HudMessage::Preset { name }) = parsed {
                let Some(preset) = presets::Preset::parse(&name) else {
                    continue;
                };
                if session.career.is_none() {
                    let checkpoint = save::encode(&arcade, session.clock_offset_ms + world_ms);
                    if session.known && (arcade.revision != session.saved_revision
                        || arcade.cash != session.saved_cash || arcade.dirty != session.saved_dirty)
                    {
                        // Capture even a build made just before the player opened the demo.
                        w.emit(format!("save {checkpoint}"));
                    }
                    session.career = Some(checkpoint);
                }
                session.demo = empire::Portfolio::default();
                session.demo_plan = blueprint::Slot::default();
                let mut back = presets::build(preset, catalog, tuning, perks, combos);
                back.revision = arcade.revision + 1;
                back.paths_revision = back.revision;
                let centre = floor_centre(&back);
                *arcade = back;
                player.ui = Ui {
                    cheer: player.ui.cheer.counts_only(),
                    ..Ui::default()
                };
                player.ui.say(preset.toast(), tick);
                framed_preset = Some((preset, centre));
                continue;
            }
            let returning = text == "return career";
            let (now_ms, loaded) = match parsed {
                Some(HudMessage::ReturnToCareer) => {
                    let Some(checkpoint) = session.career.clone() else { continue };
                    (session.clock_offset_ms + world_ms, Some(checkpoint))
                }
                Some(HudMessage::Start { now_ms }) => (now_ms, None),
                Some(HudMessage::Load { now_ms, text }) => (now_ms, Some(text)),
                _ => continue,
            };
            session.known = true;
            session.clock_offset_ms = now_ms - world_ms;
            session.saved_tick = tick;
            session.saved_cash = arcade.cash;
            session.saved_revision = arcade.revision;
            session.saved_goal = arcade.board.claimed();
            session.saved_dirty = arcade.dirty;
            let Some(text) = loaded else {
                continue;
            };
            let restored = save::decode(&text).and_then(|saved| {
                let mut back = save::restore(&saved, catalog, perks)?;
                let away = save::welcome_back(&mut back, &saved, now_ms, tuning, perks);
                Ok((back, away))
            });
            match restored {
                Ok((mut back, away)) => {
                    session.career = None;
                    if returning {
                        framed_preset = Some((presets::Preset::Starter, floor_centre(&back)));
                    }
                    back.revision = arcade.revision + 1;
                    back.paths_revision = back.revision;
                    *arcade = back;
                    player.ui = Ui {
                        cheer: player.ui.cheer.counts_only(),
                        ..Ui::default()
                    };
                    if away.earned > 0 {
                        let welcome = format!(
                            "Welcome back! You earned ${} while you were away.",
                            away.earned
                        );
                        player.ui.say(welcome, tick);
                    }
                    if away.earned > 0 && away.seconds >= 60.0 {
                        let minutes = (away.seconds / 60.0).floor().min(f64::from(u32::MAX));
                        player.ui.cheer.welcome = Welcome {
                            show: true,
                            away_minutes: minutes as u32,
                            earned: away.earned,
                            tip: hud::welcome_tip(&arcade, catalog, perks),
                        };
                    }
                    session.saved_tick = tick;
                    session.saved_cash = arcade.cash - away.earned;
                    session.saved_revision = arcade.revision;
                    session.saved_goal = arcade.board.claimed();
                    session.saved_dirty = arcade.dirty;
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
        } else if session.career.is_none() {
            let rebuilt = arcade.revision != session.saved_revision
                || arcade.board.claimed() != session.saved_goal;
            let changed =
                rebuilt || arcade.cash != session.saved_cash || arcade.dirty != session.saved_dirty;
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
                session.saved_goal = arcade.board.claimed();
                session.saved_dirty = arcade.dirty;
            }
        }
    }
    if let Some((preset, centre)) = framed_preset {
        let mut lens = w.resource_mut::<Lens>();
        let viewport = lens.viewport;
        let zoom = if viewport.min_element() > 0.0 {
            preset.framing_zoom(viewport.x, viewport.y)
        } else {
            preset.framing_zoom(1280.0, 800.0)
        };
        lens.motion.stop();
        lens.view.centre = centre;
        lens.view.zoom = zoom;
    }
}

/// Applies the HUD's messages, the shortcut keys and the pointer gestures to the arcade.
fn play(w: &mut World, input: &Input, gestures: &[Gesture], beat: &mut Beat) {
    let (Ok(catalog), Ok(atlas), Ok(tuning), Ok(perks)) = (
        w.table::<Catalog>(catalog::TABLE),
        w.table::<atlas::Atlas>(atlas::TABLE),
        w.table::<Tuning>(tuning::TABLE),
        w.table::<Perks>(perks::TABLE),
    ) else {
        return;
    };
    let (view, viewport) = {
        let lens = w.resource::<Lens>();
        (lens.view, lens.viewport)
    };
    let world = |screen: Vec2| view.to_world(viewport, screen);
    let floor = |screen: Vec2| iso::to_floor(world(screen));
    let focus = play::tile_of(iso::to_floor(view.centre));
    let tick = w.tick();
    let down: Vec<Vec2> = input
        .pointers()
        .iter()
        .filter(|pointer| pointer.down)
        .map(|pointer| pointer.position)
        .collect();
    let hovers = {
        let seen = w.resource::<Lens>().pointer_seen;
        let at = input.pointer().map_or(seen, |pointer| pointer.position);
        if at != seen {
            w.resource_mut::<Lens>().pointer_seen = at;
        }
        at != seen && down.is_empty()
    };
    let mut lifted_at = None;
    let feedback = {
        let mut arcade = w.resource_mut::<Arcade>();
        let mut player = w.resource_mut::<Player>();
        let mut table = play::Table {
            arcade: &mut arcade,
            ui: &mut player.ui,
            catalog,
            atlas,
            tuning,
            perks,
            tick,
            focus,
            feedback: Vec::new(),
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
        if viewport != Vec2::ZERO {
            for gesture in gestures {
                match *gesture {
                    Gesture::Tap { at } => table.tap(world(at), view.zoom),
                    Gesture::LongPress { at } => {
                        if table.lift(world(at)) {
                            lifted_at = Some(at);
                        }
                    }
                    Gesture::DragStart { from } => {
                        if table.ui.ghost_dragging {
                            table.drag_ghost(world(from));
                        } else {
                            table.drag(DragPhase::Start, floor(from), floor(from));
                        }
                    }
                    Gesture::Drag { from, to, .. } => {
                        if table.ui.ghost_dragging {
                            table.drag_ghost(world(to));
                        } else {
                            table.drag(DragPhase::Move, floor(from), floor(to));
                        }
                    }
                    Gesture::DragEnd { from, to } => {
                        if table.ui.ghost_dragging {
                            table.drop_ghost(world(to));
                        } else {
                            table.drag(DragPhase::End, floor(from), floor(to));
                        }
                    }
                    Gesture::DragCancel | Gesture::Pinch { .. } => table.cancel_carry(),
                }
            }
            // A contact that holds still carries the preview on while the camera scrolls.
            if let ([at], true) = (down.as_slice(), table.ui.ghost_dragging) {
                table.drag_ghost(world(*at));
            }
            if let Some(pointer) = input.pointer().filter(|_| hovers) {
                let point = floor(pointer.position);
                table.ui.hover = play::tile_of(point);
                table.ui.hover_point = [point.0, point.1];
                table.ui.hovering = true;
            }
        }
        play::remember(table.arcade, table.ui, catalog);
        table.feedback
    };
    if let Some(at) = lifted_at {
        w.resource_mut::<Lens>().tracking.grab(at);
    }
    let mut lifted = false;
    let mut effects = w.resource_mut::<scene::Effects>();
    for cue in feedback {
        match cue {
            Feedback::Placed { id, tile } => {
                effects.trigger_drop(id, tick);
                effects.spawn_popup(tile, "fx/sparkle", tick);
                effects.burst(tile, scene::SPARK_CYAN, 18);
                beat.cues.push("place");
            }
            Feedback::Built { tile } => {
                effects.spawn_popup(tile, "fx/sparkle", tick);
                beat.cues.push("build");
            }
            Feedback::Sold => beat.cues.push("sell"),
            Feedback::Claimed { cash } => {
                effects.spawn_popup(focus, "fx/sparkle", tick);
                effects.burst(focus, scene::SPARK_GOLD, 24);
                beat.gain += cash;
                beat.cues.push("claim");
            }
            Feedback::Refused => beat.cues.push("error"),
            Feedback::Collected { tile } => effects.spawn_popup(tile, "fx/sparkle", tick),
            Feedback::QuickFixed { tile, tip } => {
                effects.spawn_popup(tile, "fx/coin", tick);
                beat.gain += tip;
            }
            Feedback::Upgraded { id, tile, level } => {
                effects.trigger_drop(id, tick);
                effects.spawn_popup(tile, "fx/sparkle", tick);
                effects.burst(tile, scene::SPARK_GOLD, 24);
                if level >= u32::from(objects::MAX_LEVEL) {
                    effects.burst(tile, scene::SPARK_MAGENTA, 30);
                }
                beat.cues.push("upgrade");
            }
            Feedback::Boosted => beat.cues.push("claim"),
            Feedback::Selected => beat.cues.push("tap"),
            Feedback::Lifted { .. } => {
                beat.cues.push("tap");
                lifted = true;
            }
        }
    }
    if lifted {
        w.emit("haptic lift");
    }
}

/// Runs the arcade for one tick and tells the player what happened.
fn simulate(w: &mut World, beat: &mut Beat) {
    let (Ok(catalog), Ok(tuning), Ok(perks), Ok(combos)) = (
        w.table::<Catalog>(catalog::TABLE),
        w.table::<Tuning>(tuning::TABLE),
        w.table::<Perks>(perks::TABLE),
        w.table::<Combos>(combos::TABLE),
    ) else {
        return;
    };
    let clock = Clock {
        tick: w.tick(),
        hz: ArcadeEmpire::HZ,
    };
    let tick = clock.tick;
    let focus = play::tile_of(iso::to_floor(w.resource::<Lens>().view.centre));
    let mut arcade = w.resource_mut::<Arcade>();
    let mut dice = || w.rand(0.0f32..1.0);
    let events = arcade.step(catalog, tuning, perks, combos, clock, &mut dice);
    let open = !arcade.crowd.customers.is_empty()
        || arcade.arrivals_per_minute(catalog, tuning, perks) > 0.0;
    if open {
        w.busy("the arcade is open: customers come and go");
    }
    if arcade.hype.in_fever() && tick % PULSE_GAP_TICKS == 0 {
        beat.cues.push("fever_pulse");
    }
    let mut player = w.resource_mut::<Player>();
    play::preview_combos(&arcade, &mut player.ui, catalog, combos);
    let mut effects = w.resource_mut::<scene::Effects>();
    let mut gate = w.resource_mut::<AudioGate>();
    let mut haptic = false;
    for event in events {
        match event {
            Event::LevelUp { level } => {
                let unlocks = hud::unlocks_at(catalog, perks, level);
                let toast = if level <= 10 && !unlocks.is_empty() {
                    format!("Level {level}! New items in the shop.")
                } else if unlocks.is_empty() {
                    format!("Level {level}! Your arcade is growing.")
                } else {
                    format!("Level {level}! Unlocked {unlocks}.")
                };
                player.ui.say(toast, tick);
                player.ui.cheer.level_up(level, unlocks, tick);
                gate.fanfare(tick, &LEVEL_FANFARE);
                effects.burst(focus, scene::SPARK_GOLD, 36);
                effects.burst(focus.offset(-1, 1), scene::SPARK_CYAN, 24);
                effects.burst(focus.offset(1, -1), scene::SPARK_MAGENTA, 24);
                effects.shake(tick, 2.5, 24);
                haptic = true;
            }
            Event::Broke { name } => {
                player.ui.say(format!("The {name} broke down."), tick);
                beat.cues.push("error");
            }
            Event::Paid { tile, amount, .. } => {
                effects.spawn_popup(tile, "fx/coin", tick);
                beat.gain += amount;
                beat.cues.push("coin");
            }
            Event::FeverStart => {
                player.ui.say("Fever! Every play pays half more.", tick);
                effects.burst(focus, scene::SPARK_MAGENTA, 36);
                effects.burst(focus.offset(-2, 0), scene::SPARK_CYAN, 24);
                effects.burst(focus.offset(0, -2), scene::SPARK_GOLD, 24);
                effects.shake(tick, 3.0, 30);
                beat.cues.push("fever_start");
                haptic = true;
            }
            Event::FeverEnd { earned } => {
                player
                    .ui
                    .say(format!("The Fever is over. It earned ${earned}."), tick);
            }
            Event::ComboFound { id, name } => {
                let bonus = combos.get(&id).map(hud::bonus_text).unwrap_or_default();
                player.ui.say(format!("Combo found: {name}!"), tick);
                player.ui.cheer.combo(name, bonus, tick);
                gate.fanfare(tick, &COMBO_FANFARE);
                let members = arcade
                    .combos
                    .active
                    .iter()
                    .find(|combo| combo.id == id)
                    .map(|combo| combo.members.clone())
                    .unwrap_or_default();
                let tiles = members
                    .iter()
                    .filter_map(|member| arcade.objects.get(*member))
                    .map(|placed| placed.at);
                for (index, tile) in tiles.take(3).enumerate() {
                    effects.burst(tile, [scene::SPARK_CYAN, scene::SPARK_MAGENTA][index % 2], 24);
                }
                effects.shake(tick, 2.0, 20);
                haptic = true;
            }
            Event::Fixed { tile, .. } => {
                effects.spawn_popup(tile, "fx/sparkle", tick);
                effects.burst(tile, scene::SPARK_CYAN, 18);
                beat.cues.push("repair");
            }
            Event::TicketsRedeemed { tile, amount, .. } => {
                effects.spawn_popup(tile, "fx/ticket", tick);
                beat.gain += amount;
                beat.cues.push("ticket");
            }
            Event::Jackpot { tile, .. } => {
                effects.spawn_popup(tile, "fx/star", tick);
                effects.burst(tile, scene::SPARK_GOLD, 24);
                gate.fanfare(tick, &JACKPOT_FANFARE);
            }
            Event::PopCollected {
                tile,
                amount,
                early,
                ..
            } => {
                effects.spawn_popup(tile, "fx/coin", tick);
                beat.gain += amount;
                if early {
                    effects.burst(tile, scene::SPARK_GOLD, 36);
                    effects.shake(tick, 2.0, 18);
                    gate.fanfare(tick, &JACKPOT_FANFARE);
                    haptic = true;
                } else {
                    beat.cues.push("coin");
                }
            }
            Event::VipArrived { .. } => {
                player
                    .ui
                    .say("A VIP is here. Serve the VIP for a big tip.", tick);
                beat.cues.push("vip");
            }
            Event::VipServed { tile, tip } => {
                player.ui.say(format!("The VIP left a ${tip} tip!"), tick);
                effects.spawn_popup(tile, "fx/vip", tick);
                effects.burst(tile, scene::SPARK_GOLD, 30);
                beat.gain += tip;
                beat.cues.push("vip");
            }
            Event::Franchised { .. } => {
                gate.fanfare(tick, &LEVEL_FANFARE);
                effects.burst(focus, scene::SPARK_GOLD, 36);
                effects.burst(focus.offset(-1, 1), scene::SPARK_MAGENTA, 30);
            }
        }
    }
    if haptic {
        w.emit("haptic success");
    }
}

/// Plays the tick's sounds and counts its gain. Two fanfares that share a note at a tick play
/// it once. A muted world plays nothing and keeps no notes for later.
fn sound(w: &mut World, beat: Beat, muted: bool) {
    let tick = w.tick();
    if beat.gain > 0 {
        w.resource_mut::<Player>().ui.cheer.gained(beat.gain);
    }
    let mut plays: Vec<(String, f32)> = Vec::new();
    {
        let mut gate = w.resource_mut::<AudioGate>();
        let notes = gate.due(tick);
        if muted {
            return;
        }
        let fanfare = !notes.is_empty();
        let mut heard: Vec<&'static str> = Vec::new();
        for cue in beat.cues {
            if heard.contains(&cue) || !gate.admits(cue, tick, fanfare) {
                continue;
            }
            let step = (tick.wrapping_add(heard.len() as u64).wrapping_mul(29) % 11) as f32;
            plays.push((cue.to_owned(), 0.96 + step * 0.01));
            heard.push(cue);
        }
        for note in notes {
            if !plays.iter().any(|(name, _)| *name == note.0) {
                plays.push(note);
            }
        }
    }
    for (name, pitch) in plays {
        w.play(&name).ui().pitch(pitch).start();
    }
}

fn publish(w: &World) {
    let (Ok(catalog), Ok(tuning), Ok(perks), Ok(combos)) = (
        w.table::<Catalog>(catalog::TABLE),
        w.table::<Tuning>(tuning::TABLE),
        w.table::<Perks>(perks::TABLE),
        w.table::<Combos>(combos::TABLE),
    ) else {
        return;
    };
    let mut hud = hud::snapshot(
        &w.resource::<Arcade>(),
        &w.resource::<Player>().ui,
        catalog,
        tuning,
        perks,
        combos,
        w.tick(),
        ArcadeEmpire::HZ,
    );
    let session = w.resource::<Session>();
    hud.testing = session.career.is_some();
    hud.plan = if hud.testing { &session.demo_plan } else { &session.plan }.hud.clone();
    let portfolio = if hud.testing { &session.demo } else { &session.portfolio };
    let now = session.clock_offset_ms + w.tick() as f64 * 1000.0 / f64::from(ArcadeEmpire::HZ);
    hud.branches = portfolio.rows(&w.resource::<Arcade>(), now, tuning, perks);
    w.publish_record(&hud);
}

/// The largest half step of zoom that shows the starting land on a screen of this size.
fn fitting_zoom(viewport: Vec2) -> f32 {
    let fit = (viewport.x / 400.0).min(viewport.y / 320.0);
    ((fit * 2.0).floor() / 2.0).clamp(1.0, 3.0)
}
