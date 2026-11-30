//! Arcade Empire: the world behind the canvas.
//!
//! The pure modules (`grid`, `plot`, `view`, …) hold the rules and know nothing of the engine's
//! world. This file and `scene` connect them to it: input goes in, sprites and the HUD come out.
pub mod arcade;
pub mod atlas;
pub mod build;
pub mod catalog;
pub mod gesture;
pub mod grid;
pub mod hud;
pub mod iso;
pub mod objects;
pub mod path;
pub mod play;
pub mod plot;
pub mod scene;
pub mod tuning;
pub mod ui;
pub mod view;

pub use arcade::Arcade;
use catalog::Catalog;
use exact_game::*;
use gesture::{Contact, Gesture, Lift, Tracking};
use tuning::Tuning;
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

/// Wheel movement that doubles the zoom.
const WHEEL_PER_DOUBLING: f32 = 400.0;

pub struct ArcadeEmpire;
impl Game for ArcadeEmpire {
    const ID: &'static str = "arcade-empire";
    const HZ: u32 = 60;
    const ASSETS: &'static [&'static str] = &[atlas::TEXTURE];
    const TABLES: &'static [asset::Table] = &[
        asset::Table::of::<atlas::Atlas>(atlas::TABLE),
        asset::Table::of::<Catalog>(catalog::TABLE),
        asset::Table::of::<Tuning>(tuning::TABLE),
    ];
    type Args = Options;

    fn actions() -> Actions {
        Actions::new()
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
    }

    fn paused(args: &Options) -> bool {
        args.paused
    }

    fn tick(w: &mut World, input: &Input, _: &Options) {
        steer_camera(w, input);
        scene::sync(w);
    }
}

/// Reads the pointers and the wheel, moves the view, and returns the taps for the game.
fn steer_camera(w: &mut World, input: &Input) -> Vec<Vec2> {
    let viewport = input.viewport();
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
    let mut taps = Vec::new();
    let mut lens = w.resource_mut::<Lens>();
    if viewport.min_element() > 0.0 {
        if lens.viewport == Vec2::ZERO {
            lens.view.zoom = fitting_zoom(viewport);
        }
        lens.viewport = viewport;
    }
    let viewport = lens.viewport;
    for gesture in lens.tracking.step(&down, &lifts) {
        match gesture {
            Gesture::Tap { at } => taps.push(at),
            Gesture::Drag { delta, .. } => lens.view.pan(delta),
            Gesture::Pinch {
                centre,
                scale,
                delta,
            } => {
                lens.view.pan(delta);
                lens.view.zoom_about(viewport, centre, scale);
            }
            Gesture::DragStart { .. } | Gesture::DragEnd { .. } => {}
        }
    }
    let wheel = input.wheel().y;
    if wheel != 0.0 && viewport != Vec2::ZERO {
        let at = input.pointer().map_or(viewport / 2.0, |p| p.position);
        lens.view
            .zoom_about(viewport, at, math::exp2(-wheel / WHEEL_PER_DOUBLING));
    }
    let size = Arcade::PLOT_SIZE as f32;
    let (west, east) = (iso::to_world(0.0, size).x, iso::to_world(size, 0.0).x);
    let south = iso::to_world(size, size).y;
    lens.view
        .clamp_centre(Vec2::new(west, south), Vec2::new(east, 0.0));
    taps
}

/// The largest half step of zoom that shows the starting land on a screen of this size.
fn fitting_zoom(viewport: Vec2) -> f32 {
    let fit = (viewport.x / 400.0).min(viewport.y / 320.0);
    ((fit * 2.0).floor() / 2.0).clamp(1.0, 3.0)
}
