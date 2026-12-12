//! Construction: every change to the land, the floor, the walls and the placed items is one
//! `Command`. `Arcade::apply` checks a command, charges for it, and records how to undo it.
use crate::arcade::Arcade;
use crate::blueprint::Blueprint;
use crate::catalog::{Behavior, Catalog, ItemDef, SurfaceDef};
use crate::grid::{Edge, Rotation, Tile};
use crate::ledger::LedgerReason;
use crate::objects::Objects;
use crate::path::Ground;
use crate::plot::{Plot, Wall};
use crate::tuning::Tuning;
use exact_game::{math, Data};

/// Each copy of an item costs this many times the copy before: machines, food and services,
/// and decorations.
pub const COPY_GROWTH_ARCADE: f32 = 1.18;
pub const COPY_GROWTH_SERVICE: f32 = 1.12;
pub const COPY_GROWTH_DECOR: f32 = 1.06;
/// The most interior walls and doors a plot holds, keeping every save under Exact's 16 KB cap.
pub const MAX_INTERIOR_WALLS: u32 = 180;
pub const MAX_DOORS: u32 = 32;
pub const LOANER_ITEM: &str = "cabinet_retro";

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    BuyLand {
        tile: Tile,
    },
    BuyLandRect {
        from: Tile,
        to: Tile,
    },
    BuildFloor {
        from: Tile,
        to: Tile,
        style: String,
    },
    ExpandFloor {
        from: Tile,
        to: Tile,
        style: String,
    },
    RemoveFloor {
        from: Tile,
        to: Tile,
    },
    Place {
        item: String,
        at: Tile,
        rotation: Rotation,
    },
    Move {
        id: u32,
        at: Tile,
        rotation: Rotation,
    },
    Sell {
        id: u32,
    },
    SetWallStyle {
        style: String,
    },
    SetInteriorWall {
        edge: Edge,
        present: bool,
    },
    /// Builds or removes a run of interior walls in one step. With `auto_door`, new walls that
    /// close a room get a doorway.
    SetInteriorWalls {
        edges: Vec<Edge>,
        present: bool,
        auto_door: bool,
    },
    SetDoor {
        edge: Edge,
        open: bool,
    },
    ApplyBlueprint {
        plan: Box<Blueprint>,
    },
    Undo,
}

/// Why the arcade refused a command.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    OutsidePlot,
    LandAlreadyOwned,
    LandNotAdjacent,
    LandNotOwned,
    UnknownItem,
    UnknownStyle,
    ThemeDiscovery,
    Locked { level: u32 },
    CannotAfford { price: i64 },
    NoFloor,
    Occupied,
    ItemOnFloor,
    BlocksEntrance,
    Unreachable { item: String },
    BlueprintExtraItem { item: String },
    NoSuchObject,
    NoWall,
    NeedsFloorOnBothSides,
    LastEntrance,
    NothingToChange,
    NothingToUndo,
    NothingToRepair,
    UnknownPerk,
    MaxLevel,
    NoneHired,
    PriceLimit,
    GoalNotReady,
    AllGoalsDone,
    TooManyItems { most: u32 },
    TooManyWalls { most: u32 },
    TooManyDoors { most: u32 },
    NotFailing,
    NoLevels,
    NoSuchPop,
    UnknownBoost,
    NotEnoughTokens { price: u32 },
    FeverRunning,
    AlreadyGranted,
    TournamentOpen,
    TournamentPending,
    FranchiseLocked,
    NoStarsYet,
}

impl Refusal {
    /// The sentence the HUD shows.
    pub fn message(&self) -> String {
        match self {
            Self::OutsidePlot => "That is outside the plot.".into(),
            Self::LandAlreadyOwned => "You already own this land.".into(),
            Self::LandNotAdjacent => "Buy land next to land you own.".into(),
            Self::LandNotOwned => "Buy this land first.".into(),
            Self::UnknownItem => "That item is not in the catalogue.".into(),
            Self::ThemeDiscovery => "Discover the matching combo to unlock this theme.".into(),
            Self::UnknownStyle => "That style is not in the catalogue.".into(),
            Self::Locked { level } => format!("Unlocks at level {level}."),
            Self::CannotAfford { price } => format!("You need ${price}."),
            Self::NoFloor => "Build floor here first.".into(),
            Self::Occupied => "Something is in the way.".into(),
            Self::ItemOnFloor => "Move the item off this floor first.".into(),
            Self::BlocksEntrance => "That would block the entrance.".into(),
            Self::Unreachable { item } => format!("Customers could not reach the {item}."),
            Self::BlueprintExtraItem { item } => {
                format!("The plan has no spot for your {item}. Sell it first or use another plan.")
            }
            Self::NoSuchObject => "That item is gone.".into(),
            Self::NoWall => "There is no wall here.".into(),
            Self::NeedsFloorOnBothSides => "A wall needs floor on both sides.".into(),
            Self::LastEntrance => "The arcade needs an entrance.".into(),
            Self::NothingToChange => "Nothing to change here.".into(),
            Self::NothingToUndo => "Nothing to undo.".into(),
            Self::NothingToRepair => "Nothing needs a repair.".into(),
            Self::UnknownPerk => "That is not on the list.".into(),
            Self::MaxLevel => "That is at its top level.".into(),
            Self::NoneHired => "Nobody to dismiss.".into(),
            Self::PriceLimit => "The price cannot go further.".into(),
            Self::TournamentOpen => "Finish the current tournament first.".into(),
            Self::TournamentPending => "No tournament result yet.".into(),
            Self::GoalNotReady => "Finish the contract first.".into(),
            Self::AllGoalsDone => "All contracts are complete.".into(),
            Self::TooManyItems { most } => format!("The arcade holds {most} items."),
            Self::TooManyWalls { most } => format!("The arcade holds {most} interior walls."),
            Self::TooManyDoors { most } => format!("The arcade holds {most} doors."),
            Self::NotFailing => "Only a failing machine needs a quick fix.".into(),
            Self::NoLevels => "This item has no levels.".into(),
            Self::NoSuchPop => "That jackpot is gone.".into(),
            Self::UnknownBoost => "That boost is not on the list.".into(),
            Self::NotEnoughTokens { price } => format!("You need {price} Golden Tokens."),
            Self::FeverRunning => "A Fever is already running.".into(),
            Self::AlreadyGranted => "You already have this.".into(),
            Self::FranchiseLocked => "A franchise opens at level 10 with $150,000 earned.".into(),
            Self::NoStarsYet => "Earn more before you franchise.".into(),
        }
    }
}

/// The layout before a construction change, and the money the change cost.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct UndoEntry {
    pub plot: Plot,
    pub objects: Objects,
    pub loaner: bool,
    /// The cash that the undo returns. It is negative for a sale.
    pub refund: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpandQuote {
    pub land_tiles: Vec<Tile>,
    pub floor_tiles: Vec<Tile>,
    pub land_cost: i64,
    pub floor_cost: i64,
}

impl ExpandQuote {
    pub fn total_cost(&self) -> i64 {
        self.land_cost + self.floor_cost
    }
}

/// What a run of interior walls changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WallPlan {
    /// The edges that gain or lose a wall, in the order they were asked for.
    pub edges: Vec<Edge>,
    /// The doorway that keeps the floor behind the new walls open. It is one of `edges`.
    pub door: Option<Edge>,
}

impl Arcade {
    /// The land tiles bought so far.
    fn land_bought(&self) -> i64 {
        let (a, b) = Self::START_LAND;
        let start = ((b.x - a.x + 1) * (b.y - a.y + 1)) as i64;
        (self.plot.owned_count() as i64 - start).max(0)
    }

    /// The price of the next land tile: each tile costs more than the tile before.
    pub fn land_price(&self, tuning: &Tuning) -> i64 {
        land_price_at(tuning, self.land_bought())
    }

    /// The price of the next `count` land tiles.
    pub fn land_batch_price(&self, tuning: &Tuning, count: usize) -> i64 {
        let bought = self.land_bought();
        (0..count as i64)
            .map(|extra| land_price_at(tuning, bought + extra))
            .sum()
    }

    /// The price of one more of an item: the list price for the first, and more for each copy
    /// that already stands in the arcade.
    pub fn item_price(&self, def: &ItemDef) -> i64 {
        let copies = self.objects.copies(&def.id);
        if copies == 0 {
            return i64::from(def.price);
        }
        (def.price as f32 * math::powf(Self::copy_growth(def), copies as f32)).round() as i64
    }

    /// A player without an attraction who cannot afford the cheapest one may borrow it.
    /// A broken attraction can already be recovered with a free quick fix.
    pub fn offer_price(&self, catalog: &Catalog, def: &ItemDef) -> i64 {
        if def.id == LOANER_ITEM
            && self.cash < i64::from(def.price)
            && !self.objects.iter().any(|placed| {
                catalog.item(&placed.item).and_then(ItemDef::behavior)
                    == Some(Behavior::TimedAttraction)
            })
        {
            return 0;
        }
        self.item_price(def)
    }

    /// A loaner can only be placed before any paid cabinet. Saves keep purchase order.
    pub fn is_loaner(&self, id: u32) -> bool {
        self.loaner
            && self
                .objects
                .iter()
                .find(|p| p.item == LOANER_ITEM)
                .is_some_and(|p| p.id == id)
    }

    /// What each copy of an item costs more than the copy before, by the item's category.
    pub fn copy_growth(def: &ItemDef) -> f32 {
        match def.category.as_str() {
            "arcade" => COPY_GROWTH_ARCADE,
            "decor" => COPY_GROWTH_DECOR,
            _ => COPY_GROWTH_SERVICE,
        }
    }

    /// What a sale of a placed item returns: a share of its list price and of the list price of
    /// its levels.
    pub fn sell_value(&self, catalog: &Catalog, tuning: &Tuning, id: u32) -> i64 {
        let Some(placed) = self.objects.get(id) else {
            return 0;
        };
        let price = catalog.item(&placed.item).map_or(0, |def| def.price);
        let base = if self.is_loaner(id) { 0 } else { price };
        (base as f32 * tuning.sell_refund).floor() as i64
            + (placed.invested(price) as f32 * tuning.sell_refund).floor() as i64
    }

    pub fn land_rect_quote(
        &self,
        tuning: &Tuning,
        from: Tile,
        to: Tile,
    ) -> Result<(Vec<Tile>, i64), Refusal> {
        let mut unowned = Vec::new();
        let mut touches_owned = false;
        for tile in Tile::rectangle(from, to) {
            if !self.plot.contains(tile) {
                return Err(Refusal::OutsidePlot);
            }
            if self.plot.is_owned(tile) {
                touches_owned = true;
            } else {
                if tile.neighbours().iter().any(|n| self.plot.is_owned(*n)) {
                    touches_owned = true;
                }
                unowned.push(tile);
            }
        }
        if unowned.is_empty() {
            return Err(Refusal::LandAlreadyOwned);
        }
        if !touches_owned {
            return Err(Refusal::LandNotAdjacent);
        }
        let price = self.land_batch_price(tuning, unowned.len());
        Ok((unowned, price))
    }

    /// Even after removing every floor, the player can fit a cabinet and its customer.
    /// Only new starter floor on owned grass is free, never land or repainting.
    fn free_floor_tiles(&self, floor: &SurfaceDef) -> usize {
        if floor.id == Self::START_FLOOR {
            2usize.saturating_sub(self.plot.floor_count())
        } else {
            0
        }
    }

    pub fn next_floor_price(&self, floor: &SurfaceDef) -> u32 {
        if self.free_floor_tiles(floor) > 0 {
            0
        } else {
            floor.price
        }
    }

    pub(crate) fn floor_cost(&self, floor: &SurfaceDef, tiles: &[Tile]) -> i64 {
        let free = self.free_floor_tiles(floor);
        let covered = tiles
            .iter()
            .filter(|tile| self.plot.is_owned(**tile) && !self.plot.has_floor(**tile))
            .take(free)
            .count();
        i64::from(floor.price) * (tiles.len() - covered) as i64
    }

    pub fn expand_floor_quote(
        &self,
        catalog: &Catalog,
        tuning: &Tuning,
        from: Tile,
        to: Tile,
        style: &str,
    ) -> Result<ExpandQuote, Refusal> {
        let floor = catalog.floor(style).ok_or(Refusal::UnknownStyle)?;
        if floor.unlock_level > self.level {
            return Err(Refusal::Locked {
                level: floor.unlock_level,
            });
        }
        let mut land_tiles = Vec::new();
        let mut floor_tiles = Vec::new();
        let mut touches_owned = false;
        for tile in Tile::rectangle(from, to) {
            if !self.plot.contains(tile) {
                return Err(Refusal::OutsidePlot);
            }
            if self.plot.is_owned(tile) {
                touches_owned = true;
            } else {
                if tile.neighbours().iter().any(|n| self.plot.is_owned(*n)) {
                    touches_owned = true;
                }
                land_tiles.push(tile);
            }
            if self.plot.floor(tile) != Some(style) {
                floor_tiles.push(tile);
            }
        }
        if !land_tiles.is_empty() && !touches_owned {
            return Err(Refusal::LandNotAdjacent);
        }
        if land_tiles.is_empty() && floor_tiles.is_empty() {
            return Err(Refusal::NothingToChange);
        }
        let land_cost = self.land_batch_price(tuning, land_tiles.len());
        let floor_cost = self.floor_cost(floor, &floor_tiles);
        Ok(ExpandQuote {
            land_tiles,
            floor_tiles,
            land_cost,
            floor_cost,
        })
    }

    /// The tiles of a rectangle that would get new floor of `style`, and what they cost.
    pub fn floor_quote(
        &self,
        catalog: &Catalog,
        from: Tile,
        to: Tile,
        style: &str,
    ) -> Result<(Vec<Tile>, i64), Refusal> {
        let floor = catalog.floor(style).ok_or(Refusal::UnknownStyle)?;
        if floor.unlock_level > self.level {
            return Err(Refusal::Locked {
                level: floor.unlock_level,
            });
        }
        let mut tiles = Vec::new();
        for tile in Tile::rectangle(from, to) {
            if !self.plot.contains(tile) {
                return Err(Refusal::OutsidePlot);
            }
            if !self.plot.is_owned(tile) {
                return Err(Refusal::LandNotOwned);
            }
            if self.plot.floor(tile) != Some(style) {
                tiles.push(tile);
            }
        }
        let price = self.floor_cost(floor, &tiles);
        Ok((tiles, price))
    }

    /// The interior walls that a run of edges would build or remove. An edge without floor on
    /// both sides, and an edge that is already as asked, is left out. With `auto_door`, new
    /// walls that cut floor off from the entrances get a doorway: the edge nearest to the
    /// middle of the run that opens all of that floor again. When no edge does, it is the edge
    /// that keeps every item in reach and opens most. The walls are refused when they cut
    /// customers off from an item.
    pub fn wall_quote(
        &self,
        catalog: &Catalog,
        edges: &[Edge],
        present: bool,
        auto_door: bool,
    ) -> Result<WallPlan, Refusal> {
        self.wall_plan(catalog, edges, present, auto_door)
            .map(|(plan, _)| plan)
    }

    /// The plan of `wall_quote`, and the plot after it.
    fn wall_plan(
        &self,
        catalog: &Catalog,
        edges: &[Edge],
        present: bool,
        auto_door: bool,
    ) -> Result<(WallPlan, Plot), Refusal> {
        let mut between_floors = false;
        let mut changed: Vec<Edge> = Vec::new();
        for edge in edges {
            if !(self.plot.has_floor(edge.far()) && self.plot.has_floor(edge.near())) {
                continue;
            }
            between_floors = true;
            if self.plot.is_interior_wall(*edge) != present && !changed.contains(edge) {
                changed.push(*edge);
            }
        }
        if changed.is_empty() {
            return Err(if between_floors {
                Refusal::NothingToChange
            } else {
                Refusal::NeedsFloorOnBothSides
            });
        }
        if present {
            for placed in self.objects.iter() {
                let Some(def) = catalog.item(&placed.item) else {
                    continue;
                };
                let tiles: Vec<Tile> = def.tiles(placed.at, placed.rotation).collect();
                let splits = |edge: &Edge| tiles.contains(&edge.near()) && tiles.contains(&edge.far());
                if tiles.len() > 1 && changed.iter().any(splits) {
                    return Err(Refusal::Occupied);
                }
            }
        }
        let mut plot = self.plot.clone();
        for edge in &changed {
            plot.set_interior_wall(*edge, present);
        }
        if present && plot.interior_wall_count() > MAX_INTERIOR_WALLS as usize {
            return Err(Refusal::TooManyWalls {
                most: MAX_INTERIOR_WALLS,
            });
        }
        let covered = self.objects.covered(catalog, None);
        let mut door = None;
        if present && auto_door {
            let was = reach_on(&self.plot, &covered).count();
            let now = reach_on(&plot, &covered).count();
            if now < was {
                struct DoorCandidate {
                    keeps_items: bool,
                    opened: usize,
                    edge: Edge,
                }
                let mut best: Option<DoorCandidate> = None;
                for edge in middle_out(&changed) {
                    plot.set_door(edge, true);
                    let opened = reach_on(&plot, &covered).count();
                    if opened >= was {
                        best = Some(DoorCandidate {
                            keeps_items: true,
                            opened,
                            edge,
                        });
                    } else if opened > now {
                        let keeps_items = self.items_reachable(catalog, &self.plot, &plot).is_ok();
                        if best.as_ref().is_none_or(|b| {
                            (keeps_items, opened) > (b.keeps_items, b.opened)
                        }) {
                            best = Some(DoorCandidate {
                                keeps_items,
                                opened,
                                edge,
                            });
                        }
                    }
                    plot.set_door(edge, false);
                    if opened >= was {
                        break;
                    }
                }
                door = best.map(|candidate| candidate.edge);
                if let Some(edge) = door {
                    if plot.door_count() >= MAX_DOORS as usize {
                        return Err(Refusal::TooManyDoors { most: MAX_DOORS });
                    }
                    plot.set_door(edge, true);
                }
            }
        }
        self.items_reachable(catalog, &self.plot, &plot)?;
        let plan = WallPlan {
            edges: changed,
            door,
        };
        Ok((plan, plot))
    }

    fn check_footprint(&self, footprint: &[Tile], covered: &[Tile]) -> Result<(), Refusal> {
        for tile in footprint {
            if !self.plot.contains(*tile) {
                return Err(Refusal::OutsidePlot);
            }
            if !self.plot.has_floor(*tile) {
                return Err(Refusal::NoFloor);
            }
            if covered.binary_search(tile).is_ok() {
                return Err(Refusal::Occupied);
            }
        }
        if footprint.len() > 1 {
            for a in footprint {
                for b in footprint {
                    if let Some(edge) = Edge::between(*a, *b) {
                        if self.plot.wall(edge).is_some() {
                            return Err(Refusal::Occupied);
                        }
                    }
                }
            }
        }
        let inside_doors: Vec<Tile> = self
            .plot
            .entrances()
            .map(|door| inner_tile(&self.plot, door))
            .collect();
        if footprint.iter().any(|tile| inside_doors.contains(tile)) {
            return Err(Refusal::BlocksEntrance);
        }
        Ok(())
    }

    /// Validate a whole room in one pass. A simultaneous swap can be legal even when
    /// neither machine could move first. All customers must still be able to play.
    pub(crate) fn check_layout(&self, catalog: &Catalog) -> Result<(), Refusal> {
        let covered = self.objects.covered(catalog, None);
        if covered.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(Refusal::Occupied);
        }
        let reach = self.reach(&covered);
        for placed in self.objects.iter() {
            let def = catalog.item(&placed.item).ok_or(Refusal::UnknownItem)?;
            let body: Vec<Tile> = def.tiles(placed.at, placed.rotation).collect();
            self.check_footprint(&body, &[])?;
            if def.behavior() != Some(Behavior::Decoration)
                && !def.interaction_tiles(placed.at, placed.rotation).iter().any(|spot| {
                    self.plot.open_to(&body, *spot) && reach.contains(*spot)
                })
            {
                return Err(Refusal::Unreachable { item: def.name.clone() });
            }
        }
        Ok(())
    }

    /// Whether an item can stand at a place. `moving` names the placed item that is being
    /// moved, so that it does not collide with itself.
    pub fn can_place(
        &self,
        catalog: &Catalog,
        item: &str,
        at: Tile,
        rotation: Rotation,
        moving: Option<u32>,
    ) -> Result<(), Refusal> {
        let def = catalog.item(item).ok_or(Refusal::UnknownItem)?;
        let covered = self.objects.covered(catalog, moving);
        let footprint: Vec<Tile> = def.tiles(at, rotation).collect();
        self.check_footprint(&footprint, &covered)?;
        let mut after = covered.clone();
        after.extend(&footprint);
        after.sort_unstable();
        let before = self.reach(&covered);
        let reach = self.reach(&after);
        let usable =
            |reach: &crate::path::Reach, blocked: &[Tile], body: &[Tile], tiles: &[Tile]| {
                tiles.iter().any(|tile| {
                    self.plot.open_to(body, *tile)
                        && blocked.binary_search(tile).is_err()
                        && reach.contains(*tile)
                })
            };
        if def.behavior() != Some(Behavior::Decoration)
            && !usable(&reach, &after, &footprint, &def.interaction_tiles(at, rotation))
        {
            return Err(Refusal::Unreachable {
                item: def.name.clone(),
            });
        }
        for other in self.objects.iter().filter(|o| Some(o.id) != moving) {
            let Some(other_def) = catalog.item(&other.item) else {
                continue;
            };
            if other_def.behavior() == Some(Behavior::Decoration) {
                continue;
            }
            let other_body: Vec<Tile> = other_def.tiles(other.at, other.rotation).collect();
            let spots = other_def.interaction_tiles(other.at, other.rotation);
            if usable(&before, &covered, &other_body, &spots)
                && !usable(&reach, &after, &other_body, &spots)
            {
                return Err(Refusal::Unreachable {
                    item: other_def.name.clone(),
                });
            }
        }
        Ok(())
    }

    /// The tiles that a customer can walk to from the entrances, when `blocked` tiles hold
    /// items. `blocked` is sorted.
    fn reach(&self, blocked: &[Tile]) -> crate::path::Reach {
        reach_on(&self.plot, blocked)
    }

    pub fn apply(
        &mut self,
        catalog: &Catalog,
        tuning: &Tuning,
        command: Command,
    ) -> Result<(), Refusal> {
        if command == Command::Undo {
            return self.undo_last(catalog);
        }
        let before = UndoEntry {
            plot: self.plot.clone(),
            objects: self.objects.clone(),
            loaner: self.loaner,
            refund: 0,
        };
        let reason = match command {
            Command::BuyLand { .. } | Command::BuyLandRect { .. } => LedgerReason::Land,
            _ => LedgerReason::Purchase,
        };
        let cost = self.change(catalog, tuning, command)?;
        self.settle(reason, cost);
        self.revision += 1;
        self.undo.push(UndoEntry {
            refund: cost,
            ..before
        });
        let limit = tuning.undo_limit as usize;
        if self.undo.len() > limit {
            let extra = self.undo.len() - limit;
            self.undo.drain(..extra);
        }
        Ok(())
    }

    fn afford(&self, price: i64) -> Result<i64, Refusal> {
        if price > self.cash {
            Err(Refusal::CannotAfford { price })
        } else {
            Ok(price)
        }
    }

    /// Checks and makes one change. Returns what it costs; a sale costs a negative amount.
    fn change(
        &mut self,
        catalog: &Catalog,
        tuning: &Tuning,
        command: Command,
    ) -> Result<i64, Refusal> {
        match command {
            Command::BuyLand { tile } => {
                if !self.plot.contains(tile) {
                    return Err(Refusal::OutsidePlot);
                }
                if self.plot.is_owned(tile) {
                    return Err(Refusal::LandAlreadyOwned);
                }
                if !tile.neighbours().iter().any(|n| self.plot.is_owned(*n)) {
                    return Err(Refusal::LandNotAdjacent);
                }
                let price = self.afford(self.land_price(tuning))?;
                self.plot.own(tile);
                Ok(price)
            }
            Command::BuyLandRect { from, to } => {
                let (tiles, price) = self.land_rect_quote(tuning, from, to)?;
                let price = self.afford(price)?;
                for tile in tiles {
                    self.plot.own(tile);
                }
                Ok(price)
            }
            Command::BuildFloor { from, to, style } => {
                let (tiles, price) = self.floor_quote(catalog, from, to, &style)?;
                if tiles.is_empty() {
                    return Err(Refusal::NothingToChange);
                }
                let price = self.afford(price)?;
                for tile in tiles {
                    self.plot.set_floor(tile, Some(&style));
                }
                ensure_entrance(&mut self.plot);
                Ok(price)
            }
            Command::ExpandFloor { from, to, style } => {
                let quote = self.expand_floor_quote(catalog, tuning, from, to, &style)?;
                let price = self.afford(quote.total_cost())?;
                for tile in quote.land_tiles {
                    self.plot.own(tile);
                }
                for tile in quote.floor_tiles {
                    self.plot.set_floor(tile, Some(&style));
                }
                ensure_entrance(&mut self.plot);
                Ok(price)
            }
            Command::RemoveFloor { from, to } => {
                let tiles: Vec<Tile> = Tile::rectangle(from, to)
                    .filter(|tile| self.plot.has_floor(*tile))
                    .collect();
                if tiles.is_empty() {
                    return Err(Refusal::NothingToChange);
                }
                let covered = self.objects.covered(catalog, None);
                if tiles.iter().any(|tile| covered.binary_search(tile).is_ok()) {
                    return Err(Refusal::ItemOnFloor);
                }
                let mut plot = self.plot.clone();
                for tile in &tiles {
                    plot.set_floor(*tile, None);
                }
                ensure_entrance(&mut plot);
                let kept = std::mem::replace(&mut self.plot, plot);
                if let Err(refusal) = self.still_reachable(catalog, &kept) {
                    self.plot = kept;
                    return Err(refusal);
                }
                Ok(0)
            }
            Command::Place { item, at, rotation } => {
                let def = catalog.item(&item).ok_or(Refusal::UnknownItem)?;
                if def.unlock_level > self.level {
                    return Err(Refusal::Locked {
                        level: def.unlock_level,
                    });
                }
                if self.objects.len() >= tuning.max_items as usize {
                    return Err(Refusal::TooManyItems {
                        most: tuning.max_items,
                    });
                }
                self.can_place(catalog, &item, at, rotation, None)?;
                let price = self.afford(self.offer_price(catalog, def))?;
                if item == LOANER_ITEM && price == 0 {
                    self.loaner = true;
                }
                self.objects.add(&item, at, rotation);
                Ok(price)
            }
            Command::Move { id, at, rotation } => {
                let placed = self.objects.get(id).ok_or(Refusal::NoSuchObject)?;
                if (placed.at, placed.rotation) == (at, rotation) {
                    return Err(Refusal::NothingToChange);
                }
                let item = placed.item.clone();
                self.can_place(catalog, &item, at, rotation, Some(id))?;
                let placed = self.objects.get_mut(id).ok_or(Refusal::NoSuchObject)?;
                placed.at = at;
                placed.rotation = rotation;
                Ok(0)
            }
            Command::Sell { id } => {
                let refund = self.sell_value(catalog, tuning, id);
                let was_loaner = self.is_loaner(id);
                let sold = self.objects.remove(id).ok_or(Refusal::NoSuchObject)?;
                if was_loaner {
                    self.loaner = false;
                }
                if catalog.item(&sold.item).is_some_and(|def| def.earns()) {
                    self.ledger.reset_earning_rate();
                }
                Ok(-refund)
            }
            Command::SetWallStyle { style } => {
                let wall = catalog.wall(&style).ok_or(Refusal::UnknownStyle)?;
                if wall.unlock_level > self.level {
                    return Err(Refusal::Locked {
                        level: wall.unlock_level,
                    });
                }
                if self.plot.wall_style == style {
                    return Err(Refusal::NothingToChange);
                }
                let price = self.afford(i64::from(wall.price))?;
                self.plot.wall_style = style;
                Ok(price)
            }
            Command::SetInteriorWall { edge, present } => {
                let (_, plot) = self.wall_plan(catalog, &[edge], present, false)?;
                self.plot = plot;
                Ok(0)
            }
            Command::SetInteriorWalls {
                edges,
                present,
                auto_door,
            } => {
                let (_, plot) = self.wall_plan(catalog, &edges, present, auto_door)?;
                self.plot = plot;
                Ok(0)
            }
            Command::SetDoor { edge, open } => {
                let Some(wall) = self.plot.wall(edge) else {
                    return Err(Refusal::NoWall);
                };
                if self.plot.has_door(edge) == open {
                    return Err(Refusal::NothingToChange);
                }
                if open && self.plot.door_count() >= MAX_DOORS as usize {
                    return Err(Refusal::TooManyDoors { most: MAX_DOORS });
                }
                let mut plot = self.plot.clone();
                plot.set_door(edge, open);
                if plot.entrances().next().is_none() {
                    return Err(Refusal::LastEntrance);
                }
                let covered = self.objects.covered(catalog, None);
                let blocked = if wall == Wall::Interior {
                    covered.binary_search(&edge.near()).is_ok()
                        || covered.binary_search(&edge.far()).is_ok()
                } else {
                    covered.binary_search(&inner_tile(&plot, edge)).is_ok()
                };
                if open && blocked {
                    return Err(Refusal::Occupied);
                }
                let kept = std::mem::replace(&mut self.plot, plot);
                if let Err(refusal) = self.still_reachable(catalog, &kept) {
                    self.plot = kept;
                    return Err(refusal);
                }
                Ok(0)
            }
            Command::ApplyBlueprint { plan } => {
                let (plot, objects, price) = plan.prepare(self, catalog, tuning)?;
                let price = self.afford(price)?;
                self.plot = plot;
                self.objects = objects;
                Ok(price)
            }
            Command::Undo => Err(Refusal::NothingToUndo),
        }
    }

    /// Refuses a plot change that cuts customers off from an item they could reach on the
    /// plot `before`.
    fn still_reachable(&self, catalog: &Catalog, before: &Plot) -> Result<(), Refusal> {
        self.items_reachable(catalog, before, &self.plot)
    }

    /// Refuses the plot `after` when it cuts customers off from an item they could reach on
    /// the plot `before`.
    fn items_reachable(&self, catalog: &Catalog, before: &Plot, after: &Plot) -> Result<(), Refusal> {
        let covered = self.objects.covered(catalog, None);
        let was = reach_on(before, &covered);
        let now = reach_on(after, &covered);
        for placed in self.objects.iter() {
            let Some(def) = catalog.item(&placed.item) else {
                continue;
            };
            if def.behavior() == Some(Behavior::Decoration) {
                continue;
            }
            let body: Vec<Tile> = def.tiles(placed.at, placed.rotation).collect();
            let spots = def.interaction_tiles(placed.at, placed.rotation);
            let free = |tile: &Tile| covered.binary_search(tile).is_err();
            let could = spots
                .iter()
                .any(|t| before.open_to(&body, *t) && free(t) && was.contains(*t));
            let can = spots
                .iter()
                .any(|t| after.open_to(&body, *t) && free(t) && now.contains(*t));
            if could && !can {
                return Err(Refusal::Unreachable {
                    item: def.name.clone(),
                });
            }
        }
        Ok(())
    }

    fn undo_last(&mut self, catalog: &Catalog) -> Result<(), Refusal> {
        let entry = self.undo.last().ok_or(Refusal::NothingToUndo)?;
        if self.cash + entry.refund < 0 {
            return Err(Refusal::CannotAfford {
                price: -entry.refund,
            });
        }
        let entry = self.undo.pop().ok_or(Refusal::NothingToUndo)?;
        if self.objects.len() > entry.objects.len()
            && self.objects.iter().any(|placed| {
                entry.objects.get(placed.id).is_none()
                    && catalog.item(&placed.item).is_some_and(|def| def.earns())
            })
        {
            self.ledger.reset_earning_rate();
        }
        self.plot = entry.plot;
        self.loaner = entry.loaner;
        self.objects.rewind_to(&entry.objects);
        self.settle(LedgerReason::Refund, -entry.refund);
        self.revision += 1;
        Ok(())
    }
}

/// The price of a land tile after `bought` tiles. The price rises as a power of the tiles
/// bought, so the last tile of a large plot stays a price that a player can reach.
fn land_price_at(tuning: &Tuning, bought: i64) -> i64 {
    let grown = 1.0 + bought.max(0) as f32 / tuning.land_price_tiles.max(1.0);
    (tuning.land_base_price as f32 * math::powf(grown, tuning.land_price_power)).round() as i64
}

/// The tiles of a plot that a customer can walk to from the entrances, when `blocked` tiles hold
/// items. `blocked` is sorted.
fn reach_on(plot: &Plot, blocked: &[Tile]) -> crate::path::Reach {
    let ground = Ground {
        width: plot.width(),
        height: plot.height(),
        step: |from, to| (plot.passable(from, to) && blocked.binary_search(&to).is_err()).then_some(0),
    };
    let starts: Vec<Tile> = plot
        .entrances()
        .map(|door| inner_tile(plot, door))
        .filter(|tile| blocked.binary_search(tile).is_err())
        .collect();
    ground.reachable(starts)
}

/// The edges of a run from its middle outward.
fn middle_out(edges: &[Edge]) -> Vec<Edge> {
    let middle = edges.len().saturating_sub(1) / 2;
    let mut order: Vec<(usize, usize)> = (0..edges.len())
        .map(|at| (at.abs_diff(middle), at))
        .collect();
    order.sort_unstable();
    order.into_iter().map(|(_, at)| edges[at]).collect()
}

/// The floor tile on the inside of an exterior door.
fn inner_tile(plot: &Plot, door: Edge) -> Tile {
    if plot.has_floor(door.near()) {
        door.near()
    } else {
        door.far()
    }
}

/// Opens a door in the exterior wall nearest to the viewer when the building has none.
fn ensure_entrance(plot: &mut Plot) {
    if plot.entrances().next().is_some() {
        return;
    }
    let front = plot
        .walls()
        .into_iter()
        .filter(|(_, wall, _)| *wall == Wall::Exterior)
        .map(|(edge, _, _)| edge)
        .max_by_key(|edge| (edge.near().x + edge.near().y, edge.near().y, edge.side));
    if let Some(edge) = front {
        plot.set_door(edge, true);
    }
}
