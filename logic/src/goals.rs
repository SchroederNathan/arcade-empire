//! The contract board: three lanes, and one active contract in each.
//!
//! A contract counts from a baseline that is taken when the contract becomes active. So a
//! contract is never complete when it appears, whatever the arcade did before, and one claim
//! never completes the next contract of its lane.
use crate::arcade::Arcade;
use crate::build::Refusal;
use crate::catalog::{Behavior, Catalog};
use crate::ledger::LedgerReason;
use crate::objects::MAX_LEVEL;
use crate::perks::Perks;
use exact_game::Data;

/// The lanes: Growth is lane 0, Mastery lane 1 and Operations lane 2.
pub const LANES: usize = 3;
pub const LANE_NAMES: [&str; LANES] = ["Growth", "Mastery", "Operations"];
/// The lane whose contracts also pay a Golden Token each.
pub const TOKEN_LANE: usize = 1;
/// Three contracts of each lane make a chapter.
pub const PER_CHAPTER: u32 = 3;
/// The names of the chapters, the first chapter first.
pub const CHAPTERS: [&str; 5] = [
    "Opening Night",
    "Regulars",
    "Local Legend",
    "City Hotspot",
    "Arcade Empire",
];
/// The contracts of a chapter over all lanes.
pub const CHAPTER_CONTRACTS: u32 = PER_CHAPTER * LANES as u32;

/// What a contract of each chapter pays, and what the chapter pays when its last contract is
/// claimed.
pub const CONTRACT_CASH: [i64; 5] = [60, 150, 400, 900, 2000];
pub const CONTRACT_XP: [f32; 5] = [5.0, 10.0, 18.0, 30.0, 45.0];
pub const CHAPTER_CASH: [i64; 5] = [150, 400, 1000, 2500, 5000];
pub const CHAPTER_XP: [f32; 5] = [15.0, 30.0, 50.0, 90.0, 150.0];
pub const CHAPTER_TOKENS: u32 = 5;

/// What a contract counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Metric {
    // What stands in the arcade now. The count falls when the player sells or undoes, so a
    // purchase that is taken back does not count.
    Machines,
    FoodItems,
    DecorItems,
    FloorTiles,
    /// The levels bought for the machines that stand now.
    MachineLevels,
    /// Machines at the top level.
    MaxedMachines,
    Staff,
    ActiveCombos,
    // Totals that only rise.
    /// Dollars that guests paid for plays, food and prizes.
    Takings,
    Served,
    Tickets,
    Fevers,
    Jackpots,
    /// Jackpots that the player collected before their time ended.
    EarlyPops,
    Vips,
    ComboPlays,
    // Whole minutes that closed after the contract became active and met a condition.
    /// Happiness of this percent or more at the end of the minute.
    HappyMinutes(u32),
    /// This many dollars or more of takings less upkeep and wages in the minute.
    ProfitMinutes(i64),
}

impl Metric {
    /// A contract of this metric counts minutes in `Contract::banked`.
    pub fn banks_minutes(self) -> bool {
        matches!(self, Self::HappyMinutes(_) | Self::ProfitMinutes(_))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ContractDef {
    pub title: &'static str,
    pub hint: &'static str,
    pub metric: Metric,
    pub target: u32,
}

const fn contract(
    title: &'static str,
    hint: &'static str,
    metric: Metric,
    target: u32,
) -> ContractDef {
    ContractDef {
        title,
        hint,
        metric,
        target,
    }
}

#[rustfmt::skip]
pub const GROWTH: &[ContractDef] = &[
    contract("First cabinet", "Place 1 arcade machine", Metric::Machines, 1),
    contract("Line them up", "Place 2 more arcade machines", Metric::Machines, 2),
    contract("Snack corner", "Place 1 food or drink item", Metric::FoodItems, 1),
    contract("Tune it up", "Buy 1 machine level", Metric::MachineLevels, 1),
    contract("Add some flair", "Place 2 decor items", Metric::DecorItems, 2),
    contract("Break a wall", "Build 12 more floor tiles", Metric::FloorTiles, 12),
    contract("New arrivals", "Place 2 more arcade machines", Metric::Machines, 2),
    contract("Tune the row", "Buy 3 machine levels", Metric::MachineLevels, 3),
    contract("Bigger floor", "Build 24 more floor tiles", Metric::FloorTiles, 24),
    contract("Fill the hall", "Place 3 more arcade machines", Metric::Machines, 3),
    contract("Workshop", "Buy 6 machine levels", Metric::MachineLevels, 6),
    contract("Maxed out", "Raise 1 more machine to level 5", Metric::MaxedMachines, 1),
    contract("Arcade row", "Place 5 more arcade machines", Metric::Machines, 5),
    contract("Grand hall", "Build 32 more floor tiles", Metric::FloorTiles, 32),
    contract("Showpieces", "Raise 3 more machines to level 5", Metric::MaxedMachines, 3),
];

#[rustfmt::skip]
pub const MASTERY: &[ContractDef] = &[
    contract("Combo hunter", "Get 1 more combo active", Metric::ActiveCombos, 1),
    contract("Fever pitch", "Fill the Hype meter and start a Fever", Metric::Fevers, 1),
    contract("Jackpot!", "Hit 1 jackpot", Metric::Jackpots, 1),
    contract("Quick hands", "Collect 1 jackpot before it pays by itself", Metric::EarlyPops, 1),
    contract("Team up", "Get 15 paid plays on machines in combos", Metric::ComboPlays, 15),
    contract("Encore", "Start 2 Fevers", Metric::Fevers, 2),
    contract("Hot streak", "Hit 5 jackpots", Metric::Jackpots, 5),
    contract("Fast fingers", "Collect 3 jackpots before they pay by themselves", Metric::EarlyPops, 3),
    contract("Red carpet", "Serve 1 VIP guest", Metric::Vips, 1),
    contract("Fever streak", "Start 4 Fevers", Metric::Fevers, 4),
    contract("Lucky streak", "Hit 15 jackpots", Metric::Jackpots, 15),
    contract("Combo crowd", "Get 120 paid plays on machines in combos", Metric::ComboPlays, 120),
    contract("VIP lounge", "Serve 2 VIP guests", Metric::Vips, 2),
    contract("Golden hands", "Collect 8 jackpots before they pay by themselves", Metric::EarlyPops, 8),
    contract("Fever dream", "Start 6 Fevers", Metric::Fevers, 6),
];

#[rustfmt::skip]
pub const OPERATIONS: &[ContractDef] = &[
    contract("First regulars", "Serve 5 guests", Metric::Served, 5),
    contract("Till's ringing", "Take $500 from guests", Metric::Takings, 500),
    contract("Good first impression", "End 1 minute at 60% happiness or more", Metric::HappyMinutes(60), 1),
    contract("Hire help", "Hire 1 staff member", Metric::Staff, 1),
    contract("Steady trade", "Take $2,500 from guests", Metric::Takings, 2500),
    contract("Prize time", "Redeem 60 tickets at a prize counter", Metric::Tickets, 60),
    contract("Popular hangout", "Serve 80 guests", Metric::Served, 80),
    contract("In the black", "End 2 minutes with $600 or more of net income", Metric::ProfitMinutes(600), 2),
    contract("Second pair of hands", "Hire 1 more staff member", Metric::Staff, 1),
    contract("Big week", "Take $20,000 from guests", Metric::Takings, 20_000),
    contract("Good vibes", "End 3 minutes at 85% happiness or more", Metric::HappyMinutes(85), 3),
    contract("Ticket tycoon", "Redeem 600 tickets", Metric::Tickets, 600),
    contract("Crowd favorite", "Serve 400 guests", Metric::Served, 400),
    contract("Money machine", "End 3 minutes with $3,000 or more of net income", Metric::ProfitMinutes(3000), 3),
    contract("Franchise ready", "Take $60,000 from guests", Metric::Takings, 60_000),
];

/// The contracts of each lane, in order.
pub const TABLE: [&[ContractDef]; LANES] = [GROWTH, MASTERY, OPERATIONS];

/// The contracts of one lane.
pub const PER_LANE: u32 = GROWTH.len() as u32;

/// The state of one lane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Contract {
    /// The place of the lane's active contract in its list. Past the list, the lane is done.
    pub rank: u32,
    /// What the contract's metric read when the contract became active.
    pub baseline: i64,
    /// The whole minutes counted so far, for a contract that counts minutes.
    pub banked: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct Board {
    /// One contract for each lane.
    pub lanes: Vec<Contract>,
    /// The baselines are not taken yet. A save from before the board has ranks and no
    /// baselines; the next tick takes them, after the layout's combos are known.
    pub unsettled: bool,
}

impl Board {
    /// The board of an empty arcade: the first contract of each lane, with nothing counted.
    pub fn fresh() -> Self {
        Self {
            lanes: vec![Contract::default(); LANES],
            unsettled: false,
        }
    }

    /// The board with these ranks and no baselines yet.
    pub fn at_ranks(ranks: &[u32]) -> Self {
        let lanes = (0..LANES)
            .map(|lane| Contract {
                rank: ranks.get(lane).copied().unwrap_or(0).min(PER_LANE),
                ..Contract::default()
            })
            .collect();
        Self {
            lanes,
            unsettled: true,
        }
    }

    pub fn lane(&self, lane: usize) -> Contract {
        self.lanes.get(lane).copied().unwrap_or_default()
    }

    /// The contracts claimed so far, over all lanes.
    pub fn claimed(&self) -> u32 {
        (0..LANES)
            .map(|lane| self.lane(lane).rank.min(PER_LANE))
            .sum()
    }

    /// The chapter that is not complete yet, from 0. It is the number of chapters when every
    /// contract is claimed.
    pub fn chapter(&self) -> u32 {
        (0..LANES)
            .map(|lane| self.lane(lane).rank.min(PER_LANE) / PER_CHAPTER)
            .min()
            .unwrap_or(0)
    }
}

/// What a claim paid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reward {
    pub cash: i64,
    pub xp: f32,
    pub tokens: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct GoalHud {
    /// The number of the lane's contract from 1, and how many the lane has.
    pub step: u32,
    pub total: u32,
    pub title: String,
    pub hint: String,
    pub progress: u32,
    pub target: u32,
    /// What a claim pays now. It holds the chapter's bonus when the claim completes the chapter.
    pub reward_cash: i64,
    pub reward_tokens: u32,
    /// The chapter's number from 1, and its name.
    pub chapter: u32,
    pub chapter_name: String,
    pub ready: bool,
    pub done: bool,
    pub lane: u32,
    pub lane_name: String,
    pub reward_xp: u32,
}

/// The whole board for the HUD.
#[derive(Clone, Debug, Default, PartialEq, Data)]
pub struct BoardHud {
    /// The number of the chapter in progress from 1, and its name.
    pub chapter: u32,
    pub chapter_name: String,
    /// The contracts of that chapter that are claimed, and how many it has.
    pub chapter_done: u32,
    pub chapter_total: u32,
    /// What the chapter pays when its last contract is claimed.
    pub bonus_cash: i64,
    pub bonus_tokens: u32,
    /// The lanes with a contract that can be claimed.
    pub ready: u32,
    pub lanes: Vec<GoalHud>,
}

pub fn def(lane: usize, rank: u32) -> Option<&'static ContractDef> {
    TABLE.get(lane)?.get(rank as usize)
}

fn tier(chapter: u32) -> usize {
    (chapter as usize).min(CHAPTERS.len() - 1)
}

/// What a metric reads now.
pub fn measure(arcade: &Arcade, catalog: &Catalog, perks: &Perks, metric: Metric) -> i64 {
    let items = |wanted: Behavior| {
        arcade
            .objects
            .iter()
            .filter_map(|placed| catalog.item(&placed.item))
            .filter(|def| def.behavior() == Some(wanted))
            .count() as i64
    };
    match metric {
        Metric::Machines => items(Behavior::TimedAttraction),
        Metric::FoodItems => items(Behavior::FoodService),
        Metric::DecorItems => items(Behavior::Decoration),
        Metric::FloorTiles => arcade.plot.floor_count() as i64,
        Metric::MachineLevels => arcade
            .objects
            .iter()
            .map(|placed| i64::from(placed.level.clamp(1, MAX_LEVEL)) - 1)
            .sum(),
        Metric::MaxedMachines => arcade
            .objects
            .iter()
            .filter(|placed| placed.level >= MAX_LEVEL)
            .count() as i64,
        Metric::Staff => arcade
            .perks
            .iter()
            .filter(|owned| perks.get(&owned.id).is_some_and(|def| def.kind == "staff"))
            .map(|owned| i64::from(owned.level))
            .sum(),
        Metric::ActiveCombos => {
            let mut ids: Vec<&str> = arcade
                .combos
                .active
                .iter()
                .map(|combo| combo.id.as_str())
                .collect();
            ids.sort_unstable();
            ids.dedup();
            ids.len() as i64
        }
        Metric::Takings => arcade.ledger.lifetime_takings,
        Metric::Served => i64::from(arcade.crowd.served),
        Metric::Tickets => i64::from(arcade.tickets_redeemed),
        Metric::Fevers => i64::from(arcade.hype.fevers_triggered),
        Metric::Jackpots => i64::from(arcade.jackpots),
        Metric::EarlyPops => i64::from(arcade.early_pops),
        Metric::Vips => i64::from(arcade.vips_served),
        Metric::ComboPlays => i64::from(arcade.combo_plays),
        Metric::HappyMinutes(_) | Metric::ProfitMinutes(_) => 0,
    }
}

/// A lane's progress and target. `None` when the lane has no contract left.
pub fn progress(
    arcade: &Arcade,
    catalog: &Catalog,
    perks: &Perks,
    lane: usize,
) -> Option<(u32, u32)> {
    let state = arcade.board.lane(lane);
    let def = def(lane, state.rank)?;
    let done = if arcade.board.unsettled {
        0
    } else if def.metric.banks_minutes() {
        i64::from(state.banked)
    } else {
        measure(arcade, catalog, perks, def.metric) - state.baseline
    };
    Some((done.clamp(0, i64::from(def.target)) as u32, def.target))
}

/// Starts a lane's present contract from what the arcade reads now.
pub fn activate(arcade: &mut Arcade, catalog: &Catalog, perks: &Perks, lane: usize) {
    if arcade.board.lanes.len() < LANES {
        arcade.board.lanes.resize(LANES, Contract::default());
    }
    let rank = arcade.board.lane(lane).rank;
    let baseline = def(lane, rank).map_or(0, |def| measure(arcade, catalog, perks, def.metric));
    if let Some(state) = arcade.board.lanes.get_mut(lane) {
        *state = Contract {
            rank,
            baseline,
            banked: 0,
        };
    }
}

/// Starts every lane's present contract from what the arcade reads now.
pub fn activate_all(arcade: &mut Arcade, catalog: &Catalog, perks: &Perks) {
    for lane in 0..LANES {
        activate(arcade, catalog, perks, lane);
    }
    arcade.board.unsettled = false;
}

/// A venue built from a blueprint can already be at the physical limit
/// when a contract starts. Let it qualify at the next minute boundary.
/// A claim alone still cannot finish the next contract.
pub(crate) fn respect_capacity(arcade: &mut Arcade, max_items: u32, perks: &Perks, combos: usize) {
    for (lane, state) in arcade.board.lanes.iter_mut().enumerate() {
        let Some(goal) = def(lane, state.rank) else { continue };
        let limit = match goal.metric {
            Metric::FloorTiles => i64::from(Arcade::PLOT_SIZE).pow(2),
            Metric::Machines | Metric::FoodItems | Metric::DecorItems | Metric::MaxedMachines => i64::from(max_items),
            Metric::MachineLevels => i64::from(max_items) * i64::from(MAX_LEVEL - 1),
            Metric::Staff => perks.perks.iter().filter(|p| p.kind == "staff")
                .map(|p| i64::from(p.max_level)).sum(),
            Metric::ActiveCombos => combos as i64,
            _ => continue,
        };
        state.baseline = state.baseline.min((limit - i64::from(goal.target)).max(0));
    }
}

/// A whole minute closed with this net income. A contract that counts minutes counts it.
pub fn on_minute(arcade: &mut Arcade, net: i64) {
    if arcade.board.unsettled {
        return;
    }
    let happy = arcade.crowd.satisfaction;
    for lane in 0..arcade.board.lanes.len().min(LANES) {
        let rank = arcade.board.lanes[lane].rank;
        let counts = match def(lane, rank).map(|def| def.metric) {
            Some(Metric::HappyMinutes(at_least)) => happy >= at_least as f32,
            Some(Metric::ProfitMinutes(at_least)) => net >= at_least,
            _ => false,
        };
        if counts {
            let banked = &mut arcade.board.lanes[lane].banked;
            *banked = banked.saturating_add(1);
        }
    }
}

/// What a claim of a lane's present contract pays. The claim that completes a chapter also
/// pays the chapter's bonus.
pub fn reward(board: &Board, lane: usize) -> Reward {
    let rank = board.lane(lane).rank;
    if rank >= PER_LANE {
        return Reward::default();
    }
    let chapter = rank / PER_CHAPTER;
    let mut reward = Reward {
        cash: CONTRACT_CASH[tier(chapter)],
        xp: CONTRACT_XP[tier(chapter)],
        tokens: u32::from(lane == TOKEN_LANE),
    };
    let last_of_chapter = (rank + 1) % PER_CHAPTER == 0;
    let others_past = (0..LANES)
        .filter(|other| *other != lane)
        .all(|other| board.lane(other).rank / PER_CHAPTER > chapter);
    if last_of_chapter && others_past {
        reward.cash += CHAPTER_CASH[tier(chapter)];
        reward.xp += CHAPTER_XP[tier(chapter)];
        reward.tokens += CHAPTER_TOKENS;
    }
    reward
}

/// Pays a lane's contract and starts the next one of the lane. A lane that is not complete is
/// refused, and nothing changes.
pub fn claim(
    arcade: &mut Arcade,
    catalog: &Catalog,
    perks: &Perks,
    lane: usize,
) -> Result<Reward, Refusal> {
    if lane >= LANES {
        return Err(Refusal::GoalNotReady);
    }
    let (done, target) = progress(arcade, catalog, perks, lane).ok_or(Refusal::AllGoalsDone)?;
    if done < target {
        return Err(Refusal::GoalNotReady);
    }
    let paid = reward(&arcade.board, lane);
    arcade.credit_cash(LedgerReason::Goal, paid.cash);
    arcade.credit_tokens(LedgerReason::Goal, paid.tokens);
    arcade.xp += paid.xp;
    if let Some(state) = arcade.board.lanes.get_mut(lane) {
        state.rank += 1;
    }
    activate(arcade, catalog, perks, lane);
    Ok(paid)
}

/// The lane that the HUD shows first: the first lane that can be claimed, else the lane that
/// is nearest to its target. A lane without a contract comes last.
pub fn featured(arcade: &Arcade, catalog: &Catalog, perks: &Perks) -> usize {
    let lanes: Vec<(usize, u32, u32)> = (0..LANES)
        .filter_map(|lane| {
            let (done, target) = progress(arcade, catalog, perks, lane)?;
            Some((lane, done, target.max(1)))
        })
        .collect();
    if let Some((lane, _, _)) = lanes.iter().find(|(_, done, target)| done >= target) {
        return *lane;
    }
    let mut best: Option<(usize, u32, u32)> = None;
    for (lane, done, target) in lanes {
        // done / target > best_done / best_target, without a division.
        let nearer = best.is_none_or(|(_, best_done, best_target)| {
            u64::from(done) * u64::from(best_target) > u64::from(best_done) * u64::from(target)
        });
        if nearer {
            best = Some((lane, done, target));
        }
    }
    best.map_or(0, |(lane, _, _)| lane)
}

/// One lane for the HUD.
pub fn lane_hud(arcade: &Arcade, catalog: &Catalog, perks: &Perks, lane: usize) -> GoalHud {
    let state = arcade.board.lane(lane);
    let lane_name = LANE_NAMES.get(lane).copied().unwrap_or_default().to_owned();
    let chapter = tier(state.rank.min(PER_LANE) / PER_CHAPTER);
    let Some(def) = def(lane, state.rank) else {
        return GoalHud {
            step: PER_LANE,
            total: PER_LANE,
            title: "All contracts complete".into(),
            hint: "Keep growing your arcade empire".into(),
            progress: PER_LANE,
            target: PER_LANE,
            chapter: chapter as u32 + 1,
            chapter_name: CHAPTERS[chapter].into(),
            done: true,
            lane: lane as u32,
            lane_name,
            ..GoalHud::default()
        };
    };
    let (progress, target) = progress(arcade, catalog, perks, lane).unwrap_or((0, def.target));
    let pays = reward(&arcade.board, lane);
    GoalHud {
        step: state.rank + 1,
        total: PER_LANE,
        title: def.title.into(),
        hint: def.hint.into(),
        progress,
        target,
        reward_cash: pays.cash,
        reward_tokens: pays.tokens,
        chapter: chapter as u32 + 1,
        chapter_name: CHAPTERS[chapter].into(),
        ready: progress >= target,
        done: false,
        lane: lane as u32,
        lane_name,
        reward_xp: pays.xp.round() as u32,
    }
}

/// The featured contract. It is `done` only when every lane is done.
pub fn current(arcade: &Arcade, catalog: &Catalog, perks: &Perks) -> GoalHud {
    lane_hud(arcade, catalog, perks, featured(arcade, catalog, perks))
}

pub fn board_hud(arcade: &Arcade, catalog: &Catalog, perks: &Perks) -> BoardHud {
    let lanes: Vec<GoalHud> = (0..LANES)
        .map(|lane| lane_hud(arcade, catalog, perks, lane))
        .collect();
    let chapters = CHAPTERS.len() as u32;
    let chapter = arcade.board.chapter();
    let shown = tier(chapter);
    let chapter_done = if chapter >= chapters {
        CHAPTER_CONTRACTS
    } else {
        (0..LANES)
            .map(|lane| {
                let rank = arcade.board.lane(lane).rank;
                rank.saturating_sub(chapter * PER_CHAPTER).min(PER_CHAPTER)
            })
            .sum()
    };
    let open = chapter < chapters;
    BoardHud {
        chapter: shown as u32 + 1,
        chapter_name: CHAPTERS[shown].into(),
        chapter_done,
        chapter_total: CHAPTER_CONTRACTS,
        bonus_cash: if open { CHAPTER_CASH[shown] } else { 0 },
        bonus_tokens: if open { CHAPTER_TOKENS } else { 0 },
        ready: lanes.iter().filter(|lane| lane.ready).count() as u32,
        lanes,
    }
}
