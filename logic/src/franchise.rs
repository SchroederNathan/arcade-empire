use crate::arcade::Arcade;
use crate::build::Refusal;
use crate::catalog::Catalog;
use crate::goals;
use crate::perks::Perks;
use crate::sim::Event;
use crate::tuning::Tuning;

pub const UNLOCK_LEVEL: u32 = 10;
pub const UNLOCK_EARNED: i64 = 150_000;
/// The lifetime earnings for the first star. The stars grow with the square root of the
/// earnings: four times the money gives twice the stars.
pub const EARNED_FOR_FIRST_STAR: f64 = 15_000.0;

/// The first four stars keep the early expansion boost. After that, extra stars
/// approach a total +120% so later districts still need to invest in machines.
pub fn star_bonus(stars: u32) -> u32 {
    let extra = u64::from(stars.saturating_sub(4));
    15 * stars.min(4) + (60 * extra / (extra + 12)) as u32
}

pub fn stars_for(lifetime_earned: i64) -> u32 {
    (lifetime_earned.max(0) as f64 / EARNED_FOR_FIRST_STAR).sqrt().floor() as u32
}

impl Arcade {
    /// A franchise needs both the level and the earnings.
    pub fn franchise_unlocked(&self) -> bool {
        self.level >= UNLOCK_LEVEL && self.ledger.lifetime_earned >= UNLOCK_EARNED
    }

    pub fn stars_available(&self) -> u32 {
        stars_for(self.ledger.lifetime_earned).saturating_sub(self.stars_awarded)
    }

    pub fn star_mult(&self) -> f32 {
        1.0 + star_bonus(self.franchise_stars) as f32 / 100.0
    }

    pub(crate) fn franchise(
        &mut self,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
    ) -> Result<u32, Refusal> {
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
        self.tour.honors = old.tour.honors;
        self.franchise_stars = old.franchise_stars + stars;
        self.stars_awarded = old.stars_awarded + stars;
        self.location = old.location + 1;
        self.cosmetics = old.cosmetics;
        self.equipped = old.equipped;
        self.ledger.lifetime_earned = old.ledger.lifetime_earned;
        self.ledger.lifetime_takings = old.ledger.lifetime_takings;
        self.ledger.tokens_earned = old.ledger.tokens_earned;
        self.ledger.tokens_spent = old.ledger.tokens_spent;
        self.ledger.entitlements = old.ledger.entitlements;
        self.ledger.boosts = old.ledger.boosts;
        self.revision = old.revision + 1;
        self.paths_revision = self.revision;
        self.dirty = old.dirty;
        self.outbox = old.outbox;
        // The lifetime totals continue, so each lane counts from what they read now.
        goals::activate_all(self, catalog, perks);
        self.outbox.push(Event::Franchised { stars });
        Ok(stars)
    }
}
