//! The money book. Every dollar and every Golden Token that enters or leaves the arcade passes
//! through it with a reason, so that the income rate, the lifetime total and the timed boosts
//! have one source.
//!
//! The book is also where a future shop connects: `Ledger::grant` records an entitlement once,
//! and `Ledger::entitlement_mult` is the one place where an entitlement can change takings. The
//! game ships no purchases, so the multiplier is 1.
use exact_game::Data;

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
    pub fn is_operating_income(self) -> bool {
        matches!(self, Self::Play | Self::Food | Self::Prize)
    }

    pub fn is_operating_expense(self) -> bool {
        matches!(self, Self::Wage | Self::Upkeep | Self::Repair)
    }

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

pub const INCOME_2X: &str = "income_2x";
pub const FEVER_NOW: &str = "fever_now";

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct ActiveBoost {
    pub kind: String,
    pub remaining_seconds: u32,
}

pub fn boost_offer(kind: &str) -> Option<(u32, u32)> {
    match kind {
        INCOME_2X => Some((5, 2 * 60)),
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
    /// Active simulation ticks toward the next local payroll.
    pub minute_ticks: u32,
    pub minute_operating_income: i64,
    pub minute_operating_expense: i64,
    pub last_operating_income: i64,
    pub last_operating_expense: i64,
    pub minute_base_income: i64,
    /// Repairs are already included in operating expenses. Keep the subtotal for the
    /// breakdown and for deducting them from the pre-boost, pre-Fever takings.
    pub minute_repairs: i64,
    pub last_repairs: i64,
    /// Smoothed base net per minute. Only completed minutes of trade count for time away.
    pub base_income_per_minute: i64,
    pub lifetime_earned: i64,
    /// What guests paid for plays, food and prizes since the first game. A goal reward, a tip
    /// and a jackpot do not count.
    pub lifetime_takings: i64,
    pub tokens_earned: u32,
    pub tokens_spent: u32,
    pub boosts: Vec<ActiveBoost>,
    pub entitlements: Vec<String>,
}

impl Ledger {
    pub fn income(&mut self, reason: LedgerReason, amount: i64, base: i64) {
        if reason.is_operating_income() {
            self.minute_operating_income += amount;
            self.minute_base_income += base;
            self.lifetime_takings += amount.max(0);
        }
        if reason.is_earning() {
            self.lifetime_earned += amount.max(0);
        }
    }

    pub fn expense(&mut self, reason: LedgerReason, amount: i64) {
        if reason.is_operating_expense() {
            self.minute_operating_expense += amount;
        }
        if reason == LedgerReason::Repair {
            self.minute_repairs += amount;
        }
    }

    /// A sale or price change ends the old sample. Keep the actual receipts in the books.
    pub fn reset_earning_rate(&mut self) {
        self.base_income_per_minute = 0;
        self.minute_base_income = 0;
    }

    /// Weigh the last minute by one third, starting at zero. A losing minute stops the
    /// payout immediately. Wages and upkeep count in full even if cash ran short.
    pub fn close_minute(&mut self, wages_and_upkeep: i64) {
        let rate = self.minute_base_income - wages_and_upkeep - self.minute_repairs;
        self.base_income_per_minute = if rate <= 0 {
            rate
        } else {
            (self.base_income_per_minute.max(0) * 2 + rate) / 3
        };
        self.last_operating_income = self.minute_operating_income;
        self.last_operating_expense = self.minute_operating_expense;
        self.last_repairs = self.minute_repairs;
        self.minute_operating_income = 0;
        self.minute_operating_expense = 0;
        self.minute_base_income = 0;
        self.minute_repairs = 0;
    }

    pub fn entitlement_mult(&self) -> f32 {
        1.0
    }

    pub fn boost_mult(&self) -> f32 {
        if self.boost_seconds(INCOME_2X) > 0 {
            2.0
        } else {
            1.0
        }
    }

    pub fn boost_seconds(&self, kind: &str) -> u32 {
        self.boosts
            .iter()
            .find(|boost| boost.kind == kind)
            .map_or(0, |boost| boost.remaining_seconds)
    }

    pub fn add_boost(&mut self, kind: &str, seconds: u32) {
        match self.boosts.iter_mut().find(|boost| boost.kind == kind) {
            Some(boost) => boost.remaining_seconds = boost.remaining_seconds.saturating_add(seconds),
            None => self.boosts.push(ActiveBoost {
                kind: kind.to_owned(),
                remaining_seconds: seconds,
            }),
        }
    }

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
    pub fn credit_cash(&mut self, reason: LedgerReason, amount: i64) {
        self.credit_income(reason, amount, amount);
    }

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

    pub fn debit_cash(&mut self, reason: LedgerReason, amount: i64) -> Result<(), Refusal> {
        if amount > self.cash {
            return Err(Refusal::CannotAfford { price: amount });
        }
        self.cash -= amount;
        self.ledger.expense(reason, amount);
        Ok(())
    }

    pub(crate) fn charge(&mut self, reason: LedgerReason, due: i64) -> i64 {
        let paid = due.min(self.cash.max(0)).max(0);
        self.cash -= paid;
        self.ledger.expense(reason, paid);
        paid
    }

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

    pub fn debit_tokens(&mut self, _reason: LedgerReason, tokens: u32) -> Result<(), Refusal> {
        if tokens > self.golden_tokens {
            return Err(Refusal::NotEnoughTokens { price: tokens });
        }
        self.golden_tokens -= tokens;
        self.ledger.tokens_spent = self.ledger.tokens_spent.saturating_add(tokens);
        Ok(())
    }
}
