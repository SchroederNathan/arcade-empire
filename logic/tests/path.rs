use arcade_empire_logic::grid::{Edge, Tile};
use arcade_empire_logic::path::Ground;
use arcade_empire_logic::plot::Plot;

fn open(width: i32, height: i32) -> Ground<impl Fn(Tile, Tile) -> Option<u32>> {
    Ground {
        width,
        height,
        step: |_, _| Some(0),
    }
}

fn assert_walkable(path: &[Tile], start: Tile) {
    let mut at = start;
    for step in path {
        assert!(
            Edge::between(at, *step).is_some(),
            "{at:?} -> {step:?} is not one step"
        );
        at = *step;
    }
}

#[test]
fn a_path_on_open_ground_takes_the_fewest_steps_and_ends_at_the_goal() {
    let ground = open(8, 8);
    let (start, goal) = (Tile::new(1, 1), Tile::new(5, 4));
    let path = ground.path(start, goal).unwrap();
    assert_eq!(path.len(), 7);
    assert_eq!(path.last(), Some(&goal));
    assert_walkable(&path, start);
}

#[test]
fn a_path_to_the_start_tile_is_empty() {
    assert_eq!(
        open(4, 4).path(Tile::new(2, 2), Tile::new(2, 2)),
        Some(Vec::new())
    );
}

#[test]
fn a_goal_outside_the_grid_has_no_path() {
    assert_eq!(open(4, 4).path(Tile::new(0, 0), Tile::new(4, 0)), None);
    assert_eq!(open(4, 4).path(Tile::new(-1, 0), Tile::new(1, 0)), None);
}

#[test]
fn a_path_enters_a_room_through_its_door_and_not_through_its_walls() {
    let mut plot = Plot::new(8, 8, "brick");
    for tile in Tile::rectangle(Tile::new(2, 2), Tile::new(4, 4)) {
        plot.set_floor(tile, Some("checker"));
    }
    let (inside, outside) = (Tile::new(4, 3), Tile::new(5, 3));
    let door = Edge::between(inside, outside).unwrap();
    plot.set_door(door, true);
    let ground = Ground {
        width: 8,
        height: 8,
        step: |from, to| plot.passable(from, to).then_some(0),
    };
    let start = Tile::new(0, 3);
    let path = ground.path(start, Tile::new(2, 3)).unwrap();
    assert_walkable(&path, start);
    let enters = path.iter().position(|tile| *tile == inside).unwrap();
    assert_eq!(path[enters - 1], outside);
    assert!(path.len() > 2, "the walker must go around to the door");
}

#[test]
fn a_sealed_room_has_no_path_in_and_is_not_reachable() {
    let mut plot = Plot::new(8, 8, "brick");
    for tile in Tile::rectangle(Tile::new(2, 2), Tile::new(4, 4)) {
        plot.set_floor(tile, Some("checker"));
    }
    let ground = Ground {
        width: 8,
        height: 8,
        step: |from, to| plot.passable(from, to).then_some(0),
    };
    assert_eq!(ground.path(Tile::new(0, 0), Tile::new(3, 3)), None);
    let reach = ground.reachable([Tile::new(0, 0)]);
    assert!(reach.contains(Tile::new(7, 7)));
    assert!(!reach.contains(Tile::new(3, 3)));
    assert!(!reach.contains(Tile::new(9, 9)));
    assert_eq!(reach.count(), 64 - 9);
}

#[test]
fn a_path_avoids_a_penalised_tile_when_another_path_is_as_short() {
    let crowded = Tile::new(1, 0);
    let ground = Ground {
        width: 3,
        height: 2,
        step: |_, to| Some(if to == crowded { 30 } else { 0 }),
    };
    let path = ground.path(Tile::new(0, 0), Tile::new(2, 1)).unwrap();
    assert_eq!(path.len(), 3);
    assert!(!path.contains(&crowded));
}

#[test]
fn a_path_crosses_a_penalised_tile_when_the_way_around_costs_more() {
    let crowded = Tile::new(1, 0);
    let ground = Ground {
        width: 3,
        height: 1,
        step: |_, to| Some(if to == crowded { 30 } else { 0 }),
    };
    assert_eq!(
        ground.path(Tile::new(0, 0), Tile::new(2, 0)),
        Some(vec![crowded, Tile::new(2, 0)])
    );
}

#[test]
fn the_same_question_gets_the_same_path() {
    let ground = open(12, 12);
    let first = ground.path(Tile::new(0, 0), Tile::new(9, 7));
    for _ in 0..5 {
        assert_eq!(ground.path(Tile::new(0, 0), Tile::new(9, 7)), first);
    }
}
