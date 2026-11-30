//! The items that stand in the arcade.
use crate::catalog::Catalog;
use crate::grid::{Rotation, Tile};
use exact_game::Data;

/// One placed item. `at` is the north corner tile of its rotated footprint.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Placed {
    pub id: u32,
    pub item: String,
    pub at: Tile,
    pub rotation: Rotation,
    /// From 1, new, to 0, broken.
    pub condition: f32,
    pub uses: u32,
    pub earned: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Objects {
    list: Vec<Placed>,
    last_id: u32,
}

impl Objects {
    pub fn iter(&self) -> impl Iterator<Item = &Placed> {
        self.list.iter()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn get(&self, id: u32) -> Option<&Placed> {
        self.list.iter().find(|placed| placed.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Placed> {
        self.list.iter_mut().find(|placed| placed.id == id)
    }

    /// Adds a new item in perfect condition and returns its id. Ids are never reused.
    pub fn add(&mut self, item: &str, at: Tile, rotation: Rotation) -> u32 {
        self.last_id += 1;
        self.list.push(Placed {
            id: self.last_id,
            item: item.to_owned(),
            at,
            rotation,
            condition: 1.0,
            uses: 0,
            earned: 0,
        });
        self.last_id
    }

    /// Puts back an item from a save with its own id.
    pub fn restore(&mut self, placed: Option<Placed>, last_id: u32) {
        self.list.extend(placed);
        let highest = self.list.iter().map(|placed| placed.id).max().unwrap_or(0);
        self.last_id = self.last_id.max(last_id).max(highest);
    }

    pub fn remove(&mut self, id: u32) -> Option<Placed> {
        let at = self.list.iter().position(|placed| placed.id == id)?;
        Some(self.list.remove(at))
    }

    /// The item that covers a tile.
    pub fn covering(&self, catalog: &Catalog, tile: Tile) -> Option<&Placed> {
        self.list.iter().find(|placed| {
            catalog
                .item(&placed.item)
                .is_some_and(|def| def.tiles(placed.at, placed.rotation).any(|t| t == tile))
        })
    }

    /// Every tile that an item covers, except the item `ignoring`.
    pub fn covered(&self, catalog: &Catalog, ignoring: Option<u32>) -> Vec<Tile> {
        let mut tiles: Vec<Tile> = self
            .list
            .iter()
            .filter(|placed| Some(placed.id) != ignoring)
            .filter_map(|placed| Some((placed, catalog.item(&placed.item)?)))
            .flat_map(|(placed, def)| def.tiles(placed.at, placed.rotation))
            .collect();
        tiles.sort_unstable();
        tiles
    }

    /// Takes the layout from `earlier` and keeps the condition and takings of the items that
    /// still exist. An undo uses it, so that it cannot repair a machine.
    pub fn rewind_to(&mut self, earlier: &Objects) {
        let mut list = earlier.list.clone();
        for placed in &mut list {
            if let Some(now) = self.get(placed.id) {
                placed.condition = now.condition;
                placed.uses = now.uses;
                placed.earned = now.earned;
            }
        }
        self.list = list;
        self.last_id = self.last_id.max(earlier.last_id);
    }
}
