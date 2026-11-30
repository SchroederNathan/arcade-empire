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
}

#[derive(Clone, Copy, Debug)]
pub struct GoalDef {
    pub title: &'static str,
    pub hint: &'static str,
    pub kind: GoalKind,
    pub target: u32,
    pub reward_cash: i64,
    pub reward_xp: f32,
}

pub const GOALS: &[GoalDef] = &[
    GoalDef {
        title: "First cabinet",
        hint: "Place 1 arcade machine",
        kind: GoalKind::ArcadeMachines,
        target: 1,
        reward_cash: 120,
        reward_xp: 20.0,
    },
    GoalDef {
        title: "First regulars",
        hint: "Serve 3 guests",
        kind: GoalKind::Served,
        target: 3,
        reward_cash: 150,
        reward_xp: 25.0,
    },
    GoalDef {
        title: "Snack corner",
        hint: "Place 1 food or drink item",
        kind: GoalKind::FoodItems,
        target: 1,
        reward_cash: 140,
        reward_xp: 25.0,
    },
    GoalDef {
        title: "Add some flair",
        hint: "Place 2 decor items",
        kind: GoalKind::DecorItems,
        target: 2,
        reward_cash: 160,
        reward_xp: 30.0,
    },
    GoalDef {
        title: "Expand the room",
        hint: "Build 48 floor tiles",
        kind: GoalKind::FloorTiles,
        target: 48,
        reward_cash: 240,
        reward_xp: 40.0,
    },
    GoalDef {
        title: "Rising arcade",
        hint: "Reach level 2",
        kind: GoalKind::Level,
        target: 2,
        reward_cash: 220,
        reward_xp: 35.0,
    },
    GoalDef {
        title: "Good vibes",
        hint: "Reach 65% happiness",
        kind: GoalKind::Satisfaction,
        target: 65,
        reward_cash: 260,
        reward_xp: 45.0,
    },
    GoalDef {
        title: "Hire help",
        hint: "Hire 1 staff member",
        kind: GoalKind::StaffHired,
        target: 1,
        reward_cash: 300,
        reward_xp: 50.0,
    },
    GoalDef {
        title: "Popular hangout",
        hint: "Serve 20 guests",
        kind: GoalKind::Served,
        target: 20,
        reward_cash: 400,
        reward_xp: 70.0,
    },
    GoalDef {
        title: "Packed floor",
        hint: "Place 8 items",
        kind: GoalKind::TotalItems,
        target: 8,
        reward_cash: 500,
        reward_xp: 80.0,
    },
    GoalDef {
        title: "Grand hall",
        hint: "Build 80 floor tiles",
        kind: GoalKind::FloorTiles,
        target: 80,
        reward_cash: 700,
        reward_xp: 100.0,
    },
    GoalDef {
        title: "Local landmark",
        hint: "Reach level 5",
        kind: GoalKind::Level,
        target: 5,
        reward_cash: 950,
        reward_xp: 140.0,
    },
    GoalDef {
        title: "Crowd favorite",
        hint: "Serve 75 guests",
        kind: GoalKind::Served,
        target: 75,
        reward_cash: 1400,
        reward_xp: 200.0,
    },
    GoalDef {
        title: "Arcade empire",
        hint: "Reach level 10",
        kind: GoalKind::Level,
        target: 10,
        reward_cash: 3000,
        reward_xp: 400.0,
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
        ready: progress >= def.target,
        done: false,
    }
}
