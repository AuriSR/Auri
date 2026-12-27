//! Remote Access in a Wayland session, as NVDA has it. While the keys go
//! to another computer, every key is kept from the applications here and
//! reported by its code, pressed, repeated and released, for that computer
//! to type; none runs a command here but those NVDA keeps local (the one
//! that gives the keyboard back, the one that sends Control+Alt+Delete),
//! pressed with an Auri key. The Auri key itself goes there too.
//!
//! The keys another computer sends are taken as keys of this keyboard:
//! what is Auri's runs here (the other computer's user runs Auri's commands
//! here), and the rest is typed on the helper's virtual keyboard, whose
//! keys never come back to Auri.

use super::{Decision, Machine, Role};
use crate::gesture::keysym;
use crate::{Gesture, InputEvent, Mods, REMOTE_LOCAL_COMMANDS};
use std::time::Instant;

/// The character a key types on its first level, when it is a letter or a
/// digit of the Latin alphabet: what Windows names such a key by.
fn first_level(sym: u32) -> Option<char> {
    char::from_u32(sym).filter(|c| c.is_ascii_alphanumeric())
}

impl Machine {
    /// Every key goes to the other computer (`true`), or to this one again.
    /// False while a shortcut is asked for.
    pub(in crate::helper) fn send_keys(&mut self, on: bool) -> bool {
        if on && self.capture.asked() {
            return false;
        }
        self.sending = on;
        true
    }

    /// What the keys of the letter block type on their first level, by code.
    pub(in crate::helper) fn letters(&self) -> std::collections::HashMap<u16, char> {
        (1..=248).filter_map(|code| Some((code, first_level(self.keyboard.name(code))?))).collect()
    }

    /// A key, as the other computer is told of it.
    fn remote_key(&self, code: u16, pressed: bool, now: Instant) -> InputEvent {
        InputEvent::RemoteKey { code, pressed, num_lock: self.num_lock, first_level: first_level(self.keyboard.name(code)), at: now }
    }

    /// A key pressed while the keys go to the other computer: kept, and
    /// reported; but a command kept local, pressed with an Auri key, runs.
    pub(super) fn send_press(&mut self, code: u16, now: Instant, out: &mut Decision) -> Role {
        out.keep = true;
        let name = self.keyboard.name(code);
        let auri = self.down.keys().any(|c| self.auri_key(*c).is_some());
        if auri && name != 0 && !keysym::is_modifier(name) && self.auri_key(code).is_none() {
            let held = self.held();
            let mods = Mods { auri: true, shift: held.shift, control: held.control, alt: held.alt, super_: held.super_ };
            if let Some(id) = self.keymap.command(&Gesture::new(mods, name)).filter(|id| REMOTE_LOCAL_COMMANDS.contains(id)) {
                out.events.push(InputEvent::Command { id: id.to_string(), repeat: 1, at: now });
                // Its release stays here too.
                return Role::Other;
            }
        }
        out.events.push(self.remote_key(code, true, now));
        Role::Sent
    }

    /// The kernel repeats a key that went there: so does the other computer's keyboard.
    pub(super) fn send_repeat(&self, code: u16, now: Instant) -> Decision {
        let mut out = Decision::default();
        if self.sending && self.down.get(&code).is_some_and(|k| k.role == Role::Sent) {
            out.events.push(self.remote_key(code, true, now));
        }
        out
    }

    /// The release of a key that went there, while the keys still go there
    /// (coming back, the session lets go of what is held there itself).
    pub(super) fn send_release(&self, code: u16, now: Instant, out: &mut Decision) {
        if self.sending {
            out.events.push(self.remote_key(code, false, now));
        }
    }

    /// A key another computer sent, as a key of this keyboard: what is
    /// Auri's runs, the rest is typed for the application. Repeated presses
    /// are left to the desktop, which repeats what is down.
    pub(in crate::helper) fn remote_typed(&mut self, code: u16, pressed: bool, now: Instant) -> Decision {
        if pressed {
            if self.down.contains_key(&code) {
                return Decision::default();
            }
            // Number 0: no press of the helper's, none it waits on.
            let mut out = self.press(0, code, true, now);
            if !out.keep {
                out.emit.push((code, true));
            }
            return out;
        }
        let Some(typed) = self.down.get(&code).map(|k| k.for_application && !k.put_down) else { return Decision::default() };
        let mut out = self.release(code, now);
        if typed {
            out.emit.push((code, false));
        }
        out
    }
}
