//! The tournament clock and results belong to the arcade that entered.
use exact_game::Data;

pub const DURATION: u32 = 180;
pub const TIERS: [(u32, &str, u32, i64, u32); 5] = [
    (5, "Local Cup", 45, 500, 1),
    (11, "City Cup", 100, 2_000, 2),
    (15, "Regional Cup", 160, 5_000, 3),
    (20, "National Cup", 230, 10_000, 4),
    (25, "World Cup", 320, 20_000, 5),
];

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct League {
    pub rounds: u32,
    pub wins: u32,
    /// One bit per tier in which this arcade has won a trophy.
    pub trophies: u32,
    /// Zero between tournaments. The tier is locked on entry even after a level-up.
    pub tier: u32,
    pub left: u32,
    pub score: u32,
}

impl League {
    pub fn validate(&self) -> Result<(), String> {
        if self.tier as usize > TIERS.len()
            || self.left > DURATION
            || (self.tier == 0 && (self.left != 0 || self.score != 0))
            || self.wins > self.rounds
        {
            return Err("The tournament record is damaged.".into());
        }
        Ok(())
    }
}
