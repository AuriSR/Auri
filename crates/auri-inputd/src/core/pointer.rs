//! The pointer: what the client may do with it, and what it has down.
//!
//! The virtual pointing device is made after the virtual keyboard, for a
//! client that asked for it, and is on its own from then on: whatever goes
//! wrong with it, the keys go on.

use super::bucket::Bucket;
use super::Action;
use auri_inputd_proto::{Button, Point, Pointed, POINT_BURST, POINT_PER_SECOND};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// How far the virtual pointing device is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// There is none.
    Absent,
    /// The device layer is asked to make it.
    Making,
    /// It has been there since then.
    There(Instant),
}

#[derive(Debug)]
pub(super) struct Pointer {
    state: State,
    /// The buttons that are down on it.
    down: BTreeSet<Button>,
    /// Where it was put last: what the kernel has for its axes.
    at: (u16, u16),
    bucket: Bucket,
}

impl Pointer {
    pub(super) fn new() -> Pointer {
        Pointer { state: State::Absent, down: BTreeSet::new(), at: (0, 0), bucket: Bucket::new(POINT_PER_SECOND, POINT_BURST) }
    }

    /// The client wants it: it is made, unless it is there.
    pub(super) fn want(&mut self, out: &mut Vec<Action>) {
        if self.state == State::Absent {
            self.state = State::Making;
            out.push(Action::MakePointer);
        }
    }

    /// It was made, or could not be made, or is broken.
    pub(super) fn made(&mut self, ready: bool, now: Instant, out: &mut Vec<Action>) {
        let was = self.state;
        self.down.clear();
        self.at = (0, 0);
        if ready {
            self.state = State::There(now);
        } else {
            self.state = State::Absent;
            if matches!(was, State::There(_)) {
                out.push(Action::DropPointer);
            }
        }
    }

    /// The client wants something done with it. `settle`: the time the
    /// desktop is given to take up a new device.
    pub(super) fn act(&mut self, act: Point, now: Instant, settle: Duration, out: &mut Vec<Action>) -> Pointed {
        match self.state {
            State::Absent => return Pointed::Unavailable,
            State::Making => return Pointed::NotReady,
            State::There(since) if now < since + settle => return Pointed::NotReady,
            State::There(_) => {}
        }
        if let Point::Button { button, pressed } = act {
            if pressed == self.down.contains(&button) {
                return Pointed::Refused;
            }
            if !pressed {
                // Never refused for coming too fast: a button that stays
                // down drags whatever it was pressed on.
                self.down.remove(&button);
                out.push(Action::Point { act });
                return Pointed::Done;
            }
        }
        if !self.bucket.take(now) {
            return Pointed::TooMany;
        }
        match act {
            Point::Button { button, .. } => {
                self.down.insert(button);
            }
            Point::MoveTo { x, y } => {
                if (x, y) == self.at {
                    // The kernel passes on only what changes. The user may
                    // have moved the pointer with a mouse since: a step
                    // aside first makes the desktop hear of the place again.
                    out.push(Action::Point { act: Point::MoveTo { x: if x == 0 { 1 } else { x - 1 }, y } });
                }
                self.at = (x, y);
            }
            Point::Wheel { .. } => {}
        }
        out.push(Action::Point { act });
        Pointed::Done
    }

    /// The helper lets go: every button that is down goes up.
    pub(super) fn let_go(&mut self, out: &mut Vec<Action>) {
        for button in std::mem::take(&mut self.down) {
            out.push(Action::Point { act: Point::Button { button, pressed: false } });
        }
    }

    /// The client is gone, and the device with it.
    pub(super) fn end(&mut self, out: &mut Vec<Action>) {
        self.let_go(out);
        if self.state != State::Absent {
            out.push(Action::DropPointer);
        }
        *self = Pointer::new();
    }
}
