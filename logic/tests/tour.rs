mod common;

use arcade_empire_logic::build::{Command, Refusal};
use arcade_empire_logic::catalog::Behavior;
use arcade_empire_logic::crowd::{Activity, Customer};
use arcade_empire_logic::empire::{Portfolio, DISTRICTS};
use arcade_empire_logic::franchise::UNLOCK_EARNED;
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::save;
use arcade_empire_logic::sim::Clock;
use arcade_empire_logic::tour::{Tour, TourHud, ALL, HOUSE, SPOTLIGHT, STAGES};
use arcade_empire_logic::Arcade;
use common::{Loaded, Rules};

struct Run {
    arcade: Arcade,
    rules: Rules,
    tick: u64,
}

impl Run {
    fn new() -> Self {
        let mut rules = common::rules();
        rules.tuning.arrivals_per_appeal = 0.0;
        let mut arcade = Arcade::starter(&rules.tuning);
        arcade.level = rules.tuning.max_level;
        arcade.cash = 100_000;
        Self { arcade, rules, tick: 0 }
    }

    fn hud(&self) -> TourHud {
        self.arcade.tour.hud(self.arcade.location, self.arcade.level)
    }

    fn order(&mut self, order: Order) -> Result<(), Refusal> {
        let r = &self.rules;
        self.arcade.manage(&r.catalog, &r.tuning, &r.perks, order)
    }

    fn refused(&mut self, order: Order, reason: Refusal) {
        let before = save::encode(&self.arcade, 0.);
        assert_eq!(self.order(order), Err(reason));
        assert_eq!(save::encode(&self.arcade, 0.), before);
    }

    fn book(&mut self, route: u32) {
        self.order(Order::BookTour { route }).unwrap();
    }

    fn place(&mut self, item: &str, x: i32) -> u32 {
        let command =
            Command::Place { item: item.into(), at: Tile::new(x, 33), rotation: Rotation::new(0) };
        self.arcade.apply(&self.rules.catalog, &self.rules.tuning, command).unwrap();
        self.arcade.objects.last_id()
    }

    /// Reserve the first slot for one guest. The simulation handles the purchase,
    /// machine bonuses, jackpot roll and tour points.
    fn visit(&mut self, object: u32, tickets: u32, roll: f32) {
        let r = &self.rules;
        let a = &mut self.arcade;
        let placed = a.objects.get(object).unwrap();
        let def = r.catalog.item(&placed.item).unwrap();
        let spot = def.interaction_tiles(placed.at, placed.rotation)[0];
        let uses = placed.uses;
        a.crowd.last_id += 1;
        a.crowd.customers.push(Customer {
            id: a.crowd.last_id,
            x: spot.x as f32 + 0.5,
            y: spot.y as f32 + 0.5,
            activity: Activity::Walking { object, slot: 0 },
            budget: 1_000,
            tickets,
            ..Customer::default()
        });
        self.tick += 1;
        let clock = Clock { tick: self.tick, hz: 10 };
        a.step(&r.catalog, &r.tuning, &r.perks, &r.combos, clock, &mut Loaded(roll));
        assert_eq!(a.objects.get(object).unwrap().uses, uses + 1);
        a.crowd.customers.clear();
    }

    fn play(&mut self, id: u32) {
        self.visit(id, 0, 0.99);
    }

    fn reload(&mut self, away_ms: f64) -> i64 {
        let r = &self.rules;
        let record = save::decode(&save::encode(&self.arcade, 0.)).unwrap();
        self.arcade = save::restore(&record, &r.catalog, &r.perks).unwrap();
        save::welcome_back(&mut self.arcade, &record, away_ms, &r.tuning, &r.perks).earned
    }
}

#[test]
fn every_spotlight_has_a_paid_game_for_sale_at_the_level_it_opens() {
    let r = common::rules();
    for (slot, &(district, _, _)) in DISTRICTS.iter().enumerate() {
        let mut previous = 1;
        for stage in 0..STAGES {
            let tour = Tour { stage, ..Tour::default() };
            let hud = tour.hud(slot as u32, r.tuning.max_level);
            assert!(hud.open && hud.level >= previous, "{district} stage {stage}");
            assert!(!tour.hud(slot as u32, hud.level - 1).open);
            assert!(hud.spotlight_target > 0 && hud.house_target > 0 && hud.tokens > 0);
            assert!(
                r.catalog.items.iter().any(|item| {
                    item.behavior() == Some(Behavior::TimedAttraction)
                        && item.revenue_per_use > 0
                        && item.unlock_level <= hud.level
                        && item.answers(&hud.focus)
                }),
                "{district} stage {stage} needs {} at LV {}",
                hud.focus,
                hud.level
            );
            previous = hud.level;
        }
    }
}

#[test]
fn only_paid_games_score_and_switching_keeps_both_scores_even_after_time_away() {
    let mut run = Run::new();
    let retro = run.place("cabinet_retro", 21);
    let claw = run.place("claw_plush", 24);
    let soda = run.place("vending_soda", 25);
    let bench = run.place("bench", 26);
    run.play(retro);
    assert_eq!(run.arcade.tour, Tour::default());

    run.book(SPOTLIGHT);
    run.play(claw);
    assert_eq!(run.hud().points, 0);
    run.play(retro);
    let single = run.hud().points;
    assert!(single > 0);
    run.place("cabinet_retro", 22);
    run.place("cabinet_retro", 23);
    run.play(retro);
    assert!(run.arcade.combos.is_active("retro_row"));
    let spotlight = run.hud().points;
    assert!(spotlight - single > single, "Retro Row improves the opening act");

    run.book(HOUSE);
    run.play(bench);
    run.play(soda);
    assert_eq!(run.hud().points, 0, "resting and buying food are not games");
    run.play(claw);
    let regular = run.hud().points;
    assert!(regular > 0);
    run.order(Order::StepPrice { id: claw, up: false }).unwrap();
    run.play(claw);
    let house = run.hud().points;
    assert!(house - regular > regular, "a bargain earns extra House points");
    let index = run.rules.catalog.items.iter().position(|i| i.id == "claw_plush").unwrap();
    let price = std::mem::take(&mut run.rules.catalog.items[index].revenue_per_use);
    run.play(claw);
    assert_eq!(run.hud().points, house, "a free game earns nothing");
    run.rules.catalog.items[index].revenue_per_use = price;

    run.book(SPOTLIGHT);
    assert_eq!(run.hud().points, spotlight);
    let progress = run.arcade.tour;
    run.arcade.ledger.base_income_per_minute = 60;
    assert!(run.reload(3_600_000.) > 0);
    assert_eq!(run.arcade.tour, progress, "offline income gives no tour points");
    run.book(HOUSE);
    assert_eq!(run.hud().points, house);
}

#[test]
fn festival_house_scoring_pauses_when_retro_row_is_taken_apart() {
    let mut run = Run::new();
    let first = run.place("cabinet_retro", 21);
    run.place("cabinet_retro", 22);
    run.arcade.tour.stage = 12;
    run.book(HOUSE);
    run.play(first);
    assert_eq!(run.hud().points, 0);

    let third = run.place("cabinet_retro", 23);
    run.play(first);
    let earned = run.hud().points;
    assert!(earned > 0);
    let r = &run.rules;
    run.arcade.apply(&r.catalog, &r.tuning, Command::Sell { id: third }).unwrap();
    run.play(first);
    assert!(run.arcade.discovered_combos.contains("retro_row"));
    assert!(!run.arcade.combos.is_active("retro_row"));
    assert_eq!(run.hud().points, earned, "a discovery alone does not qualify");

    run.book(SPOTLIGHT);
    run.play(first);
    assert!(run.hud().points > 0, "the other route remains playable");
    run.book(HOUSE);
    assert_eq!(run.hud().points, earned);
    run.place("cabinet_retro", 23);
    run.play(first);
    assert!(run.hud().points > earned, "rebuilding resumes scoring");
}

#[test]
fn only_the_booked_house_special_counts_prizes_and_early_jackpots() {
    let mut run = Run::new();
    let counter = run.place("prize_counter", 21);
    let game = run.place("cabinet_retro", 23);
    run.arcade.tour.stage = 1;
    run.book(SPOTLIGHT);
    run.visit(counter, 20, 0.99);
    assert_eq!(run.hud().points, 0);
    run.book(HOUSE);
    run.visit(counter, 20, 0.99);
    assert!(run.hud().points > 0);

    run.arcade.tour = Tour { stage: 6, ..Tour::default() };
    run.book(HOUSE);
    run.visit(counter, 20, 0.99);
    assert_eq!(run.hud().points, 0);
    run.visit(game, 0, 0.);
    let id = run.arcade.pops[0].id;
    let before = run.hud().points;
    run.order(Order::CollectPop { id }).unwrap();
    assert!(run.hud().points > before);
    run.refused(Order::CollectPop { id }, Refusal::NoSuchPop);
    run.visit(game, 0, 0.);
    let pending = run.hud().points;
    assert!(!run.arcade.pops.is_empty());
    run.reload(60_000.);
    assert!(run.arcade.pops.is_empty());
    assert_eq!(run.hud().points, pending, "automatic payout gives no collection bonus");
}

#[test]
fn a_ready_route_can_be_resumed_and_only_one_reward_can_be_claimed() {
    let mut run = Run::new();
    let game = run.place("cabinet_retro", 21);
    let level = run.hud().level;
    run.arcade.level = level - 1;
    run.refused(Order::BookTour { route: HOUSE }, Refusal::Locked { level });
    run.arcade.level = level;
    run.refused(Order::BookTour { route: 42 }, Refusal::NothingToChange);
    run.book(HOUSE);
    run.refused(Order::BookTour { route: HOUSE }, Refusal::NothingToChange);
    run.refused(Order::ClaimTour, Refusal::TourPending);
    run.arcade.tour.bonus = run.hud().target - 1;
    run.play(game);
    run.play(game);
    assert_eq!(run.hud().points, run.hud().target);
    run.book(SPOTLIGHT);
    run.refused(Order::ClaimTour, Refusal::TourPending);
    run.arcade.tour.score = run.hud().target - 1;
    run.play(game);
    assert!(run.hud().ready);
    run.book(HOUSE);
    run.reload(0.);
    assert!(run.hud().ready);
    assert_eq!(run.hud().spotlight_score, run.hud().spotlight_target);
    let total = run.arcade.golden_tokens + run.hud().tokens;
    run.order(Order::ClaimTour).unwrap();
    assert_eq!(run.arcade.tour, Tour { stage: 1, ..Tour::default() });
    assert_eq!(run.arcade.golden_tokens, total);
    run.refused(Order::ClaimTour, Refusal::TourPending);
}

#[test]
fn unfinished_shows_stay_local_but_earned_upgrades_follow_the_player_between_saves() {
    let mut run = Run::new();
    let retro = run.place("cabinet_retro", 21);
    let counter = run.place("prize_counter", 22);
    run.arcade.tour.stage = STAGES - 1;
    run.book(SPOTLIGHT);
    run.arcade.tour.score = run.hud().target - 1;
    let old_town = run.arcade.tour;
    run.arcade.ledger.lifetime_earned = UNLOCK_EARNED;
    let r = &run.rules;
    let (checkpoint, _) = Portfolio::default()
        .travel(&mut run.arcade, 1, true, 0., &r.catalog, &r.tuning, &r.perks)
        .unwrap();
    assert_eq!(run.arcade.tour, Tour::default());

    run.arcade.level = run.rules.tuning.max_level;
    run.arcade.cash = 100_000;
    let claw = run.place("claw_plush", 21);
    run.arcade.tour.stage = STAGES - 1;
    run.book(SPOTLIGHT);
    run.arcade.tour.score = run.hud().target - 1;
    run.play(claw);
    run.order(Order::ClaimTour).unwrap();
    run.reload(0.);
    assert!(run.arcade.tour.has(1));
    assert!(run.hud().done && !run.hud().complete);

    let mut map = Portfolio::default();
    let r = &run.rules;
    map.store(0, &checkpoint, &r.catalog, &r.perks).unwrap();
    map.travel(&mut run.arcade, 0, false, 60_000., &r.catalog, &r.tuning, &r.perks).unwrap();
    assert_eq!(run.arcade.tour, Tour { honors: 1 << 1, ..old_town });
    let ordinary = (100. * r.tuning.ticket_value * run.arcade.global_pay_mult()).round() as i64;
    run.visit(counter, 100, 0.99);
    assert!(run.arcade.objects.get(counter).unwrap().earned > ordinary);
    run.play(retro);
    run.order(Order::ClaimTour).unwrap();
    let tokens = run.arcade.golden_tokens;

    let r = &run.rules;
    map.travel(&mut run.arcade, 1, false, 120_000., &r.catalog, &r.tuning, &r.perks).unwrap();
    run.reload(0.);
    assert_eq!(run.arcade.tour.honors, 0b11);
    assert_eq!(run.arcade.golden_tokens, tokens);
    run.refused(Order::ClaimTour, Refusal::TourDone);
    let retro = run.place("cabinet_retro", 22);
    let r = &run.rules;
    let base = r.catalog.item("cabinet_retro").unwrap().revenue_per_use;
    let ordinary = (base as f32 * run.arcade.global_pay_mult()).round() as i64;
    assert!(run.arcade.price_of(&r.catalog, &r.perks, retro) > ordinary);
}

#[test]
fn the_sixth_honor_is_permanent_and_the_final_reward_cannot_be_repeated() {
    let mut run = Run::new();
    let retro = run.place("cabinet_retro", 21);
    run.arcade.tour.honors = ALL & !1;
    run.arcade.tour.stage = STAGES - 1;
    run.book(SPOTLIGHT);
    run.arcade.tour.score = run.hud().target - 1;
    run.play(retro);
    assert!(run.hud().ready && !run.hud().complete);
    let total = run.arcade.golden_tokens + run.hud().tokens;
    run.order(Order::ClaimTour).unwrap();
    run.play(retro);
    run.reload(3_600_000.);
    let hud = run.hud();
    assert!(hud.done && hud.complete && !hud.ready);
    assert_eq!(hud.earned as usize, DISTRICTS.len());
    assert_eq!(run.arcade.tour, Tour { stage: STAGES, honors: ALL, ..Tour::default() });
    assert_eq!(run.arcade.golden_tokens, total);
    run.refused(Order::ClaimTour, Refusal::TourDone);
    for route in [SPOTLIGHT, HOUSE] {
        run.refused(Order::BookTour { route }, Refusal::TourDone);
    }
}
