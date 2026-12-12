mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::catalog::Catalog;
use arcade_empire_logic::combos::Combos;
use arcade_empire_logic::crowd::{Activity, Customer};
use arcade_empire_logic::grid::{Edge, Rotation, Tile};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::perks::Perks;
use arcade_empire_logic::sim::{
    heads_positive, sidewalk_leg, Clock, Dice, Event, EXTERIOR_MIN, STREET_PACE,
};
use arcade_empire_logic::tuning::Tuning;
use arcade_empire_logic::Arcade;

const HZ: u32 = 60;

struct TestDice(u64);

impl Dice for TestDice {
    fn roll(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

struct Run {
    arcade: Arcade,
    catalog: Catalog,
    tuning: Tuning,
    perks: Perks,
    combos: Combos,
    tick: u64,
    dice: TestDice,
    events: Vec<Event>,
}

impl Run {
    fn new() -> Self {
        Self::seeded(7)
    }

    fn seeded(seed: u64) -> Self {
        let tuning = common::tuning();
        Self {
            arcade: Arcade::starter(&tuning),
            catalog: common::catalog(),
            tuning,
            perks: common::perks(),
            combos: common::combos(),
            tick: 0,
            dice: TestDice(seed),
            events: Vec::new(),
        }
    }

    fn tick(&mut self) {
        self.tick += 1;
        let clock = Clock {
            tick: self.tick,
            hz: HZ,
        };
        let events = self.arcade.step(
            &self.catalog,
            &self.tuning,
            &self.perks,
            &self.combos,
            clock,
            &mut self.dice,
        );
        self.events.extend(events);
    }

    fn seconds(&mut self, seconds: u32) {
        for _ in 0..seconds * HZ {
            self.tick();
        }
    }

    /// Runs tick by tick and checks `each` after every tick.
    fn watch(&mut self, seconds: u32, mut each: impl FnMut(&Run)) {
        for _ in 0..seconds * HZ {
            self.tick();
            each(self);
        }
    }

    fn apply(&mut self, command: Command) {
        self.arcade
            .apply(&self.catalog, &self.tuning, command)
            .unwrap();
    }

    fn place(&mut self, item: &str, x: i32, y: i32, turns: u8) -> u32 {
        self.apply(Command::Place {
            item: item.into(),
            at: Tile::new(x, y),
            rotation: Rotation::new(turns),
        });
        self.arcade.objects.iter().last().unwrap().id
    }

    fn order(&mut self, order: Order) {
        self.arcade
            .manage(&self.catalog, &self.tuning, &self.perks, order)
            .unwrap();
    }

    fn hire(&mut self, perk: &str, levels: u32) {
        let (cash, level) = (self.arcade.cash, self.arcade.level);
        self.arcade.level = 30;
        self.arcade.cash = 10_000_000;
        for _ in 0..levels {
            self.order(Order::Hire { perk: perk.into() });
        }
        self.arcade.cash = cash;
        self.arcade.level = level;
    }

    fn uses(&self, id: u32) -> u32 {
        self.arcade.objects.get(id).unwrap().uses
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
            budget: 50,
            mood: 50.0,
            ..Customer::default()
        };
        edit(&mut customer);
        let id = customer.id;
        self.arcade.crowd.customers.push(customer);
        id
    }
}

#[test]
fn an_empty_arcade_attracts_nobody() {
    let mut run = Run::new();
    run.seconds(120);
    assert!(run.arcade.crowd.customers.is_empty());
    assert_eq!(run.arcade.cash, 600);
    run.place("plant_palm", 22, 34, 0);
    run.seconds(120);
    assert!(
        run.arcade.crowd.customers.is_empty(),
        "decorations alone attract nobody"
    );
}

#[test]
fn a_machine_attracts_customers_who_pay_each_time_they_play() {
    let mut run = Run::new();
    let cabinet = run.place("cabinet_retro", 22, 34, 0);
    run.seconds(59);
    let placed = run.arcade.objects.get(cabinet).unwrap().clone();
    assert!(placed.uses >= 2, "{} plays in a minute", placed.uses);
    assert_eq!(placed.earned, 10 * i64::from(placed.uses));
    let jackpots: i64 = run
        .events
        .iter()
        .map(|event| match event {
            Event::PopCollected { amount, .. } => *amount,
            _ => 0,
        })
        .sum();
    assert_eq!(run.arcade.cash, 600 - 200 + placed.earned + jackpots);
    assert!(placed.condition < 1.0);
}

#[test]
fn customers_never_cross_a_wall_or_stand_inside_an_item() {
    let mut run = Run::new();
    run.arcade.cash = 5000;
    run.place("cabinet_retro", 21, 33, 0);
    run.place("cabinet_retro", 25, 35, 1);
    run.place("vending_soda", 23, 33, 0);
    run.place("bench", 26, 37, 1);
    for x in 21..25 {
        run.place("plant_palm", x, 36, 0);
    }
    let mut last: Vec<(u32, Tile)> = Vec::new();
    let mut seen = 0;
    run.watch(180, |run| {
        let covered = run.arcade.objects.covered(&run.catalog, None);
        let now: Vec<(u32, Tile)> = run
            .arcade
            .crowd
            .customers
            .iter()
            .map(|customer| (customer.id, customer.tile()))
            .collect();
        for (id, tile) in &now {
            assert!(
                covered.binary_search(tile).is_err(),
                "customer {id} is inside an item at {tile:?}"
            );
            if let Some((_, before)) = last.iter().find(|(other, _)| other == id) {
                // A guest on the pavement is outside the plot, where no wall stands.
                let on_plot = run.arcade.plot.contains(*before) && run.arcade.plot.contains(*tile);
                if before != tile && on_plot {
                    assert!(
                        run.arcade.plot.passable(*before, *tile),
                        "customer {id} crossed {before:?} -> {tile:?}"
                    );
                }
            }
        }
        seen = seen.max(now.len());
        last = now;
    });
    assert!(seen >= 3, "only {seen} customers at once");
}

#[test]
fn one_place_at_an_item_holds_one_customer_and_a_user_stands_on_that_place() {
    let mut run = Run::new();
    run.arcade.cash = 20_000;
    run.arcade.level = 10;
    let hockey = run.place("air_hockey", 22, 34, 0);
    run.place("cabinet_retro", 21, 36, 0);
    let mut both = false;
    run.watch(240, |run| {
        let crowd = &run.arcade.crowd;
        let mut held: Vec<(u32, u32)> = crowd
            .customers
            .iter()
            .filter_map(|customer| customer.activity.holds())
            .collect();
        let count = held.len();
        held.sort_unstable();
        held.dedup();
        assert_eq!(held.len(), count, "two customers hold one place");
        for customer in &crowd.customers {
            if let Activity::Using { object, slot, .. } = customer.activity {
                if customer.path.is_empty() {
                    let placed = run.arcade.objects.get(object).unwrap();
                    let def = run.catalog.item(&placed.item).unwrap();
                    let spot = def.interaction_tiles(placed.at, placed.rotation)[slot as usize];
                    assert_eq!(customer.tile(), spot);
                }
            }
        }
        both |= crowd.users(hockey) == 2;
    });
    assert!(both, "the two-player table never had two players");
}

#[test]
fn customers_wait_in_a_short_queue_for_a_busy_machine() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 5.0;
    let cabinet = run.place("cabinet_retro", 22, 34, 0);
    let limit = run.tuning.max_queue as usize;
    let mut longest = 0;
    run.watch(120, |run| {
        let queue = run.arcade.crowd.queue(cabinet).len();
        assert!(queue <= limit, "{queue} customers wait");
        assert!(run.arcade.crowd.users(cabinet) <= 1);
        longest = longest.max(queue);
    });
    assert!(longest >= 1, "nobody ever waited");
}

#[test]
fn a_customer_who_waits_too_long_gives_up_unhappy() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    run.tuning.patience_per_minute = 6000.0;
    let cabinet = run.place("cabinet_retro", 22, 34, 0);
    let player = run.guest(|_| {});
    run.seconds(3);
    assert!(matches!(
        run.arcade.crowd.get(player).unwrap().activity,
        Activity::Using { .. }
    ));
    let waiter = run.guest(|_| {});
    run.seconds(4);
    assert_eq!(run.uses(cabinet), 1);
    let gone = run.arcade.crowd.get(waiter);
    assert!(gone.is_none() || gone.unwrap().activity == Activity::Leaving);
    assert!(run.arcade.crowd.satisfaction < 50.0);
}

#[test]
fn customers_leave_when_nothing_is_left_to_do_and_rate_the_visit() {
    let mut run = Run::new();
    let cabinet = run.place("cabinet_retro", 22, 34, 0);
    run.seconds(90);
    assert!(!run.arcade.crowd.customers.is_empty());
    run.apply(Command::Sell { id: cabinet });
    run.seconds(40);
    assert!(run.arcade.crowd.customers.is_empty());
    assert!(run.arcade.crowd.served >= 1);
    assert_ne!(run.arcade.crowd.satisfaction, 50.0);
}

#[test]
fn a_customer_who_cannot_pay_leaves_without_playing_and_lowers_satisfaction() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    let cabinet = run.place("cabinet_retro", 22, 34, 0);
    run.guest(|customer| customer.budget = 1);
    run.seconds(20);
    assert_eq!(run.uses(cabinet), 0);
    assert!(run.arcade.crowd.customers.is_empty());
    assert_eq!(run.arcade.crowd.satisfaction, 50.0 * 0.9 + 20.0 * 0.1);
}

#[test]
fn a_customer_stops_spending_at_their_budget() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    let cabinet = run.place("cabinet_retro", 22, 34, 0);
    let id = run.guest(|customer| {
        customer.budget = 20;
        customer.fun = 0.0;
    });
    run.seconds(60);
    assert_eq!(run.uses(cabinet), 2);
    assert!(run.arcade.crowd.get(id).is_none());
}

#[test]
fn a_hungry_customer_buys_food_and_a_tired_customer_rests() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    let soda = run.place("vending_soda", 22, 34, 0);
    let bench = run.place("bench", 25, 34, 0);
    let hungry = run.guest(|customer| {
        customer.fun = 100.0;
        customer.hunger = 60.0;
    });
    let tired = run.guest(|customer| {
        customer.fun = 100.0;
        customer.energy = 20.0;
    });
    let mut fed = false;
    let mut rested = false;
    run.watch(30, |run| {
        fed |= run
            .arcade
            .crowd
            .get(hungry)
            .is_some_and(|c| c.hunger < 70.0);
        rested |= run.arcade.crowd.get(tired).is_some_and(|c| c.energy > 50.0);
    });
    assert_eq!((run.uses(soda), run.uses(bench)), (1, 1));
    assert!(fed && rested);
    assert_eq!(run.arcade.cash, 600 - 310 - 90 + 9);
}

#[test]
fn a_customer_who_likes_a_machine_picks_it_over_an_equal_one() {
    let mut run = Run::new();
    run.arcade.level = 5;
    run.arcade.cash = 5_000;
    run.tuning.arrivals_per_appeal = 0.0;
    let retro = run.place("cabinet_retro", 23, 35, 0);
    let claw = run.place("claw_plush", 25, 35, 0);
    run.catalog
        .items
        .iter_mut()
        .for_each(|item| item.appeal = 10);
    run.guest(|customer| customer.interests = vec!["prizes".into()]);
    run.seconds(5);
    assert_eq!((run.uses(retro), run.uses(claw)), (0, 1));
}

#[test]
fn a_machine_wears_out_breaks_and_then_earns_nothing() {
    let mut run = Run::new();
    let cabinet = run.place("cabinet_retro", 22, 34, 0);
    run.arcade.objects.get_mut(cabinet).unwrap().condition = 0.03;
    run.seconds(240);
    assert_eq!(run.uses(cabinet), 2);
    assert_eq!(run.arcade.objects.get(cabinet).unwrap().condition, 0.0);
    assert!(run.events.contains(&Event::Broke {
        name: "Retro Cabinet".into()
    }));
    assert!(run.arcade.crowd.customers.is_empty());
    assert_eq!(
        run.arcade
            .arrivals_per_minute(&run.catalog, &run.tuning, &run.perks),
        0.0
    );
}

#[test]
fn upkeep_is_charged_each_minute_and_the_ledger_keeps_the_last_minute() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    run.place("cabinet_retro", 22, 34, 0);
    run.place("vending_soda", 24, 34, 0);
    run.seconds(59);
    assert_eq!(run.arcade.cash, 600 - 200 - 310);
    run.seconds(1);
    assert_eq!(run.arcade.cash, 600 - 200 - 310 - (8 + 10));
    let ledger = &run.arcade.ledger;
    assert_eq!(
        (ledger.last_operating_income, ledger.last_operating_expense),
        (0, 18)
    );
    assert_eq!(ledger.base_income_per_minute, -18);
    run.arcade.cash = 1;
    run.seconds(60);
    assert_eq!(run.arcade.cash, 0, "upkeep never takes the cash below zero");
}

#[test]
fn takings_give_experience_and_enough_experience_gives_a_level() {
    let mut run = Run::new();
    assert_eq!(run.arcade.xp_needed(&run.tuning), 20.0);
    run.place("cabinet_retro", 22, 34, 0);
    run.place("cabinet_retro", 24, 34, 0);
    run.seconds(240);
    assert!(
        run.arcade.level >= 2,
        "level {} after four minutes",
        run.arcade.level
    );
    assert!(run.events.contains(&Event::LevelUp { level: 2 }));
    assert!(run.arcade.xp < run.arcade.xp_needed(&run.tuning));
}

#[test]
fn the_level_stops_at_the_maximum() {
    let mut run = Run::new();
    run.tuning.max_level = 3;
    run.arcade.xp = 1e9;
    run.seconds(1);
    assert_eq!(run.arcade.level, 3);
}

#[test]
fn the_same_seed_gives_the_same_arcade() {
    let play = |seed: u64| {
        let mut run = Run::seeded(seed);
        run.place("cabinet_retro", 22, 34, 0);
        run.place("vending_soda", 24, 34, 0);
        run.seconds(150);
        (run.arcade.cash, run.arcade.crowd.clone())
    };
    assert_eq!(play(3), play(3));
    assert_ne!(play(3).1, play(4).1);
}

#[test]
fn customers_find_a_new_way_after_the_layout_changes() {
    let mut run = Run::new();
    run.arcade.cash = 5000;
    let cabinet = run.place("cabinet_retro", 21, 33, 0);
    run.seconds(30);
    run.apply(Command::Move {
        id: cabinet,
        at: Tile::new(26, 33),
        rotation: Rotation::new(1),
    });
    let before = run.uses(cabinet);
    let mut wrong = 0;
    run.watch(60, |run| {
        for customer in &run.arcade.crowd.customers {
            if matches!(customer.activity, Activity::Using { .. }) && customer.path.is_empty() {
                wrong += usize::from(customer.tile() != Tile::new(25, 33));
            }
        }
    });
    assert_eq!(wrong, 0);
    assert!(run.uses(cabinet) > before, "nobody played after the move");
}

#[test]
fn customers_use_a_second_entrance_when_the_first_is_closed() {
    let mut run = Run::new();
    let side = Edge::new(27, 35, arcade_empire_logic::grid::Side::West);
    run.apply(Command::SetDoor {
        edge: side,
        open: true,
    });
    run.apply(Command::SetDoor {
        edge: Arcade::START_DOOR,
        open: false,
    });
    let cabinet = run.place("cabinet_retro", 22, 34, 0);
    run.seconds(90);
    assert!(run.uses(cabinet) >= 1);
}

/// The acceptance loop: an empty arcade, one machine, customers, takings, more machines,
/// more land and more floor.
#[test]
fn a_player_grows_an_empty_arcade_with_the_money_it_earns() {
    let mut run = Run::new();
    assert!(run.arcade.objects.is_empty());
    run.place("cabinet_retro", 21, 33, 0);
    run.place("cabinet_retro", 22, 33, 0);
    run.place("bench", 26, 33, 0);
    let spent = 200 + 236 + 90;
    assert_eq!(run.arcade.cash, 600 - spent);
    let mut next_x = 23;
    for _minute in 0..12 {
        run.seconds(60);
        let soda = run.catalog.item("vending_soda").unwrap();
        if run.arcade.objects.copies("vending_soda") == 0 {
            if run.arcade.cash >= i64::from(soda.price) {
                run.place("vending_soda", 21, 37, 2);
            }
            continue;
        }
        let price = run.arcade.item_price(run.catalog.item("cabinet_retro").unwrap());
        let affordable = run.arcade.cash >= price && next_x <= 24;
        if affordable {
            run.place("cabinet_retro", next_x, 33, 0);
            next_x += 1;
        }
    }
    assert!(
        run.arcade.objects.len() >= 6,
        "{} items",
        run.arcade.objects.len()
    );
    assert!(run.arcade.level >= 3, "level {}", run.arcade.level);
    let takings: i64 = run.arcade.objects.iter().map(|placed| placed.earned).sum();
    assert!(takings > 300, "takings {takings}");

    let expansion = 120 + 122 + 6 * 10 + 840;
    let mut waited = 0;
    while run.arcade.cash < expansion {
        run.seconds(60);
        waited += 1;
        assert!(
            waited < 30,
            "the arcade earned too little to expand: ${}",
            run.arcade.cash
        );
    }
    let cash = run.arcade.cash;
    for y in [33, 34] {
        run.apply(Command::BuyLand {
            tile: Tile::new(29, y),
        });
    }
    run.apply(Command::BuildFloor {
        from: Tile::new(27, 33),
        to: Tile::new(29, 34),
        style: Arcade::START_FLOOR.into(),
    });
    assert_eq!(run.arcade.plot.floor_count(), 42);
    let claw = run.place("claw_plush", 28, 33, 0);
    assert_eq!(run.arcade.cash, cash - expansion);
    run.seconds(120);
    assert!(
        run.uses(claw) >= 1,
        "nobody reached the machine in the new wing"
    );
    assert!(run.arcade.crowd.satisfaction > 50.0);
}

#[test]
fn a_higher_price_earns_more_for_each_play_and_a_lower_price_earns_less() {
    let takings = |up: Option<bool>| {
        let mut run = Run::new();
        run.tuning.arrivals_per_appeal = 0.0;
        run.arcade.level = 3;
        run.arcade.cash = 5_000;
        let cabinet = run.place("cabinet_fighter", 22, 34, 0);
        if let Some(up) = up {
            run.order(Order::StepPrice { id: cabinet, up });
            run.order(Order::StepPrice { id: cabinet, up });
        }
        run.guest(|customer| customer.budget = 46);
        run.seconds(8);
        let placed = run.arcade.objects.get(cabinet).unwrap();
        (placed.uses, placed.earned)
    };
    assert_eq!(takings(None), (1, 23));
    assert_eq!(takings(Some(true)), (1, 46));
    assert_eq!(takings(Some(false)), (1, 12));
}

#[test]
fn an_overpriced_machine_loses_the_customer_to_a_fair_one() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    let dear = run.place("cabinet_retro", 23, 35, 0);
    let fair = run.place("cabinet_retro", 25, 35, 0);
    run.order(Order::StepPrice { id: dear, up: true });
    run.order(Order::StepPrice { id: dear, up: true });
    run.guest(|customer| customer.x = 24.5);
    run.seconds(6);
    assert_eq!((run.uses(dear), run.uses(fair)), (0, 1));
}

#[test]
fn a_technician_walks_to_a_worn_machine_and_repairs_it() {
    let wear_after = |technicians: u32| {
        let mut run = Run::new();
        run.tuning.arrivals_per_appeal = 0.0;
        run.hire("technician", technicians);
        let cabinet = run.place("cabinet_retro", 22, 34, 0);
        run.arcade.objects.get_mut(cabinet).unwrap().condition = 0.5;
        run.seconds(20);
        (
            run.arcade.objects.get(cabinet).unwrap().condition,
            run.events.clone(),
        )
    };
    assert_eq!(wear_after(0).0, 0.5);
    let (condition, events) = wear_after(1);
    assert_eq!(condition, 1.0);
    assert!(events.iter().any(|event| matches!(event, Event::Fixed { .. })));
}

#[test]
fn posters_bring_more_guests_and_wages_are_paid_each_minute() {
    let mut plain = Run::new();
    plain.place("cabinet_retro", 22, 34, 0);
    let mut busy = Run::new();
    busy.hire("posters", 5);
    busy.place("cabinet_retro", 22, 34, 0);
    let rate = |run: &Run| {
        run.arcade
            .arrivals_per_minute(&run.catalog, &run.tuning, &run.perks)
    };
    assert!((rate(&busy) / rate(&plain) - 1.5).abs() < 1e-4);

    let mut staffed = Run::new();
    staffed.tuning.arrivals_per_appeal = 0.0;
    staffed.hire("technician", 2);
    staffed.hire("host", 1);
    let cash = staffed.arcade.cash;
    staffed.seconds(60);
    assert_eq!(staffed.arcade.cash, cash - (32 + 48 + 28));
}

#[test]
fn upgrades_change_takings_wear_budgets_and_service_time() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    run.hire("tokens", 2);
    run.hire("parts", 5);
    run.arcade.level = 3;
    run.arcade.cash = 5_000;
    let cabinet = run.place("cabinet_fighter", 22, 34, 0);
    run.guest(|customer| customer.budget = 100);
    run.seconds(8);
    let placed = run.arcade.objects.get(cabinet).unwrap();
    assert_eq!(
        (placed.uses, placed.earned),
        (1, 27),
        "23 x 1.08 x 1.08 rounds to 27"
    );
    assert!((placed.condition - (1.0 - 0.02 * 0.4)).abs() < 1e-5);

    let mut rich = Run::new();
    rich.hire("loyalty", 4);
    rich.place("cabinet_retro", 22, 34, 0);
    let mut poor = Run::new();
    poor.place("cabinet_retro", 22, 34, 0);
    rich.seconds(20);
    poor.seconds(20);
    let budget = |run: &Run| {
        run.arcade
            .crowd
            .customers
            .first()
            .map(|c| c.budget)
            .unwrap()
    };
    let (rich, poor) = (budget(&rich) as f32, budget(&poor) as f32);
    assert!(
        rich >= (poor * 1.6).floor() - 1.0 && rich <= ((poor + 1.0) * 1.6).ceil(),
        "a guest with ${poor} brings ${rich} with four levels of loyalty cards"
    );
}

#[test]
fn a_cashier_at_a_counter_serves_faster_and_earns_more() {
    let served = |cashiers: u32| {
        let mut run = Run::new();
        run.tuning.arrivals_per_appeal = 0.0;
        run.tuning.litter_chance = 0.0;
        run.hire("cashier", cashiers);
        let soda = run.place("vending_soda", 25, 34, 0);
        run.seconds(10);
        let thirsty = run.guest(|customer| {
            customer.fun = 100.0;
            customer.hunger = 60.0;
        });
        let mut ticks = 0;
        run.watch(16, |run| {
            let drinking = run
                .arcade
                .crowd
                .get(thirsty)
                .is_some_and(|c| matches!(c.activity, Activity::Using { .. }) && c.path.is_empty());
            ticks += u32::from(drinking);
        });
        (ticks, run.arcade.objects.get(soda).unwrap().earned)
    };
    let (alone, plain) = served(0);
    let (helped, more) = served(1);
    assert_eq!(plain, 9);
    assert_eq!(more, 10, "9 x 1.15 rounds to 10");
    let expected = (8.0 * 0.65 * HZ as f32).round() as u32;
    assert!(alone.abs_diff(8 * HZ) <= 1, "{alone} ticks alone");
    assert!(
        helped.abs_diff(expected) <= 1,
        "{helped} ticks with a cashier, expected {expected}"
    );
}

#[test]
fn a_host_makes_each_play_near_the_host_end_happier() {
    let mood_after = |hosts: u32| {
        let mut run = Run::new();
        run.tuning.arrivals_per_appeal = 0.0;
        run.hire("host", hosts);
        // The host starts inside the entrance, and the cabinet's place is two tiles away.
        run.place("cabinet_retro", 24, 35, 0);
        let id = run.guest(|_| {});
        run.seconds(8);
        run.arcade.crowd.get(id).unwrap().mood
    };
    assert!((mood_after(1) - mood_after(0) - 4.0).abs() < 1e-4);
}

// Guests on the street

/// The border tile of the first lot's door, where its path meets the pavement.
const BORDER: Tile = Tile::new(24, 47);

fn leg(run: &Run, go_positive: bool) -> Vec<Tile> {
    sidewalk_leg(&run.arcade.plot, BORDER, Arcade::START_DOOR, go_positive)
}

/// Ticks until a guest is in the arcade's list, and returns the guest.
fn first_guest(run: &mut Run) -> Customer {
    for _ in 0..30 * HZ {
        run.tick();
        if let Some(guest) = run.arcade.crowd.customers.first() {
            return guest.clone();
        }
    }
    panic!("nobody came");
}

#[test]
fn the_walk_from_a_street_door_steps_over_the_kerb_and_follows_the_pavement_out_of_sight() {
    let run = Run::new();
    let left = leg(&run, false);
    assert_eq!(&left[..3], [Tile::new(24, 48), Tile::new(24, 49), Tile::new(23, 49)]);
    assert_eq!(left.last(), Some(&Tile::new(EXTERIOR_MIN - 2, 49)), "reaches past the drawn street end");
    let right = leg(&run, true);
    assert_eq!(&right[..3], [Tile::new(24, 48), Tile::new(24, 49), Tile::new(25, 49)]);
    assert_eq!(right.last(), Some(&Tile::new(48 + 8, 49)));
    for path in [&left, &right] {
        assert!(path.iter().all(|tile| !run.arcade.plot.contains(*tile)));
        assert!(path.windows(2).all(|pair| {
            (pair[0].x - pair[1].x).abs() + (pair[0].y - pair[1].y).abs() == 1
        }));
    }
    // Near a corner of the plot the walk ends 2 tiles past the last tile that the scene draws.
    let plot = &run.arcade.plot;
    let door = Arcade::START_DOOR;
    let near_left = sidewalk_leg(plot, Tile::new(3, 47), door, false);
    assert_eq!(near_left.last(), Some(&Tile::new(EXTERIOR_MIN - 2, 49)));
    let near_right = sidewalk_leg(plot, Tile::new(45, 47), door, true);
    assert_eq!(near_right.last(), Some(&Tile::new(48 + 8, 49)));
}

#[test]
fn a_door_to_the_side_street_and_a_door_to_the_gardens_have_their_own_walks() {
    let mut run = Run::new();
    run.arcade.cash = 100_000_000;
    // A room that reaches the last column, and a room at the first row and the first column.
    run.apply(Command::BuyLandRect {
        from: Tile::new(0, 0),
        to: Tile::new(47, 47),
    });
    run.arcade.cash = 10_000_000;
    for (from, to) in [((45, 20), (47, 22)), ((0, 0), (2, 2))] {
        run.apply(Command::BuildFloor {
            from: Tile::new(from.0, from.1),
            to: Tile::new(to.0, to.1),
            style: Arcade::START_FLOOR.into(),
        });
        run.arcade.cash = 10_000_000;
    }
    let plot = &run.arcade.plot;
    let side = arcade_empire_logic::grid::Side::West;
    let north = arcade_empire_logic::grid::Side::North;
    // The east wall of the first room faces the side street.
    let east = sidewalk_leg(plot, Tile::new(47, 21), Edge::new(48, 21, side), true);
    assert_eq!(&east[..3], [Tile::new(48, 21), Tile::new(49, 21), Tile::new(49, 22)]);
    assert_eq!(east.last(), Some(&Tile::new(49, 48 + 8)));
    let east_back = sidewalk_leg(plot, Tile::new(47, 21), Edge::new(48, 21, side), false);
    assert_eq!(east_back.last(), Some(&Tile::new(49, EXTERIOR_MIN - 2)));
    // The north and west walls of the second room face the gardens: straight out.
    let back = sidewalk_leg(plot, Tile::new(1, 0), Edge::new(1, 0, north), true);
    assert_eq!(back.first(), Some(&Tile::new(1, -1)));
    assert_eq!(back.last(), Some(&Tile::new(1, -8)));
    assert_eq!(back.len(), 8);
    let left = sidewalk_leg(plot, Tile::new(0, 1), Edge::new(0, 1, side), false);
    assert_eq!((left.first(), left.last()), (Some(&Tile::new(-1, 1)), Some(&Tile::new(-8, 1))));
}

#[test]
fn the_end_of_the_pavement_that_a_guest_uses_follows_from_the_guests_id() {
    let ends: Vec<bool> = (1..=40).map(heads_positive).collect();
    assert_eq!(ends, (1..=40).map(heads_positive).collect::<Vec<_>>());
    let positive = ends.iter().filter(|end| **end).count();
    assert!((10..=30).contains(&positive), "{positive} of 40 guests use the higher end");
}

#[test]
fn a_guest_comes_into_sight_at_the_end_of_the_pavement_and_walks_briskly_to_the_plot() {
    let mut run = Run::new();
    run.place("cabinet_retro", 22, 34, 0);
    let guest = first_guest(&mut run);
    let walk = leg(&run, heads_positive(guest.id));
    let far = *walk.last().unwrap();
    assert_eq!(guest.tile(), far, "the guest starts where the walk ends");
    assert!(!run.arcade.plot.contains(guest.tile()));
    assert_eq!(guest.activity, Activity::Arriving);
    // The path is the walk backwards, then the border tile, then the way to the door.
    assert_eq!(guest.path[..walk.len() - 1], walk[..walk.len() - 1].iter().rev().copied().collect::<Vec<_>>()[..]);
    assert_eq!(guest.path[walk.len() - 1], BORDER);
    assert_eq!(guest.path.last(), Some(&Tile::new(24, 38)), "the tile inside the door");
    let (hunger, energy) = (guest.hunger, guest.energy);
    let mut outside_ticks = 0;
    let mut inside_ticks = 0;
    run.watch(20, |run| {
        let Some(now) = run.arcade.crowd.get(guest.id) else {
            return;
        };
        if now.activity != Activity::Arriving {
            return;
        }
        if run.arcade.plot.contains(now.tile()) {
            inside_ticks += 1;
        } else {
            outside_ticks += 1;
            assert_eq!((now.hunger, now.energy), (hunger, energy), "the visit has not begun");
        }
    });
    let expected_outside = ((walk.len() as f32 - 0.5) / (2.4 * STREET_PACE) * HZ as f32) as i32;
    let expected_inside = (9.5 / 2.4 * HZ as f32) as i32;
    assert!((outside_ticks - expected_outside).abs() <= 3, "{outside_ticks} ticks on the street");
    assert!((inside_ticks - expected_inside).abs() <= 3, "{inside_ticks} ticks on the plot");
    assert!(run.uses(1) >= 1, "the guest played");
}

#[test]
fn a_guest_who_goes_home_walks_along_the_pavement_out_of_sight_and_holds_no_place_there() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    run.place("cabinet_retro", 22, 34, 0);
    let id = run.guest(|customer| customer.budget = 1);
    let walk = leg(&run, heads_positive(id));
    let far = *walk.last().unwrap();
    let mut trail: Vec<Tile> = Vec::new();
    let mut held = Vec::new();
    run.watch(25, |run| {
        if let Some(guest) = run.arcade.crowd.get(id) {
            if trail.last() != Some(&guest.tile()) {
                trail.push(guest.tile());
            }
            if guest.activity == Activity::Leaving {
                held.push((run.arcade.plot.contains(guest.tile()), run.arcade.guests_here()));
            }
        }
    });
    assert!(run.arcade.crowd.get(id).is_none(), "the guest is gone");
    assert_eq!(trail.last(), Some(&far), "the guest left at the end of the pavement");
    let on_street: Vec<Tile> = trail
        .iter()
        .copied()
        .filter(|tile| !run.arcade.plot.contains(*tile))
        .collect();
    assert_eq!(on_street, walk, "every tile of the walk, in order");
    assert!(trail.contains(&BORDER));
    assert!(held.iter().any(|(on_plot, _)| *on_plot) && held.iter().any(|(on_plot, _)| !on_plot));
    for (on_plot, guests) in held {
        assert_eq!(guests, usize::from(on_plot), "a guest on the pavement holds no place");
    }
    assert_eq!(run.arcade.crowd.served, 1);
}

/// A guest who has just come into sight, with nobody else on the way.
fn guest_on_the_street(run: &mut Run) -> Customer {
    run.place("cabinet_retro", 22, 34, 0);
    let guest = first_guest(run);
    run.tuning.arrivals_per_appeal = 0.0;
    run.seconds(2);
    let now = run.arcade.crowd.get(guest.id).unwrap().clone();
    assert!(!run.arcade.plot.contains(now.tile()) && now.activity == Activity::Arriving);
    now
}

/// A block of floor with walls all around, across the path from the street to the door.
fn build_an_island_on_the_path(run: &mut Run) -> Vec<Tile> {
    let (from, to) = (Tile::new(23, 41), Tile::new(25, 42));
    run.arcade.cash += 100_000;
    run.apply(Command::ExpandFloor {
        from,
        to,
        style: Arcade::START_FLOOR.into(),
    });
    Tile::rectangle(from, to).collect()
}

fn street_part(run: &Run, path: &[Tile]) -> Vec<Tile> {
    path.iter()
        .copied()
        .take_while(|tile| !run.arcade.plot.contains(*tile))
        .collect()
}

#[test]
fn a_layout_change_keeps_the_street_walk_of_a_guest_who_arrives_and_plans_the_plot_again() {
    let mut run = Run::new();
    let before = guest_on_the_street(&mut run);
    assert!(before.path.contains(&Tile::new(24, 42)), "the old way crosses the island's place");
    let island = build_an_island_on_the_path(&mut run);
    run.tick();
    let after = run.arcade.crowd.get(before.id).unwrap().clone();
    assert_eq!(after.activity, Activity::Arriving);
    let (kept, old) = (street_part(&run, &after.path), street_part(&run, &before.path));
    assert!(!kept.is_empty());
    assert_eq!(kept[..], old[old.len() - kept.len()..], "the walk on the street is the same");
    assert!(old.len() - kept.len() <= 1, "one tick walks one tile at most");
    assert_eq!(after.path[kept.len()], BORDER);
    assert_eq!(after.path.last(), Some(&Tile::new(24, 38)));
    assert!(after.path.iter().all(|tile| !island.contains(tile)), "the new way goes around");
    run.seconds(40);
    assert!(run.uses(1) >= 1, "the guest reached the machine");
}

#[test]
fn a_guest_on_the_street_turns_back_when_the_entrance_moves_to_another_street() {
    let mut run = Run::new();
    let before = guest_on_the_street(&mut run);
    let came_from = *leg(&run, heads_positive(before.id)).last().unwrap();
    let side = Edge::new(27, 35, arcade_empire_logic::grid::Side::West);
    run.apply(Command::SetDoor {
        edge: side,
        open: true,
    });
    run.apply(Command::SetDoor {
        edge: Arcade::START_DOOR,
        open: false,
    });
    run.tick();
    let after = run.arcade.crowd.get(before.id).unwrap().clone();
    assert_eq!(after.activity, Activity::Leaving, "the guest turned back");
    assert_eq!(after.path.last(), Some(&came_from));
    assert!(after.path.iter().all(|tile| !run.arcade.plot.contains(*tile)));
    let (served, satisfaction) = (run.arcade.crowd.served, run.arcade.crowd.satisfaction);
    let mut entered = false;
    let mut last = after.tile();
    run.watch(15, |run| {
        if let Some(guest) = run.arcade.crowd.get(before.id) {
            entered |= run.arcade.plot.contains(guest.tile());
            last = guest.tile();
        }
    });
    assert!(!entered, "the guest never came onto the plot");
    assert!(run.arcade.crowd.get(before.id).is_none());
    assert_eq!(last, came_from);
    assert_eq!(
        (run.arcade.crowd.served, run.arcade.crowd.satisfaction),
        (served, satisfaction),
        "a guest who never came in rates nothing"
    );
    assert_eq!(run.uses(1), 0);
}

#[test]
fn a_layout_change_leaves_a_guest_who_walks_home_on_the_pavement_alone() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    run.place("cabinet_retro", 22, 34, 0);
    let id = run.guest(|customer| customer.budget = 1);
    let far = *leg(&run, heads_positive(id)).last().unwrap();
    let mut on_street = false;
    for _ in 0..20 * HZ {
        run.tick();
        let guest = run.arcade.crowd.get(id).expect("the guest left too soon");
        if guest.activity == Activity::Leaving && !run.arcade.plot.contains(guest.tile()) {
            on_street = true;
            break;
        }
    }
    assert!(on_street);
    let before = run.arcade.crowd.get(id).unwrap().clone();
    build_an_island_on_the_path(&mut run);
    run.tick();
    let after = run.arcade.crowd.get(id).unwrap().clone();
    assert_eq!(after.activity, Activity::Leaving);
    assert!(before.path.len() - after.path.len() <= 1);
    assert_eq!(after.path[..], before.path[before.path.len() - after.path.len()..]);
    assert_eq!(after.path.last(), Some(&far));
    run.seconds(12);
    assert!(run.arcade.crowd.get(id).is_none());
}

#[test]
fn a_layout_change_plans_the_way_home_again_for_a_guest_on_the_plot() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    run.place("cabinet_retro", 22, 34, 0);
    let id = run.guest(|customer| customer.budget = 1);
    let far = *leg(&run, heads_positive(id)).last().unwrap();
    for _ in 0..10 * HZ {
        run.tick();
        if run.arcade.crowd.get(id).is_some_and(|guest| guest.activity == Activity::Leaving) {
            break;
        }
    }
    let before = run.arcade.crowd.get(id).unwrap().clone();
    assert!(before.activity == Activity::Leaving && run.arcade.plot.contains(before.tile()));
    assert!(before.path.contains(&Tile::new(24, 42)));
    let island = build_an_island_on_the_path(&mut run);
    run.tick();
    let after = run.arcade.crowd.get(id).unwrap().clone();
    assert_eq!(after.activity, Activity::Leaving);
    assert!(after.path.iter().all(|tile| !island.contains(tile)), "the new way goes around");
    assert!(after.path.contains(&BORDER));
    assert_eq!(after.path.last(), Some(&far), "the way home still ends out of sight");
    let mut last = after.tile();
    run.watch(25, |run| {
        if let Some(guest) = run.arcade.crowd.get(id) {
            last = guest.tile();
        }
    });
    assert!(run.arcade.crowd.get(id).is_none());
    assert_eq!(last, far);
}

#[test]
fn waiting_guest_on_two_slot_item_with_one_walled_slot_does_not_thrash() {
    let mut run = Run::new();
    run.arcade.level = 10;
    run.arcade.cash = 100_000;
    run.tuning.arrivals_per_appeal = 0.0;
    // Air Hockey at (22, 35) rot 0 has slots at (21, 35) and (24, 35). Wall off the west slot.
    run.place("air_hockey", 22, 35, 0);
    run.apply(Command::SetInteriorWall {
        edge: Edge::new(22, 35, arcade_empire_logic::grid::Side::West),
        present: true,
    });
    let first = run.guest(|c| c.budget = 500);
    let second = run.guest(|c| c.budget = 500);
    let mut waited_ticks = 0;
    let mut flip_flops = 0;
    let mut was_waiting = false;
    run.watch(12, |run| {
        if let Some(g) = run.arcade.crowd.get(second) {
            let waiting = matches!(g.activity, Activity::Waiting { .. });
            if waiting {
                waited_ticks += 1;
            }
            if was_waiting && matches!(g.activity, Activity::Choosing { .. }) {
                if run.arcade.crowd.get(first).is_some_and(|f| matches!(f.activity, Activity::Using { .. })) {
                    flip_flops += 1;
                }
            }
            was_waiting = waiting;
        }
    });
    assert!(waited_ticks > 60, "second guest waited for slot 0 ({waited_ticks} ticks)");
    assert_eq!(flip_flops, 0, "blocked slot 1 must not wake the waiter while slot 0 is busy");
}

#[test]
fn opening_an_earlier_sorting_entrance_keeps_arriving_street_guests_on_course() {
    let mut run = Run::new();
    let before = guest_on_the_street(&mut run);
    // Open a second entrance at column 22 (sorts before START_DOOR at column 24).
    run.apply(Command::SetDoor {
        edge: Edge::new(22, 39, arcade_empire_logic::grid::Side::North),
        open: true,
    });
    run.tick();
    let after = run.arcade.crowd.get(before.id).unwrap();
    assert_eq!(
        after.activity,
        Activity::Arriving,
        "opening another door must not turn away guests walking to the original door"
    );
}

#[test]
fn side_street_guest_past_corner_walks_back_when_entrance_moves() {
    let mut run = Run::new();
    run.arcade.cash = 100_000;
    let side_door = Edge::new(27, 35, arcade_empire_logic::grid::Side::West);
    run.apply(Command::SetDoor {
        edge: side_door,
        open: true,
    });
    run.apply(Command::SetDoor {
        edge: Arcade::START_DOOR,
        open: false,
    });
    run.place("cabinet_retro", 22, 34, 0);
    // Place an arriving guest on the side street south of y == 48 (near the intersection corner).
    let id = 1u32;
    let border = Tile::new(47, 35);
    let mut walk = sidewalk_leg(&run.arcade.plot, border, side_door, true);
    let far = *walk.last().unwrap();
    let corner_idx = walk.iter().position(|t| *t == Tile::new(49, 52)).unwrap();
    let spawn = walk[corner_idx];
    walk.truncate(corner_idx);
    walk.reverse();
    walk.push(border);
    run.arcade.crowd.last_id = id;
    run.arcade.crowd.customers.push(Customer {
        id,
        x: spawn.x as f32 + 0.5,
        y: spawn.y as f32 + 0.5,
        path: walk,
        activity: Activity::Arriving,
        budget: 100,
        ..Customer::default()
    });
    // Move the entrance back to the front street so the side entrance disappears.
    run.apply(Command::SetDoor {
        edge: Arcade::START_DOOR,
        open: true,
    });
    run.apply(Command::SetDoor {
        edge: side_door,
        open: false,
    });
    run.tick();
    let after = run
        .arcade
        .crowd
        .get(id)
        .expect("side-street guest past y >= 48 must walk back, not vanish");
    assert_eq!(after.activity, Activity::Leaving);
    assert_eq!(after.path.last(), Some(&far));
}

#[test]
fn bankrupt_minute_with_zero_cash_does_not_count_as_profit_minute() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    run.arcade.level = 10;
    run.arcade.cash = 1_000_000;
    // Two Dance Stages cost $870/min upkeep; Operations rank 7 is ProfitMinutes(600).
    run.place("dance_stage", 21, 33, 0);
    run.place("dance_stage", 24, 33, 0);
    run.arcade.board.lanes[2].rank = 7;
    run.arcade.board.lanes[2].banked = 0;
    run.arcade.board.unsettled = false;
    run.arcade.cash = 0;
    run.arcade.ledger.minute_operating_income = 700;
    run.seconds(60);
    assert_eq!(
        run.arcade.board.lanes[2].banked, 0,
        "a minute with $700 income and $870 upkeep due is not profitable even at $0 cash"
    );
}

#[test]
fn a_repair_can_put_a_minute_below_the_profit_contract_threshold() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    let id = run.place("cabinet_retro", 22, 34, 0);
    run.arcade.objects.get_mut(id).unwrap().condition = 0.5;
    run.arcade.board.lanes[2].rank = 7;
    run.arcade.ledger.minute_operating_income = 620;
    run.order(Order::Repair { id });
    run.seconds(60);
    assert_eq!(run.arcade.board.lanes[2].banked, 0, "$620 less $8 upkeep and $20 repair");
    assert_eq!(run.arcade.ledger.last_operating_expense, 28);
    assert_eq!(run.arcade.ledger.last_repairs, 20);
    run.arcade.ledger.minute_operating_income = 620;
    run.seconds(60);
    assert_eq!(run.arcade.board.lanes[2].banked, 1);
    assert_eq!(run.arcade.ledger.last_repairs, 0);
}

#[test]
fn a_technician_can_keep_late_machines_profitable_at_base_stats() {
    for item in ["claw_cat", "dance_stage"] {
        let mut run = Run::seeded(1);
        run.arcade.level = 10;
        run.arcade.cash = 500_000;
        let id = run.place(item, 23, 34, 0);
        run.order(Order::Hire { perk: "technician".into() });
        let start_cash = run.arcade.cash;
        let mut parts = 0;
        let mut costs = 0;
        for _ in 0..10 {
            run.seconds(60);
            parts += run.arcade.ledger.last_repairs;
            costs += run.arcade.ledger.last_operating_expense;
        }
        let fees = run.arcade.objects.get(id).unwrap().earned;
        println!("{item} ten minutes: fees {fees}, parts {parts}, total costs {costs}");
        assert!(run.arcade.repairs >= 2);
        assert!(parts > 0 && parts * 9 < fees, "{item} parts {parts} vs {fees} fees");
        assert!(fees > costs, "profitable even before jackpots and tips");
        assert_eq!(run.arcade.cash - start_cash, run.arcade.ledger.lifetime_earned - costs);
    }
}

#[test]
fn a_broke_player_on_bare_ground_can_reopen_and_earn_with_a_loaner() {
    let mut run = Run::new();
    run.apply(Command::RemoveFloor {
        from: Arcade::START_ROOM.0,
        to: Arcade::START_ROOM.1,
    });
    run.arcade.cash = 0;
    run.apply(Command::ExpandFloor {
        from: Tile::new(24, 37),
        to: Tile::new(24, 38),
        style: Arcade::START_FLOOR.into(),
    });
    assert_eq!(run.arcade.plot.entrances().count(), 1);
    let id = run.place("cabinet_retro", 24, 37, 0);
    assert_eq!(run.arcade.cash, 0);
    assert!(run.arcade.is_loaner(id));
    run.seconds(120);
    assert!(run.uses(id) > 0);
    assert!(run.arcade.cash > 0);
}
