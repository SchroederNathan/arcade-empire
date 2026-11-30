use arcade_empire_logic::gesture::{Contact, Gesture, Lift, Tracking, TAP_SLOP};
use exact_game::Vec2;

fn at(id: u64, origin: (f32, f32), position: (f32, f32)) -> Contact {
    Contact {
        id,
        origin: origin.into(),
        position: position.into(),
    }
}

fn lift(id: u64, origin: (f32, f32), at: (f32, f32)) -> Lift {
    Lift {
        id,
        origin: origin.into(),
        at: at.into(),
        cancelled: false,
    }
}

#[test]
fn a_press_and_lift_in_place_is_a_tap_at_the_lift_position() {
    let mut tracking = Tracking::default();
    assert!(tracking
        .step(&[at(1, (50., 60.), (50., 60.))], &[])
        .is_empty());
    assert!(tracking
        .step(&[at(1, (50., 60.), (53., 61.))], &[])
        .is_empty());
    let gestures = tracking.step(&[], &[lift(1, (50., 60.), (53., 61.))]);
    assert_eq!(
        gestures,
        [Gesture::Tap {
            at: Vec2::new(53., 61.)
        }]
    );
    assert_eq!(tracking, Tracking::Idle);
}

#[test]
fn a_press_and_lift_inside_one_tick_is_a_tap() {
    let mut tracking = Tracking::default();
    let gestures = tracking.step(&[], &[lift(4, (10., 10.), (10., 12.))]);
    assert_eq!(
        gestures,
        [Gesture::Tap {
            at: Vec2::new(10., 12.)
        }]
    );
}

#[test]
fn a_cancelled_press_is_not_a_tap() {
    let mut tracking = Tracking::default();
    tracking.step(&[at(1, (50., 60.), (50., 60.))], &[]);
    let cancelled = Lift {
        cancelled: true,
        ..lift(1, (50., 60.), (50., 60.))
    };
    assert!(tracking.step(&[], &[cancelled]).is_empty());
    assert_eq!(tracking, Tracking::Idle);
    assert!(Tracking::default().step(&[], &[cancelled]).is_empty());
}

#[test]
fn a_press_that_moves_past_the_slop_is_a_drag_and_never_a_tap() {
    let mut tracking = Tracking::default();
    let origin = (100., 100.);
    tracking.step(&[at(1, origin, origin)], &[]);
    let far = (100. + TAP_SLOP + 2., 100.);
    assert_eq!(
        tracking.step(&[at(1, origin, far)], &[]),
        [
            Gesture::DragStart {
                from: origin.into()
            },
            Gesture::Drag {
                from: origin.into(),
                to: far.into(),
                delta: Vec2::new(TAP_SLOP + 2., 0.)
            }
        ]
    );
    assert_eq!(
        tracking.step(&[at(1, origin, (130., 90.))], &[]),
        [Gesture::Drag {
            from: origin.into(),
            to: Vec2::new(130., 90.),
            delta: Vec2::new(130., 90.) - Vec2::from(far)
        }]
    );
    assert!(tracking.step(&[at(1, origin, (130., 90.))], &[]).is_empty());
    assert_eq!(
        tracking.step(&[], &[lift(1, origin, (131., 90.))]),
        [
            Gesture::Drag {
                from: origin.into(),
                to: Vec2::new(131., 90.),
                delta: Vec2::new(1., 0.)
            },
            Gesture::DragEnd {
                from: origin.into(),
                to: Vec2::new(131., 90.)
            }
        ]
    );
}

#[test]
fn a_fast_swipe_that_lifts_before_entering_dragging_is_a_drag_not_a_tap() {
    let mut tracking = Tracking::default();
    let origin = (100., 100.);
    tracking.step(&[at(1, origin, origin)], &[]);
    let end = (140., 100.);
    assert_eq!(
        tracking.step(&[], &[lift(1, origin, end)]),
        [
            Gesture::DragStart {
                from: origin.into()
            },
            Gesture::Drag {
                from: origin.into(),
                to: end.into(),
                delta: Vec2::new(40., 0.)
            },
            Gesture::DragEnd {
                from: origin.into(),
                to: end.into()
            }
        ]
    );
    assert_eq!(tracking, Tracking::Idle);
}

#[test]
fn the_deltas_of_a_drag_add_up_to_its_whole_movement() {
    let mut tracking = Tracking::default();
    let origin = (20., 20.);
    let mut moved = Vec2::ZERO;
    for position in [(20., 20.), (25., 20.), (40., 30.), (40., 80.), (10., 5.)] {
        for gesture in tracking.step(&[at(7, origin, position)], &[]) {
            if let Gesture::Drag { delta, .. } = gesture {
                moved += delta;
            }
        }
    }
    assert_eq!(moved, Vec2::new(-10., -15.));
}

#[test]
fn a_drag_that_returns_to_its_origin_is_still_not_a_tap() {
    let mut tracking = Tracking::default();
    let origin = (20., 20.);
    tracking.step(&[at(1, origin, origin)], &[]);
    tracking.step(&[at(1, origin, (60., 20.))], &[]);
    tracking.step(&[at(1, origin, origin)], &[]);
    let gestures = tracking.step(&[], &[lift(1, origin, origin)]);
    assert!(!gestures.iter().any(|g| matches!(g, Gesture::Tap { .. })));
}

#[test]
fn two_contacts_that_move_apart_pinch_by_the_ratio_of_their_distances() {
    let mut tracking = Tracking::default();
    let (a, b) = ((100., 100.), (200., 100.));
    assert!(tracking.step(&[at(1, a, a), at(2, b, b)], &[]).is_empty());
    let gestures = tracking.step(&[at(1, a, (50., 110.)), at(2, b, (250., 110.))], &[]);
    assert_eq!(
        gestures,
        [Gesture::Pinch {
            centre: Vec2::new(150., 110.),
            scale: 2.0,
            delta: Vec2::new(0., 10.)
        }]
    );
}

#[test]
fn a_second_contact_ends_a_drag_and_the_last_contact_continues_as_a_drag_without_a_tap() {
    let mut tracking = Tracking::default();
    let origin = (100., 100.);
    tracking.step(&[at(1, origin, origin)], &[]);
    tracking.step(&[at(1, origin, (140., 100.))], &[]);
    let second = (300., 300.);
    assert_eq!(
        tracking.step(&[at(1, origin, (140., 100.)), at(2, second, second)], &[]),
        [Gesture::DragEnd {
            from: origin.into(),
            to: Vec2::new(140., 100.)
        }]
    );
    assert_eq!(
        tracking.step(&[at(2, second, second)], &[lift(1, origin, (140., 100.))]),
        [Gesture::DragStart {
            from: second.into()
        }]
    );
    let end = tracking.step(&[], &[lift(2, second, second)]);
    assert_eq!(
        end,
        [Gesture::DragEnd {
            from: second.into(),
            to: second.into()
        }]
    );
}
