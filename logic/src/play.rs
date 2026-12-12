//! Turns what the player does into construction commands.
use crate::arcade::Arcade;
use crate::atlas::Atlas;
use crate::build::{Command, Refusal};
use crate::catalog::Catalog;
use crate::goals;
use crate::grid::{Edge, Rotation, Side, Tile};
use crate::iso;
use crate::ledger::FEVER_NOW;
use crate::manage::{Order, QUICK_FIX_BELOW};
use crate::perks::Perks;
use crate::pick;
use crate::plot::Plot;
use crate::tuning::Tuning;
use crate::ui::{GhostMemo, HudMessage, Tool, Ui, WallMemo};
use exact_game::Vec2;
use std::borrow::Cow;

/// The most edges that one drag of the wall tool builds or removes.
pub const MAX_WALL_RUN: usize = 24;
/// A wall drag longer than this many tiles takes its direction from the drag.
const WALL_TURN_TILES: f32 = 0.5;
/// A jackpot star is at least this many points wide and high for a tap.
const POP_TARGET_POINTS: f32 = 44.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Feedback {
    Placed { id: u32, tile: Tile },
    Built { tile: Tile },
    Sold,
    Claimed { cash: i64 },
    Refused,
    Collected { tile: Tile },
    QuickFixed { tile: Tile, tip: i64 },
    Upgraded { id: u32, tile: Tile, level: u32 },
    Boosted,
    Selected,
    /// A long press picked the item up.
    Lifted { id: u32 },
}

/// Everything a player action may read or change.
pub struct Table<'a> {
    pub arcade: &'a mut Arcade,
    pub ui: &'a mut Ui,
    pub catalog: &'a Catalog,
    pub atlas: &'a Atlas,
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

/// The edge on `side` of a tile that is nearest to a floor point. A north edge runs along x,
/// and a west edge runs along y.
pub fn edge_on(point: (f32, f32), side: Side) -> Edge {
    match side {
        Side::North => Edge::new(point.0.floor() as i32, point.1.round() as i32, side),
        Side::West => Edge::new(point.0.round() as i32, point.1.floor() as i32, side),
    }
}

/// The straight run of edges that a wall drag covers, at most `MAX_WALL_RUN` edges from where
/// the drag began. A drag longer than half a tile runs along the axis it moved more on, and a
/// shorter one is the one edge on `side`.
pub fn wall_run(from: (f32, f32), to: (f32, f32), side: Side) -> (Side, Vec<Edge>) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dx * dx + dy * dy <= WALL_TURN_TILES * WALL_TURN_TILES {
        return (side, vec![edge_on(from, side)]);
    }
    let side = if dx.abs() >= dy.abs() {
        Side::North
    } else {
        Side::West
    };
    let first = edge_on(from, side);
    let steps = match side {
        Side::North => to.0.floor() as i32 - first.x,
        Side::West => to.1.floor() as i32 - first.y,
    };
    let count = (steps.unsigned_abs() as usize + 1).min(MAX_WALL_RUN);
    let edges = (0..count as i32)
        .map(|step| {
            let along = step * steps.signum();
            match side {
                Side::North => Edge::new(first.x + along, first.y, side),
                Side::West => Edge::new(first.x, first.y + along, side),
            }
        })
        .collect();
    (side, edges)
}

/// The edge of the tile under a floor point that holds a wall and is nearest to the point.
pub fn nearest_wall(plot: &Plot, point: (f32, f32)) -> Option<Edge> {
    let tile = tile_of(point);
    let (fx, fy) = (point.0 - tile.x as f32, point.1 - tile.y as f32);
    let sides = [
        (fy, Edge::new(tile.x, tile.y, Side::North)),
        (fx, Edge::new(tile.x, tile.y, Side::West)),
        (1.0 - fy, Edge::new(tile.x, tile.y + 1, Side::North)),
        (1.0 - fx, Edge::new(tile.x + 1, tile.y, Side::West)),
    ];
    let mut nearest: Option<(f32, Edge)> = None;
    for (far, edge) in sides {
        if plot.wall(edge).is_some() && nearest.is_none_or(|(least, _)| far < least) {
            nearest = Some((far, edge));
        }
    }
    nearest.map(|(_, edge)| edge)
}

/// The art pixels that a jackpot star takes more on each side, so that a finger hits it.
fn pop_pad(zoom: f32) -> f32 {
    let wanted = POP_TARGET_POINTS / zoom.max(0.1);
    ((wanted - pick::POP_SIZE) * 0.5).clamp(4.0, 24.0)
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
            Command::SetInteriorWalls { edges, .. } => {
                edges.first().map(|edge| (false, edge.near()))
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

    /// The floor tile nearest to `near` where the item can stand, or `near` when no tile takes
    /// it. The tiles are tried nearest first, so the search stops at the first that fits.
    fn open_tile(&self, item: &str, rotation: Rotation, near: Tile, moving: Option<u32>) -> Tile {
        let mut tiles: Vec<Tile> = self.arcade.plot.floor_tiles().collect();
        tiles.sort_unstable_by_key(|tile| {
            let dist = (tile.x - near.x).abs() + (tile.y - near.y).abs();
            (dist, tile.y, tile.x)
        });
        tiles
            .into_iter()
            .find(|tile| {
                self.arcade
                    .can_place(self.catalog, item, *tile, rotation, moving)
                    .is_ok()
            })
            .unwrap_or(near)
    }

    pub fn message(&mut self, message: HudMessage) {
        match message {
            HudMessage::Inspect => self.pick(Tool::Inspect),
            HudMessage::ProfitMap => {
                let enable = !self.ui.showing_heatmap();
                self.pick(Tool::Inspect);
                self.ui.heatmap = enable;
            }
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
            HudMessage::Wall => {
                self.pick(Tool::Wall { side: Side::North });
                self.ui.hover = self.focus;
                self.ui.hover_point = [self.focus.x as f32 + 0.5, self.focus.y as f32 + 0.5];
                self.ui.hovering = true;
            }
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
            HudMessage::PriceUp => {
                let id = self.ui.selected;
                self.manage(Order::StepPrice { id, up: true });
            }
            HudMessage::PriceDown => {
                let id = self.ui.selected;
                self.manage(Order::StepPrice { id, up: false });
            }
            HudMessage::Hire { perk } => {
                self.manage(Order::Hire { perk });
            }
            HudMessage::Dismiss { perk } => {
                self.manage(Order::Dismiss { perk });
            }
            HudMessage::ClaimGoal { lane } => {
                let lane = lane.unwrap_or_else(|| {
                    goals::featured(self.arcade, self.catalog, self.perks) as u32
                });
                let before = self.arcade.cash;
                if self.manage(Order::ClaimGoal { lane }) {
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
            HudMessage::EnterTournament => {
                if self.manage(Order::EnterTournament) {
                    self.ui.say("Cup started! Combo games score double.", self.tick);
                }
            }
            HudMessage::FinishTournament => {
                let result = self.arcade.league.hud(self.arcade.level);
                if self.manage(Order::FinishTournament) {
                    if result.won {
                        self.feedback.push(Feedback::Claimed { cash: result.cash });
                        self.ui.say(format!("Won the {}! +${} and {} tokens.", result.cup, result.cash, result.tokens), self.tick);
                    } else {
                        self.ui.say("New season! Choose games for the next cup.", self.tick);
                    }
                }
            }
            HudMessage::Franchise | HudMessage::Travel { .. } => {}
            HudMessage::SetTheme { id } => {
                if self.manage(Order::SetTheme { id }) {
                    let name = self.arcade.theme().map_or("Original arcade", |theme| theme.name);
                    self.ui.say(format!("{name} equipped."), self.tick);
                    self.feedback.push(Feedback::Boosted);
                }
            }
            HudMessage::Grant { id } => {
                self.manage(Order::Grant { id });
            }
            HudMessage::DismissWelcome => self.ui.cheer.welcome.show = false,
            HudMessage::Preset { .. }
            | HudMessage::ReturnToCareer
            | HudMessage::Start { .. }
            | HudMessage::Load { .. }
            | HudMessage::ZoomIn
            | HudMessage::ZoomOut
            | HudMessage::Recenter => {}
        }
    }

    fn quick_fix(&mut self, id: u32) -> bool {
        let cash = self.arcade.cash;
        if !self.manage(Order::QuickFix { id }) {
            return false;
        }
        let tip = self.arcade.cash - cash;
        let tile = self.arcade.objects.get(id).map_or(self.focus, |placed| placed.at);
        self.ui.selected = id;
        self.ui.say(format!("Quick fix! +${tip} tip."), self.tick);
        self.feedback.push(Feedback::QuickFixed { tile, tip });
        true
    }

    fn collect_pop_at(&mut self, tile: Tile, machine: Option<u32>) -> bool {
        let waiting = self
            .arcade
            .pops
            .iter()
            .find(|pop| pop.tile == tile || machine == Some(pop.object))
            .map(|pop| pop.id);
        waiting.is_some_and(|id| self.collect_pop(id))
    }

    fn collect_pop(&mut self, id: u32) -> bool {
        let Some(at) = self.arcade.pops.iter().find(|pop| pop.id == id).map(|pop| pop.tile) else {
            return false;
        };
        let cash = self.arcade.cash;
        if !self.manage(Order::CollectPop { id }) {
            return false;
        }
        let amount = self.arcade.cash - cash;
        self.ui.say(format!("Jackpot! +${amount}."), self.tick);
        self.feedback.push(Feedback::Collected { tile: at });
        true
    }

    /// The item that a world point hits: the item whose sprite is under the point, or else the
    /// item on the tile under the point.
    fn item_at(&self, world: Vec2) -> Option<u32> {
        let tile = tile_of(iso::to_floor(world));
        pick::object_at(world, &self.arcade.objects, self.catalog, self.atlas).or_else(|| {
            let on_tile = self.arcade.objects.covering(self.catalog, tile);
            on_tile.map(|placed| placed.id)
        })
    }

    /// A tap with the inspect tool: a jackpot is collected, a failing machine is fixed, and
    /// the item under the tap is selected.
    fn inspect(&mut self, world: Vec2, tile: Tile, zoom: f32) {
        let star = pick::pop_at(world, self.arcade, self.catalog, self.atlas, pop_pad(zoom));
        if star.is_some_and(|id| self.collect_pop(id)) {
            return;
        }
        let found = self.item_at(world).and_then(|id| self.arcade.objects.get(id));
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
            Tool::Wall { side } => *side = side.turned(),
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
            Tool::Wall { side } => {
                let point = (self.ui.hover_point[0], self.ui.hover_point[1]);
                self.set_walls(vec![edge_on(point, side)]);
            }
            _ => {}
        }
    }

    /// Builds the walls on a run of edges, or removes them when the first edge has a wall.
    /// New walls that close a room get a doorway.
    fn set_walls(&mut self, edges: Vec<Edge>) {
        let Some(first) = edges.first() else {
            return;
        };
        let present = !self.arcade.plot.is_interior_wall(*first);
        let plan = match self.arcade.wall_quote(self.catalog, &edges, present, present) {
            Ok(plan) => plan,
            Err(refusal) => {
                self.ui.say(refusal.message(), self.tick);
                self.feedback.push(Feedback::Refused);
                return;
            }
        };
        let opens_door = plan.door.is_some();
        let command = Command::SetInteriorWalls {
            edges: plan.edges,
            present,
            auto_door: present,
        };
        if self.order(command).is_ok() && opens_door {
            self.ui.say("A doorway keeps the room open.", self.tick);
        }
    }

    /// A long press at a world point with the inspect tool: the item under it is picked up,
    /// and the contact that pressed carries it. Returns whether an item was picked up.
    pub fn lift(&mut self, world: Vec2) -> bool {
        if self.ui.tool != Tool::Inspect {
            return false;
        }
        let found = self.item_at(world).and_then(|id| self.arcade.objects.get(id));
        let Some(placed) = found else {
            return false;
        };
        let (id, at, rotation) = (placed.id, placed.at, placed.rotation);
        let point = iso::to_floor(world);
        self.ui.tool = Tool::Move { id, rotation };
        self.ui.selected = id;
        self.ui.hover = at;
        self.ui.hovering = true;
        self.ui.ghost_dragging = true;
        self.ui.grab = [point.0 - at.x as f32, point.1 - at.y as f32];
        self.feedback.push(Feedback::Lifted { id });
        true
    }

    /// The tile of a carried preview when the pointer is at a world point. The preview keeps
    /// the place under the pointer that it had when the carry began.
    fn carried_tile(&self, world: Vec2) -> Tile {
        let point = iso::to_floor(world);
        tile_of((
            point.0 - self.ui.grab[0] + 0.5,
            point.1 - self.ui.grab[1] + 0.5,
        ))
    }

    pub fn drag_ghost(&mut self, world: Vec2) {
        self.ui.hover = self.carried_tile(world);
        self.ui.hovering = true;
    }

    /// The pointer lets the preview go at a world point. A moved item takes the place.
    pub fn drop_ghost(&mut self, world: Vec2) {
        let tile = self.carried_tile(world);
        self.ui.hover = tile;
        self.ui.hovering = true;
        self.ui.ghost_dragging = false;
        if let Tool::Move { id, rotation } = self.ui.tool.clone() {
            self.finish_move(id, tile, rotation);
        }
    }

    /// A second contact or the host ended the drag or carry. Nothing is built or moved, and
    /// the preview of a moved item goes back to where the item stands.
    pub fn cancel_carry(&mut self) {
        self.ui.dragging = false;
        if !self.ui.ghost_dragging {
            return;
        }
        self.ui.ghost_dragging = false;
        if let Tool::Move { id, .. } = self.ui.tool {
            if let Some(placed) = self.arcade.objects.get(id) {
                self.ui.hover = placed.at;
            }
        }
    }

    /// A tap at a world point. `zoom` is screen points for each art pixel.
    pub fn tap(&mut self, world: Vec2, zoom: f32) {
        let point = iso::to_floor(world);
        let tile = tile_of(point);
        self.ui.hover = tile;
        self.ui.hover_point = [point.0, point.1];
        self.ui.hovering = true;
        match self.ui.tool.clone() {
            Tool::Inspect => self.inspect(world, tile, zoom),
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
            Tool::Wall { side } => self.set_walls(vec![edge_on(point, side)]),
            Tool::Door => {
                let walled = nearest_wall(&self.arcade.plot, point);
                let edge = walled.unwrap_or_else(|| nearest_edge(point));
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
        self.ui.drag_start = [from.0, from.1];
        self.ui.drag_end = [to.0, to.1];
        self.ui.dragging = phase != DragPhase::End;
        if let Tool::Wall { side } = &mut self.ui.tool {
            let (turned, edges) = wall_run(from, to, *side);
            *side = turned;
            if phase == DragPhase::End {
                self.set_walls(edges);
            }
            return;
        }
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

/// Whether a world point is on the item preview: on its sprite, or on its tiles and a margin
/// around them.
pub fn point_on_ghost(
    arcade: &Arcade,
    ui: &Ui,
    catalog: &Catalog,
    atlas: &Atlas,
    world: Vec2,
) -> bool {
    let Some(ghost) = ghost(arcade, ui, catalog) else {
        return false;
    };
    let Some(def) = catalog.item(&ghost.item) else {
        return false;
    };
    let on_sprite = pick::standing(atlas, def, ghost.at, ghost.rotation)
        .is_some_and(|standing| standing.covers(world));
    if on_sprite {
        return true;
    }
    let point = iso::to_floor(world);
    let turned = def.footprint().rotated(ghost.rotation);
    let pad = 0.65;
    let x0 = ghost.at.x as f32 - pad;
    let y0 = ghost.at.y as f32 - pad;
    let x1 = (ghost.at.x + turned.width) as f32 + pad;
    let y1 = (ghost.at.y + turned.depth) as f32 + pad;
    point.0 >= x0 && point.0 <= x1 && point.1 >= y0 && point.1 <= y1
}

/// A drag began at a world point. When the point is on the item preview, the drag carries the
/// preview. Returns whether it does.
pub fn grab_ghost(
    arcade: &Arcade,
    ui: &mut Ui,
    catalog: &Catalog,
    atlas: &Atlas,
    world: Vec2,
) -> bool {
    if !point_on_ghost(arcade, ui, catalog, atlas, world) {
        return false;
    }
    let point = iso::to_floor(world);
    ui.ghost_dragging = true;
    ui.grab = [point.0 - ui.hover.x as f32, point.1 - ui.hover.y as f32];
    true
}

/// What the pointer would place, and whether the arcade would accept it.
#[derive(Clone, Debug, PartialEq)]
pub struct Ghost {
    pub item: String,
    pub at: Tile,
    pub rotation: Rotation,
    pub allowed: bool,
}

/// The item preview, whether the player has the money for it, and whether the answer came
/// from `ui.ghost`.
fn ghost_answer(arcade: &Arcade, ui: &Ui, catalog: &Catalog) -> Option<(Ghost, bool, bool)> {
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
    let affordable = moving.is_some() || arcade.offer_price(catalog, def) <= arcade.cash;
    let memo = &ui.ghost;
    let kept = memo.known
        && memo.revision == arcade.revision
        && memo.hover == ui.hover
        && memo.affordable == affordable
        && memo.tool == ui.tool;
    let allowed = if kept {
        memo.allowed
    } else {
        affordable
            && arcade
                .can_place(catalog, &item, ui.hover, rotation, moving)
                .is_ok()
    };
    let ghost = Ghost {
        item,
        at: ui.hover,
        rotation,
        allowed,
    };
    Some((ghost, affordable, kept))
}

/// The item preview for the place and move tools.
pub fn ghost(arcade: &Arcade, ui: &Ui, catalog: &Catalog) -> Option<Ghost> {
    ghost_answer(arcade, ui, catalog).map(|(ghost, _, _)| ghost)
}

/// The edges that the wall tool points at, and whether it would build walls on them.
fn wall_request(arcade: &Arcade, ui: &Ui) -> Option<(Vec<Edge>, bool)> {
    let Tool::Wall { side } = ui.tool else {
        return None;
    };
    let edges = if ui.dragging {
        let (from, to) = (ui.drag_start, ui.drag_end);
        wall_run((from[0], from[1]), (to[0], to[1]), side).1
    } else if ui.hovering {
        vec![edge_on((ui.hover_point[0], ui.hover_point[1]), side)]
    } else {
        return None;
    };
    let present = !arcade.plot.is_interior_wall(*edges.first()?);
    Some((edges, present))
}

/// What the wall tool would do where the pointer is. `None` when the tool is not the wall tool
/// or the pointer is not on the floor.
pub fn wall_preview<'a>(
    arcade: &Arcade,
    ui: &'a Ui,
    catalog: &Catalog,
) -> Option<Cow<'a, WallMemo>> {
    let (asked, present) = wall_request(arcade, ui)?;
    let memo = &ui.wall;
    if memo.known
        && memo.revision == arcade.revision
        && memo.present == present
        && memo.asked == asked
    {
        return Some(Cow::Borrowed(memo));
    }
    let (edges, door, refusal) = match arcade.wall_quote(catalog, &asked, present, present) {
        Ok(plan) => (plan.edges, plan.door, String::new()),
        Err(refusal) => (Vec::new(), None, refusal.message()),
    };
    Some(Cow::Owned(WallMemo {
        known: true,
        revision: arcade.revision,
        asked,
        present,
        edges,
        door,
        refusal,
    }))
}

/// Keeps the answers for the previews in `ui`, so that a tick in which the layout, the tool and
/// the pointer stay the same searches the floor for nothing.
pub fn remember(arcade: &Arcade, ui: &mut Ui, catalog: &Catalog) {
    match ghost_answer(arcade, ui, catalog) {
        Some((_, _, true)) => {}
        Some((ghost, affordable, false)) => {
            ui.ghost = GhostMemo {
                known: true,
                revision: arcade.revision,
                tool: ui.tool.clone(),
                hover: ui.hover,
                affordable,
                allowed: ghost.allowed,
                preview: None,
            };
        }
        None if ui.ghost.known => ui.ghost = GhostMemo::default(),
        None => {}
    }
    let wall = match wall_preview(arcade, ui, catalog) {
        Some(Cow::Borrowed(_)) => None,
        Some(Cow::Owned(memo)) => Some(memo),
        None if ui.wall.known => Some(WallMemo::default()),
        None => None,
    };
    if let Some(memo) = wall {
        ui.wall = memo;
    }
}

/// Compare the carried layout to the one just refreshed by the simulation. Reuse
/// the result until the ghost moves, without discovering or paying out a combo.
pub fn preview_combos(
    arcade: &Arcade,
    ui: &mut Ui,
    catalog: &Catalog,
    defs: &crate::combos::Combos,
) {
    if !ui.ghost.allowed || ui.ghost.preview.is_some() {
        return;
    }
    let mut layout = arcade.objects.clone();
    match &ui.ghost.tool {
        Tool::Move { id, rotation } => {
            let Some(placed) = layout.get_mut(*id) else { return };
            placed.at = ui.ghost.hover;
            placed.rotation = *rotation;
        }
        Tool::Place { item, rotation } => {
            layout.add(item, ui.ghost.hover, *rotation);
        }
        _ => return,
    }
    let (after, _) = crate::combos::evaluate(defs, catalog, &layout);
    ui.ghost.preview = Some(crate::combos::Preview::between(&arcade.combos.active, &after));
}
