//! Each dormant branch occupies its own host string. Only the active venue owns the
//! shared wallet, so a visit cannot restore tokens or stars spent at another location.
use crate::arcade::Arcade;
use crate::build::Refusal;
use crate::catalog::Catalog;
use crate::crowd::Archetype;
use crate::goals::{self, Metric};
use crate::manage::Order;
use crate::perks::Perks;
use crate::save::{self, Save};
use crate::tuning::Tuning;
use exact_game::Data;

pub const DISTRICTS: [(&str, u32, &str); 6] = [
    ("Old Town", 1, "Neighborhood mix of families and regulars"),
    ("Boardwalk", 10, "More kids · +25% prize redemption"),
    ("Downtown", 10, "More pros · +25% Hype from plays"),
    ("Arena", 14, "Skill, sports and racing pay 30% more"),
    ("Skyline", 18, "Guests bring 30% more cash"),
    (
        "Grand Central",
        21,
        "Flagship · 25% more foot traffic and arrival capacity",
    ),
];

pub fn district(location: u32) -> usize {
    // Legacy saves have an unrestricted branch counter.
    location as usize % DISTRICTS.len()
}

pub fn visitors(location: u32, roll: f32) -> Archetype {
    let (casual, kid) = match district(location) {
        1 => (0.35, 0.85),
        2 => (0.40, 0.60),
        _ => (0.55, 0.80),
    };
    if roll < casual {
        Archetype::Casual
    } else if roll < kid {
        Archetype::Kid
    } else {
        Archetype::Pro
    }
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Branch {
    pub slot: u32,
    pub name: String,
    pub specialty: String,
    pub unlock: u32,
    pub current: bool,
    pub owned: bool,
    pub available: bool,
    pub level: u32,
    pub cash: i64,
    pub banked: i64,
    pub tour_stage: u32,
    pub honored: bool,
    pub reward: String,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Portfolio {
    venues: Vec<Archive>,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
struct Archive {
    record: Save,
    owned: Vec<crate::perks::Owned>,
    rate: i64,
}

impl Archive {
    /// Compute eligibility with the same catalog checks as an
    /// actual visit, once per branch instead of every frame.
    fn read(text: &str, catalog: &Catalog, perks: &Perks) -> Result<Self, String> {
        let record = save::decode(text)?;
        let venue = save::restore(&record, catalog, perks)?;
        Ok(Self {
            record,
            owned: venue.perks,
            rate: venue.ledger.base_income_per_minute,
        })
    }
}

impl Portfolio {
    fn venue(&self, slot: usize) -> Option<&Archive> {
        self.venues
            .iter()
            .find(|v| district(v.record.location) == slot)
    }

    pub fn store(
        &mut self,
        slot: usize,
        text: &str,
        catalog: &Catalog,
        perks: &Perks,
    ) -> Result<(), String> {
        let saved = Archive::read(text, catalog, perks)?;
        if district(saved.record.location) != slot {
            return Err("Wrong district in branch save.".into());
        }
        self.venues.retain(|v| district(v.record.location) != slot);
        self.venues.push(saved);
        Ok(())
    }

    pub fn rows(
        &self,
        arcade: &Arcade,
        now_ms: f64,
        tuning: &Tuning,
        perks: &Perks,
    ) -> Vec<Branch> {
        DISTRICTS
            .iter()
            .enumerate()
            .map(|(slot, &(name, unlock, specialty))| {
                let current = slot == district(arcade.location);
                let saved = self.venue(slot);
                let opening = arcade.franchise_unlocked()
                    && arcade.stars_available() > 0
                    && arcade.level >= unlock;
                let mut row = Branch {
                    slot: slot as u32,
                    name: name.into(),
                    specialty: specialty.into(),
                    honored: arcade.tour.has(slot),
                    reward: crate::tour::REWARDS[slot].into(),
                    unlock,
                    current,
                    owned: current || saved.is_some(),
                    available: !current && (saved.is_some() || opening),
                    ..Branch::default()
                };
                if current {
                    row.tour_stage = arcade.tour.stage;
                    row.level = arcade.level;
                    row.cash = arcade.cash;
                } else if let Some(v) = saved {
                    row.tour_stage = v.record.tour.stage;
                    row.level = v.record.level;
                    row.cash = v.record.cash.saturating_add(v.record.pending.max(0));
                    row.banked =
                        save::away(&v.record, v.rate, now_ms, tuning, perks, &v.owned).earned;
                }
                row
            })
            .collect()
    }

    /// Finish all fallible work before swapping. The host stores the outgoing branch first,
    /// then commits the new active game. Its active slot always wins over any dormant copy.
    pub fn travel(
        &mut self,
        arcade: &mut Arcade,
        slot: usize,
        opening: bool,
        now_ms: f64,
        catalog: &Catalog,
        tuning: &Tuning,
        perks: &Perks,
    ) -> Result<(String, String), String> {
        let Some(&(name, level, _)) = DISTRICTS.get(slot) else {
            return Err("Unknown district.".into());
        };
        let from = district(arcade.location);
        if from == slot || opening == self.venue(slot).is_some() {
            return Err("Choose another location.".into());
        }
        let checkpoint = save::encode(arcade, now_ms);
        let departing = Archive::read(&checkpoint, catalog, perks)?;
        let message = if let Some(saved) = self.venue(slot) {
            let saved = &saved.record;
            let mut back = save::restore(saved, catalog, perks)?;
            // Settle the local till before copying the live boost clock. The shared clock
            // already ran down while the owner was managing the other branch.
            back.ledger.lifetime_earned = arcade
                .ledger
                .lifetime_earned
                .saturating_add(saved.pending.max(0));
            let earned = save::welcome_back(&mut back, saved, now_ms, tuning, perks).earned;
            let other_takings = arcade
                .ledger
                .lifetime_takings
                .saturating_sub(back.ledger.lifetime_takings);
            for (lane, state) in back.board.lanes.iter_mut().enumerate() {
                if goals::def(lane, state.rank).is_some_and(|d| d.metric == Metric::Takings) {
                    state.baseline = state.baseline.saturating_add(other_takings);
                }
            }
            back.ledger.lifetime_takings = arcade.ledger.lifetime_takings;
            back.ledger.entitlements = arcade.ledger.entitlements.clone();
            back.ledger.boosts = arcade.ledger.boosts.clone();
            back.ledger.tokens_earned = arcade.ledger.tokens_earned;
            back.ledger.tokens_spent = arcade.ledger.tokens_spent;
            back.discovered_combos = arcade.discovered_combos.clone();
            back.golden_tokens = arcade.golden_tokens;
            back.tour.honors = arcade.tour.honors;
            back.franchise_stars = arcade.franchise_stars;
            back.stars_awarded = arcade.stars_awarded;
            back.cosmetics = arcade.cosmetics.clone();
            back.revision = arcade.revision + 1;
            back.paths_revision = back.revision;
            *arcade = back;
            format!("{name} · Collected ${earned} while away.")
        } else {
            if arcade.level < level && level > 10 {
                return Err(Refusal::Locked { level }.message());
            }
            arcade
                .manage(catalog, tuning, perks, Order::Franchise)
                .map_err(|e| e.message())?;
            arcade.location = slot as u32;
            format!(
                "A new location opens. You hold {} franchise stars.",
                arcade.franchise_stars
            )
        };
        self.venues
            .retain(|v| ![slot, from].contains(&district(v.record.location)));
        self.venues.push(departing);
        Ok((checkpoint, message))
    }
}
