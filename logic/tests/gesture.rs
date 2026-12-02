use arcade_empire_logic::gesture::{
    Contact, Gesture, Lift, Tracking, LONG_PRESS_TICKS, TAP_SLOP,
};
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
fn a_second_contact_cancels_a_drag_and_the_last_contact_pans_without_tapping_or_starting_a_tool_drag() {
    let mut tracking = Tracking::default();
    let origin = (100., 100.);
    tracking.step(&[at(1, origin, origin)], &[]);
    tracking.step(&[at(1, origin, (140., 100.))], &[]);
    let second = (300., 300.);
    assert_eq!(
        tracking.step(&[at(1, origin, (140., 100.)), at(2, second, second)], &[]),
        [Gesture::DragCancel]
    );
    // Lifting one finger settles into camera-only continuation without firing DragStart.
    assert!(tracking
        .step(&[at(2, second, second)], &[lift(1, origin, (140., 100.))])
        .is_empty());
    assert_eq!(
        tracking.step(&[at(2, second, (315., 310.))], &[]),
        [Gesture::Pinch {
            centre: Vec2::new(315., 310.),
            scale: 1.0,
            delta: Vec2::new(15., 10.)
        }]
    );
    // Lifting the surviving finger fires neither Tap nor DragEnd.
    assert!(tracking
        .step(&[], &[lift(2, second, (315., 310.))])
        .is_empty());
}

#[test]
fn a_cancelled_drag_emits_drag_cancel_instead_of_drag_end() {
    let mut tracking = Tracking::default();
    let origin = (50., 50.);
    tracking.step(&[at(1, origin, origin)], &[]);
    tracking.step(&[at(1, origin, (100., 50.))], &[]);
    let cancelled = Lift {
        id: 1,
        origin: origin.into(),
        at: Vec2::new(100., 50.),
        cancelled: true,
    };
    assert_eq!(tracking.step(&[], &[cancelled]), [Gesture::DragCancel]);
}

/// Holds one contact in place for some ticks after the tick it went down, and returns the
/// gestures of each tick.
fn hold(tracking: &mut Tracking, contact: Contact, ticks: u32) -> Vec<Vec<Gesture>> {
    (0..ticks).map(|_| tracking.step(&[contact], &[])).collect()
}

#[test]
fn a_contact_that_stays_in_place_for_350_milliseconds_is_a_long_press_once() {
    assert_eq!(LONG_PRESS_TICKS, 21, "350 milliseconds at 60 ticks a second");
    let mut tracking = Tracking::default();
    let origin = (80., 90.);
    // The finger rolls a little inside the slop.
    let resting = at(1, origin, (82., 91.));
    assert!(tracking.step(&[at(1, origin, origin)], &[]).is_empty());
    let ticks = hold(&mut tracking, resting, LONG_PRESS_TICKS + 30);
    let pressed: Vec<usize> = (0..ticks.len()).filter(|tick| !ticks[*tick].is_empty()).collect();
    assert_eq!(pressed, [LONG_PRESS_TICKS as usize - 1], "once, 21 ticks after it went down");
    assert_eq!(
        ticks[LONG_PRESS_TICKS as usize - 1],
        [Gesture::LongPress {
            at: Vec2::new(82., 91.)
        }]
    );
    // Nothing grabbed the press, so its lift is still a tap.
    assert_eq!(
        tracking.step(&[], &[lift(1, origin, (82., 91.))]),
        [Gesture::Tap {
            at: Vec2::new(82., 91.)
        }]
    );
}

#[test]
fn a_grab_turns_the_press_into_a_drag_without_slop_that_cannot_tap() {
    let mut tracking = Tracking::default();
    let origin = (80., 90.);
    assert!(!tracking.grab(origin.into()), "nothing is pressed");
    tracking.step(&[at(1, origin, origin)], &[]);
    hold(&mut tracking, at(1, origin, origin), LONG_PRESS_TICKS);
    assert!(tracking.grab(origin.into()));
    assert_eq!(
        tracking,
        Tracking::Dragging {
            id: 1,
            origin: origin.into(),
            last: origin.into()
        }
    );
    assert!(!tracking.grab(origin.into()), "a drag is not grabbed again");
    assert!(tracking.step(&[at(1, origin, origin)], &[]).is_empty());
    // One point is less than the slop of a tap. A grabbed contact drags by it.
    assert_eq!(
        tracking.step(&[at(1, origin, (81., 90.))], &[]),
        [Gesture::Drag {
            from: origin.into(),
            to: Vec2::new(81., 90.),
            delta: Vec2::new(1., 0.)
        }]
    );
    let end = tracking.step(&[], &[lift(1, origin, (81., 90.))]);
    assert_eq!(
        end,
        [Gesture::DragEnd {
            from: origin.into(),
            to: Vec2::new(81., 90.)
        }]
    );
    // A grab and a lift in place end the drag where it began, and tap nothing.
    let mut tracking = Tracking::default();
    tracking.step(&[at(1, origin, origin)], &[]);
    assert!(tracking.grab(origin.into()));
    let end = tracking.step(&[], &[lift(1, origin, origin)]);
    assert_eq!(
        end,
        [Gesture::DragEnd {
            from: origin.into(),
            to: origin.into()
        }]
    );
}

fn long_presses(ticks: &[Vec<Gesture>]) -> usize {
    let all = ticks.iter().flatten();
    all.filter(|gesture| matches!(gesture, Gesture::LongPress { .. }))
        .count()
}

#[test]
fn a_short_tap_a_drag_and_a_pinch_are_never_a_long_press() {
    let origin = (80., 90.);
    // A tap that lifts one tick before the long press.
    let mut tracking = Tracking::default();
    tracking.step(&[at(1, origin, origin)], &[]);
    let ticks = hold(&mut tracking, at(1, origin, origin), LONG_PRESS_TICKS - 1);
    assert_eq!(long_presses(&ticks), 0);
    assert_eq!(
        tracking.step(&[], &[lift(1, origin, origin)]),
        [Gesture::Tap { at: origin.into() }]
    );
    // The next press counts from zero.
    tracking.step(&[at(2, origin, origin)], &[]);
    let ticks = hold(&mut tracking, at(2, origin, origin), LONG_PRESS_TICKS - 1);
    assert_eq!(long_presses(&ticks), 0);
    assert_eq!(long_presses(&hold(&mut tracking, at(2, origin, origin), 1)), 1);

    // A contact that leaves the slop drags, however long it then holds still.
    let mut tracking = Tracking::default();
    tracking.step(&[at(1, origin, origin)], &[]);
    hold(&mut tracking, at(1, origin, origin), 5);
    let far = at(1, origin, (80. + TAP_SLOP + 4., 90.));
    let ticks = hold(&mut tracking, far, LONG_PRESS_TICKS * 3);
    assert_eq!(long_presses(&ticks), 0);
    assert!(matches!(tracking, Tracking::Dragging { .. }));

    // Two contacts pinch, and the contact that stays after a pinch drags.
    let mut tracking = Tracking::default();
    let second = (200., 90.);
    tracking.step(&[at(1, origin, origin)], &[]);
    hold(&mut tracking, at(1, origin, origin), 10);
    let mut ticks = Vec::new();
    for _ in 0..LONG_PRESS_TICKS * 2 {
        ticks.push(tracking.step(&[at(1, origin, origin), at(2, second, second)], &[]));
    }
    ticks.extend(hold(&mut tracking, at(1, origin, origin), LONG_PRESS_TICKS * 2));
    assert_eq!(long_presses(&ticks), 0);
}
