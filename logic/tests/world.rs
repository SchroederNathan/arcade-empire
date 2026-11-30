mod common;

use arcade_empire_logic::iso;
use common::{camera, drag, drawn, pointer, start, start_at, tap, PHONE};
use exact_game::{Camera, PointerPhase, Projection, Vec2, Vec3};

fn view_height(game: &exact_game::Sim<arcade_empire_logic::ArcadeEmpire>) -> f32 {
    match game.world().require::<Camera>("camera").projection {
        Projection::Orthographic { height, .. } => height,
        Projection::Perspective => panic!("the camera must be orthographic"),
    }
}

#[test]
fn a_new_game_draws_a_6_by_6_room_on_10_by_10_owned_land_in_a_24_by_24_plot() {
    let game = start();
    assert_eq!(drawn(&game, "floors/checker_purple").len(), 36);
    assert_eq!(drawn(&game, "ground/lot").len(), 100 - 36);
    assert_eq!(drawn(&game, "ground/grass").len(), 24 * 24 - 100);
}

#[test]
fn a_floor_tile_is_drawn_with_its_south_corner_where_the_projection_puts_it() {
    let game = start();
    let floor = drawn(&game, "floors/checker_purple");
    let south_of_9_9 = iso::to_world(10.0, 10.0);
    assert!(floor.iter().any(|at| at.truncate() == south_of_9_9));
    let lowest = floor.iter().map(|at| at.y).fold(f32::INFINITY, f32::min);
    assert_eq!(lowest, iso::to_world(15.0, 15.0).y);
}

#[test]
fn the_room_has_full_walls_at_the_back_curbs_at_the_front_and_one_gate() {
    let game = start();
    assert_eq!(drawn(&game, "walls/brick/back_n").len(), 6);
    assert_eq!(drawn(&game, "walls/brick/back_w").len(), 6);
    assert_eq!(drawn(&game, "walls/brick/curb_e").len(), 6);
    assert_eq!(drawn(&game, "walls/brick/curb_s").len(), 5);
    let gate = drawn(&game, "walls/brick/gate_s");
    assert_eq!(gate.len(), 1);
    assert_eq!(gate[0].truncate(), iso::to_world(13.0, 15.0));
}

#[test]
fn a_wall_is_drawn_in_front_of_the_floor_and_a_nearer_wall_in_front_of_a_farther_wall() {
    let game = start();
    let floor_z = drawn(&game, "floors/checker_purple")[0].z;
    let back = drawn(&game, "walls/brick/back_n");
    let curbs = drawn(&game, "walls/brick/curb_s");
    assert!(back.iter().chain(&curbs).all(|wall| wall.z > floor_z));
    let nearest_back = back.iter().map(|at| at.z).fold(f32::MIN, f32::max);
    let farthest_curb = curbs.iter().map(|at| at.z).fold(f32::MAX, f32::min);
    assert!(farthest_curb > nearest_back);
    assert!(camera(&game).z > farthest_curb);
}

#[test]
fn the_camera_starts_over_the_middle_of_the_room() {
    let game = start();
    assert_eq!(camera(&game).truncate(), iso::to_world(12.0, 12.0));
}

#[test]
fn a_phone_starts_at_zoom_1_and_a_desktop_window_starts_closer() {
    assert_eq!(view_height(&start()), PHONE.y);
    let desktop = start_at(Vec2::new(1280.0, 800.0));
    assert_eq!(view_height(&desktop), 800.0 / 2.5);
}

#[test]
fn a_steady_drag_moves_the_floor_with_the_pointer_and_stops_when_held() {
    let mut game = start();
    let before = camera(&game);
    pointer(&mut game, 1, PointerPhase::Down, (200.0, 400.0));
    game.run(20.0);
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        let at = (200.0 + 60.0 * t, 400.0 - 50.0 * t);
        pointer(&mut game, 1, PointerPhase::Move, at);
        game.run(20.0);
    }
    game.run(200.0);
    pointer(&mut game, 1, PointerPhase::Up, (260.0, 350.0));
    game.run(20.0);
    assert_eq!(camera(&game), before + Vec3::new(-60.0, -50.0, 0.0));
}

#[test]
fn a_fast_flick_glides_and_a_touch_stops_it() {
    let mut game = start();
    let before = camera(&game);
    drag(&mut game, (200.0, 400.0), (260.0, 350.0));
    let at_lift = camera(&game);
    game.run(120.0);
    let after_glide = camera(&game);
    assert!(
        after_glide.x < at_lift.x - 10.0 && at_lift.x <= before.x - 60.0,
        "expected glide past lift: before={before:?} at_lift={at_lift:?} after={after_glide:?}"
    );
    pointer(&mut game, 2, PointerPhase::Down, (200.0, 400.0));
    game.run(20.0);
    let stopped = camera(&game);
    game.run(80.0);
    assert_eq!(camera(&game), stopped);
}

#[test]
fn a_tap_does_not_move_the_camera() {
    let mut game = start();
    let before = camera(&game);
    tap(&mut game, (200.0, 400.0));
    assert_eq!(camera(&game), before);
}

#[test]
fn two_contacts_that_move_apart_zoom_in() {
    let mut game = start();
    let before = view_height(&game);
    pointer(&mut game, 1, PointerPhase::Down, (150.0, 400.0));
    pointer(&mut game, 2, PointerPhase::Down, (250.0, 400.0));
    game.run(20.0);
    pointer(&mut game, 1, PointerPhase::Move, (100.0, 400.0));
    pointer(&mut game, 2, PointerPhase::Move, (300.0, 400.0));
    game.run(20.0);
    assert_eq!(view_height(&game), before / 2.0);
    pointer(&mut game, 1, PointerPhase::Up, (100.0, 400.0));
    pointer(&mut game, 2, PointerPhase::Up, (300.0, 400.0));
    game.run(20.0);
    assert_eq!(view_height(&game), before / 2.0);
}

#[test]
fn the_camera_cannot_leave_the_plot() {
    let mut game = start();
    for _ in 0..12 {
        drag(&mut game, (40.0, 100.0), (380.0, 800.0));
    }
    let at = camera(&game);
    assert_eq!(at.x, iso::to_world(0.0, 24.0).x);
    assert_eq!(at.y, 0.0);
}
