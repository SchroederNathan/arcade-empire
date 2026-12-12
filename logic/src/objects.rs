//! The items that stand in the arcade.
use crate::catalog::{Catalog, ItemDef};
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
    /// The player's price for the item: -2, -1, 0, 1 or 2 steps from the list price.
    pub price_step: i32,
    /// The machine's level, from 1 to `MAX_LEVEL`. A missing level reads as level 1.
    pub level: u8,
}

/// The top level of a machine.
pub const MAX_LEVEL: u8 = 5;

/// What one level of a machine does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MachineLevel {
    /// The share of the list price that the upgrade to the next level costs. Zero at the top.
    pub upgrade_cost: f32,
    /// What each play earns, as a multiple of level 1.
    pub pay: f32,
    /// How fast a play is, as a multiple of level 1.
    pub speed: f32,
    /// The chance that a paid play hits a jackpot.
    pub jackpot: f32,
    /// The share of the usual wear.
    pub wear: f32,
    /// The tickets for each play, as a multiple of level 1.
    pub tickets: f32,
    /// Appeal added to the item's own.
    pub appeal: u32,
}

/// The machine levels, level 1 first.
pub const MACHINE_LEVELS: [MachineLevel; MAX_LEVEL as usize] = [
    MachineLevel {
        upgrade_cost: 1.0,
        pay: 1.0,
        speed: 1.0,
        jackpot: 0.0075,
        wear: 1.0,
        tickets: 1.0,
        appeal: 0,
    },
    MachineLevel {
        upgrade_cost: 2.0,
        pay: 1.30,
        speed: 1.12,
        jackpot: 0.0125,
        wear: 0.9,
        tickets: 1.25,
        appeal: 2,
    },
    MachineLevel {
        upgrade_cost: 4.0,
        pay: 1.69,
        speed: 1.25,
        jackpot: 0.0175,
        wear: 0.8,
        tickets: 1.5,
        appeal: 4,
    },
    MachineLevel {
        upgrade_cost: 8.0,
        pay: 2.20,
        speed: 1.40,
        jackpot: 0.025,
        wear: 0.7,
        tickets: 1.75,
        appeal: 6,
    },
    MachineLevel {
        upgrade_cost: 0.0,
        pay: 2.86,
        speed: 1.57,
        jackpot: 0.035,
        wear: 0.6,
        tickets: 2.0,
        appeal: 8,
    },
];

/// The price steps a player can set, cheapest first, as (step, share of the list price,
/// share of the usual desire, mood added to each play).
pub const PRICE_STEPS: [(i32, f32, f32, f32); 5] = [
    (-2, 0.5, 1.3, 2.0),
    (-1, 0.75, 1.15, 1.0),
    (0, 1.0, 1.0, 0.0),
    (1, 1.5, 0.75, -3.0),
    (2, 2.0, 0.5, -6.0),
];

impl Placed {
    /// A machine's upkeep scales with its level.
    pub fn upkeep_per_minute(&self, def: &ItemDef) -> i64 {
        (def.upkeep_per_minute as f32 * self.stats().pay).round() as i64
    }

    /// The numbers for the machine's level.
    pub fn stats(&self) -> MachineLevel {
        MACHINE_LEVELS[usize::from(self.level.clamp(1, MAX_LEVEL)) - 1]
    }

    /// What the upgrade to the next level costs for an item with this list price. `None` at
    /// the top level.
    pub fn upgrade_cost(&self, list_price: u32) -> Option<i64> {
        (self.level.max(1) < MAX_LEVEL)
            .then(|| (list_price as f32 * self.stats().upgrade_cost).round() as i64)
    }

    /// The money spent on the machine's levels so far.
    pub fn invested(&self, list_price: u32) -> i64 {
        MACHINE_LEVELS[..usize::from(self.level.clamp(1, MAX_LEVEL)) - 1]
            .iter()
            .map(|level| (list_price as f32 * level.upgrade_cost).round() as i64)
            .sum()
    }

    fn pricing(&self) -> (i32, f32, f32, f32) {
        PRICE_STEPS
            .iter()
            .copied()
            .find(|step| step.0 == self.price_step)
            .unwrap_or(PRICE_STEPS[2])
    }

    /// The share of the list price that the player charges.
    pub fn price_factor(&self) -> f32 {
        self.pricing().1
    }

    /// How the price changes how much customers want the item.
    pub fn price_desire(&self) -> f32 {
        self.pricing().2
    }

    /// The mood that the price adds to each play.
    pub fn price_mood(&self) -> f32 {
        self.pricing().3
    }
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

    pub fn last_id(&self) -> u32 {
        self.last_id
    }

    pub fn set_last_id(&mut self, id: u32) {
        self.last_id = self.last_id.max(id);
    }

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
            price_step: 0,
            level: 1,
        });
        self.last_id
    }

    pub fn restore(&mut self, placed: Option<Placed>, last_id: u32) {
        self.list.extend(placed);
        let highest = self.list.iter().map(|placed| placed.id).max().unwrap_or(0);
        self.last_id = self.last_id.max(last_id).max(highest);
    }

    /// How many of an item stand in the arcade.
    pub fn copies(&self, item: &str) -> usize {
        self.list.iter().filter(|placed| placed.item == item).count()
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

    /// Takes the layout from `earlier` and keeps the condition, the takings and the level of the
    /// items that still exist. An undo uses it, so that it cannot repair a machine or take a
    /// paid level away.
    pub fn rewind_to(&mut self, earlier: &Objects) {
        let mut list = earlier.list.clone();
        for placed in &mut list {
            if let Some(now) = self.get(placed.id) {
                placed.condition = now.condition;
                placed.uses = now.uses;
                placed.earned = now.earned;
                placed.price_step = now.price_step;
                placed.level = now.level;
            }
        }
        self.list = list;
        self.last_id = self.last_id.max(earlier.last_id);
    }
}
