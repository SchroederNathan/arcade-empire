//! The isometric projection.
//!
//! Floor coordinates are in tile units: tile `(x, y)` covers `[x, x + 1]` by `[y, y + 1]`.
//! World coordinates are art pixels with y up, so one tile is a 64 by 32 diamond.
use exact_game::Vec2;

pub const TILE_WIDTH: f32 = 64.0;
pub const TILE_HEIGHT: f32 = 32.0;

/// The world position of a floor point.
pub fn to_world(x: f32, y: f32) -> Vec2 {
    Vec2::new((x - y) * TILE_WIDTH / 2.0, -(x + y) * TILE_HEIGHT / 2.0)
}

/// The floor point at a world position.
pub fn to_floor(world: Vec2) -> (f32, f32) {
    let across = world.x / (TILE_WIDTH / 2.0);
    let down = -world.y / (TILE_HEIGHT / 2.0);
    ((down + across) / 2.0, (down - across) / 2.0)
}

/// The draw order of a floor point. A larger depth is nearer to the viewer.
pub fn depth(x: f32, y: f32) -> f32 {
    x + y
}
