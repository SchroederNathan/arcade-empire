mod common;

use arcade_empire_logic::build::{Command, Refusal};
use arcade_empire_logic::catalog::Catalog;
use arcade_empire_logic::grid::{Edge, Rotation, Side, Tile};
use arcade_empire_logic::plot::Wall;
use arcade_empire_logic::tuning::Tuning;
use arcade_empire_logic::Arcade;

struct Game {
    arcade: Arcade,
    catalog: Catalog,
    tuning: Tuning,
}

impl Game {
    fn new() -> Self {
        let tuning = common::tuning();
        Self {
            arcade: Arcade::starter(&tuning),
            catalog: common::catalog(),
            tuning,
        }
    }

    fn apply(&mut self, command: Command) -> Result<(), Refusal> {
        self.arcade.apply(&self.catalog, &self.tuning, command)
    }

    fn place(&mut self, item: &str, x: i32, y: i32, turns: u8) -> Result<(), Refusal> {
        self.apply(Command::Place {
            item: item.into(),
            at: Tile::new(x, y),
            rotation: Rotation::new(turns),
        })
    }

    fn price(&self, item: &str) -> i64 {
        i64::from(self.catalog.item(item).unwrap().price)
    }

    /// The state a refused command must leave alone.
    fn fingerprint(&self) -> (i64, usize, u32, usize, usize) {
        let a = &self.arcade;
        (
            a.cash,
            a.objects.len(),
            a.revision,
            a.undo.len(),
            a.plot.floor_count(),
        )
    }
}

#[test]
fn placing_an_item_charges_its_price_and_stands_it_in_perfect_condition() {
    let mut game = Game::new();
    let cash = game.arcade.cash;
    let revision = game.arcade.revision;
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    assert_eq!(game.arcade.cash, cash - game.price("cabinet_retro"));
    let placed = game.arcade.objects.iter().next().unwrap();
    assert_eq!(
        (placed.item.as_str(), placed.at),
        ("cabinet_retro", Tile::new(22, 34))
    );
    assert_eq!((placed.condition, placed.uses, placed.earned), (1.0, 0, 0));
    assert!(game.arcade.revision > revision);
}

#[test]
fn a_refused_placement_says_why_and_changes_nothing() {
    let mut game = Game::new();
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    let before = game.fingerprint();
    assert_eq!(game.place("cabinet_retro", 15, 27, 0), Err(Refusal::NoFloor));
    assert_eq!(
        game.place("cabinet_retro", 52, 27, 0),
        Err(Refusal::OutsidePlot)
    );
    assert_eq!(game.place("plant_palm", 22, 34, 0), Err(Refusal::Occupied));
    assert_eq!(
        game.place("hoverboard", 23, 35, 0),
        Err(Refusal::UnknownItem)
    );
    assert_eq!(
        game.place("cabinet_fighter", 23, 35, 0),
        Err(Refusal::Locked { level: 3 })
    );
    game.arcade.cash = 235;
    assert_eq!(
        game.place("cabinet_retro", 24, 34, 0),
        Err(Refusal::CannotAfford { price: 236 }),
        "the second copy of a machine costs 18 percent more"
    );
    game.arcade.cash = before.0;
    assert_eq!(game.fingerprint(), before);
}

#[test]
fn a_two_tile_item_needs_floor_under_every_tile() {
    let mut game = Game::new();
    game.arcade.level = 10;
    game.arcade.cash = 10_000;
    assert_eq!(game.place("skee_ball", 21, 38, 0), Err(Refusal::NoFloor));
    assert_eq!(game.place("skee_ball", 26, 37, 1), Err(Refusal::NoFloor));
    game.place("skee_ball", 21, 36, 0).unwrap();
    assert_eq!(game.place("plant_palm", 21, 37, 0), Err(Refusal::Occupied));
}

#[test]
fn an_item_that_customers_cannot_stand_in_front_of_is_refused() {
    let mut game = Game::new();
    let facing_the_back_wall = game.place("cabinet_retro", 21, 33, 2);
    assert_eq!(
        facing_the_back_wall,
        Err(Refusal::Unreachable {
            item: "Retro Cabinet".into()
        })
    );
    game.place("cabinet_retro", 21, 33, 0).unwrap();
}

#[test]
fn an_item_that_would_cut_customers_off_from_another_item_is_refused() {
    let mut game = Game::new();
    game.place("cabinet_retro", 21, 33, 0).unwrap();
    assert_eq!(
        game.place("plant_palm", 21, 34, 0),
        Err(Refusal::Unreachable {
            item: "Retro Cabinet".into()
        })
    );
    game.place("plant_palm", 22, 33, 0).unwrap();
}

#[test]
fn an_item_cannot_stand_on_the_tile_inside_the_entrance() {
    let mut game = Game::new();
    assert_eq!(
        game.place("plant_palm", 24, 38, 0),
        Err(Refusal::BlocksEntrance)
    );
    game.place("plant_palm", 23, 38, 0).unwrap();
}

#[test]
fn a_row_of_items_cannot_seal_the_room_off_from_the_entrance() {
    let mut game = Game::new();
    game.arcade.cash = 10_000;
    game.place("cabinet_retro", 21, 33, 0).unwrap();
    for x in 21..26 {
        game.place("plant_palm", x, 37, 0).unwrap();
    }
    assert_eq!(
        game.place("plant_palm", 26, 37, 0),
        Err(Refusal::Unreachable {
            item: "Retro Cabinet".into()
        })
    );
}

#[test]
fn moving_an_item_is_free_and_it_may_overlap_its_old_place() {
    let mut game = Game::new();
    game.arcade.level = 10;
    game.arcade.cash = 10_000;
    game.place("skee_ball", 22, 34, 0).unwrap();
    let id = game.arcade.objects.iter().next().unwrap().id;
    let cash = game.arcade.cash;
    game.apply(Command::Move {
        id,
        at: Tile::new(22, 35),
        rotation: Rotation::new(0),
    })
    .unwrap();
    assert_eq!(game.arcade.cash, cash);
    assert_eq!(game.arcade.objects.get(id).unwrap().at, Tile::new(22, 35));
    assert_eq!(
        game.apply(Command::Move {
            id,
            at: Tile::new(22, 35),
            rotation: Rotation::new(0)
        }),
        Err(Refusal::NothingToChange)
    );
    assert_eq!(
        game.apply(Command::Move {
            id: 99,
            at: Tile::new(22, 35),
            rotation: Rotation::new(0)
        }),
        Err(Refusal::NoSuchObject)
    );
}

#[test]
fn selling_an_item_returns_half_its_price() {
    let mut game = Game::new();
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    let id = game.arcade.objects.iter().next().unwrap().id;
    let cash = game.arcade.cash;
    game.apply(Command::Sell { id }).unwrap();
    assert_eq!(game.arcade.cash, cash + 100);
    assert!(game.arcade.objects.is_empty());
    assert_eq!(game.apply(Command::Sell { id }), Err(Refusal::NoSuchObject));
}

#[test]
fn undo_takes_back_a_placement_for_its_full_price() {
    let mut game = Game::new();
    let cash = game.arcade.cash;
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    game.apply(Command::Undo).unwrap();
    assert_eq!(game.arcade.cash, cash);
    assert!(game.arcade.objects.is_empty());
    assert_eq!(game.apply(Command::Undo), Err(Refusal::NothingToUndo));
}

#[test]
fn undo_brings_back_a_sold_item_with_its_wear_and_takes_back_the_refund() {
    let mut game = Game::new();
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    let id = game.arcade.objects.iter().next().unwrap().id;
    game.arcade.objects.get_mut(id).unwrap().condition = 0.4;
    game.arcade.objects.get_mut(id).unwrap().uses = 12;
    let cash = game.arcade.cash;
    game.apply(Command::Sell { id }).unwrap();
    game.apply(Command::Undo).unwrap();
    let back = game.arcade.objects.get(id).unwrap();
    assert_eq!((back.condition, back.uses), (0.4, 12));
    assert_eq!(game.arcade.cash, cash);
}

#[test]
fn undo_does_not_repair_an_item_that_wore_down_after_the_change() {
    let mut game = Game::new();
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    let id = game.arcade.objects.iter().next().unwrap().id;
    game.place("plant_palm", 25, 34, 0).unwrap();
    game.arcade.objects.get_mut(id).unwrap().condition = 0.2;
    game.apply(Command::Undo).unwrap();
    assert_eq!(game.arcade.objects.len(), 1);
    assert_eq!(game.arcade.objects.get(id).unwrap().condition, 0.2);
}

#[test]
fn a_sale_cannot_be_undone_after_its_refund_is_spent() {
    let mut game = Game::new();
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    let id = game.arcade.objects.iter().next().unwrap().id;
    game.apply(Command::Sell { id }).unwrap();
    game.arcade.cash = 10;
    assert_eq!(
        game.apply(Command::Undo),
        Err(Refusal::CannotAfford { price: 100 })
    );
    assert_eq!(game.arcade.undo.len(), 2);
}

#[test]
fn only_the_most_recent_changes_can_be_undone() {
    let mut game = Game::new();
    game.arcade.cash = 100_000;
    let limit = game.tuning.undo_limit as usize;
    for i in 0..limit + 5 {
        let id = i as i32;
        game.place("plant_palm", 21 + id % 5, 33 + id / 5, 0).unwrap();
    }
    let mut undone = 0;
    while game.apply(Command::Undo).is_ok() {
        undone += 1;
    }
    assert_eq!(undone, limit);
    assert_eq!(game.arcade.objects.len(), 5);
}

#[test]
fn land_is_bought_next_to_owned_land_and_each_tile_costs_more() {
    let mut game = Game::new();
    game.arcade.cash = 10_000;
    let first = game.arcade.land_price(&game.tuning);
    assert_eq!(first, game.tuning.land_base_price);
    assert_eq!(
        game.apply(Command::BuyLand {
            tile: Tile::new(14, 26)
        }),
        Err(Refusal::LandNotAdjacent)
    );
    assert_eq!(
        game.apply(Command::BuyLand {
            tile: Tile::new(20, 32)
        }),
        Err(Refusal::LandAlreadyOwned)
    );
    assert_eq!(
        game.apply(Command::BuyLand {
            tile: Tile::new(48, 32)
        }),
        Err(Refusal::OutsidePlot)
    );
    game.apply(Command::BuyLand {
        tile: Tile::new(29, 34),
    })
    .unwrap();
    assert_eq!(game.arcade.cash, 10_000 - first);
    assert!(game.arcade.plot.is_owned(Tile::new(29, 34)));
    assert_eq!(
        game.arcade.land_price(&game.tuning),
        122,
        "each tile costs more than the tile before"
    );
    game.apply(Command::BuyLand {
        tile: Tile::new(30, 34),
    })
    .unwrap();
    game.arcade.cash = 0;
    assert!(matches!(
        game.apply(Command::BuyLand {
            tile: Tile::new(31, 34)
        }),
        Err(Refusal::CannotAfford { .. })
    ));
}

#[test]
fn a_land_rectangle_buys_connected_unowned_tiles_with_progressive_pricing() {
    let mut game = Game::new();
    game.arcade.cash = 5_000;
    let before = game.arcade.plot.owned_count();
    let expected = 120 + 122 + 124 + 127;
    game.apply(Command::BuyLandRect {
        from: Tile::new(28, 33),
        to: Tile::new(30, 34),
    })
    .unwrap();
    assert_eq!(game.arcade.plot.owned_count(), before + 4);
    assert_eq!(game.arcade.cash, 5_000 - expected);
    assert_eq!(
        game.apply(Command::BuyLandRect {
            from: Tile::new(12, 24),
            to: Tile::new(13, 25),
        }),
        Err(Refusal::LandNotAdjacent)
    );
}

#[test]
fn expand_floor_buys_adjacent_land_and_lays_floor_in_one_undoable_step() {
    let mut game = Game::new();
    game.arcade.cash = 5_000;
    let owned_before = game.arcade.plot.owned_count();
    let floor_before = game.arcade.plot.floor_count();
    game.apply(Command::ExpandFloor {
        from: Tile::new(27, 33),
        to: Tile::new(29, 34),
        style: "checker_purple".into(),
    })
    .unwrap();
    assert_eq!(game.arcade.plot.owned_count(), owned_before + 2);
    assert_eq!(game.arcade.plot.floor_count(), floor_before + 6);
    assert_eq!(game.arcade.cash, 5_000 - (120 + 122) - 6 * 10);
    game.apply(Command::Undo).unwrap();
    assert_eq!(game.arcade.plot.owned_count(), owned_before);
    assert_eq!(game.arcade.plot.floor_count(), floor_before);
    assert_eq!(game.arcade.cash, 5_000);
}

#[test]
fn a_dragged_rectangle_builds_floor_and_charges_only_for_tiles_that_change() {
    let mut game = Game::new();
    let cash = game.arcade.cash;
    let build = |from: (i32, i32), to: (i32, i32), style: &str| Command::BuildFloor {
        from: Tile::new(from.0, from.1),
        to: Tile::new(to.0, to.1),
        style: style.into(),
    };
    game.apply(build((26, 33), (28, 34), "checker_purple"))
        .unwrap();
    assert_eq!(game.arcade.plot.floor_count(), 36 + 4);
    assert_eq!(game.arcade.cash, cash - 4 * 10);
    assert_eq!(game.arcade.plot.wall(Edge::new(27, 33, Side::West)), None);
    assert_eq!(
        game.arcade.plot.wall(Edge::new(29, 33, Side::West)),
        Some(Wall::Exterior)
    );
    assert_eq!(
        game.apply(build((26, 33), (28, 34), "checker_purple")),
        Err(Refusal::NothingToChange)
    );
    assert_eq!(
        game.apply(build((28, 33), (30, 33), "checker_purple")),
        Err(Refusal::LandNotOwned)
    );
    assert_eq!(
        game.apply(build((21, 33), (21, 33), "lava")),
        Err(Refusal::UnknownStyle)
    );
    assert_eq!(
        game.apply(build((21, 33), (21, 33), "marble")),
        Err(Refusal::Locked { level: 8 })
    );
}

#[test]
fn the_building_keeps_an_entrance_when_floor_covers_the_old_one() {
    let mut game = Game::new();
    game.apply(Command::BuildFloor {
        from: Tile::new(21, 39),
        to: Tile::new(26, 40),
        style: "checker_purple".into(),
    })
    .unwrap();
    assert!(!game.arcade.plot.has_door(Arcade::START_DOOR));
    let entrances: Vec<Edge> = game.arcade.plot.entrances().collect();
    assert_eq!(entrances.len(), 1);
    assert_eq!(game.arcade.plot.wall(entrances[0]), Some(Wall::Exterior));
    game.place("cabinet_retro", 21, 33, 0).unwrap();
}

#[test]
fn floor_under_an_item_cannot_be_removed() {
    let mut game = Game::new();
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    let remove = |x: i32, y: i32| Command::RemoveFloor {
        from: Tile::new(x, y),
        to: Tile::new(x, y),
    };
    assert_eq!(game.apply(remove(22, 34)), Err(Refusal::ItemOnFloor));
    assert_eq!(game.apply(remove(15, 27)), Err(Refusal::NothingToChange));
    game.apply(remove(26, 33)).unwrap();
    assert_eq!(game.arcade.plot.floor_count(), 35);
    game.apply(Command::Undo).unwrap();
    assert_eq!(game.arcade.plot.floor_count(), 36);
}

#[test]
fn removing_the_floor_in_front_of_a_machine_is_refused() {
    let mut game = Game::new();
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    assert_eq!(
        game.apply(Command::RemoveFloor {
            from: Tile::new(22, 35),
            to: Tile::new(22, 35)
        }),
        Err(Refusal::Unreachable {
            item: "Retro Cabinet".into()
        })
    );
    assert_eq!(game.arcade.plot.floor_count(), 36);
}

#[test]
fn an_interior_wall_needs_a_door_before_it_may_cut_off_a_machine() {
    let mut game = Game::new();
    game.place("cabinet_retro", 21, 33, 0).unwrap();
    let wall = |x: i32, present: bool| Command::SetInteriorWall {
        edge: Edge::new(x, 35, Side::North),
        present,
    };
    for x in 21..26 {
        game.apply(wall(x, true)).unwrap();
    }
    assert_eq!(
        game.apply(wall(26, true)),
        Err(Refusal::Unreachable {
            item: "Retro Cabinet".into()
        })
    );
    game.apply(Command::SetDoor {
        edge: Edge::new(21, 35, Side::North),
        open: true,
    })
    .unwrap();
    game.apply(wall(26, true)).unwrap();
    assert_eq!(game.apply(wall(26, true)), Err(Refusal::NothingToChange));
    assert_eq!(
        game.apply(Command::SetInteriorWall {
            edge: Edge::new(21, 33, Side::North),
            present: true
        }),
        Err(Refusal::NeedsFloorOnBothSides)
    );
}

#[test]
fn the_last_entrance_cannot_be_closed_and_a_second_one_can() {
    let mut game = Game::new();
    let door = |edge: Edge, open: bool| Command::SetDoor { edge, open };
    assert_eq!(
        game.apply(door(Arcade::START_DOOR, false)),
        Err(Refusal::LastEntrance)
    );
    let side = Edge::new(27, 35, Side::West);
    game.apply(door(side, true)).unwrap();
    assert_eq!(game.arcade.plot.entrances().count(), 2);
    game.apply(door(Arcade::START_DOOR, false)).unwrap();
    assert_eq!(game.arcade.plot.entrances().collect::<Vec<_>>(), [side]);
    assert_eq!(
        game.apply(door(Edge::new(15, 27, Side::North), true)),
        Err(Refusal::NoWall)
    );
}

#[test]
fn a_wall_style_is_bought_once_and_needs_its_level() {
    let mut game = Game::new();
    game.arcade.cash = 5_000;
    let style = |id: &str| Command::SetWallStyle { style: id.into() };
    assert_eq!(game.apply(style("wood")), Err(Refusal::Locked { level: 3 }));
    game.arcade.level = 3;
    game.apply(style("wood")).unwrap();
    assert_eq!(
        (game.arcade.cash, game.arcade.plot.wall_style.as_str()),
        (4_600, "wood")
    );
    assert_eq!(game.apply(style("wood")), Err(Refusal::NothingToChange));
    assert_eq!(game.apply(style("glass")), Err(Refusal::UnknownStyle));
}

#[test]
fn every_refusal_has_a_sentence_for_the_player() {
    let refusals = [
        Refusal::OutsidePlot,
        Refusal::LandAlreadyOwned,
        Refusal::LandNotAdjacent,
        Refusal::LandNotOwned,
        Refusal::UnknownItem,
        Refusal::UnknownStyle,
        Refusal::Locked { level: 4 },
        Refusal::CannotAfford { price: 120 },
        Refusal::NoFloor,
        Refusal::Occupied,
        Refusal::ItemOnFloor,
        Refusal::BlocksEntrance,
        Refusal::Unreachable {
            item: "Bench".into(),
        },
        Refusal::NoSuchObject,
        Refusal::NoWall,
        Refusal::NeedsFloorOnBothSides,
        Refusal::LastEntrance,
        Refusal::NothingToChange,
        Refusal::NothingToUndo,
        Refusal::TooManyItems { most: 400 },
        Refusal::TooManyWalls { most: 180 },
        Refusal::TooManyDoors { most: 32 },
    ];
    for refusal in refusals {
        let message = refusal.message();
        assert!(message.ends_with('.') && message.len() > 8, "{message}");
    }
    assert_eq!(
        Refusal::Locked { level: 4 }.message(),
        "Unlocks at level 4."
    );
    assert_eq!(
        Refusal::CannotAfford { price: 120 }.message(),
        "You need $120."
    );
}

/// The north edges of row `y` from column `from` to column `to`: a wall along x.
fn row(y: i32, from: i32, to: i32) -> Vec<Edge> {
    (from..=to).map(|x| Edge::new(x, y, Side::North)).collect()
}

fn walls(edges: Vec<Edge>, present: bool, auto_door: bool) -> Command {
    Command::SetInteriorWalls {
        edges,
        present,
        auto_door,
    }
}

fn interior_walls(game: &Game) -> Vec<Edge> {
    let all = game.arcade.plot.walls().into_iter();
    all.filter(|(_, wall, _)| *wall == Wall::Interior)
        .map(|(edge, _, _)| edge)
        .collect()
}

#[test]
fn a_run_of_walls_is_built_in_one_step_and_one_undo_takes_it_back() {
    let mut game = Game::new();
    let (revision, undo) = (game.arcade.revision, game.arcade.undo.len());
    game.apply(walls(row(35, 21, 24), true, false)).unwrap();
    assert_eq!(interior_walls(&game), row(35, 21, 24));
    assert_eq!(game.arcade.revision, revision + 1);
    assert_eq!(game.arcade.undo.len(), undo + 1);
    assert_eq!(game.arcade.cash, common::tuning().starting_cash, "walls are free");
    // A second run that overlaps the first builds the edges that are new.
    game.apply(walls(row(35, 23, 26), true, false)).unwrap();
    assert_eq!(interior_walls(&game), row(35, 21, 26));
    game.apply(Command::Undo).unwrap();
    assert_eq!(interior_walls(&game), row(35, 21, 24));
    game.apply(Command::Undo).unwrap();
    assert!(interior_walls(&game).is_empty());
}

#[test]
fn a_wall_quote_leaves_out_edges_without_floor_and_edges_that_are_as_asked() {
    let mut game = Game::new();
    // The room is 6 tiles wide. The run starts 2 tiles left of it and ends 2 tiles right.
    let run = row(35, 19, 28);
    let plan = game.arcade.wall_quote(&game.catalog, &run, true, false).unwrap();
    assert_eq!(plan.edges, row(35, 21, 26));
    assert_eq!(plan.door, None);
    assert!(interior_walls(&game).is_empty(), "a quote changes nothing");
    game.apply(walls(row(35, 21, 22), true, false)).unwrap();
    let plan = game.arcade.wall_quote(&game.catalog, &run, true, false).unwrap();
    assert_eq!(plan.edges, row(35, 23, 26));
    // An edge that is asked for twice is built once.
    let twice = [row(35, 23, 24), row(35, 23, 24)].concat();
    let plan = game.arcade.wall_quote(&game.catalog, &twice, true, false).unwrap();
    assert_eq!(plan.edges, row(35, 23, 24));
    // To remove, the quote holds the edges that have a wall.
    let plan = game.arcade.wall_quote(&game.catalog, &run, false, false).unwrap();
    assert_eq!(plan.edges, row(35, 21, 22));
}

#[test]
fn a_run_with_nothing_to_build_or_to_remove_is_refused() {
    let mut game = Game::new();
    let before = game.fingerprint();
    let outside = row(31, 19, 28);
    assert_eq!(
        game.apply(walls(outside.clone(), true, true)),
        Err(Refusal::NeedsFloorOnBothSides)
    );
    // The back wall of the room has floor on one side.
    assert_eq!(
        game.apply(walls(row(33, 21, 26), true, true)),
        Err(Refusal::NeedsFloorOnBothSides)
    );
    assert_eq!(
        game.apply(walls(Vec::new(), true, true)),
        Err(Refusal::NeedsFloorOnBothSides)
    );
    assert_eq!(
        game.apply(walls(row(35, 21, 24), false, false)),
        Err(Refusal::NothingToChange)
    );
    assert_eq!(game.fingerprint(), before);
    game.apply(walls(row(35, 21, 24), true, false)).unwrap();
    assert_eq!(
        game.apply(walls(row(35, 21, 24), true, false)),
        Err(Refusal::NothingToChange)
    );
    assert_eq!(
        game.arcade.wall_quote(&game.catalog, &outside, false, false),
        Err(Refusal::NeedsFloorOnBothSides)
    );
}

#[test]
fn a_wall_cannot_split_the_two_tiles_of_one_item() {
    let mut game = Game::new();
    game.arcade.level = 10;
    game.arcade.cash = 100_000;
    // A skee-ball lane covers (22, 34) and (22, 35).
    game.place("skee_ball", 22, 34, 0).unwrap();
    game.place("plant_palm", 24, 34, 0).unwrap();
    let before = game.fingerprint();
    assert_eq!(
        game.apply(walls(row(35, 21, 26), true, true)),
        Err(Refusal::Occupied),
        "the run crosses the lane"
    );
    assert_eq!(
        game.apply(walls(row(35, 22, 22), true, false)),
        Err(Refusal::Occupied)
    );
    assert_eq!(
        game.arcade.wall_quote(&game.catalog, &row(35, 22, 22), true, true),
        Err(Refusal::Occupied)
    );
    assert_eq!(game.fingerprint(), before);
    // A wall along the side of the lane, behind it or beside a palm splits nothing.
    let beside = vec![
        Edge::new(23, 34, Side::West),
        Edge::new(23, 35, Side::West),
        Edge::new(22, 34, Side::North),
        Edge::new(24, 35, Side::North),
        Edge::new(24, 34, Side::North),
    ];
    game.apply(walls(beside.clone(), true, true)).unwrap();
    let mut built = interior_walls(&game);
    built.sort_unstable();
    let mut wanted = beside;
    wanted.sort_unstable();
    assert_eq!(built, wanted);
    // To remove a wall is never refused for the item.
    game.apply(walls(row(35, 24, 24), false, false)).unwrap();
}

#[test]
fn walls_that_close_a_room_get_a_doorway_in_the_middle_of_the_run() {
    let mut game = Game::new();
    game.place("cabinet_retro", 21, 33, 0).unwrap();
    let run = row(35, 21, 26);
    assert_eq!(
        game.apply(walls(run.clone(), true, false)),
        Err(Refusal::Unreachable {
            item: "Retro Cabinet".into()
        }),
        "without a doorway the walls cut the cabinet off"
    );
    let plan = game.arcade.wall_quote(&game.catalog, &run, true, true).unwrap();
    let middle = Edge::new(23, 35, Side::North);
    assert_eq!((plan.edges.clone(), plan.door), (run.clone(), Some(middle)));
    game.apply(walls(run.clone(), true, true)).unwrap();
    assert_eq!(interior_walls(&game), run);
    let doors: Vec<Edge> = run.iter().copied().filter(|edge| game.arcade.plot.has_door(*edge)).collect();
    assert_eq!(doors, [middle]);
    assert!(game.arcade.plot.passable(Tile::new(23, 35), Tile::new(23, 34)));
    assert!(!game.arcade.plot.passable(Tile::new(22, 35), Tile::new(22, 34)));
    // The room behind the walls still takes a machine, because guests can walk in.
    game.place("cabinet_retro", 25, 33, 0).unwrap();
    // One undo takes the walls and the doorway back.
    game.apply(Command::Undo).unwrap();
    game.apply(Command::Undo).unwrap();
    assert!(interior_walls(&game).is_empty());
    assert!(!game.arcade.plot.has_door(middle));
}

#[test]
fn walls_that_close_no_room_get_no_doorway() {
    let mut game = Game::new();
    game.place("cabinet_retro", 21, 33, 0).unwrap();
    let plan = game.arcade.wall_quote(&game.catalog, &row(35, 21, 25), true, true).unwrap();
    assert_eq!(plan.door, None, "guests walk around the end of the wall");
    game.apply(walls(row(35, 21, 25), true, true)).unwrap();
    assert!(row(35, 21, 25).iter().all(|edge| !game.arcade.plot.has_door(*edge)));
    // The last edge closes the room, and it is the only new edge: it becomes the doorway.
    let last = Edge::new(26, 35, Side::North);
    game.apply(walls(vec![last], true, true)).unwrap();
    assert!(game.arcade.plot.is_interior_wall(last) && game.arcade.plot.has_door(last));
}

#[test]
fn the_doorway_moves_from_the_middle_to_the_nearest_edge_that_opens_the_room() {
    let mut game = Game::new();
    game.arcade.level = 10;
    game.place("cabinet_retro", 21, 33, 0).unwrap();
    // A palm stands behind the middle edge, and a palm in front of the next edge.
    game.place("plant_palm", 23, 34, 0).unwrap();
    game.place("plant_palm", 22, 35, 0).unwrap();
    let plan = game.arcade.wall_quote(&game.catalog, &row(35, 21, 26), true, true).unwrap();
    assert_eq!(plan.door, Some(Edge::new(24, 35, Side::North)));
    game.apply(walls(row(35, 21, 26), true, true)).unwrap();
    assert!(game.arcade.plot.has_door(Edge::new(24, 35, Side::North)));
}

#[test]
fn a_run_that_closes_two_rooms_is_refused_when_one_doorway_leaves_a_machine_cut_off() {
    let mut game = Game::new();
    // A wall from the back wall to row 35 parts the back of the room in two.
    let divider = vec![Edge::new(24, 33, Side::West), Edge::new(24, 34, Side::West)];
    game.apply(walls(divider, true, true)).unwrap();
    game.place("cabinet_retro", 21, 33, 0).unwrap();
    let run = row(35, 21, 26);
    // With an empty right half, one doorway to the left half keeps the cabinet in reach.
    let plan = game.arcade.wall_quote(&game.catalog, &run, true, true).unwrap();
    assert_eq!(plan.door, Some(Edge::new(23, 35, Side::North)));
    game.place("cabinet_retro", 26, 33, 0).unwrap();
    let before = game.fingerprint();
    assert_eq!(
        game.apply(walls(run.clone(), true, true)),
        Err(Refusal::Unreachable {
            item: "Retro Cabinet".into()
        })
    );
    assert_eq!(game.fingerprint(), before);
    // Two shorter runs give each half its own doorway.
    game.apply(walls(row(35, 21, 23), true, true)).unwrap();
    game.apply(walls(row(35, 24, 26), true, true)).unwrap();
    let doors: Vec<Edge> = run.into_iter().filter(|edge| game.arcade.plot.has_door(*edge)).collect();
    assert_eq!(doors, [Edge::new(22, 35, Side::North), Edge::new(25, 35, Side::North)]);
}

#[test]
fn removing_a_run_of_walls_takes_their_doorways_with_them() {
    let mut game = Game::new();
    game.place("cabinet_retro", 21, 33, 0).unwrap();
    game.apply(walls(row(35, 21, 26), true, true)).unwrap();
    let middle = Edge::new(23, 35, Side::North);
    assert!(game.arcade.plot.has_door(middle));
    game.apply(walls(row(35, 22, 25), false, true)).unwrap();
    assert_eq!(
        interior_walls(&game),
        [Edge::new(21, 35, Side::North), Edge::new(26, 35, Side::North)]
    );
    assert!(!game.arcade.plot.has_door(middle));
    assert!(game.arcade.plot.passable(Tile::new(23, 35), Tile::new(23, 34)));
}

#[test]
fn placing_a_machine_facing_through_an_interior_wall_is_refused() {
    let mut game = Game::new();
    // A wall on the south side of (22, 34) separates it from its south play tile (22, 35).
    let wall = Edge::new(22, 35, Side::North);
    game.apply(walls(vec![wall], true, true)).unwrap();
    assert_eq!(
        game.place("cabinet_retro", 22, 34, 0),
        Err(Refusal::Unreachable {
            item: "Retro Cabinet".into()
        })
    );
    // Turning the cabinet away from the wall makes its play tile open.
    game.place("cabinet_retro", 22, 34, 2).unwrap();
}

#[test]
fn building_an_interior_wall_across_a_machines_play_side_is_refused() {
    let mut game = Game::new();
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    let wall = Edge::new(22, 35, Side::North);
    assert_eq!(
        game.apply(walls(vec![wall], true, true)),
        Err(Refusal::Unreachable {
            item: "Retro Cabinet".into()
        })
    );
}

#[test]
fn placing_a_multi_tile_item_across_an_interior_wall_is_refused() {
    let mut game = Game::new();
    game.arcade.level = 10;
    game.arcade.cash = 100_000;
    let wall = Edge::new(23, 35, Side::North);
    game.apply(walls(vec![wall], true, true)).unwrap();
    // Skee-Ball is 1x2 at rotation 0: it covers (23, 34) and (23, 35), straddling the wall.
    assert_eq!(game.place("skee_ball", 23, 34, 0), Err(Refusal::Occupied));
}

#[test]
fn a_two_sided_machine_with_one_walled_side_only_uses_the_open_side() {
    let mut game = Game::new();
    game.arcade.level = 10;
    game.arcade.cash = 100_000;
    // Air Hockey is 2x1 at rotation 0 at (22, 35), with play tiles at (21, 35) and (24, 35).
    game.place("air_hockey", 22, 35, 0).unwrap();
    // Walled off on the west side (22, 35, West separates (21, 35) from (22, 35)): still open on the east.
    let west_wall = Edge::new(22, 35, Side::West);
    game.apply(walls(vec![west_wall], true, true)).unwrap();
    let east_wall = Edge::new(24, 35, Side::West);
    // Walled off on both sides leaves no open play tile.
    assert_eq!(
        game.apply(walls(vec![east_wall], true, true)),
        Err(Refusal::Unreachable {
            item: "Air Hockey Table".into()
        })
    );
}

#[test]
fn single_wall_command_refuses_splitting_a_multi_tile_item_and_respects_wall_limit() {
    let mut game = Game::new();
    game.arcade.level = 10;
    game.arcade.cash = 50_000_000;
    game.place("skee_ball", 22, 34, 0).unwrap();
    let split = Edge::new(22, 35, Side::North);
    assert_eq!(
        game.apply(Command::SetInteriorWall {
            edge: split,
            present: true,
        }),
        Err(Refusal::Occupied)
    );
    // Expand the whole plot so we can hit MAX_INTERIOR_WALLS cleanly.
    game.apply(Command::ExpandFloor {
        from: Tile::new(0, 0),
        to: Tile::new(47, 47),
        style: Arcade::START_FLOOR.into(),
    })
    .unwrap();
    let limit = arcade_empire_logic::build::MAX_INTERIOR_WALLS as usize;
    let mut placed = 0;
    for y in (2..46).step_by(2) {
        for x in (2..46).step_by(2) {
            if placed >= limit {
                break;
            }
            let edge = Edge::new(x, y, Side::North);
            if game
                .apply(Command::SetInteriorWall {
                    edge,
                    present: true,
                })
                .is_ok()
            {
                placed += 1;
            }
        }
    }
    assert_eq!(placed, limit);
    assert_eq!(
        game.apply(Command::SetInteriorWall {
            edge: Edge::new(45, 45, Side::North),
            present: true,
        }),
        Err(Refusal::TooManyWalls {
            most: arcade_empire_logic::build::MAX_INTERIOR_WALLS,
        })
    );
}

#[test]
fn interior_door_refuses_an_item_on_either_side_and_respects_door_limit() {
    let mut game = Game::new();
    game.arcade.level = 10;
    game.arcade.cash = 50_000_000;
    let wall = Edge::new(23, 35, Side::North);
    game.apply(Command::SetInteriorWall {
        edge: wall,
        present: true,
    })
    .unwrap();
    // Place a plant on the far side (23, 34): opening an interior doorway on wall must refuse.
    game.place("plant_palm", 23, 34, 0).unwrap();
    assert_eq!(
        game.apply(Command::SetDoor {
            edge: wall,
            open: true,
        }),
        Err(Refusal::Occupied)
    );
    // Expanding floor gives enough exterior walls to test MAX_DOORS cleanly.
    game.apply(Command::ExpandFloor {
        from: Tile::new(0, 0),
        to: Tile::new(47, 47),
        style: Arcade::START_FLOOR.into(),
    })
    .unwrap();
    let limit = arcade_empire_logic::build::MAX_DOORS as usize;
    for x in 1..47 {
        if game.arcade.plot.door_count() >= limit {
            break;
        }
        let _ = game.apply(Command::SetDoor {
            edge: Edge::new(x, 0, Side::North),
            open: true,
        });
    }
    assert_eq!(game.arcade.plot.door_count(), limit);
    assert_eq!(
        game.apply(Command::SetDoor {
            edge: Edge::new(0, 10, Side::West),
            open: true,
        }),
        Err(Refusal::TooManyDoors {
            most: arcade_empire_logic::build::MAX_DOORS,
        })
    );
}

#[test]
fn a_player_who_spent_too_much_on_land_can_borrow_one_retro_without_a_cash_loop() {
    let mut game = Game::new();
    game.apply(Command::BuyLandRect {
        from: Tile::new(18, 33),
        to: Tile::new(18, 36),
    })
    .unwrap();
    let cash = game.arcade.cash;
    assert!(cash < game.price("cabinet_retro"));

    assert_eq!(
        game.place("cabinet_retro", 15, 27, 0),
        Err(Refusal::NoFloor)
    );
    assert!(!game.arcade.loaner);
    game.place("cabinet_retro", 22, 34, 0).unwrap();
    assert_eq!(game.arcade.cash, cash);
    assert!(game.arcade.loaner);
    game.apply(Command::Undo).unwrap();
    assert!(!game.arcade.loaner);
    assert_eq!(game.arcade.cash, cash);

    game.place("cabinet_retro", 22, 34, 0).unwrap();
    let loaner = game.arcade.objects.last_id();
    assert_eq!(
        game.place("cabinet_retro", 23, 34, 0),
        Err(Refusal::CannotAfford { price: 236 })
    );
    game.apply(Command::Sell { id: loaner }).unwrap();
    assert_eq!(game.arcade.cash, cash);
    assert!(!game.arcade.loaner);
    game.apply(Command::Undo).unwrap();
    assert!(game.arcade.is_loaner(loaner));
    assert_eq!(game.arcade.cash, cash);

    game.arcade.cash = 500;
    game.place("cabinet_retro", 23, 34, 0).unwrap();
    assert_eq!(game.arcade.cash, 264);
    let paid = game.arcade.objects.last_id();
    let refund = |game: &Game, id| game.arcade.sell_value(&game.catalog, &game.tuning, id);
    assert_eq!((refund(&game, loaner), refund(&game, paid)), (0, 100));
    game.apply(Command::Sell { id: paid }).unwrap();
    assert!(game.arcade.is_loaner(loaner));
    game.apply(Command::Undo).unwrap();
    game.apply(Command::Sell { id: loaner }).unwrap();
    assert!(!game.arcade.loaner);
    assert_eq!(refund(&game, paid), 100);
    game.apply(Command::Undo).unwrap();
    game.arcade
        .manage(
            &game.catalog,
            &game.tuning,
            &common::perks(),
            arcade_empire_logic::manage::Order::UpgradeMachine { id: loaner },
        )
        .unwrap();
    assert_eq!(game.arcade.cash, 64);
    assert_eq!(
        refund(&game, loaner),
        100,
        "only paid levels have resale value"
    );
}

#[test]
fn free_starter_tiles_exclude_painting_extra_tiles_and_new_land() {
    let mut game = Game::new();
    game.apply(Command::RemoveFloor {
        from: Arcade::START_ROOM.0,
        to: Arcade::START_ROOM.1,
    })
    .unwrap();
    let from = Tile::new(19, 34);
    let to = Tile::new(19, 36);
    let floor = Arcade::START_FLOOR;
    let price = i64::from(game.catalog.floor(floor).unwrap().price);
    let (_, cost) = game
        .arcade
        .floor_quote(&game.catalog, from, to, floor)
        .unwrap();
    assert_eq!(cost, price, "the third tile is charged");
    let quote = game
        .arcade
        .expand_floor_quote(&game.catalog, &game.tuning, Tile::new(18, 34), from, floor)
        .unwrap();
    assert_eq!(quote.floor_cost, price, "the unowned tile is charged");
    assert_eq!(quote.land_cost, game.arcade.land_price(&game.tuning));

    game.arcade.level = 20;
    game.apply(Command::BuildFloor {
        from,
        to: from,
        style: "marble".into(),
    })
    .unwrap();
    let (_, cost) = game
        .arcade
        .floor_quote(&game.catalog, from, from, floor)
        .unwrap();
    assert_eq!(cost, price, "painting over another style is charged");
    let (_, cost) = game
        .arcade
        .floor_quote(&game.catalog, from.offset(0, 1), to, floor)
        .unwrap();
    assert_eq!(cost, price, "only one more tile is free");
}
