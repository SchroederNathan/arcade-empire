//! The camera over the floor: where it looks and how far it is zoomed.
use crate::grid::Tile;
use crate::iso;
use exact_game::{math, Data, Vec2};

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
    pub const MIN_ZOOM: f32 = 0.25;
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

/// How hard a contact near the border of the canvas pushes the camera outward, as a screen
/// direction with each part from -1 to 1. A contact farther than `band` points from every
/// border pushes nothing, and the push grows to 1 at the border.
pub fn edge_push(viewport: Vec2, at: Vec2, band: f32) -> Vec2 {
    let pull = |near: f32, far: f32| {
        let low = ((band - near) / band).clamp(0.0, 1.0);
        let high = ((band - far) / band).clamp(0.0, 1.0);
        high - low
    };
    Vec2::new(
        pull(at.x, viewport.x - at.x),
        pull(at.y, viewport.y - at.y),
    )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct PanMotion {
    pub velocity: Vec2,
    pub recent: Vec2,
    pub target_zoom: Option<f32>,
    pub zoom_anchor: Vec2,
    pub target_centre: Option<Vec2>,
}

impl PanMotion {
    const FLICK_MIN_SPEED: f32 = 160.0;
    const FLICK_MAX_SPEED: f32 = 2800.0;
    const DECEL_RATE: f32 = 5.4;
    const HOLD_DECAY: f32 = 22.0;
    const STOP_SPEED: f32 = 14.0;
    const EASE_RATE: f32 = 14.0;

    pub fn feed(&mut self, delta: Vec2, dt: f32) {
        self.velocity = Vec2::ZERO;
        self.target_centre = None;
        if dt > 0.0 {
            let instant = delta / dt;
            self.recent = if self.recent == Vec2::ZERO {
                instant
            } else {
                self.recent * 0.4 + instant * 0.6
            };
        }
    }

    pub fn hold(&mut self, dt: f32) {
        if self.recent != Vec2::ZERO && dt > 0.0 {
            self.recent *= math::exp(-Self::HOLD_DECAY * dt);
            if self.recent.length() < 8.0 {
                self.recent = Vec2::ZERO;
            }
        }
    }

    pub fn release(&mut self) {
        let speed = self.recent.length();
        if speed >= Self::FLICK_MIN_SPEED {
            let clamped = speed.min(Self::FLICK_MAX_SPEED);
            self.velocity = self.recent * (clamped / speed);
        } else {
            self.velocity = Vec2::ZERO;
        }
        self.recent = Vec2::ZERO;
    }

    pub fn stop(&mut self) {
        self.velocity = Vec2::ZERO;
        self.recent = Vec2::ZERO;
        self.target_centre = None;
        self.target_zoom = None;
    }

    pub fn zoom_by(&mut self, current: f32, anchor: Vec2, factor: f32) {
        let base = self.target_zoom.unwrap_or(current);
        self.target_zoom = Some((base * factor).clamp(View::MIN_ZOOM, View::MAX_ZOOM));
        self.zoom_anchor = anchor;
    }

    pub fn focus(&mut self, centre: Vec2, zoom: f32, anchor: Vec2) {
        self.velocity = Vec2::ZERO;
        self.recent = Vec2::ZERO;
        self.target_centre = Some(centre);
        self.target_zoom = Some(zoom.clamp(View::MIN_ZOOM, View::MAX_ZOOM));
        self.zoom_anchor = anchor;
    }

    pub fn step(
        &mut self,
        view: &mut View,
        viewport: Vec2,
        min: Vec2,
        max: Vec2,
        dt: f32,
    ) -> bool {
        let mut active = false;
        if self.velocity != Vec2::ZERO && dt > 0.0 {
            let before = view.centre;
            view.pan(self.velocity * dt);
            view.clamp_centre(min, max);
            if (view.centre.x - before.x).abs() < 1e-4 {
                self.velocity.x = 0.0;
            }
            if (view.centre.y - before.y).abs() < 1e-4 {
                self.velocity.y = 0.0;
            }
            self.velocity *= math::exp(-Self::DECEL_RATE * dt);
            if self.velocity.length() < Self::STOP_SPEED {
                self.velocity = Vec2::ZERO;
            } else {
                active = true;
            }
        }
        let blend = 1.0 - math::exp(-Self::EASE_RATE * dt.max(0.0));
        if let Some(target) = self.target_zoom {
            if (target - view.zoom).abs() < 0.005 {
                if viewport != Vec2::ZERO {
                    view.zoom_about(viewport, self.zoom_anchor, target / view.zoom);
                } else {
                    view.zoom = target;
                }
                self.target_zoom = None;
            } else {
                let next = view.zoom + (target - view.zoom) * blend;
                if viewport != Vec2::ZERO {
                    view.zoom_about(viewport, self.zoom_anchor, next / view.zoom);
                } else {
                    view.zoom = next;
                }
                active = true;
            }
        }
        if let Some(target) = self.target_centre {
            let diff = target - view.centre;
            if diff.length() < 0.5 {
                view.centre = target;
                self.target_centre = None;
            } else {
                view.centre += diff * blend;
                active = true;
            }
        }
        active
    }
}
