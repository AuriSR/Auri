//! A plain key (no Auri modifier) that arrived through the grab of a group
//! that is on: the command it runs, or the character it types for Auri.

use super::{keypad, Worker};
use crate::gesture::normalize_key;
use crate::{Gesture, InputEvent, Mods};
use std::time::Instant;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, KeyPressEvent, ModMask};

impl Worker {
    pub(super) fn plain(&mut self, e: &KeyPressEvent, now: Instant, sink: &impl Fn(InputEvent)) {
        let state = u16::from(e.state);
        let conn = &self.shared.conn;
        // The key took the whole keyboard for as long as it is held down
        // (that is how a grab on one key works). Give the rest back at
        // once: another key pressed meanwhile is not Auri's.
        let _ = conn.ungrab_keyboard(e.time);
        let _ = conn.flush();
        self.grabbed = false;
        if self.shared.passing.next_armed() {
            // The next key is the application's, and this one came before
            // the keys of the groups were given back: it goes on once it is up.
            self.shared.passing.took_for_next(e.detail, self.tables.shortcut_modifiers(state), now);
            return;
        }
        // A plain key that arrives here was taken for a group that is on.
        // (Asked after the keyboard was given back: a switch of groups
        // that is under way is waited for.)
        let (mask, layout) = self.shared.layers.now();
        if mask == 0 {
            tracing::debug!("a plain key arrived while no group of keys is on");
            return;
        }
        let mods = Mods {
            shift: state & u16::from(ModMask::SHIFT) != 0,
            control: state & u16::from(ModMask::CONTROL) != 0,
            alt: state & self.tables.alt != 0,
            ..Mods::default()
        };
        let no_super = state & self.tables.super_ == 0;
        // With AltGr the key types what its third level holds (@ on q of
        // the Turkish layout): that is no single letter of browse mode.
        let own_level = !self.tables.another_level(state);
        let sym = self.tables.sym(e.detail);
        let num_lock = state & self.tables.numlock != 0;
        let bound = |key: u32| self.shared.layers.command(mask, &Gesture::new(mods, normalize_key(key)), num_lock);
        // In a prompt a navigation key of the keypad does what the
        // key it stands for does there, unless it is bound itself;
        // one that stands for nothing bound is swallowed.
        let navigating = keypad::navigates(sym) && self.shared.layers.stands_alone(mask) && self.keypad_navigates(e.detail, state, layout.as_deref());
        let command = bound(sym).or_else(|| navigating.then(|| bound(keypad::stands_for(sym))).flatten()).filter(|_| no_super && own_level);
        // A key that types, taken so that it does not reach the
        // application: what it types is for Auri itself. The
        // character is that of the level this event chose (Shift,
        // Caps Lock, the level-3 modifier) on the layout in use. A
        // key that types none there (a dead key) is swallowed.
        let typed = (command.is_none() && !navigating && no_super && !mods.control && !mods.alt)
            .then(|| layout.as_ref().and_then(|l| l.character(e.detail, self.with_layout(state))))
            .flatten();
        if typed.is_some_and(|c| !self.shared.layers.takes(mask, c)) {
            // Held for what it types in another layout of the keyboard: here it is the application's.
            self.shared.passing.took_for_next(e.detail, self.tables.shortcut_modifiers(state), now);
            return;
        }
        if command.is_none() && typed.is_none() {
            // Taken, and nothing of Auri's: never said which key, only that it happened.
            tracing::debug!(
                mask,
                control = mods.control,
                shift = mods.shift,
                alt = mods.alt,
                super_ = !no_super,
                "a key taken for Auri runs nothing"
            );
            return;
        }
        // The keyboard repeating a key that waits to go on to the
        // application runs nothing: the key goes on once. (A letter typed
        // into a list may turn out to be the application's as well.)
        if !self.shared.passing.took(e.detail, self.tables.shortcut_modifiers(state), now) {
            return;
        }
        // The key held the keyboard for a moment, as the Auri
        // modifier does: applications report that as a window
        // left and entered again, which is nothing the user did.
        sink(InputEvent::Modifier { held: true, at: now });
        match (command, typed) {
            (Some(id), _) => {
                // Pressed again quickly, it is the second press of its command, and the third.
                let held = u8::from(mods.shift) | u8::from(mods.control) << 1 | u8::from(mods.alt) << 2;
                let repeat = self.taps.press(e.detail.into(), held, &id, now);
                sink(InputEvent::Command { id, repeat, at: now })
            }
            (None, Some(c)) => {
                self.taps.other_key(0);
                sink(InputEvent::Typed { character: c, at: now })
            }
            (None, None) => {}
        }
        sink(InputEvent::Modifier { held: false, at: Instant::now() });
    }
}
