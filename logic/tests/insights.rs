mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::crowd::{Activity, Customer};
use arcade_empire_logic::grid::{Rotation, Tile};
use arcade_empire_logic::hud::{self, Hud};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::scene::ProfitMark;
use arcade_empire_logic::sim::Clock;
use arcade_empire_logic::ui::{Tool, Ui};
use arcade_empire_logic::{play, save, Arcade};
use common::{Loaded, Rules};

struct Venue {
    game: Arcade,
    rules: Rules,
    tick: u64,
}

impl Venue {
    fn new() -> Self {
        let mut rules = common::rules();
        rules.tuning.arrivals_per_appeal = 0.0;
        let mut game = Arcade::starter(&rules.tuning);
        game.level = 10;
        game.cash = 1_000_000;
        Self {
            game,
            rules,
            tick: 0,
        }
    }

    fn place(&mut self, item: &str, x: i32, y: i32) -> u32 {
        self.game
            .apply(
                &self.rules.catalog,
                &self.rules.tuning,
                Command::Place {
                    item: item.into(),
                    at: Tile::new(x, y),
                    rotation: Rotation::new(0),
                },
            )
            .unwrap();
        self.game.objects.iter().last().unwrap().id
    }

    fn order(&mut self, order: Order) {
        let r = &self.rules;
        self.game
            .manage(&r.catalog, &r.tuning, &r.perks, order)
            .unwrap();
    }

    fn run(&mut self, seconds: u64) {
        let r = &self.rules;
        for _ in 0..seconds * 60 {
            self.tick += 1;
            self.game.step(
                &r.catalog,
                &r.tuning,
                &r.perks,
                &r.combos,
                Clock {
                    tick: self.tick,
                    hz: 60,
                },
                &mut Loaded(0.99),
            );
        }
    }

    fn hud(&self, ui: &Ui) -> Hud {
        let r = &self.rules;
        hud::snapshot(
            &self.game, ui, &r.catalog, &r.tuning, &r.perks, &r.combos, self.tick, 60,
        )
    }

    fn preview(&self, ui: &mut Ui) -> Hud {
        play::remember(&self.game, ui, &self.rules.catalog);
        play::preview_combos(&self.game, ui, &self.rules.catalog, &self.rules.combos);
        self.hud(ui)
    }
}

#[test]
fn report_measures_live_revenue_and_occupied_places_then_ages_out_even_if_idle() {
    let mut v = Venue::new();
    let id = v.place("air_hockey", 23, 35);
    let at = v
        .rules
        .catalog
        .item("air_hockey")
        .unwrap()
        .interaction_tiles(Tile::new(23, 35), Rotation::new(0))[0];
    v.game.crowd.customers.push(Customer {
        id: 1,
        x: at.x as f32 + 0.5,
        y: at.y as f32 + 0.5,
        activity: Activity::Walking {
            object: id,
            slot: 0,
        },
        budget: 500,
        ..Customer::default()
    });
    v.run(1);
    let performance = v.game.insights.performance(id);
    assert_eq!((performance.seconds, performance.busy_pct), (1, 50));
    assert_eq!(performance.uses, 1);
    assert!(performance.gross > 0);
    assert_eq!(performance.gross, v.game.objects.get(id).unwrap().earned);
    v.game.crowd.customers.clear();
    v.run(1);
    assert_eq!(v.game.insights.performance(id).busy_pct, 25);
    v.run(59);
    let report = v.game.insights.performance(id);
    assert_eq!((report.seconds, report.busy_pct, report.gross), (60, 0, 0));
    assert_eq!(report.uses, 0);
    assert_eq!(report.profit, -v.game.upkeep_per_minute(&v.rules.catalog));
    let saved = save::decode(&save::encode(&v.game, 0.0)).unwrap();
    let back = save::restore(&saved, &v.rules.catalog, &v.rules.perks).unwrap();
    assert_eq!(back.insights.performance(id).seconds, 0);
    assert!(back.objects.get(id).unwrap().earned > 0);
}

#[test]
fn inspector_allocates_repairs_to_each_machine_and_only_counts_parts_paid() {
    let mut v = Venue::new();
    let a = v.place("cabinet_retro", 21, 33);
    let b = v.place("cabinet_retro", 23, 33);
    v.game.objects.get_mut(a).unwrap().condition = 0.5;
    let one = v.game.repair_cost(&v.rules.catalog, a);
    v.order(Order::Repair { id: a });
    v.game.objects.get_mut(a).unwrap().condition = 0.5;
    v.game.objects.get_mut(b).unwrap().condition = 0.0;
    let two = v.game.repair_cost(&v.rules.catalog, b);
    v.order(Order::RepairAll);
    v.run(1);
    let ui = Ui {
        selected: a,
        ..Ui::default()
    };
    let report = v.hud(&ui).selected.performance;
    assert_eq!(report.repairs, one * 2);
    assert_eq!(report.profit, -report.upkeep - report.repairs);
    assert_eq!(v.game.insights.performance(b).repairs, two);
    v.run(60);
    assert_eq!(v.game.insights.performance(b).repairs, 0);
    v.order(Order::Hire {
        perk: "technician".into(),
    });
    v.game.objects.get_mut(a).unwrap().condition = 0.0;
    v.game.cash = 3;
    v.run(12);
    assert_eq!(v.game.insights.performance(a).repairs, 3);
}

#[test]
fn departing_guests_and_lost_patience_are_counted_once_and_then_expire() {
    let mut v = Venue::new();
    let id = v.place("cabinet_retro", 21, 33);
    for i in 0..v.rules.tuning.max_queue {
        v.game.crowd.customers.push(Customer {
            id: i + 1,
            x: 23.5,
            y: 36.5,
            activity: Activity::Waiting {
                object: id,
                since: 0,
            },
            patience: 0.0,
            energy: 90.0,
            hunger: 100.0,
            ..Customer::default()
        });
    }
    let ui = Ui {
        selected: id,
        ..Ui::default()
    };
    assert!(v
        .hud(&ui)
        .queue_status
        .contains("Full line · Retro Cabinet"));
    assert_eq!(v.hud(&ui).selected.waiting, v.rules.tuning.max_queue);
    v.run(2);
    let reactions = v.game.insights.feedback;
    assert_eq!(reactions.lost_patience, v.rules.tuning.max_queue);
    assert_eq!(reactions.hungry, v.rules.tuning.max_queue);
    assert!(v.hud(&ui).guest_feedback.contains("gave up waiting"));
    v.run(60);
    assert_eq!(v.hud(&ui).guest_feedback, "No feedback yet");
}

#[test]
fn combo_ghost_shows_gains_and_losses_but_only_a_real_build_reveals_the_recipe() {
    let mut v = Venue::new();
    v.place("cabinet_retro", 21, 33);
    v.place("cabinet_retro", 22, 33);
    v.run(1);
    let rotation = Rotation::new(0);
    let mut ui = Ui {
        tool: Tool::Place {
            item: "cabinet_retro".into(),
            rotation,
        },
        hover: Tile::new(23, 33),
        hovering: true,
        ..Ui::default()
    };
    let before = v.preview(&mut ui);
    assert!(before.preview_gains.contains("Retro Row · +20% pay"));
    assert!(before.combos.iter().all(|c| c.recipe.is_empty()));
    assert_eq!(v.game.objects.len(), 2);
    assert!(v.game.discovered_combos.is_empty());
    ui.hover = Tile::new(22, 33);
    assert!(v.preview(&mut ui).preview_gains.is_empty());
    let id = v.place("cabinet_retro", 23, 33);
    v.run(1);
    ui.tool = Tool::Move { id, rotation };
    ui.hover = Tile::new(26, 35);
    let moved = v.preview(&mut ui);
    assert_eq!(moved.preview_losses, "Retro Row");
    let recipe = &moved
        .combos
        .iter()
        .find(|c| c.id == "retro_row")
        .unwrap()
        .recipe;
    assert!(recipe.starts_with("3× Retro Cabinet"));
    assert!(recipe.contains("Puzzle Cabinet"));
    assert!(recipe.contains("Radius 2 tiles"));
    assert_eq!(v.game.objects.get(id).unwrap().at, Tile::new(23, 33));
    assert!(v.game.combos.is_active("retro_row"));
}

#[test]
fn a_counter_names_the_ticket_rate_and_a_price_step_quotes_its_tradeoff() {
    let mut v = Venue::new();
    let id = v.place("cabinet_retro", 21, 33);
    let ui = Ui {
        selected: id,
        ..Ui::default()
    };
    let hud = v.hud(&ui);
    let counter = hud.shop.iter().find(|r| r.id == "prize_counter").unwrap();
    assert_eq!(
        counter.detail,
        format!("${:.2}/ticket", v.rules.tuning.ticket_value)
    );
    v.order(Order::StepPrice { id, up: true });
    assert_eq!(v.hud(&ui).selected.price_effect, "-25% interest · -3 mood");
}

#[test]
fn profit_map_reconciles_earning_tiles_and_clears_when_dismissed() {
    let mut game = common::start();
    common::post(&mut game, "tool place cabinet_retro");
    common::post(&mut game, "confirm");
    common::post(&mut game, "profit map");
    assert_eq!(game.world().query::<&ProfitMark>().iter().count(), 1);
    common::post(&mut game, "profit map");
    assert_eq!(game.world().query::<&ProfitMark>().iter().count(), 0);
}
