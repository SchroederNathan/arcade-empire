//! A blueprint describes a room. Applying it reuses live items, buys missing pieces
//! and leaves the rest of the business alone.
use crate::arcade::Arcade;
use crate::build::{Refusal, MAX_DOORS, MAX_INTERIOR_WALLS};
use crate::catalog::Catalog;
use crate::grid::{Rotation, Tile};
use crate::objects::Objects;
use crate::path::Ground;
use crate::plot::Plot;
use crate::tuning::Tuning;
use exact_game::Data;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Data)]
struct Placement {
    item: String,
    at: Tile,
    rotation: Rotation,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Blueprint {
    plot: Plot,
    items: Vec<Placement>,
}

impl Blueprint {
    pub fn capture(arcade: &Arcade) -> Self {
        Self {
            plot: arcade.plot.clone(),
            items: arcade
                .objects
                .iter()
                .map(|placed| Placement {
                    item: placed.item.clone(),
                    at: placed.at,
                    rotation: placed.rotation,
                })
                .collect(),
        }
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn floor_count(&self) -> usize {
        self.plot.floor_count()
    }

    /// The full price even when the player needs to save up.
    pub fn quote(
        &self,
        arcade: &Arcade,
        catalog: &Catalog,
        tuning: &Tuning,
    ) -> Result<i64, Refusal> {
        self.prepare(arcade, catalog, tuning)
            .map(|(_, _, cost)| cost)
    }

    /// Quote and apply build the same proposed layout. The caller pays and swaps it in
    /// only once every check has passed.
    pub(crate) fn prepare(
        &self,
        arcade: &Arcade,
        catalog: &Catalog,
        tuning: &Tuning,
    ) -> Result<(Plot, Objects, i64), Refusal> {
        if self.items.len() > tuning.max_items as usize {
            return Err(Refusal::TooManyItems {
                most: tuning.max_items,
            });
        }
        let (plot, mut cost) = self.room(arcade, catalog, tuning)?;
        let mut next = Arcade {
            plot,
            objects: arcade.objects.clone(),
            ..Arcade::default()
        };
        // Match copies in purchase order, including the first Retro if it's a loaner.
        // Existing ids, levels, prices, wear and earnings belong to the live business.
        let mut filled = vec![false; self.items.len()];
        for owned in arcade.objects.iter() {
            let def = catalog.item(&owned.item).ok_or(Refusal::UnknownItem)?;
            let Some((index, spot)) = self
                .items
                .iter()
                .enumerate()
                .find(|(index, spot)| !filled[*index] && spot.item == owned.item)
            else {
                return Err(Refusal::BlueprintExtraItem {
                    item: def.name.clone(),
                });
            };
            filled[index] = true;
            let placed = next
                .objects
                .get_mut(owned.id)
                .ok_or(Refusal::NoSuchObject)?;
            placed.at = spot.at;
            placed.rotation = spot.rotation;
        }
        for (spot, reused) in self.items.iter().zip(filled) {
            let def = catalog.item(&spot.item).ok_or(Refusal::UnknownItem)?;
            if def.unlock_level > arcade.level {
                return Err(Refusal::Locked {
                    level: def.unlock_level,
                });
            }
            if !reused {
                // A plan purchases missing copies at the regular shop rate. Borrowing
                // a starter cabinet is a separate, explicit choice in the shop.
                cost = cost
                    .checked_add(next.item_price(def))
                    .ok_or(Refusal::CannotAfford { price: i64::MAX })?;
                next.objects.add(&spot.item, spot.at, spot.rotation);
            }
        }
        next.check_layout(catalog)?;
        if next.plot == arcade.plot && next.objects == arcade.objects {
            return Err(Refusal::NothingToChange);
        }
        Ok((next.plot, next.objects, cost))
    }

    fn room(
        &self,
        arcade: &Arcade,
        catalog: &Catalog,
        tuning: &Tuning,
    ) -> Result<(Plot, i64), Refusal> {
        let live = &arcade.plot;
        let mut plot = self.plot.clone();
        if plot.width() != live.width() || plot.height() != live.height() {
            return Err(Refusal::OutsidePlot);
        }
        if plot.interior_wall_count() > MAX_INTERIOR_WALLS as usize {
            return Err(Refusal::TooManyWalls {
                most: MAX_INTERIOR_WALLS,
            });
        }
        if plot.door_count() > MAX_DOORS as usize {
            return Err(Refusal::TooManyDoors { most: MAX_DOORS });
        }
        if plot.floor_count() > 0 && plot.entrances().next().is_none() {
            return Err(Refusal::LastEntrance);
        }
        let wall = catalog
            .wall(&plot.wall_style)
            .ok_or(Refusal::UnknownStyle)?;
        if wall.unlock_level > arcade.level {
            return Err(Refusal::Locked {
                level: wall.unlock_level,
            });
        }
        let mut cost = if plot.wall_style == live.wall_style {
            0
        } else {
            i64::from(wall.price)
        };
        let mut floors: BTreeMap<&str, Vec<Tile>> = BTreeMap::new();
        for tile in live.tiles() {
            if live.is_owned(tile) {
                plot.own(tile);
            }
            if let Some(style) = self.plot.floor(tile) {
                if !plot.is_owned(tile) {
                    return Err(Refusal::LandNotOwned);
                }
                if live.floor(tile) != Some(style) {
                    floors.entry(style).or_default().push(tile);
                }
            }
        }
        for (style, tiles) in floors {
            let floor = catalog.floor(style).ok_or(Refusal::UnknownStyle)?;
            if floor.unlock_level > arcade.level {
                return Err(Refusal::Locked {
                    level: floor.unlock_level,
                });
            }
            cost += arcade.floor_cost(floor, &tiles);
        }
        let bought = plot.owned_count() - live.owned_count();
        if bought > 0 {
            let ground = Ground {
                width: plot.width(),
                height: plot.height(),
                step: |_, to| plot.is_owned(to).then_some(0),
            };
            let starts = live.tiles().filter(|tile| live.is_owned(*tile));
            if ground.reachable(starts).count() != plot.owned_count() {
                return Err(Refusal::LandNotAdjacent);
            }
            cost += arcade.land_batch_price(tuning, bought);
        }
        Ok((plot, cost))
    }
}

/// A quote is calculated when the drawer opens. Recheck it on confirmation,
/// since a construction command can still arrive while a drawer is visible.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct PlanHud {
    pub saved: bool,
    pub items: u32,
    pub floors: u32,
    pub price: i64,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Slot {
    plan: Option<Blueprint>,
    pub hud: PlanHud,
}

impl Slot {
    pub fn capture(&mut self, source: &Arcade) {
        let plan = Blueprint::capture(source);
        self.hud = PlanHud {
            saved: true,
            items: plan.item_count() as u32,
            floors: plan.floor_count() as u32,
            price: 0,
            reason: "Open to see the current price.".into(),
        };
        self.plan = Some(plan);
    }

    pub fn preview(&mut self, arcade: &Arcade, catalog: &Catalog, tuning: &Tuning) {
        let Some(plan) = &self.plan else { return };
        match plan.quote(arcade, catalog, tuning) {
            Ok(price) => {
                self.hud.price = price;
                self.hud.reason.clear();
            }
            Err(why) => {
                self.hud.price = 0;
                self.hud.reason = if why == Refusal::NothingToChange {
                    "This floor already matches.".into()
                } else {
                    why.message()
                };
            }
        }
    }

    pub fn build(
        &mut self,
        arcade: &mut Arcade,
        catalog: &Catalog,
        tuning: &Tuning,
        accepted: i64,
    ) -> Result<(), String> {
        self.preview(arcade, catalog, tuning);
        let Some(plan) = &self.plan else {
            return Err("Save a blueprint first.".into());
        };
        if !self.hud.reason.is_empty() {
            return Err(self.hud.reason.clone());
        }
        if self.hud.price != accepted {
            return Err("The cost changed. Review the new total.".into());
        }
        arcade
            .apply(
                catalog,
                tuning,
                crate::build::Command::ApplyBlueprint {
                    plan: Box::new(plan.clone()),
                },
            )
            .map_err(|why| why.message())
    }
}
