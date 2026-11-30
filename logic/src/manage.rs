//! Management: repairs, prices, staff and upgrades. These orders cannot be undone.
use crate::arcade::Arcade;
use crate::build::Refusal;
use crate::catalog::Catalog;
use crate::goals;
use crate::objects::PRICE_STEPS;
use crate::perks::{level_of, total, Effect, Owned, Perks};

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Repair {
        id: u32,
    },
    RepairAll,
    /// Moves an item's price one step up or down.
    StepPrice {
        id: u32,
        up: bool,
    },
    /// Hires one more of a staff role, or buys the next level of an upgrade.
    Hire {
        perk: String,
    },
    /// Lets one of a staff role go. Nothing is refunded.
    Dismiss {
        perk: String,
    },
    ClaimGoal,
}

impl Arcade {
    /// What a full repair of an item costs now.
    pub fn repair_cost(&self, catalog: &Catalog, id: u32) -> i64 {
        let Some(placed) = self.objects.get(id) else {
            return 0;
        };
        let cost = catalog.item(&placed.item).map_or(0, |def| def.repair_cost);
        (cost as f32 * (1.0 - placed.condition)).ceil() as i64
    }

    /// What a customer pays for one use of an item.
    pub fn price_of(&self, catalog: &Catalog, perks: &Perks, id: u32) -> i64 {
        let Some(placed) = self.objects.get(id) else {
            return 0;
        };
        let list = catalog
            .item(&placed.item)
            .map_or(0, |def| def.revenue_per_use);
        let bonus = 1.0 + total(perks, &self.perks, Effect::Revenue);
        (list as f32 * placed.price_factor() * bonus).round() as i64
    }

    /// The price of the next level of a perk, when it has one.
    pub fn perk_price(&self, perks: &Perks, id: &str) -> Option<i64> {
        let perk = perks.get(id)?;
        let level = level_of(&self.perks, id);
        (level < perk.max_level).then(|| perk.price_at(level))
    }

    fn pay(&mut self, price: i64) -> Result<(), Refusal> {
        if price > self.cash {
            return Err(Refusal::CannotAfford { price });
        }
        self.cash -= price;
        self.minute_expense += price;
        Ok(())
    }

    /// Carries out an order. On a refusal nothing changes.
    pub fn manage(
        &mut self,
        catalog: &Catalog,
        perks: &Perks,
        order: Order,
    ) -> Result<(), Refusal> {
        match order {
            Order::Repair { id } => {
                if self.objects.get(id).is_none() {
                    return Err(Refusal::NoSuchObject);
                }
                let cost = self.repair_cost(catalog, id);
                if cost == 0 {
                    return Err(Refusal::NothingToRepair);
                }
                self.pay(cost)?;
                if let Some(placed) = self.objects.get_mut(id) {
                    placed.condition = 1.0;
                }
            }
            Order::RepairAll => {
                let ids: Vec<u32> = self.objects.iter().map(|placed| placed.id).collect();
                let cost: i64 = ids.iter().map(|id| self.repair_cost(catalog, *id)).sum();
                if cost == 0 {
                    return Err(Refusal::NothingToRepair);
                }
                self.pay(cost)?;
                for id in ids {
                    if let Some(placed) = self.objects.get_mut(id) {
                        placed.condition = 1.0;
                    }
                }
            }
            Order::StepPrice { id, up } => {
                let placed = self.objects.get_mut(id).ok_or(Refusal::NoSuchObject)?;
                let step = placed.price_step + if up { 1 } else { -1 };
                if !PRICE_STEPS.iter().any(|known| known.0 == step) {
                    return Err(Refusal::PriceLimit);
                }
                placed.price_step = step;
            }
            Order::Hire { perk } => {
                let def = perks.get(&perk).ok_or(Refusal::UnknownPerk)?;
                if def.unlock_level > self.level {
                    return Err(Refusal::Locked {
                        level: def.unlock_level,
                    });
                }
                let price = self.perk_price(perks, &perk).ok_or(Refusal::MaxLevel)?;
                self.pay(price)?;
                match self.perks.iter_mut().find(|owned| owned.id == perk) {
                    Some(owned) => owned.level += 1,
                    None => self.perks.push(Owned { id: perk, level: 1 }),
                }
            }
            Order::Dismiss { perk } => {
                let def = perks.get(&perk).ok_or(Refusal::UnknownPerk)?;
                let owned = self
                    .perks
                    .iter_mut()
                    .find(|owned| owned.id == perk && owned.level > 0);
                match owned {
                    Some(owned) if def.kind == "staff" => owned.level -= 1,
                    _ => return Err(Refusal::NoneHired),
                }
            }
            Order::ClaimGoal => {
                let def = goals::GOALS
                    .get(self.goal_step as usize)
                    .ok_or(Refusal::AllGoalsDone)?;
                let progress = goals::progress_of(self, catalog, perks, def.kind);
                if progress < def.target {
                    return Err(Refusal::GoalNotReady);
                }
                self.cash += def.reward_cash;
                self.xp += def.reward_xp;
                self.goal_step += 1;
            }
        }
        Ok(())
    }
}
