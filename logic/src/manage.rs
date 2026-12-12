//! Management: repairs, prices, machine levels, staff, upgrades, jackpots, boosts and the
//! franchise. These orders cannot be undone.
use crate::arcade::Arcade;
use crate::build::Refusal;
use crate::catalog::{Behavior, Catalog};
use crate::combos::PAY_PER_DISCOVERY;
use crate::goals;
use crate::ledger::{boost_offer, grant_gift, LedgerReason, FEVER_NOW};
use crate::objects::PRICE_STEPS;
use crate::perks::{compound, level_of, Effect, Owned, Perks};
use crate::sim::Event;
use crate::staff::CASHIER_PAY;
use crate::tuning::Tuning;
use exact_game::math;

/// A tap repairs a machine for free, and for a tip, when its condition is below this.
pub const QUICK_FIX_BELOW: f32 = 0.35;
/// What a quick fix pays, as a multiple of one play.
pub const QUICK_FIX_TIP: i64 = 1;
/// A complete wear cycle can cost at most a fifth of its base play revenue. Discounts,
/// upgrades and temporary boosts do not change the price of parts.
pub const REPAIR_SHARE: f32 = 0.20;
/// The share of a repair's cost that a technician's repair charges for parts.
pub const TECHNICIAN_PARTS: f32 = 0.5;
pub const QUICK_FIX_HYPE: f32 = 4.0;
/// What a jackpot pays when the player collects it before its time ends.
pub const EARLY_POP_BONUS: f32 = 1.5;
pub const EARLY_POP_HYPE: f32 = 6.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// A full repair, paid by how worn the machine is.
    Repair {
        id: u32,
    },
    RepairAll,
    /// Repairs a machine that is close to failing, for free and for a tip.
    QuickFix {
        id: u32,
    },
    /// Moves an item's price one step up or down.
    StepPrice {
        id: u32,
        up: bool,
    },
    /// Buys the next level of a machine.
    UpgradeMachine {
        id: u32,
    },
    /// Hires one more of a staff role, or buys the next level of an upgrade.
    Hire {
        perk: String,
    },
    /// Lets one of a staff role go. Nothing is refunded.
    Dismiss {
        perk: String,
    },
    /// Claims the reward of a lane's contract: lane 0, 1 or 2.
    ClaimGoal {
        lane: u32,
    },
    /// Collects a jackpot before its time ends, for more money.
    CollectPop {
        id: u32,
    },
    /// Spends Golden Tokens on a boost: `income_2x` or `fever_now`.
    UseBoost {
        kind: String,
    },
    /// Unlocks and equips a theme, or returns to the original look.
    SetTheme {
        id: String,
    },
    /// Records an entitlement and gives what it holds. An id is applied once.
    Grant {
        id: String,
    },
    EnterTournament,
    FinishTournament,
    Franchise,
}

impl Arcade {
    /// What a full repair of an item costs now: the item's repair cost by the share of its
    /// condition that is gone. Only a quick fix is free.
    pub fn repair_cost(&self, catalog: &Catalog, id: u32) -> i64 {
        let Some(placed) = self.objects.get(id) else {
            return 0;
        };
        let Some(def) = catalog.item(&placed.item) else {
            return 0;
        };
        let mut cost = def.repair_cost as f32;
        if def.wear_per_use > 0.0 && def.revenue_per_use > 0 {
            cost = cost.min(def.revenue_per_use as f32 * REPAIR_SHARE / def.wear_per_use);
        }
        (cost * (1.0 - placed.condition)).ceil() as i64
    }

    pub(crate) fn worn(&self, catalog: &Catalog, id: u32) -> bool {
        self.objects.get(id).is_some_and(|placed| {
            placed.condition < 1.0
                && catalog
                    .item(&placed.item)
                    .is_some_and(|def| def.repair_cost > 0 || def.wear_per_use > 0.0)
        })
    }

    /// What every dollar of takings is multiplied by for good: the found combos, the franchise
    /// stars and the entitlements.
    pub fn global_pay_mult(&self) -> f32 {
        (1.0 + PAY_PER_DISCOVERY * self.discovered_combos.len() as f32)
            * self.star_mult()
            * self.ledger.entitlement_mult()
    }

    /// What a customer pays for one use of an item: the list price with the player's price
    /// step, the machine's level, the Token Bonus, the combos, a cashier and the permanent
    /// bonuses. A Fever and a boost pay the arcade more and cost the customer the same.
    pub fn price_of(&self, catalog: &Catalog, perks: &Perks, id: u32) -> i64 {
        let step = self.objects.get(id).map_or(1.0, |placed| placed.price_factor());
        self.price_at(catalog, perks, id, step)
    }

    /// What one use of an item costs before the player's price step. A guest's money follows
    /// this price, so a dearer step buys the guest fewer plays.
    pub fn list_price_of(&self, catalog: &Catalog, perks: &Perks, id: u32) -> i64 {
        self.price_at(catalog, perks, id, 1.0)
    }

    fn price_at(&self, catalog: &Catalog, perks: &Perks, id: u32, step: f32) -> i64 {
        let Some(placed) = self.objects.get(id) else {
            return 0;
        };
        let Some(def) = catalog.item(&placed.item) else {
            return 0;
        };
        if def.revenue_per_use == 0 {
            return 0;
        }
        let served = def.behavior() == Some(Behavior::FoodService) && self.staff.serving(id);
        let price = def.revenue_per_use as f32
            * step
            * if crate::empire::district(self.location) == 3 && (def.answers("sport") || def.answers("racing") || def.answers("skill")) { 1.3 } else { 1.0 }
            * placed.stats().pay
            * compound(perks, &self.perks, Effect::Revenue)
            * (1.0 + self.combos.bonus(id).pay)
            * if self.theme_perk(id) == Some(crate::themes::Perk::RetroPay) { 1.15 } else { 1.0 }
            * if served { 1.0 + CASHIER_PAY } else { 1.0 }
            * self.global_pay_mult();
        (price.round() as i64).max(1)
    }

    /// The price of the next level of a perk, when it has one.
    pub fn perk_price(&self, perks: &Perks, id: &str) -> Option<i64> {
        let perk = perks.get(id)?;
        let level = level_of(&self.perks, id);
        (level < perk.max_level).then(|| perk.price_at(level))
    }

    /// The price of the next level of a machine. `None` for an item without levels and for a
    /// machine at the top level. The first copy of an item to reach a level pays the list share
    /// of the item's price. Each copy after it pays more, as each copy of the item costs more.
    pub fn upgrade_price(&self, catalog: &Catalog, id: u32) -> Option<i64> {
        let placed = self.objects.get(id)?;
        let def = catalog.item(&placed.item).filter(|def| def.earns())?;
        let list = placed.upgrade_cost(def.price)?;
        let ahead = self
            .objects
            .iter()
            .filter(|other| other.item == placed.item && other.level > placed.level)
            .count();
        if ahead == 0 {
            return Some(list);
        }
        let growth = math::powf(Self::copy_growth(def), ahead as f32);
        Some((list as f32 * growth).round() as i64)
    }

    /// Carries out an order. On a refusal nothing changes.
    pub fn manage(
        &mut self,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
        order: Order,
    ) -> Result<(), Refusal> {
        match order {
            Order::Repair { id } => {
                if self.objects.get(id).is_none() {
                    return Err(Refusal::NoSuchObject);
                }
                if !self.worn(catalog, id) {
                    return Err(Refusal::NothingToRepair);
                }
                let cost = self.repair_cost(catalog, id);
                self.debit_cash(LedgerReason::Repair, cost)?;
                self.insights.repair(id, cost);
                if let Some(placed) = self.objects.get_mut(id) {
                    placed.condition = 1.0;
                }
                self.repairs += 1;
            }
            Order::RepairAll => {
                let ids: Vec<u32> = self
                    .objects
                    .iter()
                    .map(|placed| placed.id)
                    .filter(|id| self.worn(catalog, *id))
                    .collect();
                if ids.is_empty() {
                    return Err(Refusal::NothingToRepair);
                }
                let cost: i64 = ids.iter().map(|id| self.repair_cost(catalog, *id)).sum();
                self.debit_cash(LedgerReason::Repair, cost)?;
                for id in ids {
                    self.insights.repair(id, self.repair_cost(catalog, id));
                    if let Some(placed) = self.objects.get_mut(id) {
                        placed.condition = 1.0;
                        self.repairs += 1;
                    }
                }
            }
            Order::QuickFix { id } => {
                let placed = self.objects.get(id).ok_or(Refusal::NoSuchObject)?;
                if placed.condition >= QUICK_FIX_BELOW || !self.worn(catalog, id) {
                    return Err(Refusal::NotFailing);
                }
                let tile = placed.at;
                let play = self.price_of(catalog, perks, id);
                if let Some(placed) = self.objects.get_mut(id) {
                    placed.condition = 1.0;
                }
                self.credit_cash(LedgerReason::Tip, QUICK_FIX_TIP * play);
                self.hype.add_scaled(QUICK_FIX_HYPE);
                self.xp += tuning.xp_quick_fix;
                self.quick_fixes += 1;
                self.repairs += 1;
                self.outbox.push(Event::Fixed { object: id, tile });
            }
            Order::StepPrice { id, up } => {
                let placed = self.objects.get_mut(id).ok_or(Refusal::NoSuchObject)?;
                let step = placed.price_step + if up { 1 } else { -1 };
                if !PRICE_STEPS.iter().any(|known| known.0 == step) {
                    return Err(Refusal::PriceLimit);
                }
                placed.price_step = step;
                if catalog.item(&placed.item).is_some_and(|def| def.revenue_per_use > 0) {
                    self.ledger.reset_earning_rate();
                }
            }
            Order::UpgradeMachine { id } => {
                let placed = self.objects.get(id).ok_or(Refusal::NoSuchObject)?;
                let def = catalog.item(&placed.item).ok_or(Refusal::UnknownItem)?;
                if !def.earns() {
                    return Err(Refusal::NoLevels);
                }
                let price = self.upgrade_price(catalog, id).ok_or(Refusal::MaxLevel)?;
                self.debit_cash(LedgerReason::Upgrade, price)?;
                if let Some(placed) = self.objects.get_mut(id) {
                    placed.level = placed.level.max(1) + 1;
                }
            }
            Order::Hire { perk } => {
                let def = perks.get(&perk).ok_or(Refusal::UnknownPerk)?;
                if def.unlock_level > self.level {
                    return Err(Refusal::Locked {
                        level: def.unlock_level,
                    });
                }
                let price = self.perk_price(perks, &perk).ok_or(Refusal::MaxLevel)?;
                self.debit_cash(LedgerReason::Upgrade, price)?;
                // A new wage applies immediately even if the player closes the game now.
                if def.kind == "staff" {
                    let wage = def.wage_of(level_of(&self.perks, &perk));
                    self.ledger.base_income_per_minute -= wage;
                }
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
            Order::ClaimGoal { lane } => {
                goals::claim(self, catalog, perks, lane as usize)?;
                // An undo after a claim would return the price of what the contract counted.
                self.undo.clear();
            }
            Order::CollectPop { id } => {
                let at = self
                    .pops
                    .iter()
                    .position(|pop| pop.id == id)
                    .ok_or(Refusal::NoSuchPop)?;
                let pop = self.pops.remove(at);
                let amount = (pop.amount as f32 * EARLY_POP_BONUS).round() as i64;
                self.credit_cash(LedgerReason::Jackpot, amount);
                self.hype.add_scaled(EARLY_POP_HYPE);
                self.early_pops += 1;
                self.outbox.push(Event::PopCollected {
                    pop: pop.id,
                    tile: pop.tile,
                    amount,
                    early: true,
                });
            }
            Order::UseBoost { kind } => {
                let (tokens, seconds) = boost_offer(&kind).ok_or(Refusal::UnknownBoost)?;
                if kind == FEVER_NOW && (self.hype.in_fever() || self.hype.forced) {
                    return Err(Refusal::FeverRunning);
                }
                self.debit_tokens(LedgerReason::Boost, tokens)?;
                if kind == FEVER_NOW {
                    self.hype.trigger_fever_now();
                } else {
                    self.ledger.add_boost(&kind, seconds);
                }
            }
            Order::SetTheme { id } => self.set_theme(&id)?,
            Order::Grant { id } => {
                if !self.ledger.grant(&id) {
                    return Err(Refusal::AlreadyGranted);
                }
                let (cash, tokens) = grant_gift(&id);
                self.credit_cash(LedgerReason::Grant, cash);
                self.credit_tokens(LedgerReason::Grant, tokens);
            }
            Order::EnterTournament => self.league.enter(self.level)?,
            Order::FinishTournament => self.finish_tournament()?,
            Order::Franchise => {
                self.franchise(catalog, tuning, perks)?;
            }
        }
        self.dirty += 1;
        Ok(())
    }
}
