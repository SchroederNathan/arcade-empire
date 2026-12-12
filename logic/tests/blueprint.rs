mod common;

use arcade_empire_logic::blueprint::Blueprint;
use arcade_empire_logic::build::{Command, Refusal};
use arcade_empire_logic::grid::{Edge, Rotation, Side, Tile};
use arcade_empire_logic::presets::{self, Preset};
use arcade_empire_logic::{save, Arcade};

fn apply(plan: &Blueprint) -> Command {
    Command::ApplyBlueprint {
        plan: Box::new(plan.clone()),
    }
}

#[test]
fn rebuild_buys_only_the_difference_and_undo_returns_it_in_one_step() {
    let rules = common::rules();
    let (catalog, tuning) = (&rules.catalog, &rules.tuning);
    let mut source = Arcade::starter(tuning);
    source.plot.own(Tile::new(17, 34));
    source.plot.own(Tile::new(18, 34));
    source
        .plot
        .set_floor(Tile::new(18, 34), Some(Arcade::START_FLOOR));
    source.plot.set_floor(Tile::new(21, 33), Some("wood_warm"));
    source.plot.wall_style = "wood".into();
    let wall = Edge::new(22, 37, Side::North);
    source.plot.set_interior_wall(wall, true);
    source.plot.set_door(wall, true);
    source
        .objects
        .add("cabinet_retro", Tile::new(23, 34), Rotation::new(0));
    let second = source
        .objects
        .add("cabinet_retro", Tile::new(25, 34), Rotation::new(3));
    source.objects.get_mut(second).unwrap().level = 5;
    let plan = Blueprint::capture(&source);
    assert_eq!((plan.item_count(), plan.floor_count()), (2, 37));

    let mut live = Arcade::starter(tuning);
    live.level = 3;
    live.cash = 0;
    let extra = Tile::new(29, 34);
    live.plot.own(extra);
    live.apply(
        catalog,
        tuning,
        Command::Place {
            item: "cabinet_retro".into(),
            at: Tile::new(22, 34),
            rotation: Rotation::new(1),
        },
    )
    .unwrap();
    let id = live.objects.last_id();
    let original = live.objects.get_mut(id).unwrap();
    original.level = 3;
    original.condition = 0.25;
    original.earned = 123;
    original.price_step = 1;
    let before = live.plot.clone();
    let history = live.undo.clone();
    let revision = live.revision;
    let price = live.land_batch_price(tuning, 2) + 10 + 14 + 400 + 236;
    assert_eq!(plan.quote(&live, catalog, tuning), Ok(price));
    live.cash = price - 1;
    assert_eq!(
        live.apply(catalog, tuning, apply(&plan)),
        Err(Refusal::CannotAfford { price })
    );
    assert_eq!(live.plot, before);
    assert_eq!(live.undo, history);
    assert_eq!(
        (live.revision, live.cash, live.objects.len()),
        (revision, price - 1, 1)
    );

    live.cash = price;
    live.apply(catalog, tuning, apply(&plan)).unwrap();
    assert_eq!(
        (live.revision, live.cash, live.undo.len()),
        (revision + 1, 0, history.len() + 1)
    );
    source.plot.own(extra);
    assert_eq!(live.plot, source.plot);
    assert!(live.is_loaner(id));
    let moved = live.objects.get(id).unwrap();
    assert_eq!(
        (moved.at, moved.rotation),
        (Tile::new(23, 34), Rotation::new(0))
    );
    assert_eq!(
        (moved.level, moved.condition, moved.earned, moved.price_step),
        (3, 0.25, 123, 1)
    );
    let bought = live.objects.get(live.objects.last_id()).unwrap();
    assert_eq!((bought.level, bought.condition, bought.earned), (1, 1.0, 0));
    assert_eq!(bought.rotation, Rotation::new(3));
    assert_eq!(
        plan.quote(&live, catalog, tuning),
        Err(Refusal::NothingToChange)
    );
    live.objects.get_mut(id).unwrap().condition = 0.20;
    live.apply(catalog, tuning, Command::Undo).unwrap();
    assert_eq!(live.cash, price);
    assert_eq!(live.plot, before);
    assert_eq!(live.undo, history);
    assert_eq!(live.objects.len(), 1);
    assert!(live.is_loaner(id));
    let kept = live.objects.get(id).unwrap();
    assert_eq!(
        (kept.condition, kept.at, kept.rotation),
        (0.20, Tile::new(22, 34), Rotation::new(1))
    );
}

#[test]
fn applying_an_empty_plan_never_sells_a_machine_and_new_copies_cost_the_shop_rate() {
    let rules = common::rules();
    let (catalog, tuning) = (&rules.catalog, &rules.tuning);
    let mut live = Arcade::starter(tuning);
    let empty = Blueprint::capture(&live);
    let mut source = Arcade::starter(tuning);
    for x in [22, 23] {
        source
            .objects
            .add("cabinet_retro", Tile::new(x, 34), Rotation::new(0));
    }
    let plan = Blueprint::capture(&source);
    live.cash = 0;
    assert_eq!(plan.quote(&live, catalog, tuning), Ok(200 + 236));
    live.cash = 436;
    live.apply(catalog, tuning, apply(&plan)).unwrap();
    assert_eq!(live.cash, 0);
    assert!(!live.loaner);
    let original = live.objects.clone();
    let why = Refusal::BlueprintExtraItem {
        item: "Retro Cabinet".into(),
    };
    assert_eq!(empty.quote(&live, catalog, tuning), Err(why.clone()));
    assert_eq!(live.apply(catalog, tuning, apply(&empty)), Err(why));
    assert_eq!(live.objects, original);
    assert_eq!(live.cash, 0);
    assert_eq!(live.undo.len(), 1);
}

#[test]
fn two_different_machines_can_swap_places_at_zero_cost() {
    let rules = common::rules();
    let (catalog, tuning) = (&rules.catalog, &rules.tuning);
    let mut live = Arcade::starter(tuning);
    let left = Tile::new(21, 34);
    let right = Tile::new(23, 34);
    let retro = live.objects.add("cabinet_retro", left, Rotation::default());
    let soda = live.objects.add("vending_soda", right, Rotation::default());
    let plan = Blueprint::capture(&live);
    live.objects.get_mut(retro).unwrap().at = right;
    live.objects.get_mut(soda).unwrap().at = left;
    live.cash = 0;
    assert_eq!(plan.quote(&live, catalog, tuning), Ok(0));
    live.apply(catalog, tuning, apply(&plan)).unwrap();
    assert_eq!(live.objects.get(retro).unwrap().at, left);
    assert_eq!(live.objects.get(soda).unwrap().at, right);
    live.apply(catalog, tuning, Command::Undo).unwrap();
    assert_eq!(live.objects.get(retro).unwrap().at, right);
    assert_eq!(live.objects.get(soda).unwrap().at, left);
}

#[test]
fn invalid_or_locked_plans_do_not_charge_or_change_the_live_game() {
    let rules = common::rules();
    let (catalog, tuning) = (&rules.catalog, &rules.tuning);
    let mut live = Arcade::starter(tuning);
    let before = Blueprint::capture(&live);
    let mut check = |source: Arcade, expected: Refusal| {
        let plan = Blueprint::capture(&source);
        assert_eq!(plan.quote(&live, catalog, tuning), Err(expected.clone()));
        assert_eq!(live.apply(catalog, tuning, apply(&plan)), Err(expected));
        assert_eq!(Blueprint::capture(&live), before);
        assert_eq!(live.cash, tuning.starting_cash);
        assert!(live.undo.is_empty());
    };
    let room = || Arcade::starter(tuning);
    let mut source = room();
    source.plot.own(Tile::new(12, 35));
    check(source, Refusal::LandNotAdjacent);
    let mut source = room();
    source
        .plot
        .set_floor(Tile::new(12, 35), Some(Arcade::START_FLOOR));
    check(source, Refusal::LandNotOwned);
    let mut source = room();
    source.plot.set_door(Arcade::START_DOOR, false);
    check(source, Refusal::LastEntrance);
    let mut source = room();
    source.plot.wall_style = "neon".into();
    check(source, Refusal::Locked { level: 6 });
    let mut source = room();
    source.plot.set_floor(Tile::new(22, 35), Some("wood_warm"));
    check(source, Refusal::Locked { level: 2 });
    let mut source = room();
    source
        .objects
        .add("cabinet_puzzle", Tile::new(22, 35), Rotation::default());
    check(source, Refusal::Locked { level: 2 });
    let mut source = room();
    source
        .objects
        .add("cabinet_retro", Tile::new(24, 38), Rotation::default());
    check(source, Refusal::BlocksEntrance);
    let mut source = room();
    source
        .objects
        .add("cabinet_retro", Tile::new(21, 33), Rotation::new(2));
    check(
        source,
        Refusal::Unreachable {
            item: "Retro Cabinet".into(),
        },
    );
    let mut source = room();
    for _ in 0..2 {
        source
            .objects
            .add("cabinet_retro", Tile::new(22, 34), Rotation::default());
    }
    check(source, Refusal::Occupied);
}

#[test]
fn a_saved_preset_becomes_a_layout_without_the_original_business() {
    let rules = common::rules();
    let (catalog, tuning) = (&rules.catalog, &rules.tuning);
    for size in [Preset::Small, Preset::Medium, Preset::Large] {
        let source = presets::build(size, catalog, tuning, &rules.perks, &rules.combos);
        let saved = save::decode(&save::encode(&source, 0.0)).unwrap();
        let restored = save::restore(&saved, catalog, &rules.perks).unwrap();
        let plan = Blueprint::capture(&restored);
        assert_eq!(plan, Blueprint::capture(&source));
        let mut live = Arcade::starter(tuning);
        live.level = tuning.max_level;
        let price = plan.quote(&live, catalog, tuning).unwrap();
        assert!(price > tuning.starting_cash);
        live.cash = price;
        live.apply(catalog, tuning, apply(&plan)).unwrap();
        assert_eq!(Blueprint::capture(&live), plan);
        assert_eq!(live.cash, 0);
        assert!(live.objects.iter().all(|p| p.level == 1 && p.earned == 0));
        assert!(live.perks.is_empty());
        assert_eq!(live.ledger.lifetime_earned, 0);
        live.apply(catalog, tuning, Command::Undo).unwrap();
        assert_eq!(live.cash, price);
        assert_eq!(
            Blueprint::capture(&live),
            Blueprint::capture(&Arcade::starter(tuning))
        );
    }
}

#[test]
fn the_portable_slot_keeps_only_a_layout_and_checks_the_accepted_price() {
    use common::{post, start};
    let mut first = start();
    post(&mut first, "start 100000");
    post(&mut first, "tool place cabinet_retro");
    post(&mut first, "confirm");
    post(&mut first, "plan save");
    let messages = first.take_messages();
    let record = messages.iter().find_map(|s| s.strip_prefix("blueprint ")).unwrap();
    let mut second = start();
    post(&mut second, "start 120000");
    post(&mut second, &format!("plan load {record}"));
    post(&mut second, "plan preview");
    post(&mut second, "plan apply 100");
    assert_eq!(second.world().resource::<Arcade>().cash, 600);
    assert_eq!(second.world().resource::<Arcade>().objects.len(), 0);
    post(&mut second, "preset large");
    post(&mut second, "plan save");
    assert!(!second.take_messages().iter().any(|s| s.starts_with("blueprint ")));
    post(&mut second, "return career");
    post(&mut second, "plan preview");
    post(&mut second, "plan apply 200");
    assert_eq!(second.world().resource::<Arcade>().cash, 400);
    assert_eq!(second.world().resource::<Arcade>().objects.len(), 1);
    post(&mut second, "undo");
    assert_eq!(second.world().resource::<Arcade>().cash, 600);
}
