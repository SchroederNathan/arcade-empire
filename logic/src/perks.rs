//! Staff and upgrades from `perks.json`. Both are perks: a level, a price that grows with the
//! level, and one effect. Staff also draw a wage.
use exact_game::{math, Data};

pub const TABLE: &str = "perks.json";

/// What a perk changes. `amount` in the table is the change for each level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// A technician: walks to the most worn machine and repairs it.
    Repair,
    /// A host: mood points added to each play that ends near the host.
    Mood,
    /// A cashier: the share of time saved at the counter that the cashier staffs.
    ServiceSpeed,
    /// A cleaner: sweeps litter.
    Clean,
    /// Added to the share of income earned while away.
    OfflineRate,
    /// Hours added to the longest absence that earns.
    OfflineHours,
    /// The share of extra arrivals.
    Arrivals,
    /// The share of extra takings for each play.
    Revenue,
    /// The share of wear removed.
    Wear,
    /// The share of extra money that guests bring.
    Budget,
    /// Seconds added to each Fever.
    FeverSeconds,
    /// The share of extra tickets.
    Tickets,
    /// Added to the chance that a play hits a jackpot.
    Jackpot,
}

impl Effect {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "repair" => Self::Repair,
            "mood" => Self::Mood,
            "service_speed" => Self::ServiceSpeed,
            "offline_rate" => Self::OfflineRate,
            "offline_hours" => Self::OfflineHours,
            "arrivals" => Self::Arrivals,
            "revenue" => Self::Revenue,
            "wear" => Self::Wear,
            "budget" => Self::Budget,
            "clean" => Self::Clean,
            "fever_seconds" => Self::FeverSeconds,
            "tickets" => Self::Tickets,
            "jackpot" => Self::Jackpot,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct PerkDef {
    pub id: String,
    pub name: String,
    /// `staff` or `upgrade`.
    pub kind: String,
    pub description: String,
    /// The price of the first level.
    pub price: u32,
    /// Each level costs this many times the level before.
    pub price_growth: f32,
    /// Paid each minute for the first person of a staff role. See `wage_of`.
    pub wage_per_minute: u32,
    pub max_level: u32,
    pub unlock_level: u32,
    pub effect: String,
    pub amount: f32,
}

impl PerkDef {
    pub fn effect(&self) -> Option<Effect> {
        Effect::parse(&self.effect)
    }

    /// The price of the next level for an owner of `level` levels.
    pub fn price_at(&self, level: u32) -> i64 {
        (self.price as f32 * math::powf(self.price_growth, level as f32)).round() as i64
    }
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Perks {
    pub perks: Vec<PerkDef>,
}

impl Perks {
    pub fn get(&self, id: &str) -> Option<&PerkDef> {
        self.perks.iter().find(|perk| perk.id == id)
    }

    /// Everything wrong with the table, one sentence each.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (index, perk) in self.perks.iter().enumerate() {
            let mut wrong = |what: &str| problems.push(format!("{}: {what}", perk.id));
            if self.perks[..index].iter().any(|other| other.id == perk.id) {
                wrong("two perks share this id");
            }
            if perk.effect().is_none() {
                wrong("unknown effect");
            }
            if perk.kind != "staff" && perk.kind != "upgrade" {
                wrong("kind is `staff` or `upgrade`");
            }
            if perk.kind == "upgrade" && perk.wage_per_minute != 0 {
                wrong("an upgrade draws no wage");
            }
            if perk.max_level < 1 || perk.unlock_level < 1 {
                wrong("levels start at 1");
            }
            if perk.price_growth < 1.0 || perk.amount <= 0.0 {
                wrong("the price never falls and the amount is positive");
            }
        }
        problems
    }
}

/// The levels of the perks that the player owns.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Owned {
    pub id: String,
    pub level: u32,
}

/// The level of a perk in a list of owned perks.
pub fn level_of(owned: &[Owned], id: &str) -> u32 {
    owned
        .iter()
        .find(|perk| perk.id == id)
        .map_or(0, |perk| perk.level)
}

/// The total of an effect over the owned perks.
pub fn total(perks: &Perks, owned: &[Owned], effect: Effect) -> f32 {
    perks
        .perks
        .iter()
        .filter(|perk| perk.effect() == Some(effect))
        .map(|perk| perk.amount * level_of(owned, &perk.id) as f32)
        .sum()
}

/// The product of an effect over the owned perks: each level multiplies by one plus the amount.
pub fn compound(perks: &Perks, owned: &[Owned], effect: Effect) -> f32 {
    perks
        .perks
        .iter()
        .filter(|perk| perk.effect() == Some(effect))
        .map(|perk| math::powf(1.0 + perk.amount, level_of(owned, &perk.id) as f32))
        .product()
}

/// The owned levels of the perks with an effect. For staff it is the head count.
pub fn count(perks: &Perks, owned: &[Owned], effect: Effect) -> u32 {
    perks
        .perks
        .iter()
        .filter(|perk| perk.effect() == Some(effect))
        .map(|perk| level_of(owned, &perk.id))
        .sum()
}

/// The amount of one level of the first perk with an effect.
pub fn amount(perks: &Perks, effect: Effect) -> f32 {
    perks
        .perks
        .iter()
        .find(|perk| perk.effect() == Some(effect))
        .map_or(0.0, |perk| perk.amount)
}

/// Each person hired for a role draws this many times the wage of the person before.
pub const WAGE_GROWTH: f32 = 1.5;

impl PerkDef {
    /// The wage for one minute of the person hired after `before` others of the role.
    pub fn wage_of(&self, before: u32) -> i64 {
        (self.wage_per_minute as f32 * math::powf(WAGE_GROWTH, before as f32)).round() as i64
    }
}

/// The wages for one minute. A larger crew of one role costs more for each person.
pub fn wages(perks: &Perks, owned: &[Owned]) -> i64 {
    perks
        .perks
        .iter()
        .map(|perk| {
            (0..level_of(owned, &perk.id))
                .map(|before| perk.wage_of(before))
                .sum::<i64>()
        })
        .sum()
}
