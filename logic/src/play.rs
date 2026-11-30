//! Turns what the player does into construction commands.
use crate::arcade::Arcade;
use crate::build::{Command, Refusal};
use crate::catalog::Catalog;
use crate::grid::{Edge, Rotation, Side, Tile};
use crate::manage::Order;
use crate::perks::Perks;
use crate::plot::Wall;
use crate::tuning::Tuning;
use crate::ui::{HudMessage, Tool, Ui};

/// Everything a player action may read or change.
pub struct Table<'a> {
    pub arcade: &'a mut Arcade,
    pub ui: &'a mut Ui,
    pub catalog: &'a Catalog,
    pub tuning: &'a Tuning,
    pub perks: &'a Perks,
    pub tick: u64,
}

/// A floor drag's progress.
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
        let result = self.arcade.apply(self.catalog, self.tuning, command);
        if let Err(refusal) = &result {
            self.ui.say(refusal.message(), self.tick);
        }
        if self.arcade.objects.get(self.ui.selected).is_none() {
            self.ui.selected = 0;
        }
        result
    }

    /// Carries out a management order and tells the player when the arcade refuses it.
    fn manage(&mut self, order: Order) -> bool {
        let result = self.arcade.manage(self.catalog, self.perks, order);
        if let Err(refusal) = &result {
            self.ui.say(refusal.message(), self.tick);
        }
        result.is_ok()
    }

    fn pick(&mut self, tool: Tool) {
        self.ui.tool = tool;
        self.ui.selected = 0;
        self.ui.dragging = false;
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
                Some(_) => self.pick(Tool::Place {
                    item,
                    rotation: Rotation::default(),
                }),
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
            HudMessage::MoveSelected => {
                if let Some(placed) = self.arcade.objects.get(self.ui.selected) {
                    self.ui.tool = Tool::Move {
                        id: placed.id,
                        rotation: placed.rotation,
                    };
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
            HudMessage::Start { .. } | HudMessage::Load { .. } => {}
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

    /// A tap on the floor at `point`, in tile units.
    pub fn tap(&mut self, point: (f32, f32)) {
        let tile = tile_of(point);
        self.ui.hover = tile;
        self.ui.hovering = true;
        match self.ui.tool.clone() {
            Tool::Inspect => {
                let found = self.arcade.objects.covering(self.catalog, tile);
                self.ui.selected = found.map_or(0, |placed| placed.id);
            }
            Tool::Place { item, rotation } => {
                let _ = self.order(Command::Place {
                    item,
                    at: tile,
                    rotation,
                });
            }
            Tool::Move { id, rotation } => {
                let moved = self.order(Command::Move {
                    id,
                    at: tile,
                    rotation,
                });
                if matches!(moved, Ok(()) | Err(Refusal::NothingToChange)) {
                    self.ui.tool = Tool::Inspect;
                    self.ui.selected = id;
                    self.ui.toast.clear();
                }
            }
            Tool::Floor { style } => {
                let _ = self.order(Command::BuildFloor {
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
                let _ = self.order(Command::BuyLand { tile });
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

    /// A one-finger drag on the floor while a floor tool is active.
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
            Tool::Floor { style } => Command::BuildFloor { from, to, style },
            _ => Command::RemoveFloor { from, to },
        };
        let _ = self.order(command);
    }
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
    let affordable = moving.is_some() || i64::from(def.price) <= arcade.cash;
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
