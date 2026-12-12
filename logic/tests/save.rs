mod common;

use arcade_empire_logic::build::Command;
use arcade_empire_logic::goals::{self, Board, Contract, LANES};
use arcade_empire_logic::grid::{Edge, Rotation, Side, Tile};
use arcade_empire_logic::manage::Order;
use arcade_empire_logic::perks::Owned;
use arcade_empire_logic::save::{
    away, decode, encode, persisted_bytes, restore, Save, SaveV1, SaveV2, SaveV3, SaveV4,
    SaveV5, SaveV6, SaveV7, SaveV8, VERSION,
};
use arcade_empire_logic::sim::Clock;
use arcade_empire_logic::tour::Tour;
use arcade_empire_logic::Arcade;
use common::Lcg;

/// An arcade with two floor styles, an interior wall with a door, items and takings.
fn busy_arcade() -> Arcade {
    let (catalog, tuning) = (common::catalog(), common::tuning());
    let mut arcade = Arcade::starter(&tuning);
    arcade.level = 5;
    arcade.cash = 50_000;
    let mut apply = |command: Command| arcade.apply(&catalog, &tuning, command).unwrap();
    apply(Command::BuildFloor {
        from: Tile::new(27, 33),
        to: Tile::new(28, 36),
        style: "wood_warm".into(),
    });
    apply(Command::SetInteriorWall {
        edge: Edge::new(27, 33, Side::West),
        present: true,
    });
    apply(Command::SetInteriorWall {
        edge: Edge::new(27, 34, Side::West),
        present: true,
    });
    apply(Command::SetDoor {
        edge: Edge::new(27, 34, Side::West),
        open: true,
    });
    apply(Command::SetWallStyle {
        style: "wood".into(),
    });
    for (item, x, y, turns) in [
        ("cabinet_retro", 21, 33, 0),
        ("skee_ball", 23, 33, 0),
        ("air_hockey", 24, 36, 1),
        ("plant_palm", 28, 33, 0),
    ] {
        apply(Command::Place {
            item: item.into(),
            at: Tile::new(x, y),
            rotation: Rotation::new(turns),
        });
    }
    let first = arcade.objects.iter().next().unwrap().id;
    let retro = arcade.objects.get_mut(first).unwrap();
    retro.uses = 51;
    retro.earned = 102;
    arcade.xp = 12.5;
    arcade.crowd.satisfaction = 71.0;
    arcade.crowd.served = 40;
    arcade.ledger.base_income_per_minute = 84;
    arcade.ledger.lifetime_takings = 7_000;
    arcade.combo_plays = 6;
    arcade.early_pops = 4;
    arcade.board = Board {
        lanes: vec![
            Contract {
                rank: 4,
                baseline: 0,
                banked: 0,
            },
            Contract {
                rank: 7,
                baseline: 2,
                banked: 0,
            },
            Contract {
                rank: 2,
                baseline: 0,
                banked: 0,
            },
        ],
        unsettled: false,
    };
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
    assert_eq!(back.board, arcade.board, "the ranks, the baselines and the counted minutes");
    assert_eq!(
        (back.ledger.lifetime_takings, back.combo_plays, back.early_pops),
        (7_000, 6, 4)
    );
}

#[test]
fn the_tiles_the_edges_and_the_items_are_packed_text() {
    let arcade = busy_arcade();
    let text = encode(&arcade, 0.0);
    let save = decode(&text).unwrap();
    assert_eq!((save.version, save.plot_size), (VERSION, 48));
    // 31 rows of nothing and 19 tiles more, then the lot: a run is written once.
    assert!(save.tiles.starts_with("1507.10_"), "{}", &save.tiles[..40]);
    assert!(save.tiles.len() < 200, "{} characters for 2,304 tiles", save.tiles.len());
    assert_eq!(save.floors, ["checker_purple", "wood_warm"]);
    // An edge is x + 128 y + 16384 for a west side, in base 36.
    let west = |x: u64, y: u64| x + 128 * y + 16384;
    assert_eq!(west(27, 33), 20_635);
    assert_eq!(save.walls, "fx7,g0r", "the two interior walls");
    assert_eq!(save.doors.split(',').count(), 2, "the entrance and the interior door");
    // The first item writes its id. The next ids follow by 1 and are left out.
    let records: Vec<&str> = save.objects.split(',').collect();
    assert_eq!(records.len(), 4);
    assert!(records[0].starts_with("1:"));
    assert!(records[1..].iter().all(|record| !record.contains(':')));
    assert_eq!(records[0].split('.').collect::<Vec<_>>()[1..], ["1f", "2u"], "51 uses and $102");
    assert!(persisted_bytes(&text) < 1_500, "{} bytes", persisted_bytes(&text));
    assert_eq!(
        persisted_bytes("a\"b\\"),
        4 + 2 + 2,
        "a quote and a backslash take two bytes each in the host's string"
    );
}

#[test]
fn walls_and_doors_on_the_last_row_and_column_of_the_plot_are_saved() {
    let (catalog, tuning) = (common::catalog(), common::tuning());
    let mut arcade = Arcade::starter(&tuning);
    arcade.cash = 100_000_000;
    let last = Arcade::PLOT_SIZE - 1;
    let floor = Command::ExpandFloor {
        from: Tile::new(last - 2, last - 2),
        to: Tile::new(last, last),
        style: Arcade::START_FLOOR.into(),
    };
    let land = Command::BuyLandRect {
        from: Arcade::START_LAND.1,
        to: Tile::new(last, last),
    };
    arcade.apply(&catalog, &tuning, land).unwrap();
    arcade.apply(&catalog, &tuning, floor).unwrap();
    for edge in [
        Edge::new(last + 1, last, Side::West),
        Edge::new(last, last + 1, Side::North),
    ] {
        arcade
            .apply(&catalog, &tuning, Command::SetDoor { edge, open: true })
            .unwrap();
    }
    let back = reloaded(&arcade);
    assert_eq!(back.plot, arcade.plot);
    assert!(back.plot.has_door(Edge::new(48, 47, Side::West)));
    assert!(back.plot.has_door(Edge::new(47, 48, Side::North)));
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
            at: Tile::new(26, 38),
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
                at: Tile::new(26, 38),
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
    assert_eq!(back.plot.floor(Tile::new(28, 36)), Some("checker_purple"));
    assert_eq!(back.plot.floor_count(), arcade.plot.floor_count());
    assert_eq!(back.plot.wall_style, "brick");
    assert_eq!(back.cash, arcade.cash);
}

#[test]
fn a_damaged_save_loses_only_the_items_that_no_longer_fit() {
    let mut arcade = busy_arcade();
    let good = arcade.objects.len();
    // An item off the floor, and an item on the tile of another.
    arcade.objects.add("cabinet_retro", Tile::new(2, 2), Rotation::new(0));
    arcade.objects.add("bench", Tile::new(21, 33), Rotation::new(0));
    let save: Save = decode(&encode(&arcade, 0.0)).unwrap();
    assert_eq!(save.objects.split(',').count(), good + 2);
    let back = restore(&save, &common::catalog(), &common::perks()).unwrap();
    assert_eq!(
        back.objects.len(),
        good,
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

    let refused = |edit: &dyn Fn(&mut Save)| {
        let mut damaged = save.clone();
        edit(&mut damaged);
        restore(&damaged, &common::catalog(), &common::perks()).is_err()
    };
    assert!(refused(&|save| save.objects.push_str(",!")), "an item that is not numbers");
    assert!(refused(&|save| save.objects.push_str(",1.2")), "an item with a number missing");
    assert!(refused(&|save| save.walls = "x y".into()));
    assert!(refused(&|save| save.doors = "-1".into()));
    assert!(refused(&|save| {
        save.tiles.pop();
    }));
    assert!(refused(&|save| save.tiles.push('.')), "one tile too many");
    assert!(refused(&|save| save.tiles.push_str("9999999")), "a run without a tile");
    assert!(refused(&|save| save.tiles = "99999999999999999999999.".into()));
    assert!(refused(&|save| save.plot_size = 24));
    assert!(!refused(&|_| {}));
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
    'fill: for y in (1..47).step_by(2) {
        for x in 1..47 {
            if placed == 150 {
                break 'fill;
            }
            let id = arcade.objects.add(
                &ids[placed % ids.len()],
                Tile::new(x, y),
                Rotation::new((placed % 4) as u8),
            );
            let item = arcade.objects.get_mut(id).unwrap();
            item.uses = 99_999;
            item.earned = 1_234_567;
            placed += 1;
        }
    }
    assert_eq!(arcade.objects.len(), 150);
    arcade.cash = 987_654_321;
    let text = encode(&arcade, 1_795_996_112_395.0);
    assert!(persisted_bytes(&text) < 7_000, "{} bytes", persisted_bytes(&text));
    let back = restore(&decode(&text).unwrap(), &catalog, &common::perks()).unwrap();
    assert_eq!(back.objects.len(), 150);
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(
        back.objects.iter().collect::<Vec<_>>(),
        arcade.objects.iter().collect::<Vec<_>>()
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
                perk: "host".into(),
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
            id: "host".into(),
            level: 99,
        },
    ];
    let back = reloaded(&arcade);
    assert_eq!(
        back.perks,
        [Owned {
            id: "host".into(),
            level: 3
        }]
    );
}

/// The first tick after a load. It takes the baselines of a board that has none.
fn first_tick(arcade: &mut Arcade) {
    let rules = common::rules();
    let clock = Clock { tick: 1, hz: 60 };
    arcade.step(&rules.catalog, &rules.tuning, &rules.perks, &rules.combos, clock, &mut Lcg(1));
}

#[test]
fn a_version_1_save_loads_with_list_prices_and_no_perks() {
    let arcade = busy_arcade();
    let now = common::save_v4(&arcade, 5.0);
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
            .chunks_exact(10)
            .flat_map(|object| object[..8].to_vec())
            .collect(),
        last_object_id: now.last_object_id,
    };
    let text = exact_game::json::to_string(&old).unwrap();
    assert!(text.contains("\"version\":1"));
    assert!(text.contains("\"plot_size\":24"));
    let upgraded = decode(&text).unwrap();
    assert_eq!(upgraded.version, VERSION);
    assert_eq!(upgraded.plot_size, 48, "the old plot moves into the new one");
    let back = restore(&upgraded, &common::catalog(), &common::perks()).unwrap();
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(back.objects.len(), arcade.objects.len());
    for (now, before) in back.objects.iter().zip(arcade.objects.iter()) {
        assert_eq!((now.id, &now.item, now.at, now.rotation), (before.id, &before.item, before.at, before.rotation));
    }
    assert!(back.objects.iter().all(|placed| placed.price_step == 0));
    assert!(back.perks.is_empty());
    assert_eq!(back.board.claimed(), 0);
    assert_eq!(back.cash, arcade.cash);
}

#[test]
fn a_version_2_save_loads_with_the_first_contracts() {
    let arcade = busy_arcade();
    let now = common::save_v4(&arcade, 5.0);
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
            .chunks_exact(10)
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
    assert_eq!(upgraded.goal_ranks, [0, 0, 0]);
    let back = restore(&upgraded, &common::catalog(), &common::perks()).unwrap();
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(back.objects.len(), arcade.objects.len());
    assert_eq!(back.board.claimed(), 0);
    assert_eq!(back.cash, arcade.cash);
}

#[test]
fn a_version_4_save_of_the_24_by_24_plot_moves_to_the_street_side_of_the_new_plot() {
    let arcade = busy_arcade();
    let old = common::save_v4(&arcade, 5.0);
    assert_eq!(old.tiles.chars().count(), 24 * 24);
    // The old first lot: land from (7, 7), a room from (9, 9), a door on the north of (12, 15).
    assert_eq!(old.tiles.chars().nth(7 * 24 + 7), Some('_'));
    assert_eq!(old.tiles.chars().nth(9 * 24 + 9), Some('a'));
    assert!(old.doors.chunks_exact(3).any(|door| door == [12, 15, 0]));
    assert_eq!(&old.objects[..5], [1, 0, 9, 9, 0], "the first cabinet stood at (9, 9)");
    let text = exact_game::json::to_string(&old).unwrap();
    let upgraded = decode(&text).unwrap();
    assert_eq!((upgraded.version, upgraded.plot_size), (VERSION, 48));
    let back = restore(&upgraded, &common::catalog(), &common::perks()).unwrap();
    // Everything stands 12 tiles to the right and 24 tiles to the front.
    assert_eq!(back.plot, arcade.plot);
    assert!(back.plot.has_door(Arcade::START_DOOR));
    assert!(back.plot.is_owned(Arcade::START_LAND.0) && back.plot.is_owned(Arcade::START_LAND.1));
    assert_eq!(back.plot.wall(Edge::new(27, 33, Side::West)), arcade.plot.wall(Edge::new(27, 33, Side::West)));
    assert_eq!(
        back.objects.iter().collect::<Vec<_>>(),
        arcade.objects.iter().collect::<Vec<_>>()
    );
    assert_eq!(back.objects.iter().next().unwrap().at, Tile::new(21, 33));
    assert_eq!(back.objects.last_id(), arcade.objects.last_id());
    // The loaded arcade saves in the current format and loads back the same.
    let again = reloaded(&back);
    assert_eq!(again.plot, arcade.plot);
    assert_eq!(again.objects.len(), arcade.objects.len());
}

#[test]
fn a_version_4_save_of_each_old_chapter_loads_with_no_contract_ready() {
    let rules = common::rules();
    // An arcade that has done everything that a contract counts, as an old save holds it.
    let mut arcade = busy_arcade();
    arcade.perks = vec![Owned {
        id: "host".into(),
        level: 2,
    }];
    arcade.crowd.served = 900;
    arcade.crowd.satisfaction = 95.0;
    arcade.ledger.lifetime_earned = 400_000;
    arcade.jackpots = 80;
    arcade.hype.fevers_triggered = 30;
    arcade.tickets_redeemed = 9_000;
    arcade.vips_served = 9;
    for x in 24..=26 {
        arcade.objects.add("cabinet_retro", Tile::new(x, 38), Rotation::new(2));
    }
    for (goal_step, rank) in [(0, 0), (8, 0), (9, 3), (18, 3), (19, 6), (27, 6), (28, 9), (99, 9)] {
        let old = SaveV4 {
            goal_step,
            fixes: 12,
            ..common::save_v4(&arcade, 5.0)
        };
        let upgraded = decode(&exact_game::json::to_string(&old).unwrap()).unwrap();
        assert_eq!(upgraded.goal_ranks, [rank; 3], "goal step {goal_step}");
        assert!(upgraded.goal_baselines.is_empty() && upgraded.goal_banked.is_empty());
        assert_eq!(
            (upgraded.takings, upgraded.combo_plays, upgraded.early_pops),
            (400_000, 0, 0)
        );
        let mut back = restore(&upgraded, &rules.catalog, &rules.perks).unwrap();
        assert!(back.board.unsettled);
        let ready = |arcade: &Arcade| {
            (0..LANES)
                .filter_map(|lane| goals::progress(arcade, &rules.catalog, &rules.perks, lane))
                .filter(|(done, target)| done >= target)
                .count()
        };
        assert_eq!(ready(&back), 0, "goal step {goal_step}: before the first tick");
        // A save from before the first tick still has no baselines.
        assert!(decode(&encode(&back, 6.0)).unwrap().goal_baselines.is_empty());
        first_tick(&mut back);
        assert!(!back.board.unsettled);
        assert!(!back.combos.active.is_empty(), "the retro row is active");
        for lane in 0..LANES {
            assert_eq!(back.board.lane(lane).rank, rank);
            let (done, _) = goals::progress(&back, &rules.catalog, &rules.perks, lane).unwrap();
            assert_eq!(done, 0, "goal step {goal_step}, lane {lane}: progress after the load");
        }
        let saved = decode(&encode(&back, 7.0)).unwrap();
        assert_eq!(saved.goal_baselines.len(), 3, "the baselines are saved after the first tick");
        let again = restore(&saved, &rules.catalog, &rules.perks).unwrap();
        assert_eq!(again.board, back.board);
    }
}

#[test]
fn a_version_3_save_keeps_its_goal_step_as_a_chapter() {
    let arcade = busy_arcade();
    let now = common::save_v4(&arcade, 5.0);
    let old = SaveV3 {
        version: 3,
        saved_at_ms: now.saved_at_ms,
        cash: now.cash,
        level: now.level,
        xp: now.xp,
        goal_step: 12,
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
            .chunks_exact(10)
            .flat_map(|object| object[..9].to_vec())
            .collect(),
        last_object_id: now.last_object_id,
        perks: Vec::new(),
        perk_levels: Vec::new(),
    };
    let upgraded = decode(&exact_game::json::to_string(&old).unwrap()).unwrap();
    assert_eq!(upgraded.goal_ranks, [3, 3, 3]);
    let back = restore(&upgraded, &common::catalog(), &common::perks()).unwrap();
    assert_eq!(back.plot, arcade.plot);
    assert_eq!(back.board.chapter(), 1);
}

#[test]
fn legacy_save_with_machine_facing_interior_wall_opens_the_wall_on_restore() {
    let rules = common::rules();
    let mut arcade = Arcade::starter(&rules.tuning);
    // In v4 layouts, a cabinet at (22, 34) facing south could have an interior wall on (22, 35, North).
    let wall = Edge::new(22, 35, Side::North);
    arcade.plot.set_interior_wall(wall, true);
    arcade
        .objects
        .add("cabinet_retro", Tile::new(22, 34), Rotation::new(0));
    let old = common::save_v4(&arcade, 10.0);
    let upgraded = decode(&exact_game::json::to_string(&old).unwrap()).unwrap();
    let restored = restore(&upgraded, &rules.catalog, &rules.perks).unwrap();
    assert!(
        !restored.plot.is_interior_wall(wall),
        "blocking interior wall is opened so the restored cabinet stays usable"
    );
    assert!(restored
        .plot
        .open_to(&[Tile::new(22, 34)], Tile::new(22, 35)));
}

fn legacy_venue(arcade: &Arcade) -> SaveV5 {
    let mut old = SaveV5::from(common::save_v4(arcade, 1234.0));
    old.goal_ranks = arcade.board.lanes.iter().map(|c| c.rank).collect();
    old.goal_baselines = arcade.board.lanes.iter().map(|c| c.baseline).collect();
    old.goal_banked = arcade.board.lanes.iter().map(|c| c.banked).collect();
    old.takings = arcade.ledger.lifetime_takings;
    old.early_pops = arcade.early_pops;
    old
}

#[test]
fn format_five_upgrades_without_converting_a_paid_retro_to_a_loaner() {
    let r = common::rules();
    let arcade = busy_arcade();
    let old = legacy_venue(&arcade);
    assert_eq!(old.version, 5);
    let save = decode(&exact_game::json::to_string(&old).unwrap()).unwrap();
    assert_eq!(save.version, VERSION);
    let restored = restore(&save, &r.catalog, &r.perks).unwrap();
    assert_eq!(restored.plot, arcade.plot);
    assert_eq!(restored.cash, arcade.cash);
    assert_eq!(restored.board, arcade.board);
    assert!(!restored.loaner);
    assert_eq!(restored.crowd.vip_ticks, 0);
    assert_eq!(restored.league, Default::default());
}

#[test]
fn a_loaner_and_a_paid_copy_keep_their_resale_values_after_a_reload() {
    let r = common::rules();
    let mut a = Arcade::starter(&r.tuning);
    for (x, cash) in [(21, 0), (23, 1000)] {
        a.cash = cash;
        a.apply(&r.catalog, &r.tuning, Command::Place {
            item: "cabinet_retro".into(),
            at: Tile::new(x, 33),
            rotation: Rotation::new(0),
        }).unwrap();
    }
    a.crowd.vip_ticks = 321;
    let mut back = reloaded(&a);
    assert_eq!(back.crowd.vip_ticks, 321);
    assert!(back.is_loaner(1));
    assert!(!back.is_loaner(2));
    let before = back.cash;
    back.apply(&r.catalog, &r.tuning, Command::Sell { id: 1 }).unwrap();
    assert_eq!(back.cash, before);
    let mut again = reloaded(&back);
    assert!(!again.loaner);
    again.apply(&r.catalog, &r.tuning, Command::Sell { id: 2 }).unwrap();
    assert_eq!(again.cash, before + 100);
}

#[test]
fn version_six_keeps_local_progress_and_starts_a_fresh_accounting_minute() {
    let r = common::rules();
    let active = busy_arcade();
    let mut old = SaveV6::from(legacy_venue(&active));
    old.vip_ticks = 100;
    old.league.tier = 1;
    old.league.left = 88;
    old.league.score = 52;
    old.venue.hype = 67;
    old.venue.fevers = 3;
    let saved = decode(&exact_game::json::to_string(&old).unwrap()).unwrap();
    assert_eq!(saved.version, VERSION);
    let back = restore(&saved, &r.catalog, &r.perks).unwrap();
    assert_eq!(back.league, old.league);
    assert_eq!((back.hype.charge, back.hype.fevers_triggered), (67.0, 3));
    assert_eq!(back.crowd.vip_ticks, 100);
    assert_eq!(back.ledger.minute_ticks, 0);
    assert_eq!(back.cash, active.cash);
}

#[test]
fn version_seven_reopens_cabinets_and_refunds_old_purchases_once_in_the_right_till() {
    let r = common::rules();
    let mut old = SaveV7::from(SaveV6::from(legacy_venue(&busy_arcade())));
    assert_eq!(old.version, 7);
    let venue = &mut old.venue;
    venue.cash = 100;
    venue.lifetime_earned = 70_000;
    venue.location = 1;
    venue.items = vec!["cabinet_retro".into()];
    // Real format 7 records, including the upper ten bits for condition.
    // Two Retros at (21, 33) and (23, 33), one broken and the other at 43.7%.
    venue.objects = "1:2n7se8.1f.2u,2zwney68.3.a".into();
    venue.last_object_id = 2;
    venue.perks = vec!["technician".into(), "host".into(), "parts".into()];
    venue.perk_levels = vec![2, 1, 3];
    old.ticks = 3599;
    old.gross = 400;
    old.base = 300;
    old.costs = 35;
    old.parts = 35;
    let text = exact_game::json::to_string(&old).unwrap();
    let save = decode(&text).unwrap();
    assert_eq!(save.version, VERSION);
    let cash = 100 + 800 + 1280 + 675 + 1148 + 1951;
    assert_eq!(save.cash, cash);
    let back = restore(&save, &r.catalog, &r.perks).unwrap();
    assert_eq!((back.cash, back.ledger.lifetime_earned), (cash, 70_000));
    assert_eq!(back.ledger.lifetime_takings, 7_000);
    assert_eq!(back.perks, [Owned { id: "host".into(), level: 1 }]);
    assert_eq!(back.customer_limit(&r.catalog, &r.tuning), 4);
    let first = back.objects.get(1).unwrap();
    assert_eq!((first.level, first.price_step, first.uses, first.earned), (3, 1, 51, 102));
    let second = back.objects.get(2).unwrap();
    assert_eq!((second.level, second.price_step), (5, -1));
    let latest = encode(&back, 2000.0);
    for obsolete in ["technician", "parts", "repairs", "fixes"] {
        assert!(!latest.contains(obsolete));
    }
    let mut back = reloaded(&back);
    assert_eq!(back.cash, cash);
    assert_eq!(back.ledger.minute_operating_expense, 35);
    let due = back.upkeep_per_minute(&r.catalog) + 28;
    first_tick(&mut back);
    assert_eq!(back.cash, cash - due);
    assert_eq!(back.ledger.last_operating_expense, 35 + due);
    assert_eq!(back.ledger.minute_operating_expense, 0);
    assert_eq!(back.ledger.base_income_per_minute, (84 * 2 + 300 - due - 35) / 3);

    // The visit screen and the till both include the same one-time refund.
    let mut portfolio = arcade_empire_logic::empire::Portfolio::default();
    let mut active = Arcade::starter(&r.tuning);
    portfolio.store(1, &text, &r.catalog, &r.perks).unwrap();
    assert_eq!(portfolio.rows(&active, 1234.0, &r.tuning, &r.perks)[1].cash, cash);
    portfolio.travel(&mut active, 1, false, 1234.0, &r.catalog, &r.tuning, &r.perks).unwrap();
    assert_eq!(active.cash, cash);
    assert_eq!(active.ledger.lifetime_earned, 0);
}

#[test]
fn legacy_contract_credit_survives_reloads_without_counting_new_plays() {
    let r = common::rules();
    let mut old = SaveV7::from(SaveV6::from(legacy_venue(&busy_arcade())));
    old.venue.perks = vec!["technician".into()];
    old.venue.perk_levels = vec![1];
    for (rank, repairs, baseline, progress, target) in [
        (4, 12, 12, 0, 15),
        (4, 13, 12, 15, 15),
        (11, 13, 12, 40, 120),
        (11, 14, 12, 80, 120),
        (11, 99, 12, 120, 120),
    ] {
        old.venue.repairs = repairs;
        old.venue.goal_ranks = vec![5, rank, 3];
        old.venue.goal_baselines = vec![50, baseline, 0];
        let save = decode(&exact_game::json::to_string(&old).unwrap()).unwrap();
        let back = reloaded(&restore(&save, &r.catalog, &r.perks).unwrap());
        assert_eq!(back.combo_plays, 0);
        assert_eq!(back.board.lane(0).baseline, 50);
        assert_eq!(goals::progress(&back, &r.catalog, &r.perks, 1), Some((progress, target)));
        assert_eq!(goals::progress(&back, &r.catalog, &r.perks, 2), Some((1, 1)));
    }

    // A previously unfulfilled hire still needs one new staff member.
    old.venue.goal_ranks[2] = 8;
    old.venue.goal_baselines[2] = 1;
    let save = decode(&exact_game::json::to_string(&old).unwrap()).unwrap();
    let mut back = restore(&save, &r.catalog, &r.perks).unwrap();
    assert_eq!(goals::progress(&back, &r.catalog, &r.perks, 2), Some((0, 1)));
    back.manage(&r.catalog, &r.tuning, &r.perks, Order::Hire { perk: "host".into() }).unwrap();
    assert_eq!(goals::progress(&back, &r.catalog, &r.perks, 2), Some((1, 1)));
}

#[test]
fn refunds_are_bounded_by_the_five_historical_levels_per_role() {
    let mut old = SaveV7::from(SaveV6::from(legacy_venue(&busy_arcade())));
    old.venue.cash = 0;
    old.venue.perks = vec!["technician".into(), "technician".into(), "parts".into(), "parts".into()];
    old.venue.perk_levels = vec![2, u32::MAX, u32::MAX, 5];
    let save = decode(&exact_game::json::to_string(&old).unwrap()).unwrap();
    assert_eq!(save.cash, (800 + 1280 + 2048 + 3277 + 5243) + (675 + 1148 + 1951 + 3316 + 5638));
    assert!(save.perks.is_empty() && save.perk_levels.is_empty());
}

#[test]
fn version_eight_keeps_the_entire_venue_and_starts_an_empty_tour() {
    let r = common::rules();
    let arcade = busy_arcade();
    let mut old = SaveV8::from(SaveV7::from(SaveV6::from(legacy_venue(&arcade))));
    old.location = 2;
    old.combo_plays = 125;
    old.league.tier = 1;
    old.league.left = 80;
    old.league.score = 32;
    old.costs = 28;
    old.ticks = 1200;
    assert_eq!(old.version, 8);
    let text = exact_game::json::to_string(&old).unwrap();
    let saved = decode(&text).unwrap();
    assert_eq!(saved.version, VERSION);
    assert_eq!(saved.venue, old);
    let back = restore(&saved, &r.catalog, &r.perks).unwrap();
    assert_eq!(back.tour, Tour::default());
    assert_eq!((back.location, back.combo_plays), (2, 125));
    assert_eq!((back.ledger.minute_ticks, back.ledger.minute_operating_expense), (1200, 28));
    assert_eq!(back.cash, arcade.cash);
    assert_eq!(back.board, arcade.board);
    assert_eq!(back.league, old.league);
    assert_eq!(reloaded(&back).tour, Tour::default());
}

#[test]
fn tour_progress_and_earned_honors_survive_reload_and_invalid_stages_are_refused() {
    let r = common::rules();
    let mut arcade = busy_arcade();
    arcade.tour = Tour { stage: 1, route: 1, score: 18, bonus: 0, honors: 1 << 2 };
    let text = encode(&arcade, 1_000.0);
    let mut saved = decode(&text).unwrap();
    let back = restore(&saved, &r.catalog, &r.perks).unwrap();
    assert_eq!(back.tour, arcade.tour);
    assert_eq!(encode(&back, 1_000.0), text);
    saved.tour.stage = u32::MAX;
    assert!(restore(&saved, &r.catalog, &r.perks).is_err());
}
