//! The lock lights (Caps Lock, Num Lock, Scroll Lock) as the helper reads
//! them, and what is said when the user switches one: at the press of its
//! key. The desktop puts a light out only when the key is let go of, which
//! is long enough after the press to be heard.

use super::*;

/// The lights of the locks change this soon after the key that switches one was pressed.
const LOCK_FOLLOWS: Duration = Duration::from_millis(1000);

/// What is kept of the locks beside the two that change what keys type.
#[derive(Default)]
pub(super) struct Locks {
    scroll: bool,
    /// The last press of each key that switches a lock, until its light changes.
    pressed: Vec<Pressed>,
}

/// A press of a key that switches a lock, whose light has not changed since.
/// On a keyboard without such a light it never does: then what was said last
/// is all that is known of the lock.
struct Pressed {
    name: u32,
    at: Instant,
    /// What was said of the lock at the press; `None` when that was not sure.
    said: Option<bool>,
}

fn event(name: u32, on: bool) -> InputEvent {
    match name {
        keysym::CAPS_LOCK => InputEvent::CapsLock { on },
        keysym::NUM_LOCK => InputEvent::NumLock { on },
        _ => InputEvent::ScrollLock { on },
    }
}

impl Machine {
    /// The key named `name` goes to the desktop: when it switches a lock,
    /// what to say of it (NVDA says the state of a toggle key at its press).
    /// With another modifier held (`alone` is false) the key may do
    /// something else, and Scroll Lock does nothing on most desktops: these
    /// are said once their light changed.
    pub(super) fn lock_pressed(&mut self, name: u32, alone: bool, now: Instant) -> Option<InputEvent> {
        let is = match name {
            keysym::CAPS_LOCK => self.caps_lock,
            keysym::NUM_LOCK => self.num_lock,
            keysym::SCROLL_LOCK => self.locks.scroll,
            _ => return None,
        };
        let before = self.locks.pressed.iter().find(|p| p.name == name).and_then(|p| p.said);
        let said = (alone && name != keysym::SCROLL_LOCK).then(|| !before.unwrap_or(is));
        self.locks.pressed.retain(|p| p.name != name);
        self.locks.pressed.push(Pressed { name, at: now, said });
        said.map(|on| event(name, on))
    }

    /// The lock lights, as the helper reads them.
    /// Returns what to say of them: the locks that changed right after
    /// the user pressed a key that switches a lock, when that was not said
    /// at the press. Never one that changed by itself.
    pub(in crate::helper) fn set_locks(&mut self, num: bool, caps: bool, scroll: bool, now: Instant) -> Vec<InputEvent> {
        let mut said = Vec::new();
        let locks = [(keysym::CAPS_LOCK, self.caps_lock, caps), (keysym::NUM_LOCK, self.num_lock, num), (keysym::SCROLL_LOCK, self.locks.scroll, scroll)];
        for (name, _, on) in locks.into_iter().filter(|(_, before, on)| before != on) {
            let Some(at) = self.locks.pressed.iter().position(|p| p.name == name) else { continue };
            let press = &self.locks.pressed[at];
            let soon = now.saturating_duration_since(press.at) <= LOCK_FOLLOWS;
            if soon && press.said.is_some_and(|last| last != on) {
                continue; // the light of an earlier press of a quick row: the last one's is to come
            }
            if soon && press.said.is_none() {
                said.push(event(name, on));
            }
            self.locks.pressed.remove(at);
        }
        (self.num_lock, self.caps_lock, self.locks.scroll) = (num, caps, scroll);
        said
    }
}
