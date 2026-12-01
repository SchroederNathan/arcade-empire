//! The franchise: the player sells the arcade for stars and starts a new location. A star adds
//! to all takings for good.
use crate::arcade::Arcade;
use crate::build::Refusal;
use crate::sim::Event;
use crate::tuning::Tuning;

/// A franchise opens at this level, or at this much money earned in total.
pub const UNLOCK_LEVEL: u32 = 10;
pub const UNLOCK_EARNED: i64 = 150_000;
/// The lifetime earnings for the first star. The stars grow with the square root of the
/// earnings: four times the money gives twice the stars.
pub const EARNED_FOR_FIRST_STAR: f64 = 15_000.0;
/// The share of extra takings for each star.
pub const PAY_PER_STAR: f32 = 0.15;

/// The stars that a lifetime of earnings is worth.
pub fn stars_for(lifetime_earned: i64) -> u32 {
    (lifetime_earned.max(0) as f64 / EARNED_FOR_FIRST_STAR).sqrt().floor() as u32
}

impl Arcade {
    pub fn franchise_unlocked(&self) -> bool {
        self.level >= UNLOCK_LEVEL || self.ledger.lifetime_earned >= UNLOCK_EARNED
    }

    /// The stars that a franchise would pay now.
    pub fn stars_available(&self) -> u32 {
        stars_for(self.ledger.lifetime_earned).saturating_sub(self.stars_awarded)
    }

    /// What the stars multiply takings by.
    pub fn star_mult(&self) -> f32 {
        1.0 + PAY_PER_STAR * self.franchise_stars as f32
    }

    /// Sells the arcade and starts a new one. The stars, the Golden Tokens, the found combos,
    /// the lifetime earnings, the looks and the entitlements stay. The land, the items, the
    /// cash, the level, the staff, the upgrades and the goals start again.
    pub(crate) fn franchise(&mut self, tuning: &Tuning) -> Result<u32, Refusal> {
        if !self.franchise_unlocked() {
            return Err(Refusal::FranchiseLocked);
        }
        let stars = self.stars_available();
        if stars == 0 {
            return Err(Refusal::NoStarsYet);
        }
        let old = std::mem::replace(self, Arcade::starter(tuning));
        self.discovered_combos = old.discovered_combos;
        self.golden_tokens = old.golden_tokens;
        self.franchise_stars = old.franchise_stars + stars;
        self.stars_awarded = old.stars_awarded + stars;
        self.location = old.location + 1;
        self.cosmetics = old.cosmetics;
        self.equipped = old.equipped;
        self.ledger.lifetime_earned = old.ledger.lifetime_earned;
        self.ledger.tokens_earned = old.ledger.tokens_earned;
        self.ledger.tokens_spent = old.ledger.tokens_spent;
        self.ledger.entitlements = old.ledger.entitlements;
        self.ledger.boosts = old.ledger.boosts;
        self.revision = old.revision + 1;
        self.paths_revision = self.revision;
        self.dirty = old.dirty + 1;
        self.outbox = old.outbox;
        self.outbox.push(Event::Franchised { stars });
        Ok(stars)
    }
}
