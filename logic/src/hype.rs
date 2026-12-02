use exact_game::Data;

pub const FULL: f32 = 100.0;
pub const FEVER_SECONDS: u32 = 25;
pub const COOLDOWN_SECONDS: u32 = 20;
pub const FEVER_PAY: f32 = 2.0;
pub const FEVER_TICKETS: f32 = 2.0;
pub const FEVER_ARRIVALS: f32 = 2.0;
pub const FEVER_PLAY_TIME: f32 = 0.8;
pub const MIN_PLAYS_TO_FILL: f32 = 24.0;
pub const MINUTES_TO_FILL: f32 = 2.2;
pub const IDLE_SECONDS: u32 = 20;
pub const IDLE_DECAY_PER_SECOND: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HypeChange {
    FeverStart,
    FeverEnd { earned: i64 },
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct HypeState {
    pub charge: f32,
    pub fever_ticks: u32,
    pub fever_length: u32,
    pub cooldown_ticks: u32,
    pub fever_earned: i64,
    pub fevers_triggered: u32,
    pub idle_ticks: u32,
    pub minute_plays: u32,
    pub last_minute_plays: u32,
    pub forced: bool,
}

impl HypeState {
    pub fn in_fever(&self) -> bool {
        self.fever_ticks > 0
    }

    pub fn plays_to_fill(&self) -> f32 {
        (MINUTES_TO_FILL * self.last_minute_plays as f32).max(MIN_PLAYS_TO_FILL)
    }

    pub fn add(&mut self, points: f32) {
        if !self.in_fever() {
            // Many small charges add up to a hair under the top. The meter counts that as full.
            let charge = (self.charge + points).clamp(0.0, FULL);
            self.charge = if charge > FULL - 0.01 { FULL } else { charge };
        }
    }

    pub fn add_scaled(&mut self, points: f32) {
        self.add(points * MIN_PLAYS_TO_FILL / self.plays_to_fill());
    }

    pub fn on_play(&mut self, boost: f32) {
        self.minute_plays += 1;
        self.idle_ticks = 0;
        self.add(FULL / self.plays_to_fill() * boost);
    }

    pub fn on_income(&mut self, amount: i64) {
        if self.in_fever() {
            self.fever_earned += amount;
        }
    }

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
