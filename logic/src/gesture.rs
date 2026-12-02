//! Turns pointer contacts into taps, drags and pinches.
use exact_game::{Data, Vec2};

/// A contact that moves at most this many points before it lifts is a tap.
pub const TAP_SLOP: f32 = 5.0;
/// A contact that stays inside the slop for this many ticks is a long press: 350 milliseconds.
pub const LONG_PRESS_TICKS: u32 = 21;

/// A contact that is down, with the position where it went down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub id: u64,
    pub origin: Vec2,
    pub position: Vec2,
}

/// A contact that ended this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lift {
    pub id: u64,
    pub origin: Vec2,
    pub at: Vec2,
    /// The host took the contact away. A cancelled contact never taps.
    pub cancelled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Tap {
        at: Vec2,
    },
    DragStart {
        from: Vec2,
    },
    /// `delta` is the movement since the previous tick.
    Drag {
        from: Vec2,
        to: Vec2,
        delta: Vec2,
    },
    DragEnd {
        from: Vec2,
        to: Vec2,
    },
    /// A drag ended because the host cancelled the contact or a second contact began a pinch.
    DragCancel,
    /// Two contacts moved. `scale` is the ratio of their distance to the previous tick's
    /// distance, and `delta` is the movement of their midpoint.
    Pinch {
        centre: Vec2,
        scale: f32,
        delta: Vec2,
    },
    /// One contact stayed in place for `LONG_PRESS_TICKS`. It is still down.
    LongPress {
        at: Vec2,
    },
}

/// What the pointers are doing between ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub enum Tracking {
    #[default]
    Idle,
    Pressed {
        id: u64,
        origin: Vec2,
        /// The ticks since the contact went down.
        held: u32,
    },
    Dragging {
        id: u64,
        origin: Vec2,
        last: Vec2,
    },
    Pinching {
        a: u64,
        b: u64,
        centre: Vec2,
        spread: f32,
    },
    /// One contact survived after a pinch lifted. It pans the camera without starting a tool drag
    /// or firing a tap when it lifts.
    Settling {
        id: u64,
        last: Vec2,
    },
}

impl Tracking {
    /// Turns a press into a drag that starts at `at`, with no slop. The contact that pressed
    /// then drags what the long press lifted, and its lift is not a tap. Returns false when no
    /// contact is pressed.
    pub fn grab(&mut self, at: Vec2) -> bool {
        let Self::Pressed { id, .. } = *self else {
            return false;
        };
        *self = Self::Dragging {
            id,
            origin: at,
            last: at,
        };
        true
    }

    /// Advances by one tick. `down` holds the contacts that are down now, in id order, and
    /// `lifts` the contacts that ended since the previous tick.
    pub fn step(&mut self, down: &[Contact], lifts: &[Lift]) -> Vec<Gesture> {
        let mut gestures = Vec::new();
        if let [first, second, ..] = down {
            let centre = (first.position + second.position) / 2.0;
            let spread = first.position.distance(second.position).max(1.0);
            match *self {
                Self::Pinching {
                    a,
                    b,
                    centre: before,
                    spread: old,
                } if (a, b) == (first.id, second.id) => gestures.push(Gesture::Pinch {
                    centre,
                    scale: spread / old,
                    delta: centre - before,
                }),
                Self::Dragging { .. } => gestures.push(Gesture::DragCancel),
                _ => {}
            }
            *self = Self::Pinching {
                a: first.id,
                b: second.id,
                centre,
                spread,
            };
            return gestures;
        }
        let Some(contact) = down.first() else {
            match *self {
                Self::Idle => {
                    if let Some(lift) = lifts.iter().find(|lift| !lift.cancelled) {
                        if lift.origin.distance(lift.at) <= TAP_SLOP {
                            gestures.push(Gesture::Tap { at: lift.at });
                        } else {
                            gestures.push(Gesture::DragStart { from: lift.origin });
                            gestures.push(Gesture::Drag {
                                from: lift.origin,
                                to: lift.at,
                                delta: lift.at - lift.origin,
                            });
                            gestures.push(Gesture::DragEnd {
                                from: lift.origin,
                                to: lift.at,
                            });
                        }
                    }
                }
                Self::Pressed { id, origin, .. } => {
                    if let Some(lift) = lifts.iter().find(|lift| lift.id == id && !lift.cancelled) {
                        if origin.distance(lift.at) <= TAP_SLOP {
                            gestures.push(Gesture::Tap { at: lift.at });
                        } else {
                            gestures.push(Gesture::DragStart { from: origin });
                            gestures.push(Gesture::Drag {
                                from: origin,
                                to: lift.at,
                                delta: lift.at - origin,
                            });
                            gestures.push(Gesture::DragEnd {
                                from: origin,
                                to: lift.at,
                            });
                        }
                    }
                }
                Self::Dragging { id, origin, last } => {
                    let lift = lifts.iter().find(|lift| lift.id == id);
                    if lift.is_some_and(|lift| lift.cancelled) {
                        gestures.push(Gesture::DragCancel);
                    } else {
                        let to = lift.map_or(last, |lift| lift.at);
                        if to != last {
                            gestures.push(Gesture::Drag {
                                from: origin,
                                to,
                                delta: to - last,
                            });
                        }
                        gestures.push(Gesture::DragEnd { from: origin, to });
                    }
                }
                Self::Pinching { .. } | Self::Settling { .. } => {}
            }
            *self = Self::Idle;
            return gestures;
        };
        match *self {
            Self::Dragging { id, origin, last } if id == contact.id => {
                if contact.position != last {
                    gestures.push(Gesture::Drag {
                        from: origin,
                        to: contact.position,
                        delta: contact.position - last,
                    });
                }
                *self = Self::Dragging {
                    id,
                    origin,
                    last: contact.position,
                };
            }
            Self::Pinching { .. } => {
                *self = Self::Settling {
                    id: contact.id,
                    last: contact.position,
                };
            }
            Self::Settling { id, last } if id == contact.id => {
                if contact.position != last {
                    gestures.push(Gesture::Pinch {
                        centre: contact.position,
                        scale: 1.0,
                        delta: contact.position - last,
                    });
                }
                *self = Self::Settling {
                    id,
                    last: contact.position,
                };
            }
            _ => {
                if matches!(*self, Self::Dragging { .. }) {
                    gestures.push(Gesture::DragCancel);
                }
                if contact.origin.distance(contact.position) > TAP_SLOP {
                    gestures.push(Gesture::DragStart {
                        from: contact.origin,
                    });
                    gestures.push(Gesture::Drag {
                        from: contact.origin,
                        to: contact.position,
                        delta: contact.position - contact.origin,
                    });
                    *self = Self::Dragging {
                        id: contact.id,
                        origin: contact.origin,
                        last: contact.position,
                    };
                } else {
                    let held = match *self {
                        Self::Pressed { id, held, .. } if id == contact.id => held.saturating_add(1),
                        _ => 0,
                    };
                    if held == LONG_PRESS_TICKS {
                        gestures.push(Gesture::LongPress {
                            at: contact.position,
                        });
                    }
                    *self = Self::Pressed {
                        id: contact.id,
                        origin: contact.origin,
                        held,
                    };
                }
            }
        }
        gestures
    }
}
