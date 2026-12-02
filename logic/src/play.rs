//! Turns what the player does into construction commands.
use crate::arcade::Arcade;
use crate::build::{Command, Refusal};
use crate::catalog::Catalog;
use crate::grid::{Edge, Rotation, Side, Tile};
use crate::ledger::FEVER_NOW;
use crate::manage::{Order, QUICK_FIX_BELOW};
use crate::perks::Perks;
use crate::plot::Wall;
use crate::tuning::Tuning;
use crate::ui::{HudMessage, Tool, Ui};

#[derive(Clone, Debug, PartialEq)]
pub enum Feedback {
    Placed { id: u32, tile: Tile },
    Built { tile: Tile },
    Sold,
    Claimed { cash: i64 },
    Refused,
    /// The player collected a jackpot from the floor.
    Collected { tile: Tile, amount: i64 },
    /// The player repaired a failing machine with a tap.
    QuickFixed { id: u32, tile: Tile, tip: i64 },
    Upgraded { id: u32, tile: Tile, level: u32 },
    Boosted,
    Franchised,
    /// A tap selected an item.
    Selected,
}

/// Everything a player action may read or change.
pub struct Table<'a> {
    pub arcade: &'a mut Arcade,
    pub ui: &'a mut Ui,
    pub catalog: &'a Catalog,
    pub tuning: &'a Tuning,
    pub perks: &'a Perks,
    pub tick: u64,
    pub focus: Tile,
    pub feedback: Vec<Feedback>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPhase {
    Start,
    Move,
    End,
}

/// The tile that holds a floor point.
pub fn tile_of(point: (f32, f32)) -> Tile {
    Tile::new(point.0.floor() as i32, point.1.floor() as i32)
}

/// The tile edge nearest to a floor point.
pub fn nearest_edge(point: (f32, f32)) -> Edge {
    let tile = tile_of(point);
    let (fx, fy) = (point.0 - tile.x as f32, point.1 - tile.y as f32);
    let sides = [
        (fy, Edge::new(tile.x, tile.y, Side::North)),
        (fx, Edge::new(tile.x, tile.y, Side::West)),
        (1.0 - fy, Edge::new(tile.x, tile.y + 1, Side::North)),
        (1.0 - fx, Edge::new(tile.x + 1, tile.y, Side::West)),
    ];
    let mut nearest = sides[0];
    for side in sides {
        if side.0 < nearest.0 {
            nearest = side;
        }
    }
    nearest.1
}

impl Table<'_> {
    /// Applies a command and tells the player when the arcade refuses it.
    fn order(&mut self, command: Command) -> Result<(), Refusal> {
        let feedback_hint = match &command {
            Command::Place { at, .. } => Some((true, *at)),
            Command::Move { at, .. } => Some((true, *at)),
            Command::BuildFloor { to, .. }
            | Command::ExpandFloor { to, .. }
            | Command::BuyLandRect { to, .. } => Some((false, *to)),
            Command::BuyLand { tile } => Some((false, *tile)),
            Command::SetInteriorWall { edge, .. } | Command::SetDoor { edge, .. } => {
                Some((false, edge.near()))
            }
            _ => None,
        };
        let is_sell = matches!(command, Command::Sell { .. });
        let result = self.arcade.apply(self.catalog, self.tuning, command);
        match &result {
            Ok(()) => {
                if is_sell {
                    self.feedback.push(Feedback::Sold);
                } else if let Some((placed, tile)) = feedback_hint {
                    if placed {
                        let id = self
                            .arcade
                            .objects
                            .covering(self.catalog, tile)
                            .map_or(0, |o| o.id);
                        self.feedback.push(Feedback::Placed { id, tile });
                    } else {
                        self.feedback.push(Feedback::Built { tile });
                    }
                }
            }
            Err(refusal) => {
                self.ui.say(refusal.message(), self.tick);
                self.feedback.push(Feedback::Refused);
            }
        }
        if self.arcade.objects.get(self.ui.selected).is_none() {
            self.ui.selected = 0;
        }
        result
    }

    /// Carries out a management order and tells the player when the arcade refuses it.
    fn manage(&mut self, order: Order) -> bool {
        let result = self.arcade.manage(self.catalog, self.tuning, self.perks, order);
        if let Err(refusal) = &result {
            self.ui.say(refusal.message(), self.tick);
            self.feedback.push(Feedback::Refused);
        }
        result.is_ok()
    }

    fn pick(&mut self, tool: Tool) {
        self.ui.tool = tool;
        self.ui.selected = 0;
        self.ui.dragging = false;
        self.ui.ghost_dragging = false;
    }

    fn open_tile(&self, item: &str, rotation: Rotation, near: Tile, moving: Option<u32>) -> Tile {
        let mut best: Option<(i32, Tile)> = None;
        for tile in self.arcade.plot.tiles() {
            if !self.arcade.plot.has_floor(tile) {
                continue;
            }
            if self
                .arcade
                .can_place(self.catalog, item, tile, rotation, moving)
                .is_err()
            {
                continue;
            }
            let dist = (tile.x - near.x).abs() + (tile.y - near.y).abs();
            if best.is_none_or(|(d, _)| dist < d) {
                best = Some((dist, tile));
            }
        }
        best.map_or(near, |(_, tile)| tile)
    }

    pub fn message(&mut self, message: HudMessage) {
        match message.clone() {
            HudMessage::Inspect => self.pick(Tool::Inspect),
            HudMessage::Place { item } => match self.catalog.item(&item) {
                None => self.ui.say(Refusal::UnknownItem.message(), self.tick),
                Some(def) if def.unlock_level > self.arcade.level => {
                    let locked = Refusal::Locked {
                        level: def.unlock_level,
                    };
                    self.ui.say(locked.message(), self.tick);
                }
                Some(_) => {
                    let rotation = Rotation::default();
                    let spot = self.open_tile(&item, rotation, self.focus, None);
                    self.pick(Tool::Place { item, rotation });
                    self.ui.hover = spot;
                    self.ui.hovering = true;
                }
            },
            HudMessage::Floor { style } => match self.catalog.floor(&style) {
                None => self.ui.say(Refusal::UnknownStyle.message(), self.tick),
                Some(floor) if floor.unlock_level > self.arcade.level => {
                    let locked = Refusal::Locked {
                        level: floor.unlock_level,
                    };
                    self.ui.say(locked.message(), self.tick);
                }
                Some(_) => self.pick(Tool::Floor { style }),
            },
            HudMessage::Erase => self.pick(Tool::Erase),
            HudMessage::Land => self.pick(Tool::Land),
            HudMessage::Wall => self.pick(Tool::Wall),
            HudMessage::Door => self.pick(Tool::Door),
            HudMessage::WallStyle { style } => {
                let _ = self.order(Command::SetWallStyle { style });
            }
            HudMessage::Rotate => self.rotate(),
            HudMessage::ConfirmPlace => self.confirm_ghost(),
            HudMessage::MoveSelected => {
                if let Some(placed) = self.arcade.objects.get(self.ui.selected) {
                    let (id, at, rotation) = (placed.id, placed.at, placed.rotation);
                    self.ui.tool = Tool::Move { id, rotation };
                    self.ui.hover = at;
                    self.ui.hovering = true;
                    self.ui.ghost_dragging = false;
                }
            }
            HudMessage::SellSelected => {
                let id = self.ui.selected;
                let cash = self.arcade.cash;
                if self.order(Command::Sell { id }).is_ok() {
                    let refund = self.arcade.cash - cash;
                    self.ui.say(format!("Sold for ${refund}."), self.tick);
                    self.ui.tool = Tool::Inspect;
                }
            }
            HudMessage::Deselect => self.pick(Tool::Inspect),
            HudMessage::Undo => {
                if self.order(Command::Undo).is_ok() {
                    self.ui.say("Undone.", self.tick);
                }
            }
            HudMessage::Repair => {
                let id = self.ui.selected;
                if self.manage(Order::Repair { id }) {
                    self.ui.say("Repaired.", self.tick);
                }
            }
            HudMessage::RepairAll => {
                if self.manage(Order::RepairAll) {
                    self.ui.say("Everything is repaired.", self.tick);
                }
            }
            HudMessage::PriceUp | HudMessage::PriceDown => {
                let id = self.ui.selected;
                let up = message == HudMessage::PriceUp;
                self.manage(Order::StepPrice { id, up });
            }
            HudMessage::Hire { perk } => {
                self.manage(Order::Hire { perk });
            }
            HudMessage::Dismiss { perk } => {
                self.manage(Order::Dismiss { perk });
            }
            HudMessage::ClaimGoal => {
                let before = self.arcade.cash;
                if self.manage(Order::ClaimGoal) {
                    let reward = self.arcade.cash - before;
                    self.ui.say(format!("Goal complete! +${reward}."), self.tick);
                    self.feedback.push(Feedback::Claimed { cash: reward });
                }
            }
            HudMessage::UpgradeSelected => {
                let id = self.ui.selected;
                if self.manage(Order::UpgradeMachine { id }) {
                    if let Some(placed) = self.arcade.objects.get(id) {
                        let (tile, level) = (placed.at, u32::from(placed.level));
                        self.ui.say(format!("Upgraded to level {level}."), self.tick);
                        self.feedback.push(Feedback::Upgraded { id, tile, level });
                    }
                }
            }
            HudMessage::QuickFixSelected => {
                let id = self.ui.selected;
                self.quick_fix(id);
            }
            HudMessage::UseBoost { kind } => {
                if self.manage(Order::UseBoost { kind: kind.clone() }) {
                    let text = if kind == FEVER_NOW {
                        "Fever time!"
                    } else {
                        "Double income is on."
                    };
                    self.ui.say(text, self.tick);
                    self.feedback.push(Feedback::Boosted);
                }
            }
            HudMessage::Franchise => {
                if self.manage(Order::Franchise) {
                    let stars = self.arcade.franchise_stars;
                    self.pick(Tool::Inspect);
                    self.ui.say(
                        format!("A new location opens. You hold {stars} franchise stars."),
                        self.tick,
                    );
                    self.feedback.push(Feedback::Franchised);
                }
            }
            HudMessage::Grant { id } => {
                self.manage(Order::Grant { id });
            }
            HudMessage::DismissWelcome => self.ui.cheer.welcome.show = false,
            HudMessage::Start { .. }
            | HudMessage::Load { .. }
            | HudMessage::ZoomIn
            | HudMessage::ZoomOut
            | HudMessage::Recenter => {}
        }
    }

    /// Repairs a failing machine for free. The player gets a tip, and the machine stays
    /// selected.
    fn quick_fix(&mut self, id: u32) -> bool {
        let cash = self.arcade.cash;
        if !self.manage(Order::QuickFix { id }) {
            return false;
        }
        let tip = self.arcade.cash - cash;
        let tile = self.arcade.objects.get(id).map_or(self.focus, |placed| placed.at);
        self.ui.selected = id;
        self.ui.say(format!("Quick fix! +${tip} tip."), self.tick);
        self.feedback.push(Feedback::QuickFixed { id, tile, tip });
        true
    }

    /// Collects the jackpot that waits on a tile or at the machine that covers the tile.
    fn collect_pop_at(&mut self, tile: Tile, machine: Option<u32>) -> bool {
        let waiting = self
            .arcade
            .pops
            .iter()
            .find(|pop| pop.tile == tile || machine == Some(pop.object))
            .map(|pop| (pop.id, pop.tile));
        let Some((id, at)) = waiting else {
            return false;
        };
        let cash = self.arcade.cash;
        if !self.manage(Order::CollectPop { id }) {
            return false;
        }
        let amount = self.arcade.cash - cash;
        self.ui.say(format!("Jackpot! +${amount}."), self.tick);
        self.feedback.push(Feedback::Collected { tile: at, amount });
        true
    }

    /// A tap with the inspect tool: a jackpot is collected, a failing machine is fixed, and
    /// the item under the tap is selected.
    fn inspect(&mut self, tile: Tile) {
        let found = self.arcade.objects.covering(self.catalog, tile);
        let failing = found.is_some_and(|placed| {
            placed.condition < QUICK_FIX_BELOW
                && self
                    .catalog
                    .item(&placed.item)
                    .is_some_and(|def| def.repair_cost > 0 || def.wear_per_use > 0.0)
        });
        let found = found.map(|placed| placed.id);
        if self.collect_pop_at(tile, found) {
            return;
        }
        let before = self.ui.selected;
        self.ui.selected = found.unwrap_or(0);
        if let Some(id) = found.filter(|_| failing) {
            self.quick_fix(id);
        } else if found.is_some_and(|id| id != before) {
            self.feedback.push(Feedback::Selected);
        }
    }

    fn rotate(&mut self) {
        match &mut self.ui.tool {
            Tool::Place { rotation, .. } | Tool::Move { rotation, .. } => {
                *rotation = rotation.turned();
            }
            _ => {
                if let Some(placed) = self.arcade.objects.get(self.ui.selected) {
                    let command = Command::Move {
                        id: placed.id,
                        at: placed.at,
                        rotation: placed.rotation.turned(),
                    };
                    let _ = self.order(command);
                }
            }
        }
    }

    fn finish_move(&mut self, id: u32, tile: Tile, rotation: Rotation) {
        let unchanged = self
            .arcade
            .objects
            .get(id)
            .is_some_and(|placed| placed.at == tile && placed.rotation == rotation);
        if unchanged
            || self
                .order(Command::Move {
                    id,
                    at: tile,
                    rotation,
                })
                .is_ok()
        {
            self.ui.tool = Tool::Inspect;
            self.ui.selected = id;
        }
    }

    fn confirm_ghost(&mut self) {
        if !self.ui.hovering {
            return;
        }
        let tile = self.ui.hover;
        match self.ui.tool.clone() {
            Tool::Place { item, rotation } => {
                if self
                    .order(Command::Place {
                        item: item.clone(),
                        at: tile,
                        rotation,
                    })
                    .is_ok()
                {
                    let next = self.open_tile(&item, rotation, tile, None);
                    self.ui.hover = next;
                }
            }
            Tool::Move { id, rotation } => self.finish_move(id, tile, rotation),
            _ => {}
        }
    }

    pub fn drop_ghost(&mut self, point: (f32, f32)) {
        let tile = tile_of(point);
        self.ui.hover = tile;
        self.ui.hovering = true;
        self.ui.ghost_dragging = false;
        if let Tool::Move { id, rotation } = self.ui.tool.clone() {
            self.finish_move(id, tile, rotation);
        }
    }

    /// A tap on the floor at `point`, in tile units.
    pub fn tap(&mut self, point: (f32, f32)) {
        let tile = tile_of(point);
        self.ui.hover = tile;
        self.ui.hovering = true;
        match self.ui.tool.clone() {
            Tool::Inspect => self.inspect(tile),
            Tool::Place { item, rotation } => {
                let _ = self.order(Command::Place {
                    item,
                    at: tile,
                    rotation,
                });
            }
            Tool::Move { id, rotation } => self.finish_move(id, tile, rotation),
            Tool::Floor { style } => {
                let _ = self.order(Command::ExpandFloor {
                    from: tile,
                    to: tile,
                    style,
                });
            }
            Tool::Erase => {
                let _ = self.order(Command::RemoveFloor {
                    from: tile,
                    to: tile,
                });
            }
            Tool::Land => {
                let _ = self.order(Command::BuyLandRect {
                    from: tile,
                    to: tile,
                });
            }
            Tool::Wall => {
                let edge = nearest_edge(point);
                let present = self.arcade.plot.wall(edge) != Some(Wall::Interior);
                let _ = self.order(Command::SetInteriorWall { edge, present });
            }
            Tool::Door => {
                let edge = nearest_edge(point);
                let open = !self.arcade.plot.has_door(edge);
                let _ = self.order(Command::SetDoor { edge, open });
            }
        }
    }

    /// A one-finger drag on the floor while a drag tool is active.
    pub fn drag(&mut self, phase: DragPhase, from: (f32, f32), to: (f32, f32)) {
        if !self.ui.tool.drags() {
            return;
        }
        self.ui.drag_from = tile_of(from);
        self.ui.drag_to = tile_of(to);
        self.ui.dragging = phase != DragPhase::End;
        if phase != DragPhase::End {
            return;
        }
        let (from, to) = (self.ui.drag_from, self.ui.drag_to);
        let command = match self.ui.tool.clone() {
            Tool::Floor { style } => Command::ExpandFloor { from, to, style },
            Tool::Land => Command::BuyLandRect { from, to },
            _ => Command::RemoveFloor { from, to },
        };
        let _ = self.order(command);
    }
}

pub fn point_on_ghost(arcade: &Arcade, ui: &Ui, catalog: &Catalog, point: (f32, f32)) -> bool {
    let Some(ghost) = ghost(arcade, ui, catalog) else {
        return false;
    };
    let Some(def) = catalog.item(&ghost.item) else {
        return false;
    };
    let turned = def.footprint().rotated(ghost.rotation);
    let pad = 0.65;
    let x0 = ghost.at.x as f32 - pad;
    let y0 = ghost.at.y as f32 - pad;
    let x1 = (ghost.at.x + turned.width) as f32 + pad;
    let y1 = (ghost.at.y + turned.depth) as f32 + pad;
    point.0 >= x0 && point.0 <= x1 && point.1 >= y0 && point.1 <= y1
}

/// What the pointer would place, and whether the arcade would accept it.
#[derive(Clone, Debug, PartialEq)]
pub struct Ghost {
    pub item: String,
    pub at: Tile,
    pub rotation: Rotation,
    pub allowed: bool,
}

/// The item preview for the place and move tools.
pub fn ghost(arcade: &Arcade, ui: &Ui, catalog: &Catalog) -> Option<Ghost> {
    if !ui.hovering {
        return None;
    }
    let (item, rotation, moving) = match &ui.tool {
        Tool::Place { item, rotation } => (item.clone(), *rotation, None),
        Tool::Move { id, rotation } => {
            (arcade.objects.get(*id)?.item.clone(), *rotation, Some(*id))
        }
        _ => return None,
    };
    let def = catalog.item(&item)?;
    let affordable = moving.is_some() || arcade.item_price(def) <= arcade.cash;
    let allowed = affordable
        && arcade
            .can_place(catalog, &item, ui.hover, rotation, moving)
            .is_ok();
    Some(Ghost {
        item,
        at: ui.hover,
        rotation,
        allowed,
    })
}
