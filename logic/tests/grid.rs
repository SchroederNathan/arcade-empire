use arcade_empire_logic::grid::{Edge, Footprint, Rotation, Side, Tile};

#[test]
fn four_quarter_turns_return_to_the_start() {
    let mut rotation = Rotation::new(0);
    let mut facings = Vec::new();
    for _ in 0..4 {
        facings.push(rotation.facing());
        rotation = rotation.turned();
    }
    assert_eq!(rotation, Rotation::new(0));
    assert_eq!(facings, [(0, 1), (-1, 0), (0, -1), (1, 0)]);
    assert_eq!(Rotation::new(6), Rotation::new(2));
}

#[test]
fn an_odd_rotation_swaps_the_width_and_depth_of_a_footprint() {
    let lane = Footprint::new(1, 2);
    assert_eq!(lane.rotated(Rotation::new(0)), Footprint::new(1, 2));
    assert_eq!(lane.rotated(Rotation::new(1)), Footprint::new(2, 1));
    assert_eq!(lane.rotated(Rotation::new(2)), Footprint::new(1, 2));
    assert_eq!(lane.rotated(Rotation::new(3)), Footprint::new(2, 1));
}

#[test]
fn a_footprint_covers_width_times_depth_tiles_from_its_north_corner() {
    let at = Tile::new(5, 7);
    let covered: Vec<Tile> = Footprint::new(1, 2).tiles(at, Rotation::new(0)).collect();
    assert_eq!(covered, [Tile::new(5, 7), Tile::new(5, 8)]);
    let turned: Vec<Tile> = Footprint::new(1, 2).tiles(at, Rotation::new(1)).collect();
    assert_eq!(turned, [Tile::new(5, 7), Tile::new(6, 7)]);
}

#[test]
fn the_tile_in_front_of_an_item_follows_its_rotation() {
    let cabinet = Footprint::new(1, 1);
    for turns in 0..4 {
        let rotation = Rotation::new(turns);
        assert_eq!(cabinet.rotate_offset((0, 1), rotation), rotation.facing());
    }
}

#[test]
fn a_rotated_offset_inside_a_footprint_stays_inside_the_rotated_footprint() {
    let lane = Footprint::new(1, 3);
    for turns in 0..4 {
        let rotation = Rotation::new(turns);
        let turned = lane.rotated(rotation);
        let mut cells: Vec<(i32, i32)> = (0..3)
            .map(|j| lane.rotate_offset((0, j), rotation))
            .collect();
        cells.sort();
        let mut expected: Vec<(i32, i32)> = (0..turned.depth)
            .flat_map(|j| (0..turned.width).map(move |i| (i, j)))
            .collect();
        expected.sort();
        assert_eq!(cells, expected, "rotation {turns}");
    }
}

#[test]
fn the_front_of_a_lane_stays_at_the_same_end_through_a_full_turn() {
    let lane = Footprint::new(1, 2);
    let fronts: Vec<(i32, i32)> = (0..4)
        .map(|turns| lane.rotate_offset((0, 2), Rotation::new(turns)))
        .collect();
    assert_eq!(fronts, [(0, 2), (-1, 0), (0, -1), (2, 0)]);
}

#[test]
fn two_adjacent_tiles_share_one_edge_with_one_name() {
    let (a, b) = (Tile::new(3, 4), Tile::new(3, 5));
    let edge = Edge::between(a, b).unwrap();
    assert_eq!(edge, Edge::new(3, 5, Side::North));
    assert_eq!(Edge::between(b, a), Some(edge));
    assert_eq!((edge.far(), edge.near()), (a, b));
    let west = Edge::between(Tile::new(3, 4), Tile::new(2, 4)).unwrap();
    assert_eq!(west, Edge::new(3, 4, Side::West));
    assert_eq!(
        (west.far(), west.near()),
        (Tile::new(2, 4), Tile::new(3, 4))
    );
}

#[test]
fn tiles_that_do_not_touch_share_no_edge() {
    assert_eq!(Edge::between(Tile::new(0, 0), Tile::new(1, 1)), None);
    assert_eq!(Edge::between(Tile::new(0, 0), Tile::new(0, 2)), None);
    assert_eq!(Edge::between(Tile::new(0, 0), Tile::new(0, 0)), None);
}

#[test]
fn a_rectangle_lists_every_tile_between_two_corners_in_either_order() {
    let forward: Vec<Tile> = Tile::rectangle(Tile::new(1, 1), Tile::new(2, 3)).collect();
    let backward: Vec<Tile> = Tile::rectangle(Tile::new(2, 3), Tile::new(1, 1)).collect();
    assert_eq!(forward.len(), 6);
    assert_eq!(forward, backward);
    assert_eq!(forward[0], Tile::new(1, 1));
    assert_eq!(forward[5], Tile::new(2, 3));
}
