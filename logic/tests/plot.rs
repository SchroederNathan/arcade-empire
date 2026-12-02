use arcade_empire_logic::grid::{Edge, Side, Tile};
use arcade_empire_logic::plot::{Plot, Wall};

/// A 6 by 6 plot with a 2 by 2 room at (2, 2).
fn room() -> Plot {
    let mut plot = Plot::new(6, 6, "brick");
    for tile in Tile::rectangle(Tile::new(2, 2), Tile::new(3, 3)) {
        plot.set_floor(tile, Some("checker"));
    }
    plot
}

#[test]
fn a_new_plot_has_no_owned_land_floor_or_walls() {
    let plot = Plot::new(4, 3, "brick");
    assert_eq!((plot.width(), plot.height()), (4, 3));
    assert_eq!(plot.tiles().count(), 12);
    assert_eq!((plot.owned_count(), plot.floor_count()), (0, 0));
    assert!(plot.walls().is_empty());
}

#[test]
fn owning_a_tile_outside_the_plot_changes_nothing() {
    let mut plot = Plot::new(4, 4, "brick");
    plot.own(Tile::new(1, 1));
    plot.own(Tile::new(9, 9));
    plot.own(Tile::new(-1, 0));
    assert_eq!(plot.owned_count(), 1);
    assert!(plot.is_owned(Tile::new(1, 1)));
    assert!(!plot.is_owned(Tile::new(9, 9)));
}

#[test]
fn a_room_gets_an_exterior_wall_on_every_outside_edge() {
    let plot = room();
    let walls = plot.walls();
    assert_eq!(walls.len(), 8);
    assert!(walls
        .iter()
        .all(|(_, wall, door)| *wall == Wall::Exterior && !door));
    assert_eq!(
        plot.wall(Edge::new(2, 2, Side::North)),
        Some(Wall::Exterior)
    );
    assert_eq!(plot.wall(Edge::new(4, 3, Side::West)), Some(Wall::Exterior));
    assert_eq!(plot.wall(Edge::new(3, 3, Side::North)), None);
}

#[test]
fn a_room_at_the_plot_border_has_a_wall_on_the_border() {
    let mut plot = Plot::new(2, 2, "brick");
    plot.set_floor(Tile::new(0, 0), Some("checker"));
    plot.set_floor(Tile::new(1, 1), Some("checker"));
    assert_eq!(
        plot.wall(Edge::new(0, 0, Side::North)),
        Some(Wall::Exterior)
    );
    assert_eq!(plot.wall(Edge::new(0, 0, Side::West)), Some(Wall::Exterior));
    assert_eq!(
        plot.wall(Edge::new(1, 2, Side::North)),
        Some(Wall::Exterior)
    );
    assert_eq!(plot.wall(Edge::new(2, 1, Side::West)), Some(Wall::Exterior));
    assert_eq!(plot.walls().len(), 8);
}

#[test]
fn growing_the_floor_moves_the_exterior_wall_outward() {
    let mut plot = room();
    let old = Edge::new(4, 2, Side::West);
    assert_eq!(plot.wall(old), Some(Wall::Exterior));
    plot.set_floor(Tile::new(4, 2), Some("checker"));
    assert_eq!(plot.wall(old), None);
    assert_eq!(plot.wall(Edge::new(5, 2, Side::West)), Some(Wall::Exterior));
}

#[test]
fn walls_block_steps_and_doors_open_them() {
    let mut plot = room();
    let (inside, outside) = (Tile::new(2, 3), Tile::new(2, 4));
    assert!(plot.passable(Tile::new(2, 2), Tile::new(3, 2)));
    assert!(plot.passable(Tile::new(0, 0), Tile::new(0, 1)));
    assert!(!plot.passable(inside, outside));
    assert!(!plot.passable(outside, inside));
    let door = Edge::between(inside, outside).unwrap();
    assert!(plot.set_door(door, true));
    assert!(plot.passable(inside, outside) && plot.passable(outside, inside));
    assert_eq!(plot.entrances().collect::<Vec<_>>(), [door]);
    assert!(plot.set_door(door, false));
    assert!(!plot.passable(inside, outside));
}

#[test]
fn a_step_is_refused_between_tiles_that_do_not_touch_or_leave_the_plot() {
    let plot = room();
    assert!(!plot.passable(Tile::new(0, 0), Tile::new(1, 1)));
    assert!(!plot.passable(Tile::new(0, 0), Tile::new(-1, 0)));
    assert!(!plot.passable(Tile::new(5, 5), Tile::new(5, 6)));
}

#[test]
fn a_door_needs_a_wall() {
    let mut plot = room();
    assert!(!plot.set_door(Edge::new(3, 3, Side::North), true));
    assert!(!plot.set_door(Edge::new(0, 1, Side::North), true));
    assert_eq!(plot.entrances().count(), 0);
}

#[test]
fn an_interior_wall_divides_a_room_and_needs_floor_on_both_sides() {
    let mut plot = room();
    let divider = Edge::new(3, 2, Side::West);
    assert!(plot.set_interior_wall(divider, true));
    assert_eq!(plot.wall(divider), Some(Wall::Interior));
    assert!(!plot.passable(Tile::new(2, 2), Tile::new(3, 2)));
    assert!(plot.set_door(divider, true));
    assert!(plot.passable(Tile::new(2, 2), Tile::new(3, 2)));
    assert_eq!(plot.entrances().count(), 0);
    assert!(!plot.set_interior_wall(Edge::new(2, 2, Side::North), true));
    assert!(!plot.set_interior_wall(Edge::new(0, 1, Side::North), true));
}

#[test]
fn removing_floor_drops_the_interior_walls_and_doors_that_depended_on_it() {
    let mut plot = room();
    let divider = Edge::new(3, 2, Side::West);
    plot.set_interior_wall(divider, true);
    plot.set_door(divider, true);
    let entrance = Edge::new(2, 4, Side::North);
    plot.set_door(entrance, true);

    plot.set_floor(Tile::new(3, 2), None);
    assert_eq!(plot.wall(divider), Some(Wall::Exterior));
    assert!(plot.has_door(divider));

    plot.set_floor(Tile::new(2, 2), None);
    assert_eq!(plot.wall(divider), None);
    assert!(!plot.has_door(divider));
    assert!(plot.has_door(entrance));

    plot.set_floor(Tile::new(2, 2), Some("checker"));
    plot.set_floor(Tile::new(3, 2), Some("checker"));
    assert_eq!(plot.wall(divider), None);
}

#[test]
fn a_door_closes_when_floor_is_built_on_both_sides_of_its_wall() {
    let mut plot = room();
    let entrance = Edge::new(2, 4, Side::North);
    plot.set_door(entrance, true);
    plot.set_floor(Tile::new(2, 4), Some("checker"));
    assert!(!plot.has_door(entrance));
    assert_eq!(plot.entrances().count(), 0);
}

#[test]
fn two_plots_with_the_same_floor_are_equal_whatever_the_order_of_the_styles() {
    let mut first = Plot::new(4, 4, "brick");
    first.set_floor(Tile::new(0, 0), Some("checker"));
    first.set_floor(Tile::new(1, 0), Some("carpet"));
    let mut second = Plot::new(4, 4, "brick");
    second.set_floor(Tile::new(1, 0), Some("carpet"));
    second.set_floor(Tile::new(0, 0), Some("neon"));
    second.set_floor(Tile::new(0, 0), Some("checker"));
    assert_eq!(first, second);
    second.set_floor(Tile::new(1, 0), Some("checker"));
    assert_ne!(first, second);
    assert_eq!(second.floor(Tile::new(1, 0)), Some("checker"));
}

#[test]
fn the_floor_census_counts_the_tiles_of_each_style_that_is_laid() {
    let mut plot = room();
    plot.set_floor(Tile::new(2, 2), Some("carpet"));
    plot.set_floor(Tile::new(4, 4), Some("neon"));
    plot.set_floor(Tile::new(4, 4), None);
    let mut census = plot.floor_census();
    census.sort_unstable();
    assert_eq!(census, [("carpet", 1), ("checker", 3)]);
    assert_eq!(plot.floor_count(), 4);
    let tiles: Vec<Tile> = plot.floor_tiles().collect();
    assert_eq!(
        tiles,
        [Tile::new(2, 2), Tile::new(3, 2), Tile::new(2, 3), Tile::new(3, 3)]
    );
}

#[test]
fn a_tile_without_a_style_name_has_no_floor() {
    let mut plot = room();
    plot.set_floor(Tile::new(2, 2), Some(""));
    assert!(!plot.has_floor(Tile::new(2, 2)));
    assert_eq!(plot.floor(Tile::new(2, 2)), None);
}
