//! The tycoon systems: combos, Hype and Fever, tickets and the prize counter, machine levels,
//! copy prices, quick fixes, jackpots, VIPs, the staff on the floor, the franchise, the ledger
//! and the entitlement hook.
mod common;

use arcade_empire_logic::build::{Command, Refusal};
use arcade_empire_logic::catalog::Behavior;
use arcade_empire_logic::combos::{self, PAY_CAP};
use arcade_empire_logic::crowd::{Activity, Archetype, Customer, Emote, MAX_WALKERS};
use arcade_empire_logic::franchise::stars_for;
use arcade_empire_logic::goals::{self, Board, Metric};
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::hype::{HypeChange, HypeState, COOLDOWN_SECONDS, FEVER_SECONDS};
use arcade_empire_logic::ledger::{Ledger, LedgerReason, FEVER_NOW, INCOME_2X};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::objects::{Objects, MACHINE_LEVELS};
use arcade_empire_logic::save;
use arcade_empire_logic::sim::{Clock, Dice, Event};
use arcade_empire_logic::staff::{StaffJob, StaffRole};
use arcade_empire_logic::Arcade;
use common::{Lcg, Loaded, Rules};

const HZ: u32 = 60;

struct Run {
    arcade: Arcade,
    rules: Rules,
    tick: u64,
    dice: Box<dyn Dice>,
    events: Vec<Event>,
}

impl Run {
    fn new() -> Self {
        let rules = common::rules();
        Self {
            arcade: Arcade::starter(&rules.tuning),
            rules,
            tick: 0,
            dice: Box::new(Lcg(7)),
            events: Vec::new(),
        }
    }

    /// A game where nobody arrives from the street. The test adds its own guests.
    fn quiet() -> Self {
        let mut run = Self::new();
        run.rules.tuning.arrivals_per_appeal = 0.0;
        run
    }

    fn tick(&mut self) {
        self.tick += 1;
        let clock = Clock {
            tick: self.tick,
            hz: HZ,
        };
        let rules = &self.rules;
        let events = self.arcade.step(
            &rules.catalog,
            &rules.tuning,
            &rules.perks,
            &rules.combos,
            clock,
            self.dice.as_mut(),
        );
        self.events.extend(events);
    }

    fn seconds(&mut self, seconds: u32) {
        for _ in 0..seconds * HZ {
            self.tick();
        }
    }

    fn watch(&mut self, seconds: u32, mut each: impl FnMut(&Run)) {
        for _ in 0..seconds * HZ {
            self.tick();
            each(self);
        }
    }

    fn apply(&mut self, command: Command) -> Result<(), Refusal> {
        self.arcade
            .apply(&self.rules.catalog, &self.rules.tuning, command)
    }

    fn place(&mut self, item: &str, x: i32, y: i32, turns: u8) -> u32 {
        self.apply(Command::Place {
            item: item.into(),
            at: Tile::new(x, y),
            rotation: Rotation::new(turns),
        })
        .unwrap();
        self.arcade.objects.iter().last().unwrap().id
    }

    fn order(&mut self, order: Order) -> Result<(), Refusal> {
        let rules = &self.rules;
        self.arcade
            .manage(&rules.catalog, &rules.tuning, &rules.perks, order)
    }

    /// Hires without the level and the money that the hire needs.
    fn hire(&mut self, perk: &str, levels: u32) {
        let (cash, level) = (self.arcade.cash, self.arcade.level);
        self.arcade.level = 30;
        self.arcade.cash = 10_000_000;
        for _ in 0..levels {
            self.order(Order::Hire { perk: perk.into() }).unwrap();
        }
        self.arcade.cash = cash;
        self.arcade.level = level;
    }

    fn price(&self, id: u32) -> i64 {
        self.arcade
            .price_of(&self.rules.catalog, &self.rules.perks, id)
    }

    /// Finds the combos of the present layout, as the next tick would.
    fn refresh(&mut self) -> Vec<Event> {
        let rules = &self.rules;
        self.arcade
            .refresh_layout(&rules.catalog, &rules.tuning, &rules.combos)
    }

    /// A customer who stands inside the entrance and is about to choose.
    fn guest(&mut self, edit: impl FnOnce(&mut Customer)) -> u32 {
        self.arcade.crowd.last_id += 1;
        let mut customer = Customer {
            id: self.arcade.crowd.last_id,
            x: 24.5,
            y: 38.5,
            activity: Activity::Choosing { until: 0 },
            fun: 20.0,
            energy: 90.0,
            patience: 100.0,
            budget: 500,
            mood: 50.0,
            ..Customer::default()
        };
        edit(&mut customer);
        let id = customer.id;
        self.arcade.crowd.customers.push(customer);
        id
    }

    fn saw(&self, wanted: impl Fn(&Event) -> bool) -> bool {
        self.events.iter().any(wanted)
    }
}

// Combos

#[test]
fn the_committed_combos_have_no_problems_and_there_are_ten() {
    let rules = common::rules();
    assert_eq!(
        rules.combos.problems(&rules.catalog),
        Vec::<String>::new()
    );
    assert_eq!(rules.combos.combos.len(), 10);
    let mut broken = common::combos();
    broken.combos[0].needs[0].any = vec!["unicorn".into()];
    broken.combos[1].radius = 0;
    let report = broken.problems(&rules.catalog).join("\n");
    assert!(report.contains("retro_row: no item answers `unicorn`"));
    assert!(report.contains("claw_corner: the radius is at least 1"));
}

#[test]
fn every_combo_in_the_table_can_be_built() {
    let rules = common::rules();
    let around = [(24, 34), (20, 34), (22, 36), (22, 31), (25, 37)];
    for combo in &rules.combos.combos {
        let mut objects = Objects::default();
        let mut used: Vec<&str> = Vec::new();
        let mut spots = around.iter();
        for (index, need) in combo.needs.iter().enumerate() {
            for copy in 0..need.count {
                // A different item for each need, so that no item fills two needs by chance.
                let item = rules
                    .catalog
                    .items
                    .iter()
                    .find(|item| need.met_by(item) && (copy > 0 || !used.contains(&item.id.as_str())))
                    .unwrap_or_else(|| panic!("{}: nothing fills a need", combo.id));
                used.push(&item.id);
                let at = if index == 0 && copy == 0 {
                    Tile::new(22, 34)
                } else {
                    let (x, y) = *spots.next().unwrap();
                    Tile::new(x, y)
                };
                objects.add(&item.id, at, Rotation::new(0));
            }
        }
        let (active, bonuses) = combos::evaluate(&rules.combos, &rules.catalog, &objects);
        assert!(
            active.iter().any(|found| found.id == combo.id),
            "{} is not formed by {used:?}",
            combo.id
        );
        assert!(!bonuses.is_empty());
    }
}

#[test]
fn three_retro_cabinets_side_by_side_form_retro_row_and_pay_more() {
    let mut run = Run::quiet();
    run.arcade.cash = 5_000;
    let first = run.place("cabinet_retro", 21, 33, 0);
    run.place("cabinet_retro", 22, 33, 0);
    assert_eq!(run.refresh(), [], "two cabinets are not a row");
    assert_eq!(run.price(first), 10);
    let third = run.place("cabinet_retro", 23, 33, 0);
    let found = run.refresh();
    assert_eq!(
        found,
        [Event::ComboFound {
            id: "retro_row".into(),
            name: "Retro Row".into()
        }]
    );
    assert!(run.arcade.discovered_combos.contains("retro_row"));
    assert_eq!(run.arcade.golden_tokens, 2);
    assert_eq!(run.arcade.hype.charge, 25.0);
    assert_eq!(run.arcade.xp, run.rules.tuning.xp_combo);
    assert_eq!(run.arcade.combos.active[0].members.len(), 3);
    assert_eq!(
        run.price(first),
        12,
        "10 x 1.2 for the row x 1.02 for one found combo"
    );

    run.apply(Command::Sell { id: third }).unwrap();
    assert_eq!(run.refresh(), []);
    assert!(!run.arcade.combos.is_active("retro_row"));
    assert_eq!(
        run.price(first),
        10,
        "the found combo still pays 2 percent: 10.2 rounds to 10"
    );
    assert!((run.arcade.global_pay_mult() - 1.02).abs() < 1e-6);

    run.place("cabinet_retro", 23, 33, 0);
    assert_eq!(run.refresh(), [], "a combo is found once");
    assert_eq!(run.arcade.golden_tokens, 2);
    assert!(run.arcade.combos.is_active("retro_row"));
}

#[test]
fn a_combo_needs_its_items_within_its_radius() {
    let rules = common::rules();
    let mut near = Objects::default();
    for x in [21, 23, 25] {
        near.add("cabinet_retro", Tile::new(x, 33), Rotation::new(0));
    }
    let (active, _) = combos::evaluate(&rules.combos, &rules.catalog, &near);
    assert_eq!(active.len(), 1, "one tile between the cabinets is near enough");
    assert_eq!(active[0].members.len(), 3);

    let mut far = Objects::default();
    for x in [21, 24, 27] {
        far.add("cabinet_retro", Tile::new(x, 33), Rotation::new(0));
    }
    let (active, bonuses) = combos::evaluate(&rules.combos, &rules.catalog, &far);
    assert!(active.is_empty() && bonuses.is_empty());
}

#[test]
fn an_item_fills_one_need_of_a_combo_and_not_two() {
    let rules = common::rules();
    let mut objects = Objects::default();
    // The counter has the `prizes` tag itself. It must not count as one of the two machines.
    objects.add("prize_counter", Tile::new(22, 34), Rotation::new(0));
    objects.add("skee_ball", Tile::new(25, 34), Rotation::new(0));
    let (active, _) = combos::evaluate(&rules.combos, &rules.catalog, &objects);
    assert!(!active.iter().any(|combo| combo.id == "winners_circle"));
    objects.add("claw_plush", Tile::new(22, 36), Rotation::new(0));
    let (active, bonuses) = combos::evaluate(&rules.combos, &rules.catalog, &objects);
    assert!(active.iter().any(|combo| combo.id == "winners_circle"));
    assert!((bonuses[0].ticket_value - 0.3).abs() < 1e-6);
}

#[test]
fn the_combos_of_one_machine_add_at_most_60_percent() {
    let rules = common::rules();
    let mut objects = Objects::default();
    let space = objects.add("cabinet_space", Tile::new(22, 34), Rotation::new(0));
    for (item, x, y) in [
        ("cabinet_retro", 21, 34),
        ("cabinet_retro", 23, 34),
        ("cabinet_fighter", 22, 35),
        ("arcade_sign", 21, 33),
        ("neon_sign", 23, 33),
        ("pinball", 24, 33),
    ] {
        objects.add(item, Tile::new(x, y), Rotation::new(0));
    }
    let (active, bonuses) = combos::evaluate(&rules.combos, &rules.catalog, &objects);
    let ids: Vec<&str> = active.iter().map(|combo| combo.id.as_str()).collect();
    for id in ["retro_row", "neon_lounge", "fight_night", "pinball_wizard"] {
        assert!(ids.contains(&id), "{id} is missing from {ids:?}");
    }
    let bonus = bonuses.iter().find(|bonus| bonus.object == space).unwrap();
    assert_eq!(bonus.pay, PAY_CAP, "0.2 + 0.15 + 0.2 + 0.25 is capped");
    assert!((bonus.hype - 0.25).abs() < 1e-6);
    assert!((bonus.jackpot - 0.02).abs() < 1e-6);
}

// Hype and Fever

#[test]
fn plays_fill_the_meter_and_a_full_meter_starts_a_fever_then_a_cooldown() {
    let mut hype = HypeState::default();
    assert_eq!(hype.plays_to_fill(), 24.0);
    for _ in 0..23 {
        hype.on_play(1.0);
    }
    assert!(hype.charge < 100.0);
    assert_eq!(hype.step(HZ, 0.0), None);
    hype.on_play(1.0);
    assert_eq!(hype.step(HZ, 0.0), Some(HypeChange::FeverStart));
    assert!(hype.in_fever());
    assert_eq!(hype.fever_ticks, FEVER_SECONDS * HZ);
    assert_eq!((hype.charge, hype.fevers_triggered), (0.0, 1));
    hype.on_play(1.0);
    assert_eq!(hype.charge, 0.0, "a running Fever takes no charge");
    hype.on_income(40);
    let mut ticks = 1;
    let ended = loop {
        ticks += 1;
        if let Some(change) = hype.step(HZ, 0.0) {
            break change;
        }
    };
    assert_eq!(ended, HypeChange::FeverEnd { earned: 40 });
    assert_eq!(ticks, FEVER_SECONDS * HZ + 1);
    assert_eq!(hype.cooldown_ticks, COOLDOWN_SECONDS * HZ);

    hype.add(100.0);
    for _ in 0..COOLDOWN_SECONDS * HZ - 1 {
        assert_eq!(hype.step(HZ, 0.0), None, "no Fever during the cooldown");
    }
    assert_eq!(hype.step(HZ, 0.0), Some(HypeChange::FeverStart));
}

#[test]
fn the_meter_fills_in_about_three_minutes_of_plays_at_any_size() {
    let mut hype = HypeState {
        minute_plays: 100,
        ..HypeState::default()
    };
    hype.close_minute();
    assert_eq!(hype.last_minute_plays, 100);
    assert!((hype.plays_to_fill() - 300.0).abs() < 1e-3);
    hype.on_play(1.0);
    assert!((hype.charge - 100.0 / 300.0).abs() < 1e-4);
    hype.on_play(2.0);
    assert!(
        (hype.charge - 300.0 / 300.0).abs() < 1e-4,
        "a combo can double the charge"
    );
}

#[test]
fn hype_speakers_make_a_fever_longer_and_an_idle_meter_falls() {
    let mut run = Run::quiet();
    run.hire("hype_speakers", 2);
    run.arcade.hype.charge = 100.0;
    run.tick();
    assert_eq!(run.events, [Event::FeverStart]);
    assert_eq!(run.arcade.hype.fever_length, (FEVER_SECONDS + 8) * HZ);
    assert_eq!(run.arcade.xp, run.rules.tuning.xp_fever);

    let mut idle = HypeState {
        charge: 50.0,
        ..HypeState::default()
    };
    for _ in 0..30 * HZ {
        idle.step(HZ, 0.0);
    }
    assert!(
        (idle.charge - 30.0).abs() < 0.1,
        "20 seconds of grace, then 2 points a second: {}",
        idle.charge
    );
}

#[test]
fn a_fever_pays_half_more_doubles_tickets_and_arrivals_and_shortens_plays() {
    let play = |fever: bool| {
        let mut run = Run::quiet();
        let cabinet = run.place("cabinet_retro", 24, 35, 0);
        run.arcade.hype.charge = if fever { 100.0 } else { 0.0 };
        run.tick();
        let guest = run.guest(|customer| customer.budget = 10);
        let mut playing = 0;
        let mut tickets = 0;
        run.watch(8, |run| {
            let Some(customer) = run.arcade.crowd.get(guest) else {
                return;
            };
            let using =
                matches!(customer.activity, Activity::Using { .. }) && customer.path.is_empty();
            playing += u32::from(using);
            tickets = tickets.max(customer.tickets);
        });
        let placed = run.arcade.objects.get(cabinet).unwrap();
        let ledger = run.arcade.ledger.clone();
        let rate = {
            run.rules.tuning.arrivals_per_appeal = 0.5;
            run.arcade
                .arrivals_per_minute(&run.rules.catalog, &run.rules.tuning, &run.rules.perks)
        };
        (placed.earned, tickets, playing, ledger, rate)
    };
    let (earned, tickets, playing, ledger, rate) = play(false);
    let (hot_earned, hot_tickets, hot_playing, hot_ledger, hot_rate) = play(true);
    assert_eq!((earned, hot_earned), (10, 15));
    assert_eq!((tickets, hot_tickets), (3, 6));
    assert!(playing.abs_diff(6 * HZ) <= 1, "{playing} ticks of play");
    let expected = (6.0 * 0.8 * HZ as f32).round() as u32;
    assert!(hot_playing.abs_diff(expected) <= 1, "{hot_playing} ticks");
    assert_eq!(hot_rate, 2.0 * rate);
    assert_eq!(
        (ledger.minute_base_income, hot_ledger.minute_base_income),
        (10, 10),
        "a Fever does not raise the base income"
    );
    assert_eq!(hot_ledger.minute_operating_income, 15);
}

#[test]
fn a_fever_reports_what_it_earned_when_it_ends() {
    let mut run = Run::quiet();
    run.place("cabinet_retro", 24, 35, 0);
    run.arcade.hype.charge = 100.0;
    run.tick();
    run.guest(|customer| customer.budget = 10);
    run.seconds(FEVER_SECONDS + 1);
    assert!(run.saw(|event| *event == Event::FeverEnd { earned: 15 }));
    assert!(!run.arcade.hype.in_fever());
    assert_eq!(run.arcade.hype.fevers_triggered, 1);
}

// Boosts

#[test]
fn golden_tokens_buy_a_fever_at_once() {
    let mut run = Run::quiet();
    let before = (run.arcade.golden_tokens, run.arcade.hype.clone());
    assert_eq!(
        run.order(Order::UseBoost {
            kind: FEVER_NOW.into()
        }),
        Err(Refusal::NotEnoughTokens { price: 3 })
    );
    assert_eq!((run.arcade.golden_tokens, run.arcade.hype.clone()), before);
    run.arcade.credit_tokens(LedgerReason::Goal, 4);
    run.order(Order::UseBoost {
        kind: FEVER_NOW.into(),
    })
    .unwrap();
    assert_eq!(run.arcade.golden_tokens, 1);
    run.tick();
    assert!(run.arcade.hype.in_fever());
    assert_eq!(run.events, [Event::FeverStart]);
    run.arcade.credit_tokens(LedgerReason::Goal, 3);
    assert_eq!(
        run.order(Order::UseBoost {
            kind: FEVER_NOW.into()
        }),
        Err(Refusal::FeverRunning)
    );
    assert_eq!(run.arcade.golden_tokens, 4, "a refused boost takes no tokens");
    assert_eq!(
        run.order(Order::UseBoost {
            kind: "warp".into()
        }),
        Err(Refusal::UnknownBoost)
    );
}

#[test]
fn the_income_boost_doubles_takings_for_two_minutes() {
    let mut run = Run::quiet();
    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    run.arcade.credit_tokens(LedgerReason::Goal, 10);
    run.order(Order::UseBoost {
        kind: INCOME_2X.into(),
    })
    .unwrap();
    assert_eq!(run.arcade.golden_tokens, 5);
    assert_eq!(run.arcade.ledger.boost_seconds(INCOME_2X), 120);
    assert_eq!(run.arcade.ledger.boost_mult(), 2.0);
    run.guest(|customer| customer.budget = 10);
    run.seconds(10);
    assert_eq!(run.arcade.objects.get(cabinet).unwrap().earned, 20);
    assert_eq!(run.arcade.ledger.minute_base_income, 10);
    assert_eq!(run.arcade.ledger.boost_seconds(INCOME_2X), 110);
    run.order(Order::UseBoost {
        kind: INCOME_2X.into(),
    })
    .unwrap();
    assert_eq!(
        run.arcade.ledger.boost_seconds(INCOME_2X),
        230,
        "a second boost makes the first longer"
    );
    run.arcade.ledger.elapse(4000);
    assert_eq!(run.arcade.ledger.boost_mult(), 1.0);
    assert!(run.arcade.ledger.boosts.is_empty());
}

// Tickets and the prize counter

#[test]
fn a_play_gives_tickets_and_levels_printers_and_kids_give_more() {
    let tickets = |level: u8, printers: u32, archetype: Archetype| {
        let mut run = Run::quiet();
        run.arcade.level = 2;
        run.arcade.cash = 5_000;
        run.hire("ticket_printer", printers);
        let claw = run.place("claw_plush", 24, 35, 0);
        run.arcade.objects.get_mut(claw).unwrap().level = level;
        let guest = run.guest(|customer| customer.archetype = archetype);
        run.seconds(4);
        run.arcade.crowd.get(guest).unwrap().tickets
    };
    assert_eq!(tickets(1, 0, Archetype::Casual), 8);
    assert_eq!(tickets(3, 0, Archetype::Casual), 12, "level 3 gives half more");
    assert_eq!(tickets(1, 2, Archetype::Casual), 10, "8 x 1.3 rounds to 10");
    assert_eq!(tickets(1, 0, Archetype::Kid), 10);
}

#[test]
fn a_guest_with_20_tickets_trades_them_at_the_prize_counter() {
    let mut run = Run::quiet();
    run.arcade.level = 3;
    run.arcade.cash = 5_000;
    let counter = run.place("prize_counter", 24, 35, 0);
    run.place("cabinet_retro", 21, 33, 0);
    let cash = run.arcade.cash;
    let guest = run.guest(|customer| {
        customer.tickets = 24;
        customer.fun = 40.0;
    });
    run.seconds(3);
    assert!(run.saw(|event| matches!(
        event,
        Event::TicketsRedeemed {
            tickets: 24,
            amount: 12,
            ..
        }
    )));
    assert_eq!(run.arcade.cash, cash + 12, "24 tickets at 50 cents");
    assert_eq!(run.arcade.tickets_redeemed, 24);
    assert_eq!(run.arcade.hype.charge, 2.0);
    assert_eq!(run.arcade.xp, run.rules.tuning.xp_redeem);
    let after = run.arcade.crowd.get(guest).unwrap();
    assert_eq!((after.tickets, after.mood, after.spent), (0, 58.0, 0));
    assert_eq!(after.emote.map(|(emote, _)| emote), Some(Emote::Ticket));
    assert_eq!(run.arcade.objects.get(counter).unwrap().uses, 1);
    assert_eq!(run.arcade.ledger.minute_operating_income, 12);
}

#[test]
fn a_guest_with_a_few_tickets_trades_them_on_the_way_out() {
    let visit = |tickets: u32, counter: bool| {
        let mut run = Run::quiet();
        run.arcade.level = 3;
        run.arcade.cash = 5_000;
        if counter {
            run.place("prize_counter", 24, 35, 0);
        } else {
            run.place("bench", 21, 33, 0);
        }
        let guest = run.guest(|customer| {
            customer.tickets = tickets;
            customer.fun = 100.0;
            customer.plays = 2;
        });
        run.tick();
        let emote = run
            .arcade
            .crowd
            .get(guest)
            .and_then(|c| c.emote)
            .map(|(emote, _)| emote);
        run.seconds(4);
        (run.arcade.tickets_redeemed, emote)
    };
    assert_eq!(visit(10, true), (10, None));
    assert_eq!(visit(5, true), (0, None), "too few tickets to stop for");
    assert_eq!(
        visit(10, false),
        (0, Some(Emote::NoPrizes)),
        "the guest shows that a prize counter is missing"
    );
}

#[test]
fn the_winners_circle_makes_each_ticket_worth_more() {
    let mut run = Run::quiet();
    run.arcade.level = 4;
    run.arcade.cash = 20_000;
    run.place("prize_counter", 23, 35, 0);
    run.place("claw_plush", 21, 33, 0);
    run.place("gachapon", 26, 33, 0);
    run.refresh();
    assert!(run.arcade.combos.is_active("winners_circle"));
    let cash = run.arcade.cash;
    run.guest(|customer| {
        customer.tickets = 100;
        customer.fun = 100.0;
    });
    run.seconds(3);
    assert_eq!(
        run.arcade.cash,
        cash + 66,
        "100 tickets x 0.5 x 1.3 for the combo x 1.02 for one found combo"
    );
}

// Machine levels and copy prices

#[test]
fn a_machine_level_costs_a_share_of_the_list_price_and_raises_what_it_earns() {
    let mut run = Run::quiet();
    run.arcade.cash = 10_000;
    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    let bench = run.place("bench", 21, 33, 0);
    let mut paid = Vec::new();
    let mut prices = vec![run.price(cabinet)];
    loop {
        let cash = run.arcade.cash;
        match run.order(Order::UpgradeMachine { id: cabinet }) {
            Ok(()) => {
                paid.push(cash - run.arcade.cash);
                prices.push(run.price(cabinet));
            }
            Err(refusal) => {
                assert_eq!(refusal, Refusal::MaxLevel);
                break;
            }
        }
    }
    assert_eq!(paid, [200, 400, 800, 1600], "1, 2, 4 and 8 times the list price");
    assert_eq!(prices, [10, 13, 17, 22, 29]);
    assert_eq!(run.arcade.objects.get(cabinet).unwrap().level, 5);
    assert_eq!(
        run.arcade.upgrade_price(&run.rules.catalog, cabinet),
        None
    );
    assert_eq!(
        run.order(Order::UpgradeMachine { id: bench }),
        Err(Refusal::NoLevels)
    );
    assert_eq!(
        run.order(Order::UpgradeMachine { id: 99 }),
        Err(Refusal::NoSuchObject)
    );
    let guest = run.guest(|customer| customer.budget = 29);
    let mut playing = 0;
    run.watch(6, |run| {
        let using = run
            .arcade
            .crowd
            .get(guest)
            .is_some_and(|c| matches!(c.activity, Activity::Using { .. }) && c.path.is_empty());
        playing += u32::from(using);
    });
    let expected = (6.0 / 1.57 * HZ as f32).round() as u32;
    assert!(playing.abs_diff(expected) <= 1, "{playing} ticks at level 5");
}

#[test]
fn a_level_the_player_cannot_pay_for_changes_nothing() {
    let mut run = Run::quiet();
    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    run.arcade.cash = 199;
    assert_eq!(
        run.order(Order::UpgradeMachine { id: cabinet }),
        Err(Refusal::CannotAfford { price: 200 })
    );
    assert_eq!(run.arcade.cash, 199);
    assert_eq!(run.arcade.objects.get(cabinet).unwrap().level, 1);
}

#[test]
fn each_copy_of_an_item_pays_more_for_a_level_than_the_copy_before() {
    let mut run = Run::quiet();
    run.arcade.cash = 100_000;
    let ids: Vec<u32> = (21..=23).map(|x| run.place("cabinet_retro", x, 33, 0)).collect();
    let other = run.place("vending_soda", 25, 33, 0);
    let quote = |run: &Run, id: u32| run.arcade.upgrade_price(&run.rules.catalog, id).unwrap();
    assert_eq!(quote(&run, ids[0]), 200, "the first copy pays the list price");
    run.order(Order::UpgradeMachine { id: ids[0] }).unwrap();
    assert_eq!(quote(&run, ids[1]), 236, "200 x 1.18 for the second copy at level 2");
    assert_eq!(quote(&run, other), 310, "another item counts its own copies");
    let cash = run.arcade.cash;
    run.order(Order::UpgradeMachine { id: ids[1] }).unwrap();
    assert_eq!(run.arcade.cash, cash - 236);
    assert_eq!(quote(&run, ids[2]), 278, "200 x 1.18 x 1.18 for the third");
    assert_eq!(quote(&run, ids[0]), 400, "the first copy to reach level 3 pays the list share");
    assert_eq!(
        run.arcade.sell_value(&run.rules.catalog, &run.rules.tuning, ids[1]),
        100 + 100,
        "a sale returns half the list price of the item and of its levels"
    );
}

#[test]
fn the_machine_levels_only_get_better() {
    for pair in MACHINE_LEVELS.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        assert!(high.pay > low.pay && high.speed > low.speed);
        assert!(high.jackpot > low.jackpot && high.tickets > low.tickets);
        assert!(high.wear < low.wear && high.appeal > low.appeal);
    }
    assert_eq!(MACHINE_LEVELS[0].pay, 1.0);
    assert_eq!(MACHINE_LEVELS[4].upgrade_cost, 0.0);
}

#[test]
fn the_first_copy_costs_the_list_price_and_each_next_copy_costs_more() {
    let mut run = Run::quiet();
    run.arcade.cash = 100_000;
    let paid = |run: &mut Run, item: &str, x: i32, y: i32| {
        let cash = run.arcade.cash;
        run.place(item, x, y, 0);
        cash - run.arcade.cash
    };
    let retro: Vec<i64> = (21..=23).map(|x| paid(&mut run, "cabinet_retro", x, 33)).collect();
    assert_eq!(retro, [200, 236, 278], "200 x 1.18 for each copy");
    let palms: Vec<i64> = (21..=23).map(|x| paid(&mut run, "plant_palm", x, 36)).collect();
    assert_eq!(palms, [60, 64, 67], "60 x 1.06 for each copy");
    let sodas: Vec<i64> = (25..=26).map(|x| paid(&mut run, "vending_soda", x, 33)).collect();
    assert_eq!(sodas, [310, 347], "310 x 1.12 for the second");
    let def = run.rules.catalog.item("cabinet_retro").unwrap().clone();
    assert_eq!(run.arcade.item_price(&def), 329);
    let first = run.arcade.objects.iter().next().unwrap().id;
    run.apply(Command::Sell { id: first }).unwrap();
    assert_eq!(
        run.arcade.item_price(&def),
        278,
        "a sale makes the next copy cheaper again"
    );
}

#[test]
fn a_sale_returns_half_the_list_price_and_half_the_money_spent_on_levels() {
    let mut run = Run::quiet();
    run.arcade.cash = 10_000;
    run.place("cabinet_retro", 21, 33, 0);
    let second = run.place("cabinet_retro", 22, 33, 0);
    run.order(Order::UpgradeMachine { id: second }).unwrap();
    run.order(Order::UpgradeMachine { id: second }).unwrap();
    let value = run
        .arcade
        .sell_value(&run.rules.catalog, &run.rules.tuning, second);
    assert_eq!(value, 100 + (200 + 400) / 2);
    let cash = run.arcade.cash;
    run.apply(Command::Sell { id: second }).unwrap();
    assert_eq!(run.arcade.cash, cash + value);
    run.apply(Command::Undo).unwrap();
    assert_eq!(run.arcade.cash, cash);
    assert_eq!(
        run.arcade.objects.get(second).unwrap().level,
        3,
        "an undone sale brings the machine back with its levels"
    );
}

#[test]
fn the_plot_holds_a_fixed_number_of_items() {
    let mut run = Run::quiet();
    run.rules.tuning.max_items = 2;
    run.place("plant_palm", 21, 33, 0);
    run.place("plant_palm", 22, 33, 0);
    let before = (run.arcade.cash, run.arcade.objects.len());
    assert_eq!(
        run.apply(Command::Place {
            item: "plant_palm".into(),
            at: Tile::new(23, 33),
            rotation: Rotation::new(0),
        }),
        Err(Refusal::TooManyItems { most: 2 })
    );
    assert_eq!((run.arcade.cash, run.arcade.objects.len()), before);
}

// Quick fixes

#[test]
fn a_quick_fix_repairs_a_failing_machine_for_free_and_pays_a_tip() {
    let mut run = Run::quiet();
    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    run.arcade.objects.get_mut(cabinet).unwrap().condition = 0.5;
    let before = (run.arcade.cash, run.arcade.hype.charge, run.arcade.xp);
    assert_eq!(
        run.order(Order::QuickFix { id: cabinet }),
        Err(Refusal::NotFailing)
    );
    assert_eq!(
        (run.arcade.cash, run.arcade.hype.charge, run.arcade.xp),
        before
    );
    assert_eq!(run.arcade.objects.get(cabinet).unwrap().condition, 0.5);

    run.arcade.objects.get_mut(cabinet).unwrap().condition = 0.2;
    run.order(Order::QuickFix { id: cabinet }).unwrap();
    assert_eq!(run.arcade.objects.get(cabinet).unwrap().condition, 1.0);
    assert_eq!(run.arcade.cash, before.0 + 10, "one play at $10");
    assert_eq!(run.arcade.hype.charge, 4.0);
    assert_eq!(run.arcade.xp, run.rules.tuning.xp_quick_fix);
    assert_eq!((run.arcade.quick_fixes, run.arcade.repairs), (1, 1));
    run.tick();
    assert_eq!(
        run.events,
        [Event::Fixed {
            object: cabinet,
            tile: Tile::new(24, 35)
        }]
    );
    assert_eq!(
        run.order(Order::QuickFix { id: 99 }),
        Err(Refusal::NoSuchObject)
    );
}

#[test]
fn a_broken_machine_can_be_quick_fixed_and_works_again() {
    let mut run = Run::quiet();
    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    run.arcade.objects.get_mut(cabinet).unwrap().condition = 0.0;
    run.guest(|_| {});
    run.seconds(3);
    assert_eq!(run.arcade.objects.get(cabinet).unwrap().uses, 0);
    run.order(Order::QuickFix { id: cabinet }).unwrap();
    run.guest(|_| {});
    run.seconds(3);
    assert_eq!(run.arcade.objects.get(cabinet).unwrap().uses, 1);
}

// Jackpots

#[test]
fn a_jackpot_waits_on_the_floor_and_pays_six_plays_after_five_seconds() {
    let mut run = Run::quiet();
    run.dice = Box::new(Loaded(0.0));
    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    run.guest(|customer| customer.budget = 10);
    run.seconds(2);
    assert_eq!(run.arcade.pops.len(), 1);
    let pop = run.arcade.pops[0].clone();
    assert_eq!((pop.object, pop.amount), (cabinet, 60));
    assert!(run.saw(|event| matches!(event, Event::Jackpot { amount: 60, .. })));
    assert_eq!(run.arcade.jackpots, 1);
    let cash = run.arcade.cash;
    run.seconds(5);
    assert!(run.arcade.pops.is_empty());
    assert_eq!(run.arcade.cash, cash + 60);
    assert!(run.saw(|event| matches!(
        event,
        Event::PopCollected {
            amount: 60,
            early: false,
            ..
        }
    )));
    assert_eq!(
        run.arcade.ledger.minute_base_income, 10,
        "a jackpot is not part of the income rate"
    );
}

#[test]
fn collecting_a_jackpot_early_pays_half_more_and_adds_hype() {
    let mut run = Run::quiet();
    run.dice = Box::new(Loaded(0.0));
    run.place("cabinet_retro", 24, 35, 0);
    run.guest(|customer| customer.budget = 10);
    run.seconds(2);
    let pop = run.arcade.pops[0].id;
    let (cash, hype) = (run.arcade.cash, run.arcade.hype.charge);
    run.order(Order::CollectPop { id: pop }).unwrap();
    assert_eq!(run.arcade.cash, cash + 90);
    assert_eq!(run.arcade.early_pops, 1);
    assert_eq!(run.arcade.hype.charge, hype + 6.0);
    assert!(run.arcade.pops.is_empty());
    assert_eq!(
        run.order(Order::CollectPop { id: pop }),
        Err(Refusal::NoSuchPop)
    );
    run.seconds(6);
    assert_eq!(run.arcade.cash, cash + 90, "a collected jackpot pays once");
    assert!(run.saw(|event| matches!(
        event,
        Event::PopCollected {
            amount: 90,
            early: true,
            ..
        }
    )));
}

#[test]
fn machine_levels_golden_rollers_and_combos_raise_the_chance_of_a_jackpot() {
    let jackpots = |level: u8, rollers: u32| {
        let mut run = Run::quiet();
        // A roll of 0.01 misses the 0.75 percent of a level 1 machine.
        run.dice = Box::new(Loaded(0.01));
        run.hire("golden_rollers", rollers);
        let cabinet = run.place("cabinet_retro", 24, 35, 0);
        run.arcade.objects.get_mut(cabinet).unwrap().level = level;
        run.guest(|customer| customer.budget = 13);
        run.seconds(2);
        run.arcade.jackpots
    };
    assert_eq!(jackpots(1, 0), 0);
    assert_eq!(jackpots(2, 0), 1, "level 2 has 1.25 percent");
    assert_eq!(jackpots(1, 1), 1, "one roller adds 0.6 percent");
}

// VIP guests

#[test]
fn a_vip_who_gets_three_plays_pays_a_large_tip_and_a_golden_token() {
    let mut run = Run::quiet();
    run.rules.tuning.arrivals_per_appeal = 0.01;
    run.rules.tuning.vip_interval_seconds = 5;
    run.arcade.level = 4;
    run.arcade.cash = 5_000;
    for x in [21, 23, 25] {
        run.place("cabinet_retro", x, 33, 0);
    }
    run.seconds(8);
    assert!(run.saw(|event| matches!(event, Event::VipArrived { .. })));
    let vip = run
        .arcade
        .crowd
        .customers
        .iter()
        .find(|customer| customer.archetype == Archetype::Vip)
        .unwrap()
        .clone();
    assert!(vip.look >= 10 && vip.look <= 11, "look {}", vip.look);
    assert!(vip.leave_by > 0 && vip.budget >= 6 * 24);
    assert_eq!(vip.emote.map(|(emote, _)| emote), Some(Emote::Vip));
    let (cash, tokens) = (run.arcade.cash, run.arcade.golden_tokens);
    let paid_before: i64 = run.arcade.objects.iter().map(|placed| placed.earned).sum();
    run.seconds(40);
    let tip = run
        .events
        .iter()
        .find_map(|event| match event {
            Event::VipServed { tip, .. } => Some(*tip),
            _ => None,
        })
        .expect("the VIP was not served");
    assert_eq!(tip, 100, "the least tip, because the income rate is still low");
    assert_eq!(run.arcade.vips_served, 1);
    assert!(run.arcade.golden_tokens > tokens);
    let paid: i64 = run.arcade.objects.iter().map(|placed| placed.earned).sum();
    assert!(run.arcade.cash >= cash + 100 + (paid - paid_before) - 20);
    assert!(run.arcade.crowd.satisfaction > 50.0, "a served VIP rates the visit 100");
}

#[test]
fn a_vip_tips_the_income_rate_of_a_large_arcade() {
    let mut run = Run::quiet();
    run.rules.tuning.vip_interval_seconds = 0;
    run.place("cabinet_retro", 24, 35, 0);
    run.arcade.ledger.base_income_per_minute = 900;
    run.guest(|customer| {
        customer.archetype = Archetype::Vip;
        customer.plays = 2;
        customer.leave_by = 100_000;
    });
    run.seconds(9);
    assert!(run.saw(|event| matches!(event, Event::VipServed { tip: 900, .. })));
    assert_eq!(run.arcade.golden_tokens, 1);
    assert_eq!(run.arcade.hype.charge, 15.0 + 100.0 / 24.0);
}

#[test]
fn a_vip_who_is_not_served_in_time_leaves_angry() {
    let mut run = Run::quiet();
    run.place("bench", 21, 33, 0);
    let vip = run.guest(|customer| {
        customer.archetype = Archetype::Vip;
        customer.leave_by = 60;
        customer.activity = Activity::Choosing { until: 90 };
    });
    run.seconds(2);
    let gone = run.arcade.crowd.get(vip);
    assert!(gone.is_none() || gone.unwrap().activity == Activity::Leaving);
    assert!(!run.saw(|event| matches!(event, Event::VipServed { .. })));
    assert_eq!(run.arcade.crowd.satisfaction, 50.0 * 0.9);
    assert_eq!(run.arcade.vips_served, 0);
}

#[test]
fn no_vip_visits_before_the_level_that_the_tuning_names() {
    let mut run = Run::new();
    run.rules.tuning.vip_interval_seconds = 5;
    run.arcade.level = 3;
    run.place("cabinet_retro", 24, 35, 0);
    run.seconds(30);
    assert!(!run.saw(|event| matches!(event, Event::VipArrived { .. })));
    assert!(run
        .arcade
        .crowd
        .customers
        .iter()
        .all(|customer| customer.look < 10));
}

// Staff on the floor

#[test]
fn each_hired_level_is_one_person_on_the_floor() {
    let mut run = Run::quiet();
    run.hire("technician", 2);
    run.hire("cleaner", 1);
    run.hire("manager", 1);
    run.hire("posters", 3);
    run.tick();
    let staff = &run.arcade.staff;
    assert_eq!(staff.members.len(), 4, "an upgrade is not a person");
    assert_eq!(staff.count(StaffRole::Technician), 2);
    assert_eq!(staff.count(StaffRole::Cleaner), 1);
    assert_eq!(staff.count(StaffRole::Manager), 1);
    assert_eq!(
        staff.members[0].tile(),
        Tile::new(24, 38),
        "new staff start inside the entrance"
    );
    run.order(Order::Dismiss {
        perk: "technician".into(),
    })
    .unwrap();
    run.tick();
    assert_eq!(run.arcade.staff.count(StaffRole::Technician), 1);
    assert_eq!(run.arcade.staff.members.len(), 3);
}

#[test]
fn a_technician_walks_to_the_most_worn_machine_and_repairs_it_in_one_visit() {
    let mut run = Run::quiet();
    run.arcade.cash = 5_000;
    run.hire("technician", 1);
    let worn = run.place("cabinet_retro", 21, 33, 0);
    let worse = run.place("cabinet_retro", 26, 33, 0);
    let fine = run.place("cabinet_retro", 23, 33, 0);
    run.arcade.objects.get_mut(worn).unwrap().condition = 0.5;
    run.arcade.objects.get_mut(worse).unwrap().condition = 0.3;
    run.arcade.objects.get_mut(fine).unwrap().condition = 0.7;
    let cash = run.arcade.cash;
    let mut walked = false;
    let mut worked = 0;
    let mut steps: Vec<f32> = Vec::new();
    run.watch(12, |run| {
        let member = &run.arcade.staff.members[0];
        walked |= !member.path.is_empty();
        if member.job == (StaffJob::Repair { object: worse }) && member.is_working() {
            worked += 1;
        }
        steps.push(run.arcade.objects.get(worse).unwrap().condition);
    });
    assert!(walked, "the technician never walked");
    assert!(
        (worked as i32 - (3.5 * HZ as f32) as i32).abs() <= 2,
        "{worked} ticks of work"
    );
    steps.dedup();
    assert_eq!(
        steps,
        [0.3, 1.0],
        "the condition goes to new in one step, with no slow creep"
    );
    assert!(run.saw(|event| *event
        == Event::Fixed {
            object: worse,
            tile: Tile::new(26, 33)
        }));
    run.seconds(12);
    assert_eq!(run.arcade.objects.get(worn).unwrap().condition, 1.0);
    assert_eq!(
        (run.arcade.cash, run.arcade.repairs),
        (cash - 14 - 10, 2),
        "the parts cost half of the $28 and the $20 that the player would pay"
    );
    assert_eq!(
        run.arcade.objects.get(fine).unwrap().condition,
        0.7,
        "a machine above 65 percent is left alone"
    );
}

#[test]
fn a_technician_repairs_for_an_arcade_without_money_and_takes_what_cash_there_is() {
    let mut run = Run::quiet();
    run.arcade.cash = 5_000;
    run.hire("technician", 1);
    let cabinet = run.place("cabinet_retro", 21, 33, 0);
    run.arcade.objects.get_mut(cabinet).unwrap().condition = 0.0;
    run.arcade.cash = 3;
    run.seconds(12);
    assert_eq!(run.arcade.objects.get(cabinet).unwrap().condition, 1.0);
    assert_eq!(run.arcade.cash, 0, "the parts cost $20, and the arcade had $3");
    assert_eq!(run.arcade.repairs, 1);
}

#[test]
fn two_technicians_take_two_different_machines() {
    let mut run = Run::quiet();
    run.hire("technician", 2);
    let a = run.place("cabinet_retro", 21, 33, 0);
    let b = run.place("cabinet_retro", 26, 33, 0);
    run.arcade.objects.get_mut(a).unwrap().condition = 0.4;
    run.arcade.objects.get_mut(b).unwrap().condition = 0.3;
    run.seconds(2);
    let mut jobs: Vec<StaffJob> = run.arcade.staff.members.iter().map(|m| m.job).collect();
    jobs.sort_by_key(|job| format!("{job:?}"));
    assert_eq!(
        jobs,
        [
            StaffJob::Repair { object: a },
            StaffJob::Repair { object: b }
        ]
    );
}

#[test]
fn a_snack_can_leave_litter_that_spoils_plays_until_a_cleaner_sweeps_it() {
    let mut run = Run::quiet();
    run.rules.tuning.litter_chance = 1.0;
    run.place("vending_soda", 24, 35, 0);
    run.guest(|customer| {
        customer.fun = 100.0;
        customer.hunger = 60.0;
    });
    run.seconds(11);
    assert_eq!(run.arcade.staff.litter.len(), 1);
    assert_eq!(run.arcade.staff.litter[0].tile, Tile::new(24, 36));

    let mood_of_a_play = |run: &mut Run| {
        let cabinet = run.place("cabinet_retro", 25, 35, 0);
        let guest = run.guest(|_| {});
        run.seconds(8);
        let mood = run.arcade.crowd.get(guest).unwrap().mood;
        run.arcade.crowd.customers.clear();
        run.apply(Command::Sell { id: cabinet }).unwrap();
        mood
    };
    let spoiled = mood_of_a_play(&mut run);
    run.hire("cleaner", 1);
    let mut swept_at = None;
    run.watch(10, |run| {
        if run.arcade.staff.litter.is_empty() && swept_at.is_none() {
            swept_at = Some(run.tick);
        }
    });
    assert!(swept_at.is_some(), "the cleaner never swept the litter");
    let clean = mood_of_a_play(&mut run);
    assert_eq!(clean - spoiled, 2.0);
}

#[test]
fn litter_stops_at_the_most_that_the_tuning_allows_and_at_one_piece_a_tile() {
    let mut run = Run::quiet();
    let most = run.rules.tuning.max_litter;
    let staff = &mut run.arcade.staff;
    assert!(staff.drop_litter(Tile::new(21, 33), most));
    assert!(!staff.drop_litter(Tile::new(21, 33), most));
    for x in 0..30 {
        staff.drop_litter(Tile::new(x, 3), most);
    }
    assert_eq!(staff.litter.len(), most as usize);
    assert!(staff.litter_near(Tile::new(23, 35)));
    assert!(!staff.litter_near(Tile::new(24, 36)));
}

#[test]
fn a_host_walks_to_the_longest_queue_and_keeps_it_calm() {
    let patience_of_the_waiter = |hosts: u32| {
        let mut run = Run::quiet();
        run.arcade.level = 3;
        run.arcade.cash = 5_000;
        run.hire("host", hosts);
        let cabinet = run.place("cabinet_fighter", 21, 33, 0);
        run.guest(|customer| customer.fun = 0.0);
        run.seconds(3);
        let waiter = run.guest(|customer| customer.fun = 0.0);
        run.seconds(5);
        assert!(matches!(
            run.arcade.crowd.get(waiter).unwrap().activity,
            Activity::Waiting { .. }
        ));
        let job = run.arcade.staff.members.first().map(|member| member.job);
        (
            run.arcade.crowd.get(waiter).unwrap().patience,
            job,
            cabinet,
        )
    };
    let (alone, _, _) = patience_of_the_waiter(0);
    let (greeted, job, cabinet) = patience_of_the_waiter(1);
    assert_eq!(job, Some(StaffJob::Greet { object: cabinet }));
    assert!(alone < 99.0, "patience {alone} without a host");
    assert!(
        greeted > alone,
        "patience {greeted} with a host and {alone} without"
    );
}

#[test]
fn a_cashier_goes_to_the_busiest_counter() {
    let mut run = Run::quiet();
    run.arcade.cash = 5_000;
    run.hire("cashier", 1);
    let quiet = run.place("vending_soda", 21, 33, 0);
    let busy = run.place("vending_soda", 26, 33, 0);
    run.arcade.objects.get_mut(busy).unwrap().uses = 40;
    run.seconds(6);
    let cashier = &run.arcade.staff.members[0];
    assert_eq!(cashier.job, StaffJob::Serve { object: busy });
    assert!(cashier.is_working());
    assert!(run.arcade.staff.serving(busy) && !run.arcade.staff.serving(quiet));
    assert_eq!((run.price(busy), run.price(quiet)), (10, 9));
}

#[test]
fn a_manager_patrols_the_floor() {
    let mut run = Run::quiet();
    run.hire("manager", 1);
    run.place("cabinet_retro", 21, 33, 0);
    let mut tiles: Vec<Tile> = Vec::new();
    run.watch(40, |run| tiles.push(run.arcade.staff.members[0].tile()));
    tiles.sort_unstable();
    tiles.dedup();
    assert!(tiles.len() >= 6, "the manager stood on {} tiles", tiles.len());
    let covered = run.arcade.objects.covered(&run.rules.catalog, None);
    assert!(tiles
        .iter()
        .all(|tile| run.arcade.plot.has_floor(*tile) && covered.binary_search(tile).is_err()));
}

#[test]
fn staff_find_new_work_after_the_layout_changes() {
    let mut run = Run::quiet();
    run.hire("technician", 1);
    let cabinet = run.place("cabinet_retro", 21, 33, 0);
    run.arcade.objects.get_mut(cabinet).unwrap().condition = 0.4;
    run.seconds(1);
    assert_eq!(
        run.arcade.staff.members[0].job,
        StaffJob::Repair { object: cabinet }
    );
    run.apply(Command::Sell { id: cabinet }).unwrap();
    run.seconds(2);
    assert_eq!(run.arcade.staff.members[0].job, StaffJob::Idle);
}

// Guests

#[test]
fn a_guest_brings_money_for_the_plays_wanted_and_for_the_dearest_machine() {
    let mut run = Run::quiet();
    run.arcade.cash = 1_000_000;
    run.arcade.level = 10;
    for x in 21..=23 {
        run.place("cabinet_retro", x, 33, 0);
    }
    let budget = |run: &Run, archetype: Archetype, eager: f32| {
        let rules = &run.rules;
        run.arcade
            .guest_budget(&rules.catalog, &rules.tuning, &rules.perks, archetype, eager)
    };
    assert_eq!(budget(&run, Archetype::Casual, 0.5), 30, "three plays at $10");
    assert_eq!(budget(&run, Archetype::Casual, 0.0), 24);
    assert_eq!(budget(&run, Archetype::Casual, 1.0), 36);
    assert_eq!(budget(&run, Archetype::Kid, 0.5), 18);
    assert_eq!(budget(&run, Archetype::Pro, 0.5), 48);
    assert_eq!(budget(&run, Archetype::Vip, 0.5), 180);
    // A guest's money follows the list price. A dearer price step buys fewer plays with it.
    for id in run.arcade.objects.iter().map(|placed| placed.id).collect::<Vec<_>>() {
        run.order(Order::StepPrice { id, up: true }).unwrap();
        run.order(Order::StepPrice { id, up: true }).unwrap();
        assert_eq!((run.price(id), run.arcade.list_price_of(&run.rules.catalog, &run.rules.perks, id)), (20, 10));
    }
    assert_eq!(budget(&run, Archetype::Casual, 0.5), 30, "one play at $20, not three");
    assert_eq!(budget(&run, Archetype::Kid, 0.5), 18, "a kid cannot pay for one play at $20");
    for id in run.arcade.objects.iter().map(|placed| placed.id).collect::<Vec<_>>() {
        for _ in 0..4 {
            run.order(Order::StepPrice { id, up: false }).unwrap();
        }
        assert_eq!(run.price(id), 5);
    }
    assert_eq!(budget(&run, Archetype::Casual, 0.5), 30, "six plays at $5");
    for id in run.arcade.objects.iter().map(|placed| placed.id).collect::<Vec<_>>() {
        run.order(Order::StepPrice { id, up: true }).unwrap();
        run.order(Order::StepPrice { id, up: true }).unwrap();
    }
    run.place("dance_stage", 24, 35, 0);
    let dance = run.arcade.objects.iter().last().unwrap().id;
    assert!(
        budget(&run, Archetype::Casual, 0.0) >= run.price(dance),
        "every guest can pay for one play of the dearest machine"
    );
    let plain = budget(&run, Archetype::Casual, 0.0);
    run.hire("loyalty", 2);
    let loyal = budget(&run, Archetype::Casual, 0.0);
    assert!(
        (loyal as f32 - plain as f32 * 1.3).abs() <= 1.5,
        "${loyal} with two levels of loyalty cards, ${plain} without"
    );
}

#[test]
fn a_hungry_guest_goes_home_when_no_food_is_sold_and_stays_when_it_is() {
    let visit = |food: bool| {
        let mut run = Run::quiet();
        run.rules.tuning.litter_chance = 0.0;
        let cabinet = run.place("cabinet_retro", 21, 33, 0);
        if food {
            run.place("vending_soda", 26, 33, 0);
        }
        let guest = run.guest(|customer| {
            customer.hunger = 85.0;
            customer.fun = 0.0;
        });
        run.tick();
        let emote = run
            .arcade
            .crowd
            .get(guest)
            .and_then(|c| c.emote)
            .map(|(emote, _)| emote);
        run.seconds(40);
        (run.arcade.objects.get(cabinet).unwrap().uses, emote)
    };
    assert_eq!(visit(false), (0, Some(Emote::Hungry)));
    let (plays, emote) = visit(true);
    assert_eq!(emote, None);
    assert!(plays >= 2, "{plays} plays after a drink");
}

#[test]
fn a_meal_gives_a_guest_a_second_wind() {
    let mut run = Run::quiet();
    run.rules.tuning.litter_chance = 0.0;
    run.place("vending_soda", 24, 35, 0);
    let guest = run.guest(|customer| {
        customer.fun = 95.0;
        customer.hunger = 60.0;
    });
    run.seconds(10);
    let after = run.arcade.crowd.get(guest).unwrap();
    assert_eq!(after.fun, 75.0, "a drink takes 20 points of fun away");
    assert!(after.hunger < 40.0);
}

#[test]
fn the_floor_never_holds_more_than_48_walkers_and_the_guests_beyond_pay_at_the_door() {
    let mut run = Run::new();
    run.arcade.cash = 50_000_000;
    run.arcade.level = 25;
    run.rules.tuning.arrivals_per_appeal = 50.0;
    run.rules.tuning.arrivals_cap_max = 2_000.0;
    run.rules.tuning.arrivals_cap_base = 2_000.0;
    run.rules.tuning.vip_interval_seconds = 0;
    run.apply(Command::ExpandFloor {
        from: Tile::new(14, 26),
        to: Tile::new(33, 45),
        style: Arcade::START_FLOOR.into(),
    })
    .unwrap();
    // The price of a copy grows too fast to buy a hundred, so the machines are put down
    // without a purchase.
    for y in [27, 30, 33, 36, 41, 44] {
        for x in 15..=32 {
            if x != 24 {
                run.arcade
                    .objects
                    .add("cabinet_retro", Tile::new(x, y), Rotation::new(0));
            }
        }
    }
    run.arcade.revision += 1;
    let places = run
        .arcade
        .customer_limit(&run.rules.catalog, &run.rules.tuning);
    assert!(places > MAX_WALKERS, "{places} places");
    let mut most = 0;
    let mut in_sight = 0;
    run.watch(60, |run| {
        most = most.max(run.arcade.guests_here());
        in_sight = in_sight.max(run.arcade.crowd.customers.len());
    });
    assert_eq!(most, MAX_WALKERS);
    assert!(
        in_sight > MAX_WALKERS,
        "the guests on the pavement who have left hold no place: {in_sight} people in sight"
    );
    let at_machines: i64 = run.arcade.objects.iter().map(|placed| placed.earned).sum();
    let ledger = &run.arcade.ledger;
    let takings = ledger.last_operating_income + ledger.minute_operating_income;
    assert!(
        takings > at_machines,
        "takings {takings} and {at_machines} at the machines: nothing was paid at the door"
    );
}

#[test]
fn overflow_guests_pay_half_more_during_a_fever() {
    let mut run = Run::new();
    run.arcade.cash = 50_000_000;
    run.arcade.level = 25;
    run.rules.tuning.arrivals_per_appeal = 50.0;
    run.rules.tuning.arrivals_cap_max = 2_000.0;
    run.rules.tuning.arrivals_cap_base = 2_000.0;
    run.rules.tuning.vip_interval_seconds = 0;
    run.apply(Command::ExpandFloor {
        from: Tile::new(14, 26),
        to: Tile::new(33, 45),
        style: Arcade::START_FLOOR.into(),
    })
    .unwrap();
    for y in [27, 30, 33, 36, 41, 44] {
        for x in 15..=32 {
            if x != 24 {
                run.arcade
                    .objects
                    .add("cabinet_retro", Tile::new(x, y), Rotation::new(0));
            }
        }
    }
    run.arcade.revision += 1;
    run.watch(15, |_| {});
    assert_eq!(run.arcade.guests_here(), MAX_WALKERS);
    run.arcade.hype.trigger_fever_now();
    run.tick();
    assert!(run.arcade.hype.in_fever());
    let before_base = run.arcade.ledger.minute_base_income;
    let before_op = run.arcade.ledger.minute_operating_income;
    run.arcade.crowd.arrival_progress = 0.99;
    let at_machines_before: i64 = run.arcade.objects.iter().map(|placed| placed.earned).sum();
    run.tick();
    let at_machines_after: i64 = run.arcade.objects.iter().map(|placed| placed.earned).sum();
    let door_op = (run.arcade.ledger.minute_operating_income - before_op)
        - (at_machines_after - at_machines_before);
    let at_machines_base = ((at_machines_after - at_machines_before) as f32 / 1.5).round() as i64;
    let door_base = (run.arcade.ledger.minute_base_income - before_base) - at_machines_base;
    assert!(door_base > 0, "expected an overflow payment at the door");
    assert_eq!(door_op, (door_base as f32 * 1.5).round() as i64);
}

#[test]
fn the_arrival_cap_grows_with_the_level_and_with_posters() {
    let mut run = Run::quiet();
    let cap = |run: &Run| run.arcade.arrivals_cap(&run.rules.tuning, &run.rules.perks);
    assert_eq!(cap(&run), 13.0);
    run.arcade.level = 5;
    assert_eq!(cap(&run), 25.0);
    run.arcade.level = 25;
    assert_eq!(cap(&run), 50.0);
    run.hire("posters", 10);
    assert!((cap(&run) - 75.0).abs() < 1e-3, "posters raise the cap by half their share");
}

// Decoration

#[test]
fn floor_and_wall_styles_count_as_decoration_and_draw_guests() {
    let mut run = Run::quiet();
    run.rules.tuning.arrivals_per_appeal = 0.5;
    run.arcade.cash = 1_000_000;
    run.arcade.level = 25;
    run.place("cabinet_retro", 24, 35, 0);
    let catalog = run.rules.catalog.clone();
    let rate = |run: &Run| {
        run.arcade
            .arrivals_per_minute(&run.rules.catalog, &run.rules.tuning, &run.rules.perks)
    };
    assert_eq!(run.arcade.decor_score(&catalog), 0.0);
    assert_eq!(run.arcade.vibe_bonus(&catalog), 0.0);
    let plain = rate(&run);

    run.apply(Command::BuildFloor {
        from: Arcade::START_ROOM.0,
        to: Arcade::START_ROOM.1,
        style: "marble".into(),
    })
    .unwrap();
    assert_eq!(
        run.arcade.decor_score(&catalog),
        36.0,
        "36 tiles of a 4 point floor at a quarter each"
    );
    run.apply(Command::SetWallStyle {
        style: "neon".into(),
    })
    .unwrap();
    assert_eq!(
        run.arcade.decor_score(&catalog),
        36.0 + 30.0,
        "24 outer wall segments of a 5 point wall at a quarter each"
    );
    run.place("plant_palm", 21, 33, 0);
    assert_eq!(run.arcade.decor_score(&catalog), 69.0);
    assert!((rate(&run) - plain - 0.5 * 0.25 * 69.0).abs() < 1e-3);
    assert_eq!(run.arcade.vibe_bonus(&catalog), 4.0, "the vibe has a top");
    run.refresh();
    assert_eq!(run.arcade.decor.score, 69.0, "a tick keeps the score for the layout");
}

#[test]
fn a_good_looking_venue_makes_each_play_end_happier() {
    let mood = |decorated: bool| {
        let mut run = Run::quiet();
        run.arcade.cash = 1_000_000;
        run.arcade.level = 25;
        if decorated {
            run.apply(Command::BuildFloor {
                from: Arcade::START_ROOM.0,
                to: Arcade::START_ROOM.1,
                style: "wood_warm".into(),
            })
            .unwrap();
        }
        run.place("cabinet_retro", 24, 35, 0);
        let guest = run.guest(|_| {});
        run.seconds(8);
        run.arcade.crowd.get(guest).unwrap().mood
    };
    assert_eq!(mood(true) - mood(false), 1.0, "36 x 0.25 over 36 tiles x 4");
}

// The franchise

#[test]
fn the_stars_grow_with_the_square_root_of_the_lifetime_earnings() {
    assert_eq!(stars_for(0), 0);
    assert_eq!(stars_for(14_999), 0);
    assert_eq!(stars_for(15_000), 1);
    assert_eq!(stars_for(59_999), 1);
    assert_eq!(stars_for(60_000), 2);
    assert_eq!(stars_for(150_000), 3);
    assert_eq!(stars_for(1_500_000), 10);
    assert_eq!(stars_for(-5), 0);
}

#[test]
fn a_franchise_is_locked_until_level_10_and_150_000_dollars_earned() {
    let mut run = Run::quiet();
    run.place("cabinet_retro", 21, 33, 0);
    run.arcade.level = 10;
    run.arcade.ledger.lifetime_earned = 149_999;
    let before = (run.arcade.cash, run.arcade.objects.len(), run.arcade.revision);
    assert_eq!(run.order(Order::Franchise), Err(Refusal::FranchiseLocked));
    assert_eq!(
        (run.arcade.cash, run.arcade.objects.len(), run.arcade.revision),
        before
    );
    assert!(!run.arcade.franchise_unlocked(), "level 10 alone does not open the franchise");
    run.arcade.level = 9;
    run.arcade.ledger.lifetime_earned = 900_000;
    assert!(!run.arcade.franchise_unlocked(), "the earnings alone do not open it");
    assert_eq!(run.order(Order::Franchise), Err(Refusal::FranchiseLocked));
    assert_eq!(
        Refusal::FranchiseLocked.message(),
        "A franchise opens at level 10 with $150,000 earned."
    );
    run.arcade.level = 10;
    run.arcade.ledger.lifetime_earned = 150_000;
    assert!(run.arcade.franchise_unlocked());
    run.arcade.stars_awarded = 3;
    assert_eq!(
        run.order(Order::Franchise),
        Err(Refusal::NoStarsYet),
        "an open franchise needs a star that is not paid yet"
    );
    assert_eq!(run.arcade.objects.len(), 1);
}

#[test]
fn a_franchise_starts_a_new_location_and_keeps_what_lasts() {
    let mut run = Run::quiet();
    run.arcade.cash = 80_000;
    run.arcade.level = 10;
    for x in 21..=23 {
        run.place("cabinet_retro", x, 33, 0);
    }
    run.refresh();
    run.hire("tokens", 2);
    run.hire("technician", 1);
    run.order(Order::Grant {
        id: "welcome_tokens".into(),
    })
    .unwrap();
    run.arcade.credit_tokens(LedgerReason::Goal, 5);
    run.order(Order::UseBoost {
        kind: INCOME_2X.into(),
    })
    .unwrap();
    run.arcade.cosmetics = vec!["gold_floor".into()];
    run.arcade.equipped = "gold_floor".into();
    run.arcade.board.lanes[0].rank = 7;
    run.arcade.board.lanes[2].rank = 4;
    run.arcade.xp = 55.0;
    run.arcade.jackpots = 4;
    run.arcade.crowd.served = 90;
    run.arcade.ledger.lifetime_earned = 150_000;
    run.arcade.ledger.lifetime_takings = 120_000;
    run.arcade.ledger.base_income_per_minute = 700;
    let tokens = run.arcade.golden_tokens;
    let revision = run.arcade.revision;
    assert_eq!(run.arcade.stars_available(), 3);

    run.order(Order::Franchise).unwrap();
    let arcade = &run.arcade;
    assert_eq!(
        (arcade.franchise_stars, arcade.stars_awarded, arcade.location),
        (3, 3, 1)
    );
    assert_eq!((arcade.cash, arcade.level, arcade.xp), (600, 1, 0.0));
    assert_eq!(arcade.board, Board::fresh(), "the new location starts the board again");
    for lane in 0..goals::LANES {
        let progress = goals::progress(arcade, &run.rules.catalog, &run.rules.perks, lane);
        assert_eq!(progress.map(|(done, _)| done), Some(0), "no lane is ready after a franchise");
    }
    assert_eq!(arcade.ledger.lifetime_takings, 120_000, "the takings since the first game go on");
    assert!(arcade.objects.is_empty() && arcade.perks.is_empty() && arcade.undo.is_empty());
    assert_eq!(arcade.plot.floor_count(), 36);
    assert_eq!((arcade.jackpots, arcade.crowd.served), (0, 0));
    assert_eq!(arcade.ledger.base_income_per_minute, 0);
    assert!(arcade.revision > revision, "the scene draws the new location");
    assert_eq!(arcade.golden_tokens, tokens);
    assert!(arcade.discovered_combos.contains("retro_row"));
    assert_eq!(arcade.ledger.lifetime_earned, 150_000);
    assert!(arcade.ledger.has_entitlement("welcome_tokens"));
    assert_eq!(arcade.ledger.boost_seconds(INCOME_2X), 120);
    assert_eq!(arcade.cosmetics, ["gold_floor"]);
    assert_eq!(arcade.equipped, "gold_floor");
    assert!((arcade.star_mult() - 1.45).abs() < 1e-6);

    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    run.arcade.ledger.boosts.clear();
    assert_eq!(
        run.price(cabinet),
        15,
        "10 x 1.45 for three stars x 1.02 for one found combo"
    );
    run.tick();
    assert!(run.saw(|event| *event == Event::Franchised { stars: 3 }));
    assert_eq!(
        run.order(Order::Franchise),
        Err(Refusal::FranchiseLocked),
        "the new location starts at level 1"
    );
    run.arcade.level = 10;
    assert_eq!(
        run.order(Order::Franchise),
        Err(Refusal::NoStarsYet),
        "the same earnings pay their stars once"
    );
    run.arcade.ledger.lifetime_earned = 240_000;
    assert_eq!(run.arcade.stars_available(), 1);
}

// The ledger and the entitlement hook

#[test]
fn the_income_rate_counts_repairs_and_excludes_boosts_tips_and_construction() {
    let mut ledger = Ledger::default();
    ledger.income(LedgerReason::Play, 40, 20);
    ledger.income(LedgerReason::Food, 9, 9);
    ledger.income(LedgerReason::Prize, 12, 12);
    ledger.income(LedgerReason::Jackpot, 500, 500);
    ledger.income(LedgerReason::Tip, 150, 150);
    ledger.income(LedgerReason::Refund, 75, 75);
    ledger.income(LedgerReason::Grant, 500, 500);
    ledger.expense(LedgerReason::Upgrade, 400);
    ledger.expense(LedgerReason::Repair, 30);
    ledger.expense(LedgerReason::Purchase, 150);
    ledger.expense(LedgerReason::Upkeep, 5);
    ledger.expense(LedgerReason::Wage, 8);
    assert_eq!(
        (ledger.minute_operating_income, ledger.minute_operating_expense),
        (61, 43)
    );
    assert_eq!(ledger.minute_base_income, 41);
    assert_eq!(
        ledger.lifetime_earned,
        40 + 9 + 12 + 500 + 150,
        "a refund and a gift are not earnings"
    );
    ledger.close_minute(13);
    assert_eq!((ledger.last_repairs, ledger.minute_repairs), (30, 0));
    assert_eq!(ledger.base_income_per_minute, 41 - 13 - 30);
    assert_eq!(
        (ledger.last_operating_income, ledger.last_operating_expense),
        (61, 43)
    );
    assert_eq!(
        (ledger.minute_operating_income, ledger.minute_base_income),
        (0, 0)
    );
}

#[test]
fn a_slow_minute_lowers_the_measured_rate_and_a_loss_stops_the_payout() {
    let mut ledger = Ledger::default();
    ledger.income(LedgerReason::Play, 310, 310);
    ledger.close_minute(10);
    assert_eq!(ledger.base_income_per_minute, 100, "an opening surge counts for one third");
    ledger.income(LedgerReason::Play, 50, 50);
    ledger.close_minute(10);
    assert_eq!(ledger.base_income_per_minute, 80);
    ledger.close_minute(10);
    assert_eq!(ledger.base_income_per_minute, -10);
}

#[test]
fn cash_and_tokens_move_through_the_ledger_and_a_debit_never_overdraws() {
    let mut run = Run::quiet();
    run.arcade.credit_cash(LedgerReason::Goal, 250);
    assert_eq!(run.arcade.cash, 850);
    assert_eq!(run.arcade.ledger.lifetime_earned, 250);
    assert_eq!(run.arcade.ledger.minute_operating_income, 0);
    run.arcade.credit_cash(LedgerReason::Goal, -40);
    assert_eq!(run.arcade.cash, 850, "a credit adds or does nothing");
    assert_eq!(
        run.arcade.debit_cash(LedgerReason::Upgrade, 2000),
        Err(Refusal::CannotAfford { price: 2000 })
    );
    assert_eq!(run.arcade.cash, 850);
    run.arcade.debit_cash(LedgerReason::Wage, 50).unwrap();
    assert_eq!(run.arcade.cash, 800);
    assert_eq!(run.arcade.ledger.minute_operating_expense, 50);

    run.arcade.credit_tokens(LedgerReason::Goal, 4);
    assert_eq!(
        run.arcade.debit_tokens(LedgerReason::Boost, 5),
        Err(Refusal::NotEnoughTokens { price: 5 })
    );
    run.arcade.debit_tokens(LedgerReason::Boost, 3).unwrap();
    assert_eq!(run.arcade.golden_tokens, 1);
    assert_eq!(
        (run.arcade.ledger.tokens_earned, run.arcade.ledger.tokens_spent),
        (4, 3)
    );
}

#[test]
fn operating_costs_include_repairs_and_exclude_upgrade_purchases() {
    let mut run = Run::new();
    run.place("cabinet_retro", 24, 35, 0);
    run.place("cabinet_retro", 21, 33, 0);
    run.seconds(120);
    let steady = run.arcade.ledger.base_income_per_minute;
    assert!(steady > 0, "rate {steady}");
    run.arcade.level = 5;
    run.arcade.cash = 50_000;
    run.order(Order::Hire {
        perk: "tokens".into(),
    })
    .unwrap();
    let cabinet = run.arcade.objects.iter().next().unwrap().id;
    run.arcade.objects.get_mut(cabinet).unwrap().condition = 0.5;
    run.order(Order::Repair { id: cabinet }).unwrap();
    run.order(Order::UpgradeMachine { id: cabinet }).unwrap();
    run.seconds(60);
    assert!(
        run.arcade.ledger.base_income_per_minute > steady / 2,
        "rate {} after one-time costs, {steady} before",
        run.arcade.ledger.base_income_per_minute
    );
    assert_eq!(
        run.arcade.ledger.last_operating_expense,
        8 + 10 + 20,
        "upkeep and the repair only"
    );
}

#[test]
fn an_entitlement_is_granted_once() {
    let mut run = Run::quiet();
    assert_eq!(run.arcade.ledger.entitlement_mult(), 1.0);
    run.order(Order::Grant {
        id: "welcome_tokens".into(),
    })
    .unwrap();
    assert_eq!(run.arcade.golden_tokens, 10);
    let before = (run.arcade.cash, run.arcade.golden_tokens, run.arcade.dirty);
    assert_eq!(
        run.order(Order::Grant {
            id: "welcome_tokens".into()
        }),
        Err(Refusal::AlreadyGranted)
    );
    assert_eq!(
        (run.arcade.cash, run.arcade.golden_tokens, run.arcade.dirty),
        before
    );
    run.order(Order::Grant {
        id: "starter_cash".into(),
    })
    .unwrap();
    assert_eq!(run.arcade.cash, before.0 + 500);
    assert_eq!(
        run.arcade.ledger.lifetime_earned, 0,
        "a gift is not money that the arcade earned"
    );
    run.order(Order::Grant {
        id: "remove_ads".into(),
    })
    .unwrap();
    assert!(run.arcade.ledger.has_entitlement("remove_ads"));
    assert_eq!(
        run.arcade.ledger.entitlement_mult(),
        1.0,
        "no entitlement changes takings today"
    );
    assert_eq!(
        run.order(Order::Grant { id: String::new() }),
        Err(Refusal::AlreadyGranted)
    );
    assert_eq!(run.arcade.ledger.entitlements.len(), 3);
}

#[test]
fn every_order_that_a_save_must_record_marks_the_arcade_as_changed() {
    let mut run = Run::quiet();
    run.hire("host", 1);
    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    let dirty = run.arcade.dirty;
    let (cash, revision) = (run.arcade.cash, run.arcade.revision);
    run.order(Order::StepPrice {
        id: cabinet,
        up: true,
    })
    .unwrap();
    assert_eq!(run.arcade.dirty, dirty + 1);
    run.order(Order::Dismiss {
        perk: "host".into(),
    })
    .unwrap();
    assert_eq!(run.arcade.dirty, dirty + 2);
    assert_eq!(
        (run.arcade.cash, run.arcade.revision),
        (cash, revision),
        "neither order moves the cash or the layout"
    );
    assert!(run
        .order(Order::Dismiss {
            perk: "host".into()
        })
        .is_err());
    assert_eq!(run.arcade.dirty, dirty + 2, "a refused order marks nothing");
}

// Goals

#[test]
fn claiming_a_contract_pays_cash_and_experience_and_counts_as_earned() {
    let mut run = Run::quiet();
    run.place("cabinet_retro", 24, 35, 0);
    let cash = run.arcade.cash;
    run.order(Order::ClaimGoal { lane: 0 }).unwrap();
    assert_eq!(run.arcade.cash, cash + 60);
    assert_eq!(run.arcade.golden_tokens, 0, "only a Mastery contract pays a token");
    assert_eq!(run.arcade.xp, 5.0);
    assert_eq!(run.arcade.ledger.lifetime_earned, 60);
    assert_eq!(run.arcade.ledger.lifetime_takings, 0, "a reward is not takings");
    let next = goals::current(&run.arcade, &run.rules.catalog, &run.rules.perks);
    assert_eq!((next.step, next.total), (2, 15));
    assert_eq!((next.chapter, next.chapter_name.as_str()), (1, "Opening Night"));
    assert_eq!((next.reward_cash, next.reward_xp, next.reward_tokens), (60, 5, 0));
}

#[test]
fn the_contract_metrics_read_the_arcade() {
    let mut run = Run::quiet();
    run.arcade.cash = 100_000;
    run.arcade.level = 10;
    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    run.order(Order::UpgradeMachine { id: cabinet }).unwrap();
    run.place("prize_counter", 21, 37, 0);
    run.place("vending_soda", 26, 33, 0);
    run.place("plant_palm", 21, 33, 0);
    run.hire("tokens", 2);
    run.hire("posters", 1);
    run.hire("host", 1);
    run.arcade.tickets_redeemed = 40;
    run.arcade.hype.fevers_triggered = 3;
    run.arcade.jackpots = 2;
    run.arcade.early_pops = 1;
    run.arcade.vips_served = 1;
    run.arcade.repairs = 6;
    run.arcade.crowd.served = 17;
    run.arcade.ledger.lifetime_earned = 12_345;
    run.arcade.ledger.lifetime_takings = 9_000;
    let read = |metric| goals::measure(&run.arcade, &run.rules.catalog, &run.rules.perks, metric);
    assert_eq!(read(Metric::Machines), 1, "a prize counter is not a machine");
    assert_eq!(read(Metric::FoodItems), 1);
    assert_eq!(read(Metric::DecorItems), 1);
    assert_eq!(read(Metric::FloorTiles), 36);
    assert_eq!(read(Metric::MachineLevels), 1, "the levels bought, not the level");
    assert_eq!(read(Metric::MaxedMachines), 0);
    assert_eq!(read(Metric::Staff), 1, "upgrades are not staff");
    assert_eq!(read(Metric::Tickets), 40);
    assert_eq!(read(Metric::Fevers), 3);
    assert_eq!(read(Metric::Jackpots), 2);
    assert_eq!(read(Metric::EarlyPops), 1);
    assert_eq!(read(Metric::Vips), 1);
    assert_eq!(read(Metric::Repairs), 6);
    assert_eq!(read(Metric::Served), 17);
    assert_eq!(read(Metric::Takings), 9_000, "what guests paid, not everything earned");
    assert_eq!(read(Metric::ActiveCombos), 0);
    assert_eq!(read(Metric::HappyMinutes(60)), 0, "minutes are counted on the board");
}

// The economy tables

#[test]
fn every_paying_item_earns_more_with_the_first_token_bonus() {
    let rules = common::rules();
    for item in rules.catalog.items.iter().filter(|item| item.revenue_per_use > 0) {
        let boosted = (item.revenue_per_use as f32 * 1.12).round() as u32;
        assert!(
            boosted > item.revenue_per_use,
            "{}: ${} stays ${boosted} with a 12 percent bonus",
            item.id,
            item.revenue_per_use
        );
    }
    let mut run = Run::quiet();
    let cabinet = run.place("cabinet_retro", 24, 35, 0);
    assert_eq!(run.price(cabinet), 10);
    run.hire("tokens", 1);
    assert_eq!(run.price(cabinet), 11);
}

#[test]
fn the_new_machines_the_new_floor_and_the_prize_counter_are_in_the_catalogue() {
    let catalog = common::catalog();
    let row = |id: &str| catalog.item(id).unwrap_or_else(|| panic!("no {id}"));
    let pinball = row("pinball");
    assert_eq!((pinball.footprint, pinball.unlock_level), ([1, 2], 5));
    assert_eq!(pinball.interaction_offsets, [[0, 2]]);
    assert_eq!((pinball.glow.as_str(), pinball.sprite.as_str()), ("#ff6ef7", "machines/pinball"));
    assert_eq!(pinball.tags, ["retro", "skill"]);
    let gachapon = row("gachapon");
    assert_eq!((gachapon.footprint, gachapon.unlock_level), ([1, 1], 4));
    assert_eq!((gachapon.glow.as_str(), gachapon.tags.clone()), ("#ffd23f", vec!["prizes".to_owned(), "claw".to_owned()]));
    let vr = row("vr_pod");
    assert_eq!((vr.footprint, vr.unlock_level, vr.glow.as_str()), ([1, 1], 8, "#52e5ff"));
    assert_eq!(vr.tags, ["action", "space", "neon"]);
    for machine in [pinball, gachapon, vr] {
        assert_eq!(machine.behavior(), Some(Behavior::TimedAttraction));
        assert_eq!((machine.category.as_str(), machine.rotations), ("arcade", 4));
        assert_eq!(machine.animations, ["idle", "active"]);
        assert!(machine.tickets_per_use > 0);
    }
    assert_eq!(row("prize_counter").unlock_level, 3);
    let floor = catalog.floor("neon_grid").unwrap();
    assert_eq!(
        (floor.name.as_str(), floor.price, floor.unlock_level, floor.decoration),
        ("Neon Grid", 42, 7, 4)
    );
    assert_eq!(floor.sprite, "floors/neon_grid");
    assert_eq!((row("bench").glow.as_str(), row("plant_palm").glow.as_str()), ("", ""));
    let tagged = |tag: &str| -> Vec<&str> {
        catalog
            .items
            .iter()
            .filter(|item| item.tags.iter().any(|known| known == tag))
            .map(|item| item.id.as_str())
            .collect()
    };
    assert_eq!(tagged("claw"), ["claw_plush", "gachapon", "claw_dino", "claw_cat"]);
    assert_eq!(tagged("neon"), ["vr_pod", "neon_sign", "lava_lamp", "arcade_sign"]);
    assert_eq!(tagged("plush"), ["plush_shelf", "plush_statue"]);
    assert_eq!(tagged("green"), ["plant_palm", "plant_fern"]);
    assert_eq!(tagged("seat"), ["dining_table", "bench"]);
    assert_eq!(tagged("space"), ["cabinet_space", "vr_pod"]);
    assert_eq!(tagged("robot"), ["robot_statue"]);
    assert_eq!(tagged("retro"), ["cabinet_retro", "cabinet_puzzle", "cabinet_space", "pinball"]);
}

#[test]
fn a_bad_glow_or_tickets_on_a_counter_is_reported() {
    let atlas = common::atlas();
    let mut catalog = common::catalog();
    catalog.items[0].glow = "cyan".into();
    let soda = catalog.items.iter().position(|item| item.id == "vending_soda").unwrap();
    catalog.items[soda].tickets_per_use = 3;
    let report = catalog.problems(&atlas).join("\n");
    assert!(report.contains("cabinet_retro: the glow is empty or a colour such as #52e5ff"));
    assert!(report.contains("vending_soda: only a machine that guests play gives tickets"));
}

// Saves

#[test]
fn a_version_3_save_loads_with_level_1_machines_the_same_cash_and_an_income_rate() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    arcade.cash = 4_321;
    for x in 21..=22 {
        arcade
            .apply(
                &rules.catalog,
                &rules.tuning,
                Command::Place {
                    item: "cabinet_retro".into(),
                    at: Tile::new(x, 33),
                    rotation: Rotation::new(0),
                },
            )
            .unwrap();
    }
    let now = common::save_v4(&arcade, 5.0);
    let old = save::SaveV3 {
        version: 3,
        saved_at_ms: now.saved_at_ms,
        cash: now.cash,
        level: now.level,
        xp: now.xp,
        goal_step: 4,
        satisfaction: now.satisfaction,
        served: now.served,
        income_per_minute: 0,
        plot_size: now.plot_size,
        wall_style: now.wall_style.clone(),
        floors: now.floors.clone(),
        tiles: now.tiles.clone(),
        walls: now.walls.clone(),
        doors: now.doors.clone(),
        items: now.items.clone(),
        objects: now
            .objects
            .chunks_exact(10)
            .flat_map(|object| object[..9].to_vec())
            .collect(),
        last_object_id: now.last_object_id,
        perks: vec!["technician".into()],
        perk_levels: vec![1],
    };
    let text = exact_game::json::to_string(&old).unwrap();
    assert!(text.contains("\"version\":3"));
    let upgraded = save::decode(&text).unwrap();
    assert_eq!(upgraded.version, save::VERSION);
    assert_eq!(save::VERSION, 5);
    assert_eq!(upgraded.objects.split(',').count(), 2);
    assert_eq!(upgraded.cash, arcade.cash, "the cash is not changed");
    assert_eq!((upgraded.golden_tokens, upgraded.franchise_stars), (0, 0));
    let back = save::restore(&upgraded, &rules.catalog, &rules.perks).unwrap();
    assert_eq!(back.cash, arcade.cash);
    assert_eq!(back.objects.len(), 2);
    assert!(back.objects.iter().all(|placed| placed.level == 1));
    assert_eq!(back.board.claimed(), 0, "goal step 4 was in the first chapter");
    assert_eq!(
        back.ledger.base_income_per_minute,
        0,
        "a legacy save with no measured trade cannot earn on assumed demand"
    );
}

#[test]
fn a_version_4_save_keeps_the_levels_and_everything_a_franchise_keeps() {
    let rules = common::rules();
    let mut run = Run::quiet();
    run.arcade.cash = 50_000;
    let first = run.place("cabinet_retro", 21, 33, 0);
    run.place("cabinet_retro", 22, 33, 0);
    run.place("cabinet_retro", 23, 33, 0);
    run.refresh();
    run.order(Order::UpgradeMachine { id: first }).unwrap();
    run.order(Order::UpgradeMachine { id: first }).unwrap();
    run.order(Order::Grant {
        id: "welcome_tokens".into(),
    })
    .unwrap();
    run.order(Order::UseBoost {
        kind: INCOME_2X.into(),
    })
    .unwrap();
    let arcade = &mut run.arcade;
    arcade.franchise_stars = 2;
    arcade.stars_awarded = 2;
    arcade.location = 1;
    arcade.jackpots = 7;
    arcade.tickets_redeemed = 1_234;
    arcade.vips_served = 3;
    arcade.quick_fixes = 9;
    arcade.hype.fevers_triggered = 5;
    arcade.hype.charge = 37.0;
    arcade.cosmetics = vec!["gold_floor".into(), "pink_walls".into()];
    arcade.equipped = "gold_floor".into();
    arcade.ledger.lifetime_earned = 98_765;
    arcade.ledger.base_income_per_minute = 432;

    let text = save::encode(arcade, 1_000.0);
    let back = save::restore(&save::decode(&text).unwrap(), &rules.catalog, &rules.perks).unwrap();
    assert_eq!(back.objects.get(first).unwrap().level, 3);
    assert_eq!(
        back.objects.iter().collect::<Vec<_>>(),
        arcade.objects.iter().collect::<Vec<_>>()
    );
    assert_eq!(back.discovered_combos, arcade.discovered_combos);
    assert_eq!(back.golden_tokens, arcade.golden_tokens);
    assert_eq!(
        (back.franchise_stars, back.stars_awarded, back.location),
        (2, 2, 1)
    );
    assert_eq!(
        (back.jackpots, back.tickets_redeemed, back.vips_served, back.quick_fixes),
        (7, 1_234, 3, 9)
    );
    assert_eq!((back.hype.fevers_triggered, back.hype.charge), (5, 37.0));
    assert_eq!(back.cosmetics, arcade.cosmetics);
    assert_eq!(back.equipped, "gold_floor");
    assert_eq!(back.ledger.lifetime_earned, 98_765);
    assert_eq!(back.ledger.base_income_per_minute, 432);
    assert_eq!(back.ledger.entitlements, ["welcome_tokens"]);
    assert_eq!(back.ledger.boost_seconds(INCOME_2X), 120);
    assert_eq!(
        save::encode(&back, 1_000.0),
        text,
        "a save of the restored arcade is the same text"
    );
}

#[test]
fn an_absence_is_paid_at_the_base_rate_and_runs_down_the_boosts() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    arcade.apply(&rules.catalog, &rules.tuning, Command::Place {
        item: "cabinet_retro".into(),
        at: Tile::new(21, 33),
        rotation: Rotation::new(0),
    }).unwrap();
    arcade.ledger.base_income_per_minute = 120;
    arcade.ledger.add_boost(INCOME_2X, 1800);
    arcade.ledger.add_boost("long", 9_000);
    let text = save::encode(&arcade, 0.0);
    let saved = save::decode(&text).unwrap();
    assert_eq!(saved.income_per_minute, 120);

    let mut back = save::restore(&saved, &rules.catalog, &rules.perks).unwrap();
    let hour = 3_600_000.0;
    let gone = save::welcome_back(&mut back, &saved, hour, &rules.tuning, &rules.perks);
    assert_eq!((gone.seconds, gone.earned), (3600.0, 120 * 60 / 2));
    assert_eq!(back.cash, arcade.cash + 3600);
    assert_eq!(back.ledger.lifetime_earned, 3600);
    assert_eq!(
        back.ledger.boost_seconds(INCOME_2X),
        0,
        "the boost ran out while the player was away"
    );
    assert_eq!(back.ledger.boost_seconds("long"), 5_400);
    assert_eq!(
        back.ledger.boost_mult(),
        1.0,
        "an absence is never paid double"
    );
}

#[test]
fn an_unplayed_cabinet_cannot_earn_overnight_at_any_price() {
    let rules = common::rules();
    let mut run = Run::new();
    let id = run.place("cabinet_retro", 24, 35, 0);
    for step in 0..=2 {
        if step > 0 {
            run.order(Order::StepPrice { id, up: true }).unwrap();
        }
        let saved = save::decode(&save::encode(&run.arcade, 0.0)).unwrap();
        let mut back = save::restore(&saved, &rules.catalog, &rules.perks).unwrap();
        let gone = save::welcome_back(&mut back, &saved, 28_800_000.0, &rules.tuning, &rules.perks);
        assert_eq!(gone.earned, 0);
    }
}

#[test]
fn selling_undoing_or_repricing_an_earner_restarts_the_offline_sample() {
    for action in 0..3 {
        let mut run = Run::new();
        let id = run.place("cabinet_retro", 24, 35, 0);
        run.seconds(90);
        assert!(run.arcade.ledger.base_income_per_minute > 0);
        let takings = run.arcade.ledger.minute_operating_income;
        match action {
            0 => run.apply(Command::Sell { id }).unwrap(),
            1 => run.apply(Command::Undo).unwrap(),
            _ => run.order(Order::StepPrice { id, up: true }).unwrap(),
        }
        assert_eq!(run.arcade.ledger.base_income_per_minute, 0);
        assert_eq!(run.arcade.ledger.minute_base_income, 0);
        assert_eq!(run.arcade.ledger.minute_operating_income, takings);
    }
}

#[test]
fn a_saved_rate_requires_a_working_source_of_revenue() {
    let rules = common::rules();
    let mut run = Run::new();
    run.arcade.ledger.base_income_per_minute = 80;
    for broken in [false, true] {
        if broken {
            let id = run.place("cabinet_retro", 24, 35, 0);
            run.arcade.objects.get_mut(id).unwrap().condition = 0.0;
        }
        let saved = save::decode(&save::encode(&run.arcade, 0.0)).unwrap();
        let mut back = save::restore(&saved, &rules.catalog, &rules.perks).unwrap();
        let gone = save::welcome_back(&mut back, &saved, 3_600_000.0, &rules.tuning, &rules.perks);
        assert_eq!(gone.earned, 0);
    }
}
