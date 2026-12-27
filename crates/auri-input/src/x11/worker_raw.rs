//! The keys as the X server's raw events tell them, and the emergency
//! chord (both Shift keys and Escape) recognized on the key thread itself.

use super::*;

/// The release of one key reaches the key thread twice within this (from the keyboard and from the device behind it).
const LOCK_TOLD_TWICE: std::time::Duration = std::time::Duration::from_millis(150);

impl Worker {
    /// Track the Shift keys and recognize the emergency chord. Called for raw
    /// events and for keys that arrive through Auri's own grab, because while
    /// the grab is active raw events may not be delivered. Returns true when
    /// the key was the chord's Escape.
    pub(super) fn emergency(&mut self, sym: u32, pressed: bool, sink: &impl Fn(InputEvent)) -> bool {
        match sym {
            keysym::SHIFT_L => self.shift_left = pressed,
            keysym::SHIFT_R => self.shift_right = pressed,
            keysym::CONTROL_L => self.control.0 = pressed,
            keysym::CONTROL_R => self.control.1 = pressed,
            keysym::ALT_L | keysym::META_L => self.alt.0 = pressed,
            keysym::ALT_R => self.alt.1 = pressed,
            keysym::SUPER_L => self.super_.0 = pressed,
            keysym::SUPER_R => self.super_.1 = pressed,
            _ => {}
        }
        if !(pressed && sym == keysym::ESCAPE && self.shift_left && self.shift_right) {
            return false;
        }
        // A Shift release can be missed; ask the server before believing both are down.
        let shift_down = self
            .shared
            .conn
            .query_pointer(self.shared.root)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_none_or(|p| u16::from(p.mask) & u16::from(KeyButMask::SHIFT) != 0);
        if !shift_down {
            self.shift_left = false;
            self.shift_right = false;
            return false;
        }
        // Handled here, on this thread, with no help from the rest of Auri.
        if !self.panicked {
            self.panicked = true;
            self.shared.release();
            self.modifier.reset();
            if self.held_code.take().is_some() | self.passing.take().is_some() {
                sink(InputEvent::Modifier { held: false, at: Instant::now() });
            }
            (self.grabbed, self.regrabbed) = (false, false);
            self.down.clear();
            sink(InputEvent::Panic);
        }
        true
    }

    /// A physical key changed, whoever receives it.
    pub(super) fn raw(&mut self, detail: u32, pressed: bool, sink: &impl Fn(InputEvent)) {
        let Ok(code) = u8::try_from(detail) else { return };
        // A key Auri typed itself for the application: not the user's.
        if self.shared.passing.is_echo(code, pressed, Instant::now()) {
            return;
        }
        let sym = self.tables.sym(code);
        self.capture.raw(&self.tables, code, pressed);
        if self.emergency(sym, pressed, sink) {
            return;
        }
        if !pressed {
            self.lock_switched(code, sym, sink);
            self.passing_up(code);
            // Normally the second report of this release; the only one if another
            // program's grab took the ordinary release away.
            self.end_hold(code, sink);
            self.taps.released(code.into());
            if self.last_reported.take_if(|c| *c == code).is_some() {
                sink(InputEvent::KeyReleased { at: Instant::now() });
            }
            return;
        }
        self.shared.passing.next_key(code, true);
        // Any other key ends a row of quick presses of a plain key: the Auri
        // key (Caps Lock too) and its chords too. Not another modifier:
        // Shift pressed again with the key (Shift+Keypad Minus twice) is
        // part of the same press.
        if !keysym::is_modifier(sym) || self.tables.auri_codes.contains_key(&code) {
            self.taps.other_key(code.into());
        }
        // Auri's own chords are not "a key was pressed" for anyone else.
        if (self.tables.auri_codes.contains_key(&code) && !self.panicked) || self.modifier.is_held() {
            return;
        }
        self.modifier.other_key();
        let cancels = !keysym::is_modifier(sym) || matches!(sym, keysym::CONTROL_L | keysym::CONTROL_R);
        // The class says what kind of key it was; for typing keys, nothing more.
        let class = classify_key(
            self.keypad(sym),
            self.control.0 || self.control.1,
            self.alt.0 || self.alt.1 || self.super_.0 || self.super_.1,
            self.shift_left || self.shift_right,
        );
        if class != crate::KeyClass::Modifier {
            self.last_reported = Some(code);
        }
        let mods = Mods {
            auri: false,
            shift: self.shift_left || self.shift_right,
            control: self.control.0 || self.control.1,
            alt: self.alt.0 || self.alt.1,
            super_: self.super_.0 || self.super_.1,
        };
        // Not while every key goes to another computer, which says its own, nor
        // while a shortcut is being captured: the shortcuts page says it.
        let said_elsewhere = self.shared.remote.load(Ordering::SeqCst) || self.shared.capturing();
        if let Some(name) = crate::command_key(mods, sym).filter(|_| !said_elsewhere) {
            sink(InputEvent::CommandKey { name, cancels });
        }
        sink(InputEvent::KeyPressed { cancels, class, at: Instant::now() });
        if class == crate::KeyClass::Typing {
            self.typed_through(code, sink);
        }
    }

    /// A key that switches a lock was let go of: what the lock is now, as
    /// NVDA says the state of a toggle key once it was pressed. At the
    /// release: Caps Lock goes off only then. Not Caps Lock where it is an
    /// Auri key (its double press says it), nor a lock this keyboard has no
    /// modifier for, whose state nobody knows.
    fn lock_switched(&mut self, code: u8, sym: u32, sink: &impl Fn(InputEvent)) {
        if self.tables.auri_codes.contains_key(&code) || self.shared.remote.load(Ordering::SeqCst) || self.shared.capturing() {
            return;
        }
        let mask = match sym {
            keysym::CAPS_LOCK => u16::from(ModMask::LOCK),
            keysym::NUM_LOCK => self.tables.numlock,
            keysym::SCROLL_LOCK => self.tables.scrolllock,
            _ => return,
        };
        if mask == 0 {
            return;
        }
        let Some(state) = self.shared.conn.xkb_get_state(USE_CORE_KBD).ok().and_then(|c| c.reply().ok()) else { return };
        let on = u16::from(state.locked_mods) & mask != 0;
        let now = Instant::now();
        if self.lock_said.is_some_and(|(key, was, at)| key == sym && was == on && now.duration_since(at) < LOCK_TOLD_TWICE) {
            return;
        }
        self.lock_said = Some((sym, on, now));
        sink(match sym {
            keysym::CAPS_LOCK => InputEvent::CapsLock { on },
            keysym::NUM_LOCK => InputEvent::NumLock { on },
            _ => InputEvent::ScrollLock { on },
        });
    }

    /// The character a key just reported types for the application, while
    /// such characters are asked for: by the keyboard and the modifiers and
    /// the layout as the server has them now. Never while the keys go
    /// elsewhere, and never for a key that types none (a dead key).
    pub(super) fn typed_through(&self, code: u8, sink: &impl Fn(InputEvent)) {
        let shared = &self.shared;
        if !shared.typed_characters.load(Ordering::SeqCst) || shared.remote.load(Ordering::SeqCst) || shared.capturing() {
            return;
        }
        let Some(layout) = shared.layout() else { return };
        let Some(state) = shared.conn.xkb_get_state(USE_CORE_KBD).ok().and_then(|c| c.reply().ok()) else { return };
        let state = u16::from(state.mods) | (u16::from(state.group) & 3) << 13;
        if let Some(character) = layout.character(code, state).filter(|c| !c.is_control()) {
            sink(InputEvent::TypedThrough { character, at: Instant::now() });
        }
    }
}
