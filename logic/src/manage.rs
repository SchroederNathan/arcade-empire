//! Prices, machine levels, staff, upgrades, jackpots, boosts and franchises.
//! These orders cannot be undone.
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

/// What a jackpot pays when the player collects it before its time ends.
pub const EARLY_POP_BONUS: f32 = 1.5;
pub const EARLY_POP_HYPE: f32 = 6.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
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
    BookTour { route: u32 },
    ClaimTour,
    EnterTournament,
    FinishTournament,
    Franchise,
}

impl Arcade {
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
            * if self.tour.has(0) && def.answers("retro") { 1.1 } else { 1.0 }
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
                    let previous = placed.upkeep_per_minute(def);
                    placed.level = placed.level.max(1) + 1;
                    // The extra cost is known immediately. The new sales rate
                    // still has to be observed before it can earn offline.
                    self.ledger.base_income_per_minute -= placed.upkeep_per_minute(def) - previous;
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
                self.tour.on_prize(self.location, &self.combos, true);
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
            Order::BookTour { route } => self.tour.book(self.location, self.level, route)?,
            Order::ClaimTour => self.claim_show()?,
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
