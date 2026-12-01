//! The money book. Every dollar and every Golden Token that enters or leaves the arcade passes
//! through it with a reason, so that the income rate, the lifetime total and the timed boosts
//! have one source.
//!
//! The book is also where a future shop connects: `Ledger::grant` records an entitlement once,
//! and `Ledger::entitlement_mult` is the one place where an entitlement can change takings. The
//! game ships no purchases, so the multiplier is 1.
use exact_game::Data;

/// Why money or tokens moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LedgerReason {
    Play,
    Food,
    Prize,
    Tip,
    Jackpot,
    Goal,
    Combo,
    Offline,
    Grant,
    Purchase,
    Upgrade,
    Repair,
    Wage,
    Upkeep,
    Land,
    Refund,
    Boost,
    Prestige,
}

impl LedgerReason {
    /// Takings from the arcade's daily business. Only these make the income rate.
    pub fn is_operating_income(self) -> bool {
        matches!(self, Self::Play | Self::Food | Self::Prize)
    }

    /// The costs that return every minute. A hire, a repair or a purchase is paid once and is
    /// not one of them.
    pub fn is_operating_expense(self) -> bool {
        matches!(self, Self::Wage | Self::Upkeep)
    }

    /// Money that the arcade earned, as opposed to money that came back or was given.
    pub fn is_earning(self) -> bool {
        matches!(
            self,
            Self::Play
                | Self::Food
                | Self::Prize
                | Self::Tip
                | Self::Jackpot
                | Self::Goal
                | Self::Combo
                | Self::Offline
        )
    }
}

/// The boost that doubles what the arcade earns.
pub const INCOME_2X: &str = "income_2x";
/// The boost that starts a Fever at once.
pub const FEVER_NOW: &str = "fever_now";

/// A boost that runs for a time.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ActiveBoost {
    pub kind: String,
    pub remaining_seconds: u32,
}

/// What a boost costs in Golden Tokens and how long it runs. A boost of 0 seconds acts once.
pub fn boost_offer(kind: &str) -> Option<(u32, u32)> {
    match kind {
        INCOME_2X => Some((5, 30 * 60)),
        FEVER_NOW => Some((3, 0)),
        _ => None,
    }
}

/// What an entitlement gives when it is first granted, as (cash, Golden Tokens). An id that is
/// not listed gives nothing at once: the ledger remembers it, and later code can ask for it.
pub fn grant_gift(id: &str) -> (i64, u32) {
    match id {
        "welcome_tokens" => (0, 10),
        "starter_cash" => (500, 0),
        _ => (0, 0),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Ledger {
    /// Daily takings and returning costs during the minute in progress.
    pub minute_operating_income: i64,
    pub minute_operating_expense: i64,
    /// The same for the last whole minute.
    pub last_operating_income: i64,
    pub last_operating_expense: i64,
    /// Daily takings at their base value, without a Fever or a boost, during the minute in
    /// progress.
    pub minute_base_income: i64,
    /// Base daily takings less returning costs, for the last whole minute. Offline earnings use
    /// it. A hire or a repair never lowers it, a Fever never raises it, and a reload keeps it.
    pub base_income_per_minute: i64,
    /// Whole minutes that must pass before a lower rate replaces `base_income_per_minute`. A
    /// reload sets it, because the first minutes after a reload start with an empty floor.
    pub settling_minutes: u32,
    /// Every dollar that the arcade has earned. A franchise keeps it.
    pub lifetime_earned: i64,
    pub tokens_earned: u32,
    pub tokens_spent: u32,
    pub boosts: Vec<ActiveBoost>,
    /// The ids of the entitlements that were granted. Each id is applied once.
    pub entitlements: Vec<String>,
}

impl Ledger {
    /// Records money that came in. `base` is the amount without a Fever or a boost.
    pub fn income(&mut self, reason: LedgerReason, amount: i64, base: i64) {
        if reason.is_operating_income() {
            self.minute_operating_income += amount;
            self.minute_base_income += base;
        }
        if reason.is_earning() {
            self.lifetime_earned += amount.max(0);
        }
    }

    /// Records money that went out.
    pub fn expense(&mut self, reason: LedgerReason, amount: i64) {
        if reason.is_operating_expense() {
            self.minute_operating_expense += amount;
        }
    }

    /// Ends the minute in progress. `due` is the upkeep and the wages for a minute, whether or
    /// not the arcade could pay all of it.
    pub fn close_minute(&mut self, due: i64) {
        let rate = self.minute_base_income - due;
        self.base_income_per_minute = if self.settling_minutes > 0 {
            self.settling_minutes -= 1;
            self.base_income_per_minute.max(rate)
        } else {
            rate
        };
        self.last_operating_income = self.minute_operating_income;
        self.last_operating_expense = self.minute_operating_expense;
        self.minute_operating_income = 0;
        self.minute_operating_expense = 0;
        self.minute_base_income = 0;
    }

    /// What every dollar of takings is multiplied by for the entitlements that the player
    /// holds. No entitlement changes takings today.
    pub fn entitlement_mult(&self) -> f32 {
        1.0
    }

    /// What the running boosts multiply takings by.
    pub fn boost_mult(&self) -> f32 {
        if self.boost_seconds(INCOME_2X) > 0 {
            2.0
        } else {
            1.0
        }
    }

    /// The seconds that a boost still runs.
    pub fn boost_seconds(&self, kind: &str) -> u32 {
        self.boosts
            .iter()
            .find(|boost| boost.kind == kind)
            .map_or(0, |boost| boost.remaining_seconds)
    }

    /// Starts a boost, or makes a running one longer.
    pub fn add_boost(&mut self, kind: &str, seconds: u32) {
        match self.boosts.iter_mut().find(|boost| boost.kind == kind) {
            Some(boost) => boost.remaining_seconds = boost.remaining_seconds.saturating_add(seconds),
            None => self.boosts.push(ActiveBoost {
                kind: kind.to_owned(),
                remaining_seconds: seconds,
            }),
        }
    }

    /// Runs the boosts for some seconds and drops the ones that end.
    pub fn elapse(&mut self, seconds: u64) {
        let seconds = seconds.min(u64::from(u32::MAX)) as u32;
        for boost in &mut self.boosts {
            boost.remaining_seconds = boost.remaining_seconds.saturating_sub(seconds);
        }
        self.boosts.retain(|boost| boost.remaining_seconds > 0);
    }

    pub fn has_entitlement(&self, id: &str) -> bool {
        self.entitlements.iter().any(|known| known == id)
    }

    /// Records an entitlement. Returns false, and changes nothing, when it is already held.
    pub fn grant(&mut self, id: &str) -> bool {
        if id.is_empty() || self.has_entitlement(id) {
            return false;
        }
        self.entitlements.push(id.to_owned());
        true
    }
}

use crate::arcade::Arcade;
use crate::build::Refusal;

impl Arcade {
    /// Adds money that the arcade received.
    pub fn credit_cash(&mut self, reason: LedgerReason, amount: i64) {
        self.credit_income(reason, amount, amount);
    }

    /// Adds takings. `base` is what they would be without a Fever or a boost.
    pub fn credit_income(&mut self, reason: LedgerReason, amount: i64, base: i64) {
        if amount <= 0 {
            return;
        }
        self.cash += amount;
        self.ledger.income(reason, amount, base);
        if reason.is_operating_income() || matches!(reason, LedgerReason::Jackpot | LedgerReason::Tip)
        {
            self.hype.on_income(amount);
        }
    }

    /// Takes money for something the player chose. Refuses, and takes nothing, when the cash
    /// does not cover it.
    pub fn debit_cash(&mut self, reason: LedgerReason, amount: i64) -> Result<(), Refusal> {
        if amount > self.cash {
            return Err(Refusal::CannotAfford { price: amount });
        }
        self.cash -= amount;
        self.ledger.expense(reason, amount);
        Ok(())
    }

    /// Takes a cost that returns every minute, as far as the cash goes. Returns what was paid.
    pub(crate) fn charge(&mut self, reason: LedgerReason, due: i64) -> i64 {
        let paid = due.min(self.cash.max(0)).max(0);
        self.cash -= paid;
        self.ledger.expense(reason, paid);
        paid
    }

    /// Settles a construction change: a cost that the caller has checked, or a refund when
    /// `cost` is negative.
    pub(crate) fn settle(&mut self, reason: LedgerReason, cost: i64) {
        if cost >= 0 {
            self.cash -= cost;
            self.ledger.expense(reason, cost);
        } else {
            self.cash -= cost;
            self.ledger.income(LedgerReason::Refund, -cost, -cost);
        }
    }

    pub fn credit_tokens(&mut self, _reason: LedgerReason, tokens: u32) {
        self.golden_tokens = self.golden_tokens.saturating_add(tokens);
        self.ledger.tokens_earned = self.ledger.tokens_earned.saturating_add(tokens);
    }

    /// Takes Golden Tokens. Refuses, and takes nothing, when the player has too few.
    pub fn debit_tokens(&mut self, _reason: LedgerReason, tokens: u32) -> Result<(), Refusal> {
        if tokens > self.golden_tokens {
            return Err(Refusal::NotEnoughTokens { price: tokens });
        }
        self.golden_tokens -= tokens;
        self.ledger.tokens_spent = self.ledger.tokens_spent.saturating_add(tokens);
        Ok(())
    }
}
