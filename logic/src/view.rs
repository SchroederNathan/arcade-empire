//! The camera over the floor: where it looks and how far it is zoomed.
use crate::grid::Tile;
use crate::iso;
use exact_game::{Data, Vec2};

/// The camera state. `zoom` is screen points per art pixel.
#[derive(Clone, Copy, Debug, PartialEq, Data)]
pub struct View {
    pub centre: Vec2,
    pub zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            centre: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl View {
    pub const MIN_ZOOM: f32 = 0.5;
    pub const MAX_ZOOM: f32 = 4.0;

    /// The world position under a screen point. Screen y is down and world y is up.
    pub fn to_world(&self, viewport: Vec2, screen: Vec2) -> Vec2 {
        let from_centre = (screen - viewport / 2.0) / self.zoom;
        self.centre + Vec2::new(from_centre.x, -from_centre.y)
    }

    pub fn to_screen(&self, viewport: Vec2, world: Vec2) -> Vec2 {
        let from_centre = (world - self.centre) * self.zoom;
        viewport / 2.0 + Vec2::new(from_centre.x, -from_centre.y)
    }

    /// The tile under a screen point.
    pub fn tile_at(&self, viewport: Vec2, screen: Vec2) -> Tile {
        let (x, y) = iso::to_floor(self.to_world(viewport, screen));
        Tile::new(x.floor() as i32, y.floor() as i32)
    }

    /// Moves the camera so that the floor follows a pointer that moved by `screen_delta`.
    pub fn pan(&mut self, screen_delta: Vec2) {
        self.centre -= Vec2::new(screen_delta.x, -screen_delta.y) / self.zoom;
    }

    /// Multiplies the zoom by `factor` and keeps the world point under `screen` in place.
    pub fn zoom_about(&mut self, viewport: Vec2, screen: Vec2, factor: f32) {
        let anchor = self.to_world(viewport, screen);
        self.zoom = (self.zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        let moved = self.to_world(viewport, screen);
        self.centre += anchor - moved;
    }

    /// Keeps the camera centre inside a world rectangle.
    pub fn clamp_centre(&mut self, min: Vec2, max: Vec2) {
        self.centre = self.centre.clamp(min, max);
    }

    /// The height of the visible world in art pixels.
    pub fn visible_height(&self, viewport: Vec2) -> f32 {
        viewport.y / self.zoom
    }
}
