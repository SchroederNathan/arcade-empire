use arcade_empire_logic::grid::Tile;
use arcade_empire_logic::iso;
use arcade_empire_logic::view::{PanMotion, View};
use exact_game::Vec2;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);

fn near(a: Vec2, b: Vec2) -> bool {
    a.distance(b) < 1e-3
}

#[test]
fn the_screen_centre_shows_the_view_centre() {
    let view = View {
        centre: Vec2::new(40., -200.),
        zoom: 2.0,
    };
    assert!(near(view.to_world(PHONE, PHONE / 2.0), view.centre));
    assert!(near(view.to_screen(PHONE, view.centre), PHONE / 2.0));
}

#[test]
fn a_point_right_and_down_on_the_screen_is_right_and_lower_in_the_world() {
    let view = View {
        centre: Vec2::ZERO,
        zoom: 2.0,
    };
    let world = view.to_world(PHONE, PHONE / 2.0 + Vec2::new(20., 10.));
    assert!(near(world, Vec2::new(10., -5.)));
    assert!(near(
        view.to_screen(PHONE, world),
        PHONE / 2.0 + Vec2::new(20., 10.)
    ));
}

#[test]
fn a_pan_keeps_the_grabbed_world_point_under_the_pointer() {
    let mut view = View {
        centre: Vec2::new(12., -340.),
        zoom: 1.5,
    };
    let (from, to) = (Vec2::new(100., 300.), Vec2::new(160., 250.));
    let grabbed = view.to_world(PHONE, from);
    view.pan(to - from);
    assert!(near(view.to_world(PHONE, to), grabbed));
}

#[test]
fn a_zoom_keeps_the_world_point_under_the_pointer_and_scales_the_view() {
    let mut view = View {
        centre: Vec2::new(0., -300.),
        zoom: 1.0,
    };
    let pointer = Vec2::new(300., 200.);
    let anchored = view.to_world(PHONE, pointer);
    view.zoom_about(PHONE, pointer, 2.0);
    assert_eq!(view.zoom, 2.0);
    assert!(near(view.to_world(PHONE, pointer), anchored));
    assert_eq!(view.visible_height(PHONE), 422.0);
}

#[test]
fn the_zoom_stops_at_its_limits() {
    let mut view = View::default();
    view.zoom_about(PHONE, PHONE / 2.0, 100.0);
    assert_eq!(view.zoom, View::MAX_ZOOM);
    view.zoom_about(PHONE, PHONE / 2.0, 0.0001);
    assert_eq!(view.zoom, View::MIN_ZOOM);
    assert_eq!(
        (View::MIN_ZOOM, View::MAX_ZOOM),
        (0.25, 4.0),
        "the far zoom shows a large part of the 48 by 48 plot"
    );
}

#[test]
fn the_centre_stays_inside_its_limits() {
    let mut view = View::default();
    view.pan(Vec2::new(-100_000., 100_000.));
    view.clamp_centre(Vec2::new(-500., -800.), Vec2::new(500., 0.));
    assert_eq!(view.centre, Vec2::new(500., 0.));
}

#[test]
fn the_tile_under_a_screen_point_is_the_tile_drawn_there() {
    let view = View {
        centre: iso::to_world(6.5, 3.5),
        zoom: 3.0,
    };
    assert_eq!(view.tile_at(PHONE, PHONE / 2.0), Tile::new(6, 3));
    let east_neighbour = view.to_screen(PHONE, iso::to_world(7.5, 3.5));
    assert_eq!(view.tile_at(PHONE, east_neighbour), Tile::new(7, 3));
    assert!(near(east_neighbour - PHONE / 2.0, Vec2::new(96., 48.)));
}

#[test]
fn a_fast_flick_glides_and_decelerates_to_rest_while_holding_cancels_inertia() {
    let mut view = View::default();
    let mut motion = PanMotion::default();
    for _ in 0..4 {
        motion.feed(Vec2::new(18., 0.), 1.0 / 60.0);
    }
    motion.release();
    assert!(motion.velocity.x > 500.0);
    let mut moving = true;
    for _ in 0..120 {
        moving = motion.step(
            &mut view,
            PHONE,
            Vec2::new(-1000., -1000.),
            Vec2::new(1000., 1000.),
            1.0 / 60.0,
        );
    }
    assert!(!moving);
    assert!(view.centre.x < -80.0);

    let mut held = PanMotion::default();
    held.feed(Vec2::new(18., 0.), 1.0 / 60.0);
    for _ in 0..15 {
        held.hold(1.0 / 60.0);
    }
    held.release();
    assert_eq!(held.velocity, Vec2::ZERO);
}
