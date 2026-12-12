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

    fn hire(&mut self, perk: &str) -> Result<(), Refusal> {
        self.order(Order::Hire { perk: perk.into() })
    }
}

#[test]
fn a_price_moves_one_step_at_a_time_between_half_and_double() {
    let mut game = Game::new();
    game.arcade.level = 3;
    let id = game
        .arcade
        .objects
        .add("cabinet_fighter", Tile::new(22, 34), Rotation::new(0));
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
        .add("bench", Tile::new(22, 34), Rotation::new(0));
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
    assert_eq!(game.hire("host"), Err(Refusal::Locked { level: 2 }));
    game.arcade.level = 2;
    assert_eq!(game.hire("janitor"), Err(Refusal::UnknownPerk));
    assert_eq!(
        game.hire("host"),
        Err(Refusal::CannotAfford { price: 700 }),
        "the start cash does not pay for staff"
    );
    game.arcade.cash = 1_000;
    game.hire("host").unwrap();
    assert_eq!(game.arcade.cash, 300);
    assert_eq!(level_of(&game.arcade.perks, "host"), 1);
    assert_eq!(game.arcade.perk_price(&game.perks, "host"), Some(1120));
    assert_eq!(
        game.hire("host"),
        Err(Refusal::CannotAfford { price: 1120 })
    );
    assert_eq!(game.arcade.cash, 300);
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
fn retired_perks_cannot_be_purchased_or_dismissed() {
    let mut game = Game::new();
    game.arcade.level = 10;
    game.arcade.cash = 10_000;
    let before = (game.arcade.cash, game.arcade.dirty);
    for perk in ["technician", "parts"] {
        assert_eq!(game.arcade.perk_price(&game.perks, perk), None);
        assert_eq!(game.hire(perk), Err(Refusal::UnknownPerk));
        assert_eq!(
            game.order(Order::Dismiss { perk: perk.into() }),
            Err(Refusal::UnknownPerk)
        );
    }
    assert_eq!((game.arcade.cash, game.arcade.dirty), before);
    assert!(game.arcade.perks.is_empty());
}

#[test]
fn upgrades_raise_the_fixed_bill_and_adjust_the_rate_before_going_offline() {
    let mut game = Game::new();
    let id = game.arcade.objects.add("cabinet_retro", Tile::new(22, 34), Rotation::new(0));
    game.arcade.cash = 10_000;
    game.arcade.ledger.base_income_per_minute = 100;
    for due in [12, 17, 25, 36] {
        game.order(Order::UpgradeMachine { id }).unwrap();
        assert_eq!(game.arcade.upkeep_per_minute(&game.catalog), due);
        assert_eq!(game.arcade.ledger.base_income_per_minute, 100 - (due - 8));
    }
    game.order(Order::StepPrice { id, up: true }).unwrap();
    assert_eq!(game.arcade.upkeep_per_minute(&game.catalog), 36);
    assert_eq!(game.arcade.ledger.minute_operating_expense, 0);
}
