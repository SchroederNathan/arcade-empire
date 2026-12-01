use crate::arcade::Arcade;
use crate::catalog::{Behavior, Catalog};
use crate::perks::Perks;
use exact_game::Data;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalKind {
    ArcadeMachines,
    Served,
    FoodItems,
    DecorItems,
    FloorTiles,
    Level,
    Satisfaction,
    StaffHired,
    TotalItems,
    /// The highest level of any machine.
    MachineLevel,
    TicketsRedeemed,
    Fevers,
    /// Combos found so far.
    Combos,
    Jackpots,
    /// The levels of all upgrades together.
    Upgrades,
    Vips,
    /// Dollars earned since the first game.
    LifetimeEarned,
}

#[derive(Clone, Copy, Debug)]
pub struct GoalDef {
    /// Goals come in chapters. The last goal of a chapter pays more Golden Tokens.
    pub chapter: u32,
    pub title: &'static str,
    pub hint: &'static str,
    pub kind: GoalKind,
    pub target: u32,
    pub reward_cash: i64,
    pub reward_xp: f32,
    pub reward_tokens: u32,
}

/// The names of the chapters, the first chapter first.
pub const CHAPTERS: [&str; 3] = ["Opening Night", "Local Legend", "Arcade Empire"];

pub const GOALS: &[GoalDef] = &[
    GoalDef {
        chapter: 1,
        title: "First cabinet",
        hint: "Place 1 arcade machine",
        kind: GoalKind::ArcadeMachines,
        target: 1,
        reward_cash: 120,
        reward_xp: 8.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 1,
        title: "First regulars",
        hint: "Serve 3 guests",
        kind: GoalKind::Served,
        target: 3,
        reward_cash: 150,
        reward_xp: 10.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 1,
        title: "Tune it up",
        hint: "Upgrade a machine to level 2",
        kind: GoalKind::MachineLevel,
        target: 2,
        reward_cash: 150,
        reward_xp: 12.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 1,
        title: "Snack corner",
        hint: "Place 1 food or drink item",
        kind: GoalKind::FoodItems,
        target: 1,
        reward_cash: 180,
        reward_xp: 15.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 1,
        title: "Add some flair",
        hint: "Place 2 decor items",
        kind: GoalKind::DecorItems,
        target: 2,
        reward_cash: 200,
        reward_xp: 18.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 1,
        title: "Rising arcade",
        hint: "Reach level 3",
        kind: GoalKind::Level,
        target: 3,
        reward_cash: 300,
        reward_xp: 25.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 1,
        title: "Prize time",
        hint: "Redeem 40 tickets at a prize counter",
        kind: GoalKind::TicketsRedeemed,
        target: 40,
        reward_cash: 400,
        reward_xp: 35.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 1,
        title: "Hire help",
        hint: "Hire 1 staff member",
        kind: GoalKind::StaffHired,
        target: 1,
        reward_cash: 450,
        reward_xp: 40.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 1,
        title: "Fever pitch",
        hint: "Fill the Hype meter and start a Fever",
        kind: GoalKind::Fevers,
        target: 1,
        reward_cash: 600,
        reward_xp: 60.0,
        reward_tokens: 5,
    },
    GoalDef {
        chapter: 2,
        title: "Expand the room",
        hint: "Build 48 floor tiles",
        kind: GoalKind::FloorTiles,
        target: 48,
        reward_cash: 600,
        reward_xp: 60.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 2,
        title: "Combo hunter",
        hint: "Discover 1 combo",
        kind: GoalKind::Combos,
        target: 1,
        reward_cash: 700,
        reward_xp: 70.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 2,
        title: "Popular hangout",
        hint: "Serve 60 guests",
        kind: GoalKind::Served,
        target: 60,
        reward_cash: 800,
        reward_xp: 80.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 2,
        title: "Packed floor",
        hint: "Place 10 items",
        kind: GoalKind::TotalItems,
        target: 10,
        reward_cash: 900,
        reward_xp: 90.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 2,
        title: "Jackpot!",
        hint: "Hit 3 jackpots",
        kind: GoalKind::Jackpots,
        target: 3,
        reward_cash: 1000,
        reward_xp: 100.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 2,
        title: "Good vibes",
        hint: "Reach 70% happiness",
        kind: GoalKind::Satisfaction,
        target: 70,
        reward_cash: 1100,
        reward_xp: 110.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 2,
        title: "Local landmark",
        hint: "Reach level 5",
        kind: GoalKind::Level,
        target: 5,
        reward_cash: 1300,
        reward_xp: 130.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 2,
        title: "Power up",
        hint: "Buy 4 upgrade levels",
        kind: GoalKind::Upgrades,
        target: 4,
        reward_cash: 1500,
        reward_xp: 150.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 2,
        title: "Red carpet",
        hint: "Serve 1 VIP guest",
        kind: GoalKind::Vips,
        target: 1,
        reward_cash: 1800,
        reward_xp: 170.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 2,
        title: "Combo collector",
        hint: "Discover 3 combos",
        kind: GoalKind::Combos,
        target: 3,
        reward_cash: 2500,
        reward_xp: 220.0,
        reward_tokens: 5,
    },
    GoalDef {
        chapter: 3,
        title: "Grand hall",
        hint: "Build 80 floor tiles",
        kind: GoalKind::FloorTiles,
        target: 80,
        reward_cash: 2500,
        reward_xp: 220.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 3,
        title: "Crowd favorite",
        hint: "Serve 300 guests",
        kind: GoalKind::Served,
        target: 300,
        reward_cash: 3000,
        reward_xp: 260.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 3,
        title: "Maxed out",
        hint: "Upgrade a machine to level 5",
        kind: GoalKind::MachineLevel,
        target: 5,
        reward_cash: 3500,
        reward_xp: 300.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 3,
        title: "Ticket tycoon",
        hint: "Redeem 3,000 tickets",
        kind: GoalKind::TicketsRedeemed,
        target: 3000,
        reward_cash: 4000,
        reward_xp: 340.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 3,
        title: "Full crew",
        hint: "Hire 5 staff members",
        kind: GoalKind::StaffHired,
        target: 5,
        reward_cash: 5000,
        reward_xp: 380.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 3,
        title: "Fever dream",
        hint: "Start 10 Fevers",
        kind: GoalKind::Fevers,
        target: 10,
        reward_cash: 6000,
        reward_xp: 420.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 3,
        title: "Combo master",
        hint: "Discover 6 combos",
        kind: GoalKind::Combos,
        target: 6,
        reward_cash: 8000,
        reward_xp: 480.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 3,
        title: "Arcade empire",
        hint: "Reach level 10",
        kind: GoalKind::Level,
        target: 10,
        reward_cash: 10000,
        reward_xp: 560.0,
        reward_tokens: 1,
    },
    GoalDef {
        chapter: 3,
        title: "Franchise ready",
        hint: "Earn $150,000 in total",
        kind: GoalKind::LifetimeEarned,
        target: 150000,
        reward_cash: 15000,
        reward_xp: 700.0,
        reward_tokens: 5,
    },
];

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct GoalHud {
    pub step: u32,
    pub total: u32,
    pub title: String,
    pub hint: String,
    pub progress: u32,
    pub target: u32,
    pub reward_cash: i64,
    pub reward_tokens: u32,
    /// The chapter's number from 1, and its name.
    pub chapter: u32,
    pub chapter_name: String,
    pub ready: bool,
    pub done: bool,
}

pub fn progress_of(arcade: &Arcade, catalog: &Catalog, perks: &Perks, kind: GoalKind) -> u32 {
    match kind {
        GoalKind::ArcadeMachines => arcade
            .objects
            .iter()
            .filter_map(|p| catalog.item(&p.item))
            .filter(|def| {
                matches!(
                    def.behavior(),
                    Some(Behavior::TimedAttraction | Behavior::PrizeRedemption)
                )
            })
            .count() as u32,
        GoalKind::Served => arcade.crowd.served,
        GoalKind::FoodItems => arcade
            .objects
            .iter()
            .filter_map(|p| catalog.item(&p.item))
            .filter(|def| def.behavior() == Some(Behavior::FoodService))
            .count() as u32,
        GoalKind::DecorItems => arcade
            .objects
            .iter()
            .filter_map(|p| catalog.item(&p.item))
            .filter(|def| def.behavior() == Some(Behavior::Decoration))
            .count() as u32,
        GoalKind::FloorTiles => arcade.plot.floor_count() as u32,
        GoalKind::Level => arcade.level,
        GoalKind::Satisfaction => arcade.crowd.satisfaction.round() as u32,
        GoalKind::StaffHired => arcade
            .perks
            .iter()
            .filter(|owned| {
                perks
                    .get(&owned.id)
                    .is_some_and(|def| def.kind == "staff")
            })
            .map(|owned| owned.level)
            .sum(),
        GoalKind::TotalItems => arcade.objects.len() as u32,
        GoalKind::MachineLevel => arcade
            .objects
            .iter()
            .map(|placed| u32::from(placed.level.max(1)))
            .max()
            .unwrap_or(0),
        GoalKind::TicketsRedeemed => arcade.tickets_redeemed,
        GoalKind::Fevers => arcade.hype.fevers_triggered,
        GoalKind::Combos => arcade.discovered_combos.len() as u32,
        GoalKind::Jackpots => arcade.jackpots,
        GoalKind::Upgrades => arcade
            .perks
            .iter()
            .filter(|owned| {
                perks
                    .get(&owned.id)
                    .is_some_and(|def| def.kind == "upgrade")
            })
            .map(|owned| owned.level)
            .sum(),
        GoalKind::Vips => arcade.vips_served,
        GoalKind::LifetimeEarned => arcade.ledger.lifetime_earned.clamp(0, i64::from(u32::MAX)) as u32,
    }
}

pub fn current(arcade: &Arcade, catalog: &Catalog, perks: &Perks) -> GoalHud {
    let total = GOALS.len() as u32;
    let Some(def) = GOALS.get(arcade.goal_step as usize) else {
        return GoalHud {
            step: total,
            total,
            title: "All goals complete".into(),
            hint: "Keep growing your arcade empire".into(),
            progress: total,
            target: total,
            reward_cash: 0,
            reward_tokens: 0,
            chapter: CHAPTERS.len() as u32,
            chapter_name: CHAPTERS[CHAPTERS.len() - 1].into(),
            ready: false,
            done: true,
        };
    };
    let progress = progress_of(arcade, catalog, perks, def.kind).min(def.target);
    GoalHud {
        step: arcade.goal_step + 1,
        total,
        title: def.title.into(),
        hint: def.hint.into(),
        progress,
        target: def.target,
        reward_cash: def.reward_cash,
        reward_tokens: def.reward_tokens,
        chapter: def.chapter,
        chapter_name: CHAPTERS
            .get(def.chapter.saturating_sub(1) as usize)
            .copied()
            .unwrap_or_default()
            .into(),
        ready: progress >= def.target,
        done: false,
    }
}
