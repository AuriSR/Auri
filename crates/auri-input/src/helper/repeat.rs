//! A key Auri keeps, held down: it does again what it did, by Auri's own
//! clock.
//!
//! The helper hands on the repeating of the kernel, which begins after a
//! quarter of a second: much sooner than any desktop, so that a slightly
//! long press of a key of browse mode would run its command twice. A key
//! that is passed on is repeated for the application by the desktop. One
//! that Auri keeps is repeated here: after the delay and at the interval
//! the common desktops have, until the caller hands over the desktop's own.
//! Only the key pressed last repeats, and only while it is down: its
//! release ends it, and so does any other key that is pressed.
//!
//! What repeats is what the X11 backend repeats: a plain key of a group
//! runs its command again, a character is typed again, and a chord with the
//! Auri key is one press however long it is held. Pure: time is passed in.

use super::plain::Meaning;
use super::{Machine, Role};
use crate::InputEvent;
use std::time::{Duration, Instant};

/// How long a key is held before it repeats.
const DELAY: Duration = Duration::from_millis(500);
/// How long it is from one repetition to the next.
const INTERVAL: Duration = Duration::from_millis(33);

/// The key that repeats, if one does, and how keys repeat.
pub(super) struct Repeating {
    delay: Duration,
    /// Zero: no key repeats.
    interval: Duration,
    /// The key that is held, and when it repeats next.
    key: Option<(u16, Instant)>,
}

impl Default for Repeating {
    fn default() -> Repeating {
        Repeating { delay: DELAY, interval: INTERVAL, key: None }
    }
}

impl Repeating {
    /// A key Auri keeps went down: it is the one that repeats from now on.
    pub(super) fn start(&mut self, code: u16, now: Instant) {
        self.key = (!self.interval.is_zero()).then(|| (code, now + self.delay));
    }

    /// No key repeats any more: another one was pressed, or every key is up.
    pub(super) fn stop(&mut self) {
        self.key = None;
    }

    /// A key went up.
    pub(super) fn released(&mut self, code: u16) {
        self.key = self.key.filter(|(held, _)| *held != code);
    }
}

impl Machine {
    /// How long a kept key is held before it repeats, and how often it
    /// repeats then. An interval of zero: it does not repeat.
    pub(in crate::helper) fn set_repeat(&mut self, delay: Duration, interval: Duration) {
        (self.repeating.delay, self.repeating.interval) = (delay, interval);
        if interval.is_zero() {
            self.repeating.stop();
        }
    }

    /// When the key that is held repeats next, if one repeats.
    pub(in crate::helper) fn repeat_due(&self) -> Option<Instant> {
        self.repeating.key.map(|(_, due)| due)
    }

    /// It is `now`: what the key that is held does again, if its time has come.
    pub(in crate::helper) fn repeat_now(&mut self, now: Instant) -> Vec<InputEvent> {
        let Some((code, due)) = self.repeating.key.filter(|(_, due)| *due <= now) else { return Vec::new() };
        let role = self.down.get(&code).map(|key| key.role);
        // Not while every key is Auri's or the application's; and only what
        // the key still means: its group may be off since, or the key may
        // have gone on to the application, which it does once.
        let silent = self.capture.asked() || self.passing.next_armed();
        let again = match (role, self.meaning(code)) {
            _ if silent => None,
            (Some(Role::Command), Meaning::Command(id)) if self.passing.again(code, now) => {
                let repeat = self.taps.press(code, self.with(), &id, now);
                Some(InputEvent::Command { id, repeat, at: now })
            }
            (Some(Role::Typed), Meaning::Typed(character)) if self.passing.again(code, now) => Some(InputEvent::Typed { character, at: now }),
            _ => None,
        };
        // A key that does nothing any more repeats no longer. One whose
        // time came late (this thread was kept from running) is not made up
        // for by a burst: the next is a whole interval from now.
        let next = Some(due + self.repeating.interval).filter(|next| *next > now).unwrap_or(now + self.repeating.interval);
        self.repeating.key = again.is_some().then_some((code, next));
        again.into_iter().collect()
    }
}
