use arcade_empire_logic::atlas::Atlas;
use arcade_empire_logic::catalog::{Behavior, Catalog, CATEGORIES};
use arcade_empire_logic::grid::{Rotation, Tile};

fn atlas() -> Atlas {
    exact_game::json::from_str(include_str!("../../atlas.json")).unwrap()
}

fn catalog() -> Catalog {
    exact_game::json::from_str(include_str!("../../items.json")).unwrap()
}

#[test]
fn the_committed_catalogue_has_no_problems() {
    assert_eq!(catalog().problems(&atlas()), Vec::<String>::new());
}

#[test]
fn every_shop_category_has_an_item_a_new_player_can_buy() {
    let catalog = catalog();
    for category in CATEGORIES {
        assert!(
            catalog
                .items
                .iter()
                .any(|item| item.category == category && item.unlock_level == 1),
            "no level 1 item in {category}"
        );
    }
    assert!(catalog.floors.iter().any(|floor| floor.unlock_level == 1));
    assert!(catalog
        .walls
        .iter()
        .any(|wall| wall.unlock_level == 1 && wall.price == 0));
}

#[test]
fn the_first_milestone_has_five_arcade_machines_by_level_3() {
    let early = catalog()
        .items
        .iter()
        .filter(|item| item.category == "arcade" && item.unlock_level <= 3)
        .count();
    assert!(early >= 4, "{early} arcade machines by level 3");
    let arcade = catalog()
        .items
        .iter()
        .filter(|item| item.category == "arcade")
        .count();
    assert!(arcade >= 5);
}

#[test]
fn a_broken_row_is_reported_with_its_id_and_reason() {
    let atlas = atlas();
    let mut catalog = catalog();
    let report = |catalog: &Catalog| catalog.problems(&atlas).join("\n");

    catalog.items[0].behavior = "teleporter".into();
    assert!(report(&catalog).contains("cabinet_retro: unknown behavior `teleporter`"));

    let mut catalog = self::catalog();
    catalog.items[0].sprite = "machines/missing".into();
    assert!(report(&catalog)
        .contains("cabinet_retro: the atlas has no frame machines/missing/idle.0.0"));

    let mut catalog = self::catalog();
    catalog.items[0].footprint = [2, 1];
    assert!(report(&catalog).contains("a 2 by 1 footprint needs 96"));

    let mut catalog = self::catalog();
    catalog.items[0].interaction_offsets = vec![[0, 0]];
    assert!(report(&catalog).contains("an interaction tile lies inside the footprint"));

    let mut catalog = self::catalog();
    catalog.items[0].capacity = 3;
    assert!(report(&catalog).contains("the capacity must equal the number of interaction tiles"));

    let mut catalog = self::catalog();
    let copy = catalog.items[0].clone();
    catalog.items.push(copy);
    assert!(report(&catalog).contains("cabinet_retro: two items share this id"));

    let mut catalog = self::catalog();
    catalog.floors[0].sprite = "floors/missing".into();
    catalog.walls[0].sprite = "walls/missing".into();
    let problems = report(&catalog);
    assert!(problems.contains("the atlas has no sprite floors/missing"));
    assert!(problems.contains("the atlas has no sprite walls/missing/back_n"));
}

#[test]
fn an_item_is_found_by_id_with_its_behaviour() {
    let catalog = catalog();
    let claw = catalog.item("claw_plush").unwrap();
    assert_eq!(claw.behavior(), Some(Behavior::TimedAttraction));
    assert_eq!(
        catalog.item("plant_palm").unwrap().behavior(),
        Some(Behavior::Decoration)
    );
    assert_eq!(
        catalog.item("bench").unwrap().behavior(),
        Some(Behavior::Seating)
    );
    assert!(catalog.item("nope").is_none());
    assert!(catalog.floor("marble").is_some() && catalog.wall("neon").is_some());
}

#[test]
fn customers_stand_in_front_of_a_cabinet_whichever_way_it_faces() {
    let catalog = catalog();
    let cabinet = catalog.item("cabinet_retro").unwrap();
    let at = Tile::new(10, 10);
    assert_eq!(
        cabinet.interaction_tiles(at, Rotation::new(0)),
        [Tile::new(10, 11)]
    );
    assert_eq!(
        cabinet.interaction_tiles(at, Rotation::new(1)),
        [Tile::new(9, 10)]
    );
    assert_eq!(
        cabinet.interaction_tiles(at, Rotation::new(2)),
        [Tile::new(10, 9)]
    );
    assert_eq!(
        cabinet.interaction_tiles(at, Rotation::new(3)),
        [Tile::new(11, 10)]
    );
}

#[test]
fn a_two_player_table_has_a_player_tile_at_each_end_after_a_turn() {
    let catalog = catalog();
    let hockey = catalog.item("air_hockey").unwrap();
    let at = Tile::new(5, 5);
    assert_eq!(
        hockey.tiles(at, Rotation::new(0)).collect::<Vec<_>>(),
        [Tile::new(5, 5), Tile::new(6, 5)]
    );
    assert_eq!(
        hockey.interaction_tiles(at, Rotation::new(0)),
        [Tile::new(4, 5), Tile::new(7, 5)]
    );
    assert_eq!(
        hockey.tiles(at, Rotation::new(1)).collect::<Vec<_>>(),
        [Tile::new(5, 5), Tile::new(5, 6)]
    );
    assert_eq!(
        hockey.interaction_tiles(at, Rotation::new(1)),
        [Tile::new(5, 4), Tile::new(5, 7)]
    );
}
