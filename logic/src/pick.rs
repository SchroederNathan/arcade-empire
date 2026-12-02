//! Where an item's sprite stands in the world, and which item or jackpot a world point hits.
//!
//! The scene draws an item from `standing`, and a tap is tested against the same record, so
//! the picture and the hit test cannot disagree.
use crate::arcade::Arcade;
use crate::atlas::{Atlas, AtlasSprite};
use crate::catalog::{Catalog, ItemDef};
use crate::crowd::Pop;
use crate::grid::{Rotation, Tile};
use crate::iso;
use crate::objects::Objects;
use exact_game::Vec2;

/// The width and height of a jackpot star, in art pixels.
pub const POP_SIZE: f32 = 22.0;
/// How far the star floats above the top of its machine.
pub const POP_RISE: f32 = 14.0;
/// How far the star floats above the middle of a tile when its machine is gone.
pub const POP_TILE_RISE: f32 = 40.0;
/// How high the star hops.
pub const POP_HOP: f32 = 7.0;

/// The idle sprite of an item as it stands in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing<'a> {
    pub frame: &'a AtlasSprite,
    /// The world position of the sprite's lower left corner.
    pub min: Vec2,
    /// The world position of the south corner of the footprint. The sprite's bottom edge is
    /// on it.
    pub south: Vec2,
    /// The draw depth of the footprint's front tile.
    pub front: f32,
}

/// The idle sprite of an item whose rotated footprint has its north corner at `at`.
pub fn standing<'a>(
    atlas: &'a Atlas,
    def: &ItemDef,
    at: Tile,
    rotation: Rotation,
) -> Option<Standing<'a>> {
    let name = format!("{}/idle.{}.0", def.sprite, def.drawn_rotation(rotation));
    let frame = atlas.find(&name)?;
    let t = def.footprint().rotated(rotation);
    let south = iso::to_world((at.x + t.width) as f32, (at.y + t.depth) as f32);
    let anchor_x = t.width as f32 / (t.width + t.depth) as f32;
    Some(Standing {
        frame,
        min: Vec2::new(south.x - anchor_x * f32::from(frame.w), south.y),
        south,
        front: iso::depth((at.x + t.width - 1) as f32, (at.y + t.depth - 1) as f32),
    })
}

impl Standing<'_> {
    /// The part of the sprite's width that lies left of the south corner.
    pub fn anchor_x(&self) -> f32 {
        (self.south.x - self.min.x) / f32::from(self.frame.w)
    }

    /// The world position of the middle of the sprite's top edge.
    pub fn top(&self) -> Vec2 {
        Vec2::new(
            self.min.x + f32::from(self.frame.w) * 0.5,
            self.south.y + f32::from(self.frame.h),
        )
    }

    /// Whether a world point is on a solid pixel of the sprite.
    pub fn covers(&self, world: Vec2) -> bool {
        let at = world - self.min;
        let (w, h) = (f32::from(self.frame.w), f32::from(self.frame.h));
        if at.x < 0.0 || at.y < 0.0 || at.x >= w || at.y >= h {
            return false;
        }
        let (col, up) = (at.x as u16, at.y as u16);
        self.frame.solid_at(col, self.frame.h - 1 - up)
    }
}

/// The placed item whose sprite a world point hits. When the sprites of two items cover the
/// point, the item that is drawn in front wins.
pub fn object_at(world: Vec2, objects: &Objects, catalog: &Catalog, atlas: &Atlas) -> Option<u32> {
    objects
        .iter()
        .filter_map(|placed| {
            let def = catalog.item(&placed.item)?;
            let stand = standing(atlas, def, placed.at, placed.rotation)?;
            stand
                .covers(world)
                .then_some((stand.front, -stand.south.y, placed.id))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)))
        .map(|(_, _, id)| id)
}

/// The middle of the bottom edge of a jackpot star before it hops, and its draw depth.
pub fn pop_anchor(pop: &Pop, objects: &Objects, catalog: &Catalog, atlas: &Atlas) -> (Vec2, f32) {
    let machine = objects.get(pop.object).and_then(|placed| {
        let def = catalog.item(&placed.item)?;
        standing(atlas, def, placed.at, placed.rotation)
    });
    match machine {
        Some(stand) => (stand.top() + Vec2::new(0.0, POP_RISE), stand.front),
        None => {
            let (x, y) = (pop.tile.x as f32, pop.tile.y as f32);
            let middle = iso::to_world(x + 0.5, y + 0.5);
            (middle + Vec2::new(0.0, POP_TILE_RISE), iso::depth(x, y))
        }
    }
}

/// The waiting jackpot whose star a world point hits. The star takes `pad` art pixels more on
/// each side, and the height of its hop above. The star in front wins.
pub fn pop_at(
    world: Vec2,
    arcade: &Arcade,
    catalog: &Catalog,
    atlas: &Atlas,
    pad: f32,
) -> Option<u32> {
    let half = POP_SIZE * 0.5 + pad;
    arcade
        .pops
        .iter()
        .filter_map(|pop| {
            let (bottom, front) = pop_anchor(pop, &arcade.objects, catalog, atlas);
            let inside = (world.x - bottom.x).abs() <= half
                && world.y >= bottom.y - pad
                && world.y <= bottom.y + POP_SIZE + POP_HOP + pad;
            inside.then_some((front, -bottom.y, pop.id))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)))
        .map(|(_, _, id)| id)
}
