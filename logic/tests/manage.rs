mod common;

use arcade_empire_logic::build::Refusal;
use arcade_empire_logic::catalog::Catalog;
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::perks::{level_of, Perks};
use arcade_empire_logic::tuning::Tuning;
use arcade_empire_logic::Arcade;

struct Game {
    arcade: Arcade,
    catalog: Catalog,
    perks: Perks,
    tuning: Tuning,
}

impl Game {
    fn new() -> Self {
        Self {
            arcade: Arcade::starter(&common::tuning()),
            catalog: common::catalog(),
            perks: common::perks(),
            tuning: common::tuning(),
        }
    }

    fn order(&mut self, order: Order) -> Result<(), Refusal> {
        self.arcade
            .manage(&self.catalog, &self.tuning, &self.perks, order)
    }

    fn cabinet(&mut self, condition: f32) -> u32 {
        let x = 9 + self.arcade.objects.len() as i32;
        let id = self
            .arcade
            .objects
            .add("cabinet_retro", Tile::new(x, 9), Rotation::new(0));
        self.arcade.objects.get_mut(id).unwrap().condition = condition;
        id
    }

    fn hire(&mut self, perk: &str) -> Result<(), Refusal> {
        self.order(Order::Hire { perk: perk.into() })
    }
}

#[test]
fn a_repair_costs_the_share_of_the_repair_price_that_the_wear_is() {
    let mut game = Game::new();
    let id = game.cabinet(0.4);
    assert_eq!(game.arcade.repair_cost(&game.catalog, id), 6);
    game.order(Order::Repair { id }).unwrap();
    assert_eq!(game.arcade.cash, 994);
    assert_eq!(game.arcade.objects.get(id).unwrap().condition, 1.0);
    assert_eq!(
        game.arcade.ledger.minute_operating_expense, 0,
        "a repair is paid once, so it is not a cost of every minute"
    );
    assert_eq!(
        game.order(Order::Repair { id }),
        Err(Refusal::NothingToRepair)
    );
    assert_eq!(
        game.order(Order::Repair { id: 77 }),
        Err(Refusal::NoSuchObject)
    );
}

#[test]
fn a_repair_the_player_cannot_pay_for_changes_nothing() {
    let mut game = Game::new();
    let id = game.cabinet(0.5);
    game.arcade.cash = 4;
    assert_eq!(
        game.order(Order::Repair { id }),
        Err(Refusal::CannotAfford { price: 5 })
    );
    assert_eq!(game.arcade.cash, 4);
    assert_eq!(game.arcade.objects.get(id).unwrap().condition, 0.5);
}

#[test]
fn repair_all_fixes_every_item_for_the_sum_of_the_repairs() {
    let mut game = Game::new();
    let (a, b) = (game.cabinet(0.0), game.cabinet(0.5));
    game.cabinet(1.0);
    game.order(Order::RepairAll).unwrap();
    assert_eq!(
        game.arcade.cash,
        1000 - 5,
        "the broken cabinet is repaired for free, and the worn one for half its repair price"
    );
    for id in [a, b] {
        assert_eq!(game.arcade.objects.get(id).unwrap().condition, 1.0);
    }
    assert_eq!(game.order(Order::RepairAll), Err(Refusal::NothingToRepair));
}

#[test]
fn a_price_moves_one_step_at_a_time_between_half_and_double() {
    let mut game = Game::new();
    game.arcade.level = 3;
    let id = game
        .arcade
        .objects
        .add("cabinet_fighter", Tile::new(10, 10), Rotation::new(0));
    let price = |game: &Game| game.arcade.price_of(&game.catalog, &game.perks, id);
    assert_eq!(price(&game), 23);
    let mut prices = Vec::new();
    while game.order(Order::StepPrice { id, up: true }).is_ok() {
        prices.push(price(&game));
    }
    assert_eq!(prices, [35, 46]);
    assert_eq!(
        game.order(Order::StepPrice { id, up: true }),
        Err(Refusal::PriceLimit)
    );
    let mut prices = Vec::new();
    while game.order(Order::StepPrice { id, up: false }).is_ok() {
        prices.push(price(&game));
    }
    assert_eq!(prices, [35, 23, 17, 12]);
    assert_eq!(
        game.order(Order::StepPrice { id: 77, up: true }),
        Err(Refusal::NoSuchObject)
    );
}

#[test]
fn a_free_item_stays_free_at_any_price_step() {
    let mut game = Game::new();
    let bench = game
        .arcade
        .objects
        .add("bench", Tile::new(10, 10), Rotation::new(0));
    game.order(Order::StepPrice {
        id: bench,
        up: true,
    })
    .unwrap();
    assert_eq!(game.arcade.price_of(&game.catalog, &game.perks, bench), 0);
}

#[test]
fn hiring_needs_the_level_and_the_money_and_each_hire_costs_more() {
    let mut game = Game::new();
    assert_eq!(game.hire("technician"), Err(Refusal::Locked { level: 2 }));
    game.arcade.level = 2;
    assert_eq!(game.hire("janitor"), Err(Refusal::UnknownPerk));
    game.hire("technician").unwrap();
    assert_eq!(game.arcade.cash, 600);
    assert_eq!(level_of(&game.arcade.perks, "technician"), 1);
    assert_eq!(game.arcade.perk_price(&game.perks, "technician"), Some(640));
    assert_eq!(
        game.hire("technician"),
        Err(Refusal::CannotAfford { price: 640 })
    );
    assert_eq!(game.arcade.cash, 600);
}

#[test]
fn a_perk_stops_at_its_top_level() {
    let mut game = Game::new();
    game.arcade.level = 30;
    game.arcade.cash = 10_000_000;
    let mut hired = 0;
    while game.hire("manager").is_ok() {
        hired += 1;
    }
    assert_eq!(hired, 2);
    assert_eq!(game.hire("manager"), Err(Refusal::MaxLevel));
    assert_eq!(game.arcade.perk_price(&game.perks, "manager"), None);
}

#[test]
fn staff_can_be_dismissed_without_a_refund_and_upgrades_cannot() {
    let mut game = Game::new();
    game.arcade.level = 30;
    game.arcade.cash = 10_000;
    game.hire("host").unwrap();
    game.hire("posters").unwrap();
    let cash = game.arcade.cash;
    game.order(Order::Dismiss {
        perk: "host".into(),
    })
    .unwrap();
    assert_eq!(level_of(&game.arcade.perks, "host"), 0);
    assert_eq!(game.arcade.cash, cash);
    assert_eq!(
        game.order(Order::Dismiss {
            perk: "host".into()
        }),
        Err(Refusal::NoneHired)
    );
    assert_eq!(
        game.order(Order::Dismiss {
            perk: "posters".into()
        }),
        Err(Refusal::NoneHired)
    );
    assert_eq!(level_of(&game.arcade.perks, "posters"), 1);
}

#[test]
fn a_machine_that_is_close_to_failing_is_repaired_for_free() {
    let mut game = Game::new();
    let id = game.cabinet(0.2);
    game.arcade.cash = 0;
    assert_eq!(game.arcade.repair_cost(&game.catalog, id), 0);
    game.order(Order::Repair { id }).unwrap();
    assert_eq!(game.arcade.cash, 0);
    assert_eq!(game.arcade.objects.get(id).unwrap().condition, 1.0);
}
