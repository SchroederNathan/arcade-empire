//! One opt-in tournament per venue. Only active play advances the clock. Each
//! season has a simulated opponent with a fixed finishing score, visible up front.
use crate::arcade::Arcade;
use crate::build::Refusal;
use crate::catalog::ItemDef;
use crate::ledger::LedgerReason;
use exact_game::Data;

pub const DURATION: u32 = 180;
pub const TIERS: [(u32, &str, u32, i64, u32); 5] = [
    (5, "Local Cup", 45, 500, 1),
    (11, "City Cup", 100, 2_000, 2),
    (15, "Regional Cup", 160, 5_000, 3),
    (20, "National Cup", 230, 10_000, 4),
    (25, "World Cup", 320, 20_000, 5),
];

struct Season {
    name: &'static str,
    rival: &'static str,
    focus: &'static str,
    tags: &'static [&'static str],
}

const SEASONS: [Season; 4] = [
    Season {
        name: "Spring Classics",
        rival: "Pixel Park",
        focus: "Retro",
        tags: &["retro"],
    },
    Season {
        name: "Summer Carnival",
        rival: "Pier 9",
        focus: "Prize",
        tags: &["prizes"],
    },
    Season {
        name: "Autumn Rally",
        rival: "Turbo Town",
        focus: "Action or racing",
        tags: &["action", "racing"],
    },
    Season {
        name: "Winter Lights",
        rival: "Moonbeam",
        focus: "Space, rhythm or skill",
        tags: &["space", "rhythm", "skill"],
    },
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

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct LeagueHud {
    pub season: String,
    pub cup: String,
    pub rival: String,
    pub focus: String,
    pub target: u32,
    pub opponent: u32,
    pub score: u32,
    pub left: u32,
    pub entered: bool,
    pub won: bool,
    pub cash: i64,
    pub tokens: u32,
    pub wins: u32,
    pub trophies: String,
    pub next: String,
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

    fn season(&self) -> &'static Season {
        &SEASONS[self.rounds as usize % SEASONS.len()]
    }

    fn division(&self, level: u32) -> usize {
        if self.tier > 0 {
            (self.tier as usize - 1).min(TIERS.len() - 1)
        } else {
            TIERS.iter().rposition(|t| level >= t.0).unwrap_or(0)
        }
    }

    pub fn hud(&self, level: u32) -> LeagueHud {
        let season = self.season();
        let index = self.division(level);
        let (_, cup, target, cash, tokens) = TIERS[index];
        let entered = self.tier > 0;
        let elapsed = if entered { DURATION - self.left } else { 0 };
        let trophies = TIERS
            .iter()
            .enumerate()
            .filter(|(i, _)| self.trophies & (1 << i) != 0)
            .map(|(_, t)| t.1)
            .collect::<Vec<_>>()
            .join(" · ");
        let next = TIERS
            .iter()
            .find(|t| t.0 > level)
            .map(|t| format!("{} at LV {}", t.1, t.0))
            .unwrap_or_default();
        LeagueHud {
            season: season.name.into(),
            cup: cup.into(),
            rival: season.rival.into(),
            focus: season.focus.into(),
            target,
            opponent: target * elapsed / DURATION,
            score: self.score,
            left: self.left,
            entered,
            won: entered && self.left == 0 && self.score > target,
            cash,
            tokens,
            wins: self.wins,
            trophies,
            next,
        }
    }

    pub(crate) fn enter(&mut self, level: u32) -> Result<(), Refusal> {
        if level < TIERS[0].0 {
            return Err(Refusal::Locked { level: TIERS[0].0 });
        }
        if self.tier > 0 {
            return Err(Refusal::TournamentOpen);
        }
        self.tier = self.division(level) as u32 + 1;
        self.left = DURATION;
        self.score = 0;
        Ok(())
    }

    pub(crate) fn on_play(&mut self, def: &ItemDef, combo: bool) {
        if self.left > 0 && self.season().tags.iter().any(|tag| def.answers(tag)) {
            self.score = self.score.saturating_add(if combo { 2 } else { 1 });
        }
    }
}

impl Arcade {
    pub(crate) fn finish_tournament(&mut self) -> Result<(), Refusal> {
        if self.league.tier == 0 || self.league.left > 0 {
            return Err(Refusal::TournamentPending);
        }
        let result = self.league.hud(self.level);
        if result.won {
            self.league.wins = self.league.wins.saturating_add(1);
            self.league.trophies |= 1 << (self.league.tier - 1);
            self.credit_cash(LedgerReason::Goal, result.cash);
            self.credit_tokens(LedgerReason::Goal, result.tokens);
            self.xp += 10.0 * result.tokens as f32;
        }
        self.league.rounds = self.league.rounds.saturating_add(1);
        self.league.tier = 0;
        self.league.score = 0;
        Ok(())
    }
}
