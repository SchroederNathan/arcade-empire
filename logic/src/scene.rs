//! Draws the simulation: one sprite entity for each thing the player sees.
use crate::atlas::{self, Atlas};
use crate::grid::{Side, Tile};
use crate::iso;
use crate::plot::Plot;
use crate::{Arcade, Lens};
use exact_game::asset::AlphaMode;
use exact_game::*;

pub const CAMERA_Z: f32 = 1000.0;
/// The camera's view height in art pixels before the host reports its canvas size.
pub const DEFAULT_VIEW_HEIGHT: f32 = 844.0;

const GROUND_Z: f32 = -10.0;
const BACK_WALL_BIAS: f32 = 0.1;
const CURB_BIAS: f32 = 0.9;

/// What a sprite of the plot shows. The scene replaces these sprites after a layout change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub enum LayoutKind {
    #[default]
    Ground,
    Wall,
}

#[derive(Default, Component)]
pub struct Layout {
    pub kind: LayoutKind,
    pub tile: Tile,
}

/// The layout revision that the plot sprites show.
#[derive(Default, Resource)]
pub struct Shown {
    pub revision: u32,
}

/// Makes the sprites and the camera match the simulation.
pub fn sync(w: &mut World) {
    if w.try_resource::<Shown>().is_none() {
        w.insert_resource(Shown::default());
    }
    let revision = w.resource::<Arcade>().revision;
    if w.resource::<Shown>().revision != revision {
        let stale: Vec<Entity> = w.query::<&Layout>().iter().map(|(e, _)| e).collect();
        for entity in stale {
            w.despawn(entity);
        }
        let sprites = layout_sprites(w);
        for sprite in sprites {
            w.spawn(sprite);
        }
        w.resource_mut::<Shown>().revision = revision;
    }
    aim_camera(w);
}

fn aim_camera(w: &mut World) {
    let (view, viewport) = {
        let lens = w.resource::<Lens>();
        (lens.view, lens.viewport)
    };
    let height = if viewport == Vec2::ZERO {
        DEFAULT_VIEW_HEIGHT
    } else {
        view.visible_height(viewport)
    };
    let position = Vec3::new(view.centre.x, view.centre.y, CAMERA_Z);
    if w.require::<Transform>("camera").position != position {
        w.require_mut::<Transform>("camera").position = position;
    }
    let projection = Projection::Orthographic {
        height,
        integer_scale: false,
    };
    if w.require::<Camera>("camera").projection != projection {
        w.require_mut::<Camera>("camera").projection = projection;
    }
}

/// A sprite of a 1 by 1 tile image whose south corner is on the image's bottom edge.
fn tile_sprite(atlas: &Atlas, name: &str, tile: Tile, z: f32) -> Option<(Transform, Sprite)> {
    let frame = atlas.find(name)?;
    let south = iso::to_world((tile.x + 1) as f32, (tile.y + 1) as f32);
    Some((
        Transform::at(south.x, south.y, z),
        Sprite {
            anchor: Vec2::new(0.5, 0.0),
            frame: frame.frame(),
            alpha: AlphaMode::Mask,
            ..Sprite::new(atlas::TEXTURE, [f32::from(frame.w), f32::from(frame.h)])
        },
    ))
}

fn ground_name(plot: &Plot, tile: Tile) -> String {
    match plot.floor(tile) {
        Some(style) => format!("floors/{style}"),
        None if plot.is_owned(tile) => "ground/lot".to_owned(),
        None => "ground/grass".to_owned(),
    }
}

fn layout_sprites(w: &World) -> Vec<(Transform, Sprite, Layout)> {
    let arcade = w.resource::<Arcade>();
    let plot = &arcade.plot;
    let Ok(atlas) = w.table::<Atlas>(atlas::TABLE) else {
        return Vec::new();
    };
    let mut sprites = Vec::new();
    let mut push = |name: &str, tile: Tile, z: f32, kind: LayoutKind| {
        if let Some((transform, sprite)) = tile_sprite(atlas, name, tile, z) {
            sprites.push((transform, sprite, Layout { kind, tile }));
        }
    };
    for tile in plot.tiles() {
        push(&ground_name(plot, tile), tile, GROUND_Z, LayoutKind::Ground);
    }
    for (edge, _, door) in plot.walls() {
        let style = &plot.wall_style;
        let (tile, part, bias) = match (plot.has_floor(edge.near()), edge.side, door) {
            (true, Side::North, false) => (edge.near(), "back_n", BACK_WALL_BIAS),
            (true, Side::North, true) => (edge.near(), "door_n", BACK_WALL_BIAS),
            (true, Side::West, false) => (edge.near(), "back_w", BACK_WALL_BIAS),
            (true, Side::West, true) => (edge.near(), "door_w", BACK_WALL_BIAS),
            (false, Side::North, false) => (edge.far(), "curb_s", CURB_BIAS),
            (false, Side::North, true) => (edge.far(), "gate_s", CURB_BIAS),
            (false, Side::West, false) => (edge.far(), "curb_e", CURB_BIAS),
            (false, Side::West, true) => (edge.far(), "gate_e", CURB_BIAS),
        };
        let z = iso::depth(tile.x as f32, tile.y as f32) + bias;
        push(&format!("walls/{style}/{part}"), tile, z, LayoutKind::Wall);
    }
    sprites
}
