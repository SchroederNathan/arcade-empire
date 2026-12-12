//! A district runs its own programme. Only paid games at the active venue can
//! advance an event. Both bookings keep their own progress until one is claimed.
use crate::arcade::Arcade;
use crate::build::Refusal;
use crate::catalog::ItemDef;
use crate::combos::ComboState;
use crate::empire::{district, DISTRICTS};
use crate::ledger::LedgerReason;
use exact_game::Data;

pub const STAGES: u32 = 19;
pub const ALL: u32 = (1 << DISTRICTS.len()) - 1;
pub const SPOTLIGHT: u32 = 1;
pub const HOUSE: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Data)]
pub struct Tour {
    pub stage: u32,
    pub route: u32,
    /// Spotlight and house scores are independent. No converting points at switch time.
    pub score: u32,
    pub bonus: u32,
    /// One permanent reward per district. Only this field follows the player.
    pub honors: u32,
}

#[derive(Clone, Copy)]
struct Feature {
    tag: &'static str,
    name: &'static str,
    // Relative opportunity for this kind of game. A single big attraction
    // serves fewer players than a whole row of cabinets.
    weight: u32,
}

const fn game(tag: &'static str, name: &'static str, weight: u32) -> Feature {
    Feature { tag, name, weight }
}

const RETRO: Feature = game("retro", "Retro", 100);
const PUZZLE: Feature = game("puzzle", "Puzzle", 38);
const CLAW: Feature = game("claw", "Claw", 88);
const PRIZE: Feature = game("prizes", "Prize", 96);
const FIGHT: Feature = game("action", "Action", 82);
const SPACE: Feature = game("space", "Space", 52);
const SKILL: Feature = game("skill", "Skill", 46);
const RACE: Feature = game("racing", "Racing", 44);
const SPORT: Feature = game("sport", "Sports", 38);
const PIN: Feature = game("pinball", "Pinball", 30);
const DANCE: Feature = game("rhythm", "Rhythm", 26);

// The first booking is available at level two, long before the big games arrive.
// Later bookings alternate the local specialty with supporting collections.
const LINEUPS: [[Feature; 6]; 6] = [
    [RETRO, PUZZLE, RETRO, PIN, SPACE, RETRO],
    [CLAW, PRIZE, SKILL, CLAW, SPORT, PRIZE],
    [PUZZLE, SPACE, FIGHT, DANCE, SPACE, FIGHT],
    [RETRO, SPORT, RACE, SKILL, FIGHT, RACE],
    [PUZZLE, PIN, SPACE, SKILL, PIN, SPACE],
    [CLAW, FIGHT, DANCE, RACE, PRIZE, DANCE],
];

// Each festival has three named shows where the house needs a live installation.
// The featured collection remains an alternative for players keeping a compact floor.
#[rustfmt::skip]
const FESTIVALS: [[(&str, &str); 3]; DISTRICTS.len()] = [
    [("Flashback", "retro_row"), ("Puzzle picnic", "zen_garden"), ("Silver ball social", "pinball_wizard")],
    [("Plush parade", "claw_corner"), ("Pier picnic", "snack_stop"), ("Boardwalk bounty", "winners_circle")],
    [("City lights", "neon_lounge"), ("Throwback night", "retro_row"), ("Midnight showdown", "fight_night")],
    [("Pole position", "speedway"), ("Victory lap", "winners_circle"), ("Arena legends", "fight_night")],
    [("Rooftop retreat", "zen_garden"), ("Aurora nights", "neon_lounge"), ("Starlight tilt", "pinball_wizard")],
    [("Clash at Central", "fight_night"), ("Express lane", "speedway"), ("Last train live", "rhythm_pit")],
];

fn festival(location: u32, stage: u32) -> Option<(&'static str, &'static str)> {
    let bill = match stage {
        12 => 0,
        15 => 1,
        18 => 2,
        _ => return None,
    };
    Some(FESTIVALS[district(location)][bill])
}

pub fn house_combo(location: u32, stage: u32) -> Option<&'static str> {
    festival(location, stage).map(|(_, combo)| combo)
}

pub const REWARDS: [&str; 6] = [
    "Retro games earn 10% more",
    "Prize counters pay 15% more",
    "Fever lasts 4 seconds longer",
    "Action and racing games run 10% faster",
    "VIPs tip 50% more",
    "All venues attract 10% more guests",
];

#[derive(Clone, Copy, Debug)]
enum Rule {
    Combo,
    Bargain,
    Premium,
    Upgraded,
    Maxed,
    Fever,
    Fan,
    Return,
    Happy,
    Theme,
    Tickets,
    Collect,
}

impl Rule {
    fn hint(self) -> &'static str {
        match self {
            Self::Combo => "+1 on a machine in a combo",
            Self::Bargain => "+1 at a reduced price",
            Self::Premium => "+2 above list price",
            Self::Upgraded => "+1 on LV 3+ machines",
            Self::Maxed => "+1 on LV 5 machines",
            Self::Fever => "+3 during Fever",
            Self::Fan => "+1 when the game matches a guest’s interests",
            Self::Return => "+1 after a guest’s first play",
            Self::Happy => "+1 when the guest is at least 85% happy",
            Self::Theme => "+3 on machines with a theme bonus",
            Self::Tickets => "+6 per prize counter visit",
            Self::Collect => "+24 per jackpot collected early",
        }
    }

    fn extra(self, play: &Play) -> u32 {
        match self {
            Self::Combo => play.combo as u32,
            Self::Bargain => (play.price < 0) as u32,
            Self::Premium => 2 * (play.price > 0) as u32,
            Self::Upgraded => (play.level >= 3) as u32,
            Self::Maxed => (play.level >= 5) as u32,
            Self::Fever => 3 * play.fever as u32,
            Self::Fan => play.liked as u32,
            Self::Return => play.returning as u32,
            Self::Happy => play.happy as u32,
            Self::Theme => 3 * play.themed as u32,
            Self::Tickets | Self::Collect => 0,
        }
    }
}

pub(crate) struct Play {
    pub combo: bool,
    pub price: i32,
    pub level: u8,
    pub fever: bool,
    pub liked: bool,
    pub returning: bool,
    pub happy: bool,
    pub themed: bool,
}

// Level, show, collection slot, spotlight bonus, house bonus, house points.
// The last seven shows are the district festival at the level cap.
#[rustfmt::skip]
const SHOWS: [(u32, &str, usize, Rule, Rule, u32); STAGES as usize] = {
    use Rule::*;
    [
        ( 2, "Opening act",     0, Combo,    Bargain,    60),
        ( 6, "Fan club",        1, Fan,      Tickets,   210),
        (10, "Double bill",     2, Bargain,  Combo,     440),
        (13, "Box office",      3, Premium,  Upgraded,  620),
        (15, "After hours",     4, Fever,    Return,    720),
        (17, "Local heroes",    5, Upgraded, Happy,     850),
        (19, "Collector fair",  1, Combo,    Collect,   980),
        (20, "High rollers",    3, Maxed,    Premium,   780),
        (21, "Open house",      0, Bargain,  Theme,     880),
        (22, "Crowd favorite",  4, Fan,      Fever,    1180),
        (23, "Prize parade",    2, Happy,    Tickets,  1290),
        (24, "Top billing",     5, Theme,    Maxed,    1450),
        (25, "Festival kickoff",0, Combo,    Bargain,  1480),
        (25, "Late show",       2, Fever,    Collect,  1620),
        (25, "Red carpet",      3, Premium,  Happy,    1880),
        (25, "Remix",           1, Theme,    Combo,    2020),
        (25, "All stars",       4, Maxed,    Tickets,  2070),
        (25, "Standing room",   2, Bargain,  Return,   2160),
        (25, "Grand finale",    5, Fan,      Fever,    2440),
    ]
};

#[derive(Clone, Copy)]
struct Show {
    level: u32,
    name: &'static str,
    feature: Feature,
    spotlight: Rule,
    house: Rule,
    target: u32,
    house_target: u32,
}

fn show(location: u32, stage: u32) -> Option<Show> {
    let &(level, name, slot, spotlight, house, house_target) = SHOWS.get(stage as usize)?;
    let feature = LINEUPS[district(location)][slot];
    Some(Show {
        level,
        name: festival(location, stage).map_or(name, |(title, _)| title),
        feature,
        spotlight,
        house,
        house_target,
        target: (house_target * feature.weight / 100).max(15),
    })
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct TourHud {
    pub stage: u32,
    pub total: u32,
    pub name: String,
    pub district: String,
    pub slot: u32,
    pub level: u32,
    pub open: bool,
    pub route: u32,
    pub focus: String,
    pub collection: String,
    pub machines: u32,
    pub house_combo: String,
    pub recipe: String,
    pub combo_live: bool,
    pub next: String,
    pub shows_won: u32,
    pub spotlight_rule: String,
    pub house_rule: String,
    pub spotlight_score: u32,
    pub spotlight_target: u32,
    pub house_score: u32,
    pub house_target: u32,
    pub points: u32,
    pub target: u32,
    pub ready: bool,
    pub tokens: u32,
    pub earned: u32,
    pub reward: String,
    pub done: bool,
    pub complete: bool,
}

impl Tour {
    pub fn has(&self, slot: usize) -> bool {
        slot < DISTRICTS.len() && self.honors & (1 << slot) != 0
    }

    pub fn validate(&self, location: u32) -> Result<(), String> {
        let invalid = || "The district tour record is damaged.".to_owned();
        if self.honors & !ALL != 0 || self.has(district(location)) != (self.stage == STAGES) {
            return Err(invalid());
        }
        if self.stage == STAGES && self.route == 0 && self.score == 0 && self.bonus == 0 {
            return Ok(());
        }
        let event = show(location, self.stage).ok_or_else(invalid)?;
        if self.route > HOUSE
            || self.score > event.target
            || self.bonus > event.house_target
            || (self.route == 0 && (self.score != 0 || self.bonus != 0))
        {
            return Err(invalid());
        }
        Ok(())
    }

    fn tokens(&self) -> u32 {
        match self.stage {
            0..=5 => 1,
            6..=11 => 2,
            12..=17 => 3,
            18 => 5,
            _ => 0,
        }
    }

    pub fn hud(&self, location: u32, level: u32) -> TourHud {
        let slot = district(location);
        let mut hud = TourHud {
            stage: self.stage,
            total: STAGES,
            district: DISTRICTS[slot].0.into(),
            slot: slot as u32,
            route: self.route,
            spotlight_score: self.score,
            house_score: self.bonus,
            earned: self.honors.count_ones(),
            reward: REWARDS[slot].into(),
            done: self.stage == STAGES,
            complete: self.honors == ALL,
            tokens: self.tokens(),
            ..TourHud::default()
        };
        if let Some(event) = show(location, self.stage) {
            hud.name = event.name.into();
            hud.level = event.level;
            hud.open = level >= event.level;
            hud.focus = event.feature.tag.into();
            hud.collection = event.feature.name.into();
            hud.spotlight_rule = event.spotlight.hint().into();
            hud.house_rule = event.house.hint().into();
            if let Some(next) = show(location, self.stage + 1) {
                hud.next = format!("{} · {} · LV {}", next.name, next.feature.name, next.level);
            }
            hud.spotlight_target = event.target;
            hud.house_target = event.house_target;
            (hud.points, hud.target) = match self.route {
                SPOTLIGHT => (self.score, event.target),
                HOUSE => (self.bonus, event.house_target),
                _ => (0, 0),
            };
            hud.ready = hud.open && hud.target > 0 && hud.points >= hud.target;
        }
        hud
    }

    /// New fans keep their other interest, including one from an equipped theme.
    pub(crate) fn interest(&self, location: u32) -> Option<&'static str> {
        if self.route != SPOTLIGHT {
            return None;
        }
        let event = show(location, self.stage)?;
        (self.score < event.target).then_some(event.feature.tag)
    }

    fn house_live(&self, location: u32, combos: &ComboState) -> bool {
        self.route == HOUSE
            && house_combo(location, self.stage).is_none_or(|id| combos.is_active(id))
    }

    pub(crate) fn on_play(
        &mut self,
        location: u32,
        combos: &ComboState,
        game: &ItemDef,
        play: Play,
    ) {
        if self.route == 0 {
            return;
        }
        let Some(event) = show(location, self.stage) else {
            return;
        };
        match self.route {
            SPOTLIGHT if game.answers(event.feature.tag) => {
                self.score = (self.score + 2 + event.spotlight.extra(&play)).min(event.target);
            }
            HOUSE if self.house_live(location, combos) => {
                self.bonus = (self.bonus + 1 + event.house.extra(&play)).min(event.house_target);
            }
            _ => {}
        }
    }

    pub(crate) fn on_prize(&mut self, location: u32, combos: &ComboState, jackpot: bool) {
        if !self.house_live(location, combos) {
            return;
        }
        let Some(event) = show(location, self.stage) else {
            return;
        };
        let extra = match (event.house, jackpot) {
            (Rule::Tickets, false) => 6,
            (Rule::Collect, true) => 24,
            _ => 0,
        };
        self.bonus = (self.bonus + extra).min(event.house_target);
    }

    pub(crate) fn book(&mut self, location: u32, level: u32, route: u32) -> Result<(), Refusal> {
        let event = show(location, self.stage).ok_or(Refusal::TourDone)?;
        if level < event.level {
            return Err(Refusal::Locked { level: event.level });
        }
        if !matches!(route, SPOTLIGHT | HOUSE) || self.route == route {
            return Err(Refusal::NothingToChange);
        }
        self.route = route;
        Ok(())
    }
}

impl Arcade {
    pub(crate) fn duration_mult(&self, game: &ItemDef, id: u32) -> f32 {
        let faster = self.tour.has(3) && (game.answers("action") || game.answers("racing"));
        self.theme_duration_mult(id) * if faster { 0.9 } else { 1.0 }
    }

    pub(crate) fn claim_show(&mut self) -> Result<(), Refusal> {
        let hud = self.tour.hud(self.location, self.level);
        if hud.done {
            return Err(Refusal::TourDone);
        }
        if !hud.ready {
            return Err(Refusal::TourPending);
        }
        self.credit_tokens(LedgerReason::Goal, hud.tokens);
        self.tour = Tour {
            stage: self.tour.stage + 1,
            honors: self.tour.honors,
            ..Tour::default()
        };
        if self.tour.stage == STAGES {
            self.tour.honors |= 1 << district(self.location);
            self.revision += 1;
        }
        Ok(())
    }
}
