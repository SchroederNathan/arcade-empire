//! Hype and Fever. Every play charges the Hype meter. A full meter starts a Fever: for a short
//! time plays pay double, give double tickets and take less time, and guests arrive twice as
//! fast.
use exact_game::Data;

/// A full meter.
pub const FULL: f32 = 100.0;
/// Seconds of Fever before the Hype Speakers add theirs.
pub const FEVER_SECONDS: u32 = 25;
/// Seconds after a Fever before the next one can start.
pub const COOLDOWN_SECONDS: u32 = 20;
/// What a Fever multiplies takings, tickets and arrivals by.
pub const FEVER_PAY: f32 = 2.0;
pub const FEVER_TICKETS: f32 = 2.0;
pub const FEVER_ARRIVALS: f32 = 2.0;
/// The share of the usual time that a play takes during a Fever.
pub const FEVER_PLAY_TIME: f32 = 0.8;
/// The fewest plays that fill the meter.
pub const MIN_PLAYS_TO_FILL: f32 = 24.0;
/// The meter fills in this many minutes of plays at the last minute's rate.
pub const MINUTES_TO_FILL: f32 = 2.2;
/// Seconds without a play before the meter starts to fall, and the points it loses each second.
pub const IDLE_SECONDS: u32 = 20;
pub const IDLE_DECAY_PER_SECOND: f32 = 2.0;

/// What the meter did in a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HypeChange {
    FeverStart,
    FeverEnd { earned: i64 },
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct HypeState {
    /// From 0 to 100.
    pub charge: f32,
    /// Ticks of Fever left. Zero when no Fever runs.
    pub fever_ticks: u32,
    /// The length of the Fever that runs, for a progress bar.
    pub fever_length: u32,
    /// Ticks before the next Fever can start.
    pub cooldown_ticks: u32,
    /// Takings during the Fever that runs, or during the last one.
    pub fever_earned: i64,
    pub fevers_triggered: u32,
    /// Ticks since the last play.
    pub idle_ticks: u32,
    /// Plays during the minute in progress, and during the last whole minute.
    pub minute_plays: u32,
    pub last_minute_plays: u32,
    /// A boost asked for a Fever. It starts on the next tick.
    pub forced: bool,
}

impl HypeState {
    pub fn in_fever(&self) -> bool {
        self.fever_ticks > 0
    }

    /// The plays that fill an empty meter: enough for a Fever about every two minutes at the
    /// size the arcade has now.
    pub fn plays_to_fill(&self) -> f32 {
        (MINUTES_TO_FILL * self.last_minute_plays as f32).max(MIN_PLAYS_TO_FILL)
    }

    /// Adds points to the meter. A running Fever takes none.
    pub fn add(&mut self, points: f32) {
        if !self.in_fever() {
            // Many small charges add up to a hair under the top. The meter counts that as full.
            let charge = (self.charge + points).clamp(0.0, FULL);
            self.charge = if charge > FULL - 0.01 { FULL } else { charge };
        }
    }

    /// Adds the charge of some plays' worth of excitement: a redeemed prize, a quick fix or a
    /// collected jackpot. `points` is the charge in the smallest arcade. A large arcade has more
    /// of these events, so each one counts for less, and a Fever comes as often at any size.
    pub fn add_scaled(&mut self, points: f32) {
        self.add(points * MIN_PLAYS_TO_FILL / self.plays_to_fill());
    }

    /// Counts a paid play. `boost` multiplies the charge: 1 for a plain play.
    pub fn on_play(&mut self, boost: f32) {
        self.minute_plays += 1;
        self.idle_ticks = 0;
        self.add(FULL / self.plays_to_fill() * boost);
    }

    /// Counts takings toward the Fever that runs.
    pub fn on_income(&mut self, amount: i64) {
        if self.in_fever() {
            self.fever_earned += amount;
        }
    }

    /// Asks for a Fever on the next tick. Returns false while a Fever runs.
    pub fn trigger_fever_now(&mut self) -> bool {
        if self.in_fever() || self.forced {
            return false;
        }
        self.forced = true;
        true
    }

    pub fn close_minute(&mut self) {
        self.last_minute_plays = self.minute_plays;
        self.minute_plays = 0;
    }

    /// Advances the meter by one tick. `extra_seconds` is what the Hype Speakers add.
    pub fn step(&mut self, hz: u32, extra_seconds: f32) -> Option<HypeChange> {
        if self.fever_ticks > 0 {
            self.fever_ticks -= 1;
            if self.fever_ticks == 0 {
                self.cooldown_ticks = COOLDOWN_SECONDS * hz;
                return Some(HypeChange::FeverEnd {
                    earned: self.fever_earned,
                });
            }
            return None;
        }
        self.cooldown_ticks = self.cooldown_ticks.saturating_sub(1);
        self.idle_ticks = self.idle_ticks.saturating_add(1);
        if self.idle_ticks > IDLE_SECONDS * hz {
            self.charge = (self.charge - IDLE_DECAY_PER_SECOND / hz as f32).max(0.0);
        }
        let full = self.charge >= FULL && self.cooldown_ticks == 0;
        if !full && !self.forced {
            return None;
        }
        self.forced = false;
        self.charge = 0.0;
        self.cooldown_ticks = 0;
        self.fever_length = ((FEVER_SECONDS as f32 + extra_seconds) * hz as f32).round() as u32;
        self.fever_ticks = self.fever_length.max(1);
        self.fever_earned = 0;
        self.fevers_triggered += 1;
        Some(HypeChange::FeverStart)
    }
}
