mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::grid::{Edge, Rotation, Side, Tile};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::perks::Owned;
use arcade_empire_logic::save::{
    away, decode, encode, restore, Save, SaveV1, SaveV2, OBJECT_FIELDS, VERSION,
};
use arcade_empire_logic::Arcade;

/// An arcade with two floor styles, an interior wall with a door, items and takings.
fn busy_arcade() -> Arcade {
    let (catalog, tuning) = (common::catalog(), common::tuning());
    let mut arcade = Arcade::starter(&tuning);
    arcade.level = 5;
    arcade.cash = 50_000;
    let mut apply = |command: Command| arcade.apply(&catalog, &tuning, command).unwrap();
    apply(Command::BuildFloor {
        from: Tile::new(15, 9),
        to: Tile::new(16, 12),
        style: "wood_warm".into(),
    });
    apply(Command::SetInteriorWall {
        edge: Edge::new(15, 9, Side::West),
        present: true,
    });
    apply(Command::SetInteriorWall {
        edge: Edge::new(15, 10, Side::West),
        present: true,
    });
    apply(Command::SetDoor {
        edge: Edge::new(15, 10, Side::West),
        open: true,
    });
    apply(Command::SetWallStyle {
        style: "wood".into(),
    });
    for (item, x, y, turns) in [
        ("cabinet_retro", 9, 9, 0),
        ("skee_ball", 11, 9, 0),
        ("air_hockey", 12, 12, 1),
        ("plant_palm", 16, 9, 0),
    ] {
        apply(Command::Place {
            item: item.into(),
            at: Tile::new(x, y),
            rotation: Rotation::new(turns),
        });
    }
    let first = arcade.objects.iter().next().unwrap().id;
    let worn = arcade.objects.get_mut(first).unwrap();
    worn.condition = 0.437;
    worn.uses = 51;
    worn.earned = 102;
    arcade.xp = 12.5;
    arcade.crowd.satisfaction = 71.0;
    arcade.crowd.served = 40;
    arcade.ledger.base_income_per_minute = 84;
    arcade.goal_step = 3;
    arcade
}

fn reloaded(arcade: &Arcade) -> Arcade {
    let text = encode(arcade, 1_000.0);
    restore(
        &decode(&text).unwrap(),
        &common::catalog(),
        &common::perks(),
    )
    .unwrap()
}

#[test]
fn a_saved_arcade_comes_back_with_its_layout_items_money_and_progress() {
    let arcade = busy_arcade();
    let back = reloaded(&arcade);
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(
        back.objects.iter().collect::<Vec<_>>(),
        arcade.objects.iter().collect::<Vec<_>>()
    );
    assert_eq!((back.cash, back.level, back.xp), (arcade.cash, 5, 12.5));
    assert_eq!((back.crowd.satisfaction, back.crowd.served), (71.0, 40));
    assert_eq!(back.plot.wall_style, "wood");
    assert_eq!(back.goal_step, 3);
}

#[test]
fn customers_and_the_undo_history_are_not_saved() {
    let mut arcade = busy_arcade();
    arcade.crowd.last_id = 1;
    arcade.crowd.customers.push(Default::default());
    assert!(!arcade.undo.is_empty());
    let back = reloaded(&arcade);
    assert!(back.crowd.customers.is_empty());
    assert!(back.undo.is_empty());
}

#[test]
fn a_new_item_after_a_reload_gets_an_id_that_was_never_used() {
    let (catalog, tuning) = (common::catalog(), common::tuning());
    let mut arcade = busy_arcade();
    let last = arcade.objects.iter().map(|placed| placed.id).max().unwrap();
    arcade
        .apply(&catalog, &tuning, Command::Sell { id: last })
        .unwrap();
    let mut back = reloaded(&arcade);
    back.apply(
        &catalog,
        &tuning,
        Command::Place {
            item: "bench".into(),
            at: Tile::new(14, 14),
            rotation: Rotation::new(2),
        },
    )
    .unwrap();
    let newest = back.objects.iter().map(|placed| placed.id).max().unwrap();
    assert!(newest > last, "id {newest} after {last}");
    let mut ids: Vec<u32> = back.objects.iter().map(|placed| placed.id).collect();
    ids.dedup();
    assert_eq!(ids.len(), back.objects.len());

    for id in ids {
        back.apply(&catalog, &tuning, Command::Sell { id }).unwrap();
    }
    let mut empty_back = reloaded(&back);
    empty_back
        .apply(
            &catalog,
            &tuning,
            Command::Place {
                item: "bench".into(),
                at: Tile::new(14, 14),
                rotation: Rotation::new(2),
            },
        )
        .unwrap();
    let after_empty = empty_back.objects.iter().next().unwrap().id;
    assert!(after_empty > newest, "id {after_empty} after {newest}");
}

#[test]
fn text_that_is_not_a_save_is_refused() {
    assert!(decode("").unwrap_err().starts_with("not a save"));
    assert!(decode("hello").unwrap_err().starts_with("not a save"));
    assert!(decode("{\"cash\": 5}").is_err());
}

#[test]
fn a_save_from_a_newer_game_is_refused_by_its_version() {
    let text = encode(&busy_arcade(), 0.0);
    assert!(
        text.contains(&format!("\"version\":{VERSION}")),
        "{}",
        &text[..60]
    );
    let newer = text.replacen(&format!("\"version\":{VERSION}"), "\"version\":99", 1);
    let error = decode(&newer).unwrap_err();
    assert!(
        error.contains("version 99") && error.contains(&format!("version {VERSION}")),
        "{error}"
    );
}

#[test]
fn a_save_survives_a_content_update_that_removes_an_item_and_two_styles() {
    let arcade = busy_arcade();
    let mut catalog = common::catalog();
    catalog.items.retain(|item| item.id != "skee_ball");
    catalog.floors.retain(|floor| floor.id != "wood_warm");
    catalog.walls.retain(|wall| wall.id != "wood");
    let back = restore(
        &decode(&encode(&arcade, 0.0)).unwrap(),
        &catalog,
        &common::perks(),
    )
    .unwrap();
    let items: Vec<&str> = back
        .objects
        .iter()
        .map(|placed| placed.item.as_str())
        .collect();
    assert_eq!(items, ["cabinet_retro", "air_hockey", "plant_palm"]);
    assert_eq!(back.plot.floor(Tile::new(16, 12)), Some("checker_purple"));
    assert_eq!(back.plot.floor_count(), arcade.plot.floor_count());
    assert_eq!(back.plot.wall_style, "brick");
    assert_eq!(back.cash, arcade.cash);
}

#[test]
fn a_damaged_save_loses_only_the_items_that_no_longer_fit() {
    let arcade = busy_arcade();
    let mut save: Save = decode(&encode(&arcade, 0.0)).unwrap();
    save.objects[2] = 2;
    save.objects[3] = 2;
    let second = OBJECT_FIELDS;
    save.objects[second + 2] = save.objects[2 * OBJECT_FIELDS + 2];
    save.objects[second + 3] = save.objects[2 * OBJECT_FIELDS + 3];
    let back = restore(&save, &common::catalog(), &common::perks()).unwrap();
    assert_eq!(
        back.objects.len(),
        arcade.objects.len() - 2,
        "the item off the floor and one of the two that overlap are left out"
    );
    assert!(back
        .objects
        .iter()
        .all(|placed| back.plot.has_floor(placed.at)));
    let covered = back.objects.covered(&common::catalog(), None);
    assert!(
        covered.windows(2).all(|pair| pair[0] != pair[1]),
        "two items share a tile"
    );

    save.objects.pop();
    assert!(restore(&save, &common::catalog(), &common::perks()).is_err());
    let mut wrong_size = decode(&encode(&arcade, 0.0)).unwrap();
    wrong_size.tiles.pop();
    assert!(restore(&wrong_size, &common::catalog(), &common::perks()).is_err());
}

#[test]
fn a_full_plot_with_150_items_fits_in_the_16_kilobytes_a_host_keeps() {
    let (catalog, tuning) = (common::catalog(), common::tuning());
    let mut arcade = Arcade::starter(&tuning);
    arcade.level = 30;
    for tile in arcade.plot.tiles().collect::<Vec<_>>() {
        arcade.plot.own(tile);
        arcade.plot.set_floor(
            tile,
            Some(if (tile.x + tile.y) % 2 == 0 {
                "marble"
            } else {
                "carpet_galaxy"
            }),
        );
    }
    let ids: Vec<String> = catalog
        .items
        .iter()
        .filter(|item| item.footprint == [1, 1])
        .map(|item| item.id.clone())
        .collect();
    let mut placed = 0;
    'fill: for y in (1..23).step_by(2) {
        for x in 1..23 {
            if placed == 150 {
                break 'fill;
            }
            let id = arcade.objects.add(
                &ids[placed % ids.len()],
                Tile::new(x, y),
                Rotation::new((placed % 4) as u8),
            );
            let item = arcade.objects.get_mut(id).unwrap();
            item.condition = 0.123;
            item.uses = 99_999;
            item.earned = 1_234_567;
            placed += 1;
        }
    }
    assert_eq!(arcade.objects.len(), 150);
    arcade.cash = 987_654_321;
    let text = encode(&arcade, 1_795_996_112_395.0);
    assert!(text.len() < 16_000, "{} bytes", text.len());
    assert_eq!(
        restore(&decode(&text).unwrap(), &catalog, &common::perks())
            .unwrap()
            .objects
            .len(),
        150
    );
}

#[test]
fn an_absence_earns_half_the_income_rate_for_at_most_eight_hours() {
    let (tuning, perks) = (common::tuning(), common::perks());
    let mut save = decode(&encode(&busy_arcade(), 1_000_000.0)).unwrap();
    assert_eq!(save.income_per_minute, 84);
    let hour = 3_600_000.0;
    let gone =
        |save: &Save, hours: f64| {
            let rate = save.income_per_minute;
            away(save, rate, 1_000_000.0 + hours * hour, &tuning, &perks, &[])
        };
    assert_eq!(
        (gone(&save, 1.0).seconds, gone(&save, 1.0).earned),
        (3600.0, 84 * 60 / 2)
    );
    assert_eq!(gone(&save, 8.0).earned, 84 * 60 * 8 / 2);
    assert_eq!(gone(&save, 100.0).earned, 84 * 60 * 8 / 2);
    assert_eq!(
        gone(&save, -5.0).earned,
        0,
        "a clock that ran backwards earns nothing"
    );
    save.income_per_minute = -30;
    assert_eq!(
        gone(&save, 1.0).earned,
        0,
        "a loss does not grow while away"
    );
}

#[test]
fn a_manager_and_a_night_safe_raise_what_an_absence_earns() {
    let (tuning, perks) = (common::tuning(), common::perks());
    let save = decode(&encode(&busy_arcade(), 0.0)).unwrap();
    let owned = [
        Owned {
            id: "manager".into(),
            level: 2,
        },
        Owned {
            id: "safe".into(),
            level: 1,
        },
    ];
    let ten_hours = 36_000_000.0;
    let earned = away(&save, save.income_per_minute, ten_hours, &tuning, &perks, &owned).earned;
    assert_eq!(earned, (84.0 * 60.0 * 10.0 * 0.9_f64).floor() as i64);
}

#[test]
fn prices_staff_and_upgrades_are_saved() {
    let (catalog, tuning, perks) = (common::catalog(), common::tuning(), common::perks());
    let mut arcade = busy_arcade();
    let first = arcade.objects.iter().next().unwrap().id;
    arcade
        .manage(
            &catalog,
            &tuning,
            &perks,
            Order::StepPrice {
                id: first,
                up: true,
            },
        )
        .unwrap();
    arcade
        .manage(
            &catalog,
            &tuning,
            &perks,
            Order::Hire {
                perk: "technician".into(),
            },
        )
        .unwrap();
    arcade
        .manage(
            &catalog,
            &tuning,
            &perks,
            Order::Hire {
                perk: "posters".into(),
            },
        )
        .unwrap();
    arcade
        .manage(
            &catalog,
            &tuning,
            &perks,
            Order::Hire {
                perk: "posters".into(),
            },
        )
        .unwrap();
    let back = reloaded(&arcade);
    assert_eq!(back.objects.get(first).unwrap().price_step, 1);
    assert_eq!(back.perks, arcade.perks);
    assert_eq!(back.cash, arcade.cash);
}

#[test]
fn a_perk_that_the_table_no_longer_has_is_left_out_and_a_level_is_capped() {
    let mut arcade = busy_arcade();
    arcade.perks = vec![
        Owned {
            id: "jukebox".into(),
            level: 3,
        },
        Owned {
            id: "technician".into(),
            level: 99,
        },
    ];
    let back = reloaded(&arcade);
    assert_eq!(
        back.perks,
        [Owned {
            id: "technician".into(),
            level: 5
        }]
    );
}

#[test]
fn a_version_1_save_loads_with_list_prices_and_no_perks() {
    let arcade = busy_arcade();
    let now: Save = decode(&encode(&arcade, 5.0)).unwrap();
    let old = SaveV1 {
        version: 1,
        saved_at_ms: now.saved_at_ms,
        cash: now.cash,
        level: now.level,
        xp: now.xp,
        satisfaction: now.satisfaction,
        served: now.served,
        income_per_minute: now.income_per_minute,
        plot_size: now.plot_size,
        wall_style: now.wall_style.clone(),
        floors: now.floors.clone(),
        tiles: now.tiles.clone(),
        walls: now.walls.clone(),
        doors: now.doors.clone(),
        items: now.items.clone(),
        objects: now
            .objects
            .chunks_exact(OBJECT_FIELDS)
            .flat_map(|object| object[..8].to_vec())
            .collect(),
        last_object_id: now.last_object_id,
    };
    let text = exact_game::json::to_string(&old).unwrap();
    assert!(text.contains("\"version\":1"));
    let upgraded = decode(&text).unwrap();
    assert_eq!(upgraded.version, VERSION);
    assert_eq!(upgraded.objects, now.objects);
    let back = restore(&upgraded, &common::catalog(), &common::perks()).unwrap();
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(back.objects.len(), arcade.objects.len());
    assert!(back.objects.iter().all(|placed| placed.price_step == 0));
    assert!(back.perks.is_empty());
    assert_eq!(back.goal_step, 0);
    assert_eq!(back.cash, arcade.cash);
}

#[test]
fn a_version_2_save_loads_with_goal_step_zero() {
    let arcade = busy_arcade();
    let now: Save = decode(&encode(&arcade, 5.0)).unwrap();
    let old = SaveV2 {
        version: 2,
        saved_at_ms: now.saved_at_ms,
        cash: now.cash,
        level: now.level,
        xp: now.xp,
        satisfaction: now.satisfaction,
        served: now.served,
        income_per_minute: now.income_per_minute,
        plot_size: now.plot_size,
        wall_style: now.wall_style.clone(),
        floors: now.floors.clone(),
        tiles: now.tiles.clone(),
        walls: now.walls.clone(),
        doors: now.doors.clone(),
        items: now.items.clone(),
        objects: now
            .objects
            .chunks_exact(OBJECT_FIELDS)
            .flat_map(|object| object[..9].to_vec())
            .collect(),
        last_object_id: now.last_object_id,
        perks: now.perks.clone(),
        perk_levels: now.perk_levels.clone(),
    };
    let text = exact_game::json::to_string(&old).unwrap();
    assert!(text.contains("\"version\":2"));
    let upgraded = decode(&text).unwrap();
    assert_eq!(upgraded.version, VERSION);
    assert_eq!(upgraded.goal_step, 0);
    let back = restore(&upgraded, &common::catalog(), &common::perks()).unwrap();
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(back.objects.len(), arcade.objects.len());
    assert_eq!(back.goal_step, 0);
    assert_eq!(back.cash, arcade.cash);
}
