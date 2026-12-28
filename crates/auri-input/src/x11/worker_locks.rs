//! The keys that switch a lock (Caps Lock, Num Lock, Scroll Lock): what the
//! lock becomes, said as the key goes down.
//!
//! The server switches a lock on at the press of its key and off only at the
//! release. Whoever waits for the release says it as much later as the user
//! holds the key, which is long enough to be heard. So what the lock was is
//! known before the key comes: the server tells of every change of the locks,
//! and it tells of a key itself first and of what the key changed afterwards.

use super::*;

/// The locks as the server last told of them, and the key of one that is down.
#[derive(Default)]
pub(super) struct Locks {
    /// The modifiers that are locked; `None` when the server does not tell.
    on: Option<u16>,
    down: Option<LockKey>,
}

/// A key that switches a lock and is down.
struct LockKey {
    code: u8,
    /// What was said of the lock at the press; `None` when that was not sure.
    said: Option<bool>,
}

/// What the server is asked to tell of the locks: every change of the locked modifiers, no other change of the state.
pub(in crate::x11) fn changes_of_the_locks() -> xkb::SelectEventsAux {
    let locked = xkb::StatePart::MODIFIER_LOCK;
    xkb::SelectEventsAux::new().state_notify(xkb::SelectEventsAuxStateNotify { affect_state: locked, state_details: locked })
}

impl Worker {
    /// Ask what is locked now: at the start, and after a change of the keyboard.
    pub(super) fn read_locks(&mut self) {
        self.locks.on = self.shared.locks_told.then(|| self.locked_now()).flatten();
    }

    /// The server tells that a lock changed, whoever switched it.
    pub(super) fn locks_changed(&mut self, event: &xkb::StateNotifyEvent) {
        self.locks.on = Some(event.locked_mods.into());
    }

    /// A key that switches a lock went down: what the lock is from now on, as
    /// NVDA says the state of a toggle key at its press. With another
    /// modifier held the key may do something else (Shift with Num Lock moves
    /// the pointer with some keyboards): then it is said at the release.
    pub(super) fn lock_pressed(&mut self, code: u8, sym: u32, sink: &impl Fn(InputEvent)) {
        // Each key is told twice, by the keyboard and by the device behind it.
        if self.locks.down.as_ref().is_some_and(|key| key.code == code) {
            return;
        }
        let Some(mask) = self.lock_mask(code, sym) else { return };
        let alone = !(self.shift_left || self.shift_right || self.control.0 || self.control.1 || self.alt.0 || self.alt.1 || self.super_.0 || self.super_.1);
        let said = self.locks.on.filter(|_| alone).map(|locked| locked & mask == 0);
        self.locks.down = Some(LockKey { code, said });
        if let Some(event) = said.and_then(|on| lock_event(sym, on)) {
            sink(event);
        }
    }

    /// The key was let go of, and the lock is what it will be: said when
    /// nothing was said at the press, or when it came otherwise.
    pub(super) fn lock_released(&mut self, code: u8, sym: u32, sink: &impl Fn(InputEvent)) {
        let Some(key) = self.locks.down.take_if(|key| key.code == code) else { return };
        let (Some(mask), Some(locked)) = (self.lock_mask(code, sym), self.locked_now()) else { return };
        let on = locked & mask != 0;
        if let Some(event) = lock_event(sym, on).filter(|_| key.said != Some(on)) {
            sink(event);
        }
    }

    /// The modifier this key locks. None for Caps Lock where it is an Auri
    /// key (its double press says it), for a lock this keyboard has no
    /// modifier for, whose state nobody knows, and while the keys go elsewhere.
    fn lock_mask(&self, code: u8, sym: u32) -> Option<u16> {
        if self.tables.auri_codes.contains_key(&code) || self.shared.remote.load(Ordering::SeqCst) || self.shared.capturing() {
            return None;
        }
        let mask = match sym {
            keysym::CAPS_LOCK => u16::from(ModMask::LOCK),
            keysym::NUM_LOCK => self.tables.numlock,
            keysym::SCROLL_LOCK => self.tables.scrolllock,
            _ => 0,
        };
        Some(mask).filter(|mask| *mask != 0)
    }

    fn locked_now(&self) -> Option<u16> {
        let state = self.shared.conn.xkb_get_state(USE_CORE_KBD).ok()?.reply().ok()?;
        Some(state.locked_mods.into())
    }
}

fn lock_event(sym: u32, on: bool) -> Option<InputEvent> {
    match sym {
        keysym::CAPS_LOCK => Some(InputEvent::CapsLock { on }),
        keysym::NUM_LOCK => Some(InputEvent::NumLock { on }),
        keysym::SCROLL_LOCK => Some(InputEvent::ScrollLock { on }),
        _ => None,
    }
}
