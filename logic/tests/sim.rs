mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::catalog::Catalog;
use arcade_empire_logic::combos::Combos;
use arcade_empire_logic::crowd::{Activity, Customer};
use arcade_empire_logic::grid::{Edge, Rotation, Tile};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::perks::Perks;
use arcade_empire_logic::sim::{Clock, Dice, Event};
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
            x: 12.5,
            y: 14.5,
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
    assert_eq!(run.arcade.cash, 1000);
    run.place("plant_palm", 10, 10, 0);
    run.seconds(120);
    assert!(
        run.arcade.crowd.customers.is_empty(),
        "decorations alone attract nobody"
    );
}

#[test]
fn a_machine_attracts_customers_who_pay_each_time_they_play() {
    let mut run = Run::new();
    let cabinet = run.place("cabinet_retro", 10, 10, 0);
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
    assert_eq!(run.arcade.cash, 1000 - 150 + placed.earned + jackpots);
    assert!(placed.condition < 1.0);
}

#[test]
fn customers_never_cross_a_wall_or_stand_inside_an_item() {
    let mut run = Run::new();
    run.arcade.cash = 5000;
    run.place("cabinet_retro", 9, 9, 0);
    run.place("cabinet_retro", 13, 11, 1);
    run.place("vending_soda", 11, 9, 0);
    run.place("bench", 14, 13, 1);
    for x in 9..13 {
        run.place("plant_palm", x, 12, 0);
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
                if before != tile {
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
    let hockey = run.place("air_hockey", 10, 10, 0);
    run.place("cabinet_retro", 9, 12, 0);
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
    let cabinet = run.place("cabinet_retro", 10, 10, 0);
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
    let cabinet = run.place("cabinet_retro", 10, 10, 0);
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
    let cabinet = run.place("cabinet_retro", 10, 10, 0);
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
    let cabinet = run.place("cabinet_retro", 10, 10, 0);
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
    let cabinet = run.place("cabinet_retro", 10, 10, 0);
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
    let soda = run.place("vending_soda", 10, 10, 0);
    let bench = run.place("bench", 13, 10, 0);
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
    assert_eq!(run.arcade.cash, 1000 - 220 - 90 + 9);
}

#[test]
fn a_customer_who_likes_a_machine_picks_it_over_an_equal_one() {
    let mut run = Run::new();
    run.arcade.level = 5;
    run.tuning.arrivals_per_appeal = 0.0;
    let retro = run.place("cabinet_retro", 11, 11, 0);
    let claw = run.place("claw_plush", 13, 11, 0);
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
    let cabinet = run.place("cabinet_retro", 10, 10, 0);
    run.arcade.objects.get_mut(cabinet).unwrap().condition = 0.015;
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
    run.place("cabinet_retro", 10, 10, 0);
    run.place("vending_soda", 12, 10, 0);
    run.seconds(59);
    assert_eq!(run.arcade.cash, 1000 - 150 - 220);
    run.seconds(1);
    assert_eq!(run.arcade.cash, 1000 - 150 - 220 - 5);
    let ledger = &run.arcade.ledger;
    assert_eq!(
        (ledger.last_operating_income, ledger.last_operating_expense),
        (0, 5)
    );
    assert_eq!(ledger.base_income_per_minute, -5);
    run.arcade.cash = 1;
    run.seconds(60);
    assert_eq!(run.arcade.cash, 0, "upkeep never takes the cash below zero");
}

#[test]
fn takings_give_experience_and_enough_experience_gives_a_level() {
    let mut run = Run::new();
    assert_eq!(run.arcade.xp_needed(&run.tuning), 20.0);
    run.place("cabinet_retro", 10, 10, 0);
    run.place("cabinet_retro", 12, 10, 0);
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
        run.place("cabinet_retro", 10, 10, 0);
        run.place("vending_soda", 12, 10, 0);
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
    let cabinet = run.place("cabinet_retro", 9, 9, 0);
    run.seconds(30);
    run.apply(Command::Move {
        id: cabinet,
        at: Tile::new(14, 9),
        rotation: Rotation::new(1),
    });
    let before = run.uses(cabinet);
    let mut wrong = 0;
    run.watch(60, |run| {
        for customer in &run.arcade.crowd.customers {
            if matches!(customer.activity, Activity::Using { .. }) && customer.path.is_empty() {
                wrong += usize::from(customer.tile() != Tile::new(13, 9));
            }
        }
    });
    assert_eq!(wrong, 0);
    assert!(run.uses(cabinet) > before, "nobody played after the move");
}

#[test]
fn customers_use_a_second_entrance_when_the_first_is_closed() {
    let mut run = Run::new();
    let side = Edge::new(15, 11, arcade_empire_logic::grid::Side::West);
    run.apply(Command::SetDoor {
        edge: side,
        open: true,
    });
    run.apply(Command::SetDoor {
        edge: Arcade::START_DOOR,
        open: false,
    });
    let cabinet = run.place("cabinet_retro", 10, 10, 0);
    run.seconds(90);
    assert!(run.uses(cabinet) >= 1);
}

/// The acceptance loop: an empty arcade, one machine, customers, takings, more machines,
/// more land and more floor.
#[test]
fn a_player_grows_an_empty_arcade_with_the_money_it_earns() {
    let mut run = Run::new();
    assert!(run.arcade.objects.is_empty());
    run.place("cabinet_retro", 9, 9, 0);
    run.place("cabinet_retro", 10, 9, 0);
    run.place("vending_soda", 11, 9, 0);
    run.place("bench", 14, 9, 0);
    let spent = 150 + 173 + 220 + 90;
    assert_eq!(run.arcade.cash, 1000 - spent);
    let mut next_x = 12;
    for _minute in 0..12 {
        run.seconds(60);
        let price = run.arcade.item_price(run.catalog.item("cabinet_retro").unwrap());
        let affordable = run.arcade.cash >= price && next_x <= 13;
        if affordable {
            run.place("cabinet_retro", next_x, 9, 0);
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

    let expansion = 60 + 61 + 6 * 10 + 600;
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
    for y in [9, 10] {
        run.apply(Command::BuyLand {
            tile: Tile::new(17, y),
        });
    }
    run.apply(Command::BuildFloor {
        from: Tile::new(15, 9),
        to: Tile::new(17, 10),
        style: Arcade::START_FLOOR.into(),
    });
    assert_eq!(run.arcade.plot.floor_count(), 42);
    let claw = run.place("claw_plush", 16, 9, 0);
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
        let cabinet = run.place("cabinet_fighter", 10, 10, 0);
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
    let dear = run.place("cabinet_retro", 11, 11, 0);
    let fair = run.place("cabinet_retro", 13, 11, 0);
    run.order(Order::StepPrice { id: dear, up: true });
    run.order(Order::StepPrice { id: dear, up: true });
    run.guest(|customer| customer.x = 12.5);
    run.seconds(6);
    assert_eq!((run.uses(dear), run.uses(fair)), (0, 1));
}

#[test]
fn a_technician_walks_to_a_worn_machine_and_repairs_it() {
    let wear_after = |technicians: u32| {
        let mut run = Run::new();
        run.tuning.arrivals_per_appeal = 0.0;
        run.hire("technician", technicians);
        let cabinet = run.place("cabinet_retro", 10, 10, 0);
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
    plain.place("cabinet_retro", 10, 10, 0);
    let mut busy = Run::new();
    busy.hire("posters", 5);
    busy.place("cabinet_retro", 10, 10, 0);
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
    assert_eq!(staffed.arcade.cash, cash - (2 * 8 + 7));
}

#[test]
fn upgrades_change_takings_wear_budgets_and_service_time() {
    let mut run = Run::new();
    run.tuning.arrivals_per_appeal = 0.0;
    run.hire("tokens", 2);
    run.hire("parts", 5);
    run.arcade.level = 3;
    run.arcade.cash = 5_000;
    let cabinet = run.place("cabinet_fighter", 10, 10, 0);
    run.guest(|customer| customer.budget = 100);
    run.seconds(8);
    let placed = run.arcade.objects.get(cabinet).unwrap();
    assert_eq!(
        (placed.uses, placed.earned),
        (1, 29),
        "23 x 1.12 x 1.12 rounds to 29"
    );
    assert!((placed.condition - (1.0 - 0.01 * 0.4)).abs() < 1e-5);

    let mut rich = Run::new();
    rich.hire("loyalty", 4);
    rich.place("cabinet_retro", 10, 10, 0);
    let mut poor = Run::new();
    poor.place("cabinet_retro", 10, 10, 0);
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
        let soda = run.place("vending_soda", 13, 10, 0);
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
        run.place("cabinet_retro", 12, 11, 0);
        let id = run.guest(|_| {});
        run.seconds(8);
        run.arcade.crowd.get(id).unwrap().mood
    };
    assert_eq!(mood_after(1) - mood_after(0), 4.0);
}
