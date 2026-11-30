use arcade_empire_logic::iso::{depth, to_floor, to_world, TILE_HEIGHT, TILE_WIDTH};
use exact_game::Vec2;

#[test]
fn a_tile_is_a_64_by_32_diamond() {
    assert_eq!(to_world(0.0, 0.0), Vec2::ZERO);
    assert_eq!(to_world(1.0, 0.0), Vec2::new(32.0, -16.0));
    assert_eq!(to_world(0.0, 1.0), Vec2::new(-32.0, -16.0));
    assert_eq!(to_world(1.0, 1.0), Vec2::new(0.0, -32.0));
    assert_eq!(to_world(1.0, 0.0).x - to_world(0.0, 1.0).x, TILE_WIDTH);
    assert_eq!(to_world(0.0, 0.0).y - to_world(1.0, 1.0).y, TILE_HEIGHT);
}

#[test]
fn a_world_position_maps_back_to_its_floor_point() {
    for (x, y) in [(0.0, 0.0), (3.25, 7.5), (-2.0, 11.0), (23.99, 0.01)] {
        let (fx, fy) = to_floor(to_world(x, y));
        assert!(
            (fx - x).abs() < 1e-4 && (fy - y).abs() < 1e-4,
            "{x},{y} -> {fx},{fy}"
        );
    }
}

#[test]
fn the_centre_of_a_tile_is_inside_that_tile() {
    let centre = (to_world(4.0, 9.0) + to_world(5.0, 10.0)) / 2.0;
    let (x, y) = to_floor(centre);
    assert_eq!((x.floor(), y.floor()), (4.0, 9.0));
}

#[test]
fn a_point_lower_on_the_screen_is_nearer_to_the_viewer() {
    assert!(depth(2.0, 3.0) > depth(2.0, 2.0));
    assert!(depth(3.0, 2.0) > depth(2.0, 2.0));
    assert!(to_world(2.0, 3.0).y < to_world(2.0, 2.0).y);
    assert!(to_world(3.0, 2.0).y < to_world(2.0, 2.0).y);
}
