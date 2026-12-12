//! The contract board: three lanes, baselines taken at activation, and claims that never cascade.
mod common;

use arcade_empire_logic::build::{Command, Refusal};
use arcade_empire_logic::crowd::Pop;
use arcade_empire_logic::goals::{
    self, Board, Contract, Metric, CHAPTERS, CHAPTER_CASH, CHAPTER_TOKENS, CHAPTER_XP,
    CONTRACT_CASH, CONTRACT_XP, LANES, PER_CHAPTER, PER_LANE, TABLE,
};
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::perks::Owned;
use arcade_empire_logic::scene::{Effects, PopupSprite};
use arcade_empire_logic::sim::Clock;
use arcade_empire_logic::Arcade;
use common::{post, published_number, start, tap_tile, Lcg, Rules};

const HZ: u32 = 60;
const GROWTH: usize = 0;
const MASTERY: usize = 1;
const OPERATIONS: usize = 2;

struct Game {
    arcade: Arcade,
    rules: Rules,
    tick: u64,
}

impl Game {
    fn new() -> Self {
        let rules = common::rules();
        Self {
            arcade: Arcade::starter(&rules.tuning),
            rules,
            tick: 0,
        }
    }

    /// A game with money for everything and nobody on the street.
    fn rich() -> Self {
        let mut game = Self::new();
        game.arcade.cash = 10_000_000;
        game.arcade.level = game.rules.tuning.max_level;
        game.rules.tuning.arrivals_per_appeal = 0.0;
        game
    }

    fn place(&mut self, item: &str, dx: i32, dy: i32) -> u32 {
        let at = Arcade::START_ROOM.0.offset(dx, dy);
        let place = Command::Place {
            item: item.into(),
            at,
            rotation: Rotation::new(0),
        };
        self.arcade
            .apply(&self.rules.catalog, &self.rules.tuning, place)
            .unwrap_or_else(|refusal| panic!("{item} at {at:?}: {refusal:?}"));
        self.arcade.objects.last_id()
    }

    fn apply(&mut self, command: Command) -> Result<(), Refusal> {
        self.arcade.apply(&self.rules.catalog, &self.rules.tuning, command)
    }

    fn order(&mut self, order: Order) -> Result<(), Refusal> {
        let rules = &self.rules;
        self.arcade.manage(&rules.catalog, &rules.tuning, &rules.perks, order)
    }

    fn claim(&mut self, lane: usize) -> Result<(), Refusal> {
        self.order(Order::ClaimGoal { lane: lane as u32 })
    }

    fn progress(&self, lane: usize) -> (u32, u32) {
        let rules = &self.rules;
        goals::progress(&self.arcade, &rules.catalog, &rules.perks, lane).unwrap()
    }

    fn tick(&mut self) {
        self.tick += 1;
        let rules = &self.rules;
        let clock = Clock {
            tick: self.tick,
            hz: HZ,
        };
        let mut dice = Lcg(self.tick);
        self.arcade.step(
            &rules.catalog,
            &rules.tuning,
            &rules.perks,
            &rules.combos,
            clock,
            &mut dice,
        );
    }

    fn minute(&mut self) {
        for _ in 0..60 * HZ {
            self.tick();
        }
    }

    /// Puts a lane on a contract and starts the contract now.
    fn jump(&mut self, lane: usize, rank: u32) {
        self.arcade.board.lanes[lane].rank = rank;
        let rules = &self.rules;
        goals::activate(&mut self.arcade, &rules.catalog, &rules.perks, lane);
    }
}

#[test]
fn the_board_has_three_lanes_of_fifteen_contracts_in_five_chapters() {
    assert_eq!((LANES, PER_CHAPTER, PER_LANE), (3, 3, 15));
    assert_eq!(CHAPTERS.len() as u32 * PER_CHAPTER, PER_LANE);
    for lane in TABLE {
        assert_eq!(lane.len() as u32, PER_LANE);
        for def in lane {
            assert!(def.target >= 1 && !def.title.is_empty() && !def.hint.is_empty());
        }
    }
    // What the whole board pays: $40,640, 1,307 experience and 40 Golden Tokens.
    let contracts = (LANES as i64) * i64::from(PER_CHAPTER);
    let cash: i64 = CONTRACT_CASH.iter().map(|cash| cash * contracts).sum::<i64>()
        + CHAPTER_CASH.iter().sum::<i64>();
    let xp: f32 = CONTRACT_XP.iter().map(|xp| xp * contracts as f32).sum::<f32>()
        + CHAPTER_XP.iter().sum::<f32>();
    let tokens = PER_LANE + CHAPTER_TOKENS * CHAPTERS.len() as u32;
    assert_eq!((cash, xp, tokens), (40_640, 1307.0, 40));
    // Only the first Mastery contract asks for a combo: a second one stalled the lane.
    let combo_contracts = TABLE
        .iter()
        .flat_map(|lane| lane.iter())
        .filter(|def| def.metric == Metric::ActiveCombos)
        .count();
    assert_eq!(combo_contracts, 1);
}

#[test]
fn a_new_arcade_has_no_progress_in_any_lane_and_a_claim_is_refused() {
    let mut game = Game::new();
    assert_eq!(game.arcade.board, Board::fresh());
    let mut activated = Arcade::starter(&game.rules.tuning);
    goals::activate_all(&mut activated, &game.rules.catalog, &game.rules.perks);
    assert_eq!(activated.board, game.arcade.board, "the fresh board is the activated board");
    let before = (game.arcade.cash, game.arcade.xp, game.arcade.board.clone(), game.arcade.dirty);
    for lane in 0..LANES {
        assert_eq!(game.progress(lane).0, 0);
        assert_eq!(game.claim(lane), Err(Refusal::GoalNotReady));
    }
    assert_eq!(game.claim(3), Err(Refusal::GoalNotReady), "there is no lane 3");
    let after = (game.arcade.cash, game.arcade.xp, game.arcade.board.clone(), game.arcade.dirty);
    assert_eq!(before, after, "a refused claim changes nothing");
    let goal = goals::current(&game.arcade, &game.rules.catalog, &game.rules.perks);
    assert_eq!((goal.lane, goal.lane_name.as_str(), goal.step, goal.total), (0, "Growth", 1, 15));
    assert_eq!((goal.title.as_str(), goal.hint.as_str()), ("First cabinet", "Place 1 arcade machine"));
    assert!(!goal.ready && !goal.done);
}

#[test]
fn a_claim_pays_the_contract_and_starts_the_next_one_from_nothing() {
    let mut game = Game::new();
    game.place("cabinet_retro", 0, 0);
    assert_eq!(game.progress(GROWTH), (1, 1));
    let goal = goals::current(&game.arcade, &game.rules.catalog, &game.rules.perks);
    assert!(goal.ready);
    assert_eq!((goal.reward_cash, goal.reward_xp, goal.reward_tokens), (60, 5, 0));
    let (cash, xp, tokens) = (game.arcade.cash, game.arcade.xp, game.arcade.golden_tokens);
    let others = (game.arcade.board.lane(MASTERY), game.arcade.board.lane(OPERATIONS));
    game.claim(GROWTH).unwrap();
    assert_eq!(game.arcade.cash, cash + 60);
    assert_eq!(game.arcade.xp, xp + 5.0);
    assert_eq!(game.arcade.golden_tokens, tokens, "only a Mastery contract pays a token");
    assert_eq!(
        game.arcade.board.lane(GROWTH),
        Contract {
            rank: 1,
            baseline: 1,
            banked: 0
        }
    );
    assert_eq!(
        (game.arcade.board.lane(MASTERY), game.arcade.board.lane(OPERATIONS)),
        others,
        "a claim leaves the other lanes alone"
    );
    // The next contract asks for 2 more machines. The one that stands does not count.
    assert_eq!(game.progress(GROWTH), (0, 2));
    assert_eq!(game.claim(GROWTH), Err(Refusal::GoalNotReady));
    game.place("cabinet_retro", 1, 0);
    assert_eq!(game.progress(GROWTH), (1, 2));
}

#[test]
fn no_contract_is_complete_when_it_becomes_active_whatever_the_arcade_did_before() {
    // An arcade that is far ahead of the board in everything that a contract counts.
    let mut game = Game::rich();
    let mut dx = 0;
    for item in ["cabinet_retro", "cabinet_retro", "cabinet_retro", "vending_soda", "plant_palm"] {
        let id = game.place(item, dx, 0);
        dx += 1;
        while game.order(Order::UpgradeMachine { id }).is_ok() {}
    }
    game.arcade.perks = vec![Owned {
        id: "host".into(),
        level: 3,
    }];
    game.arcade.crowd.served = 5_000;
    game.arcade.crowd.satisfaction = 99.0;
    game.arcade.ledger.lifetime_takings = 900_000;
    game.arcade.tickets_redeemed = 50_000;
    game.arcade.hype.fevers_triggered = 99;
    game.arcade.jackpots = 500;
    game.arcade.early_pops = 300;
    game.arcade.vips_served = 40;
    game.arcade.combo_plays = 700;
    game.tick();
    assert!(!game.arcade.combos.active.is_empty(), "the retro row is active");
    for lane in 0..LANES {
        for rank in 0..PER_LANE {
            game.jump(lane, rank);
            let (done, target) = game.progress(lane);
            assert_eq!(done, 0, "lane {lane} contract {rank} had progress when it became active");
            assert!(done < target);
            assert_eq!(game.claim(lane), Err(Refusal::GoalNotReady));
        }
    }
    // A minute that closes later does not complete a contract that counts several minutes.
    game.jump(OPERATIONS, 10);
    game.minute();
    assert_eq!(game.progress(OPERATIONS), (1, 3), "one happy minute of three");
}

#[test]
fn selling_or_undoing_lowers_a_contract_that_counts_what_stands() {
    let mut game = Game::rich();
    game.jump(GROWTH, 1);
    let first = game.place("cabinet_retro", 0, 0);
    game.place("cabinet_retro", 1, 0);
    assert_eq!(game.progress(GROWTH), (2, 2));
    game.apply(Command::Undo).unwrap();
    assert_eq!(game.progress(GROWTH), (1, 2), "the undone machine does not count");
    game.apply(Command::Sell { id: first }).unwrap();
    assert_eq!(game.progress(GROWTH), (0, 2));
    assert_eq!(game.claim(GROWTH), Err(Refusal::GoalNotReady));
    // A total never falls: served guests stay served.
    game.arcade.crowd.served = 5;
    assert_eq!(game.progress(OPERATIONS), (5, 5));
    game.apply(Command::Undo).unwrap();
    assert_eq!(game.progress(OPERATIONS), (5, 5));
}

#[test]
fn a_claim_clears_the_undo_history_so_the_counted_purchase_stays_paid() {
    let mut game = Game::new();
    game.place("cabinet_retro", 0, 0);
    assert_eq!(game.arcade.undo.len(), 1);
    game.claim(GROWTH).unwrap();
    assert!(game.arcade.undo.is_empty());
    assert_eq!(game.apply(Command::Undo), Err(Refusal::NothingToUndo));
    assert_eq!(game.arcade.objects.len(), 1);
}

#[test]
fn the_claim_that_completes_a_chapter_also_pays_the_chapter() {
    let mut game = Game::rich();
    // Growth and Mastery are in chapter 2. Operations is on the last contract of chapter 1.
    game.jump(GROWTH, 3);
    game.jump(MASTERY, 4);
    game.jump(OPERATIONS, 2);
    let rules = &game.rules;
    let board = goals::board_hud(&game.arcade, &rules.catalog, &rules.perks);
    assert_eq!((board.chapter, board.chapter_name.as_str()), (1, "Opening Night"));
    assert_eq!((board.chapter_done, board.chapter_total), (8, 9));
    assert_eq!((board.bonus_cash, board.bonus_tokens, board.ready), (150, 5, 0));
    assert_eq!(board.lanes.len(), 3);
    assert_eq!(board.lanes[OPERATIONS].title, "Good first impression");
    assert_eq!(
        (board.lanes[OPERATIONS].reward_cash, board.lanes[OPERATIONS].reward_xp, board.lanes[OPERATIONS].reward_tokens),
        (60 + 150, 5 + 15, 5),
        "the lane shows what its claim pays with the chapter"
    );
    assert_eq!(
        (board.lanes[MASTERY].reward_cash, board.lanes[MASTERY].reward_tokens, board.lanes[MASTERY].chapter),
        (150, 1, 2)
    );
    game.arcade.crowd.satisfaction = 80.0;
    game.minute();
    assert_eq!(game.progress(OPERATIONS), (1, 1));
    let (cash, xp, tokens) = (game.arcade.cash, game.arcade.xp, game.arcade.golden_tokens);
    game.claim(OPERATIONS).unwrap();
    assert_eq!(game.arcade.cash - cash, 60 + 150);
    assert_eq!(game.arcade.xp - xp, 5.0 + 15.0);
    assert_eq!(game.arcade.golden_tokens - tokens, 5);
    let rules = &game.rules;
    let board = goals::board_hud(&game.arcade, &rules.catalog, &rules.perks);
    assert_eq!((board.chapter, board.chapter_name.as_str()), (2, "Regulars"));
    assert_eq!((board.chapter_done, board.bonus_cash), (1, 400));
    // A lane that is ahead of the chapter gets no bonus for it.
    game.jump(GROWTH, 5);
    assert_eq!(goals::reward(&game.arcade.board, GROWTH).cash, 150);
}

#[test]
fn a_mastery_contract_pays_a_golden_token() {
    let mut game = Game::rich();
    game.jump(MASTERY, 2);
    game.arcade.jackpots += 1;
    let tokens = game.arcade.golden_tokens;
    game.claim(MASTERY).unwrap();
    assert_eq!(game.arcade.golden_tokens, tokens + 1);
    assert_eq!(game.arcade.board.lane(MASTERY).rank, 3);
}

#[test]
fn minutes_count_only_when_they_close_after_the_contract_became_active() {
    let mut game = Game::rich();
    game.arcade.crowd.satisfaction = 90.0;
    game.minute();
    game.minute();
    // Two happy minutes have passed. The contract starts now and has none of them.
    game.jump(OPERATIONS, 2);
    assert_eq!(game.progress(OPERATIONS), (0, 1));
    game.minute();
    assert_eq!(game.progress(OPERATIONS), (1, 1));
    // A minute below the mark does not count.
    game.jump(OPERATIONS, 10);
    game.arcade.crowd.satisfaction = 84.0;
    game.minute();
    assert_eq!(game.progress(OPERATIONS), (0, 3));
    game.arcade.crowd.satisfaction = 85.0;
    game.minute();
    assert_eq!(game.progress(OPERATIONS), (1, 3));
    // A profit contract reads the minute's takings less upkeep and wages.
    game.jump(OPERATIONS, 7);
    goals::on_minute(&mut game.arcade, 599);
    assert_eq!(game.progress(OPERATIONS), (0, 2));
    goals::on_minute(&mut game.arcade, 600);
    goals::on_minute(&mut game.arcade, 9_000);
    assert_eq!(game.progress(OPERATIONS), (2, 2));
    // A lane on another kind of contract counts no minutes.
    assert_eq!(game.arcade.board.lane(GROWTH).banked, 0);
}

#[test]
fn takings_count_what_guests_pay_and_not_a_goal_reward_a_tip_or_a_jackpot() {
    use arcade_empire_logic::ledger::LedgerReason;
    let mut game = Game::rich();
    game.jump(OPERATIONS, 1);
    game.arcade.credit_cash(LedgerReason::Goal, 10_000);
    game.arcade.credit_cash(LedgerReason::Tip, 10_000);
    game.arcade.credit_cash(LedgerReason::Jackpot, 10_000);
    assert_eq!(game.progress(OPERATIONS), (0, 500));
    game.arcade.credit_cash(LedgerReason::Play, 200);
    game.arcade.credit_cash(LedgerReason::Food, 100);
    game.arcade.credit_cash(LedgerReason::Prize, 150);
    assert_eq!(game.progress(OPERATIONS), (450, 500));
    assert_eq!(game.arcade.ledger.lifetime_takings, 450);
    assert_eq!(game.arcade.ledger.lifetime_earned, 30_450);
}

#[test]
fn mastery_rewards_combo_plays_only_after_the_contract_starts() {
    let mut game = Game::rich();
    let id = game.place("cabinet_retro", 0, 0);
    game.jump(MASTERY, 3);
    game.arcade.pops.push(Pop {
        id: 1,
        object: id,
        tile: Tile::new(0, 0),
        amount: 60,
        until_tick: 10_000,
    });
    game.order(Order::CollectPop { id: 1 }).unwrap();
    assert_eq!(game.arcade.early_pops, 1);
    assert_eq!(game.progress(MASTERY), (1, 1));
    game.claim(MASTERY).unwrap();
    assert_eq!(game.progress(MASTERY), (0, 15));
    game.place("cabinet_retro", 1, 0);
    game.place("cabinet_retro", 2, 0);
    game.rules.tuning.arrivals_per_appeal = common::tuning().arrivals_per_appeal;
    for _ in 0..3 {
        game.minute();
    }
    assert_eq!(game.progress(MASTERY), (15, 15));
    game.claim(MASTERY).unwrap();
    game.jump(MASTERY, 11);
    assert_eq!(game.progress(MASTERY), (0, 120));
    let previous = game.arcade.combo_plays;
    game.minute();
    let plays = game.arcade.combo_plays - previous;
    assert!(plays > 0);
    assert_eq!(game.progress(MASTERY), (plays, 120));
}

#[test]
fn the_featured_contract_is_the_first_ready_lane_else_the_nearest_to_its_target() {
    let mut game = Game::rich();
    let rules = &game.rules;
    assert_eq!(goals::featured(&game.arcade, &rules.catalog, &rules.perks), GROWTH);
    game.arcade.crowd.served = 3;
    let rules = &game.rules;
    assert_eq!(
        goals::featured(&game.arcade, &rules.catalog, &rules.perks),
        OPERATIONS,
        "3 of 5 guests is the most progress"
    );
    game.jump(MASTERY, 1);
    game.arcade.hype.fevers_triggered += 1;
    let rules = &game.rules;
    assert_eq!(goals::featured(&game.arcade, &rules.catalog, &rules.perks), MASTERY);
    let goal = goals::current(&game.arcade, &rules.catalog, &rules.perks);
    assert_eq!((goal.lane, goal.lane_name.as_str(), goal.title.as_str()), (1, "Mastery", "Fever pitch"));
    assert!(goal.ready);
    let board = goals::board_hud(&game.arcade, &rules.catalog, &rules.perks);
    assert_eq!(board.ready, 1);
}

#[test]
fn a_finished_lane_is_done_and_refuses_a_claim_and_a_finished_board_shows_it() {
    let mut game = Game::rich();
    game.jump(GROWTH, PER_LANE);
    assert_eq!(game.claim(GROWTH), Err(Refusal::AllGoalsDone));
    let rules = &game.rules;
    let lane = goals::lane_hud(&game.arcade, &rules.catalog, &rules.perks, GROWTH);
    assert!(lane.done && !lane.ready);
    assert_eq!((lane.step, lane.total, lane.reward_cash), (15, 15, 0));
    let goal = goals::current(&game.arcade, &rules.catalog, &rules.perks);
    assert!(!goal.done, "the other lanes still have contracts");
    assert_ne!(goal.lane, 0);
    game.jump(MASTERY, PER_LANE);
    game.jump(OPERATIONS, PER_LANE);
    let rules = &game.rules;
    let goal = goals::current(&game.arcade, &rules.catalog, &rules.perks);
    assert!(goal.done && !goal.ready);
    let board = goals::board_hud(&game.arcade, &rules.catalog, &rules.perks);
    assert_eq!((board.chapter, board.chapter_name.as_str()), (5, "Arcade Empire"));
    assert_eq!((board.chapter_done, board.chapter_total, board.bonus_cash, board.ready), (9, 9, 0, 0));
    assert_eq!(game.arcade.board.claimed(), 45);
}

#[test]
fn the_last_claim_of_the_board_pays_the_last_chapter() {
    let mut game = Game::rich();
    game.jump(GROWTH, PER_LANE);
    game.jump(MASTERY, PER_LANE);
    game.jump(OPERATIONS, PER_LANE - 1);
    game.arcade.ledger.lifetime_takings += 60_000;
    let cash = game.arcade.cash;
    game.claim(OPERATIONS).unwrap();
    assert_eq!(game.arcade.cash - cash, 2000 + 5000);
    assert_eq!(game.claim(OPERATIONS), Err(Refusal::AllGoalsDone));
}

#[test]
fn claiming_a_goal_through_the_hud_awards_cash_and_spawns_feedback() {
    let mut game = start();
    let room = Arcade::START_ROOM.0;
    post(&mut game, "tool place cabinet_retro");
    tap_tile(&mut game, room.x, room.y);
    assert!(
        !game.world().resource::<Effects>().drops.is_empty(),
        "placing a machine queues a drop-in bounce"
    );
    let cash_after_place = published_number(&game, "cash");
    post(&mut game, "claim goal");
    assert_eq!(published_number(&game, "cash"), cash_after_place + 60.0);
    assert_eq!(game.world().resource::<Arcade>().board.lane(GROWTH).rank, 1);
    let popups = game.world().query::<&PopupSprite>().iter().count();
    assert!(popups >= 1, "claiming a goal spawns a sparkle popup");
    // A claim names its lane, and a lane that is not ready is refused.
    let cash = published_number(&game, "cash");
    post(&mut game, "claim goal 2");
    assert_eq!(published_number(&game, "cash"), cash);
    assert_eq!(game.world().resource::<Arcade>().board.claimed(), 1);
}

#[test]
fn a_maximum_size_blueprint_can_finish_an_expansion_goal_at_the_next_minute() {
    let mut game = Game::rich();
    let plot = &mut game.arcade.plot;
    for tile in plot.tiles().collect::<Vec<_>>() {
        plot.own(tile);
        plot.set_floor(tile, Some(Arcade::START_FLOOR));
    }
    game.jump(GROWTH, 5);
    assert_eq!(game.progress(GROWTH), (0, 12));
    game.arcade.ledger.minute_ticks = HZ * 60 - 1;
    game.tick();
    assert_eq!(game.progress(GROWTH), (12, 12));
    game.claim(GROWTH).unwrap();
    assert_eq!(game.progress(GROWTH), (0, 2));
}
