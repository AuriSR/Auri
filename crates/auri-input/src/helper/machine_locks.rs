//! The lock lights (Caps Lock, Num Lock, Scroll Lock) as the helper reads
//! them, and what is said when the user switches one.

use super::*;

/// The lights of the locks change this soon after the key that switches one was pressed.
const LOCK_FOLLOWS: Duration = Duration::from_millis(1000);

/// What is kept of the locks beside the two that change what keys type.
#[derive(Default)]
pub(super) struct Locks {
    scroll: bool,
    /// When a key that switches a lock last went to the desktop: the lights that change soon after are said.
    pressed: Option<Instant>,
}

impl Locks {
    /// A key named `name` went to the desktop.
    pub(super) fn pressed(&mut self, name: u32, now: Instant) {
        if matches!(name, keysym::CAPS_LOCK | keysym::NUM_LOCK | keysym::SCROLL_LOCK) {
            self.pressed = Some(now);
        }
    }
}

impl Machine {
    /// The lock lights, as the helper reads them.
    /// Returns what to say of them: the locks that changed right after
    /// the user pressed a key that switches a lock (NVDA says the state of a
    /// toggle key once it was pressed), never one that changed by itself.
    pub(in crate::helper) fn set_locks(&mut self, num: bool, caps: bool, scroll: bool, now: Instant) -> Vec<InputEvent> {
        let mut said = Vec::new();
        if self.locks.pressed.take().is_some_and(|at| now.saturating_duration_since(at) <= LOCK_FOLLOWS) {
            if caps != self.caps_lock {
                said.push(InputEvent::CapsLock { on: caps });
            }
            if num != self.num_lock {
                said.push(InputEvent::NumLock { on: num });
            }
            if scroll != self.locks.scroll {
                said.push(InputEvent::ScrollLock { on: scroll });
            }
        }
        (self.num_lock, self.caps_lock, self.locks.scroll) = (num, caps, scroll);
        said
    }
}
