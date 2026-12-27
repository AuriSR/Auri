//! Typing for Auri itself through XTEST (braille input, as NVDA's
//! `sendChars` and its emulated gestures): each character pressed on the key
//! of the layout in use that types it, a key pressed with its modifiers. The
//! keys go through the server as the keyboard's do: one that is Auri's
//! (the Auri key with another, a key of browse mode) runs its command.

use super::shared::Shared;
use super::tables::Keyboard;
use super::USE_CORE_KBD;
use crate::gesture::keysym;
use crate::typing::{key_presses, text_presses, ModifierKeys, Presses};
use std::sync::Arc;
use x11rb::connection::Connection as _;
use x11rb::protocol::xkb::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;

/// The other key that chooses the third level on old keyboard descriptions.
const MODE_SWITCH: u32 = 0xff7e;

/// Types for Auri.
#[derive(Clone)]
pub struct Typist(pub(super) Arc<Shared>);

/// The keyboard as it is now: the layout, the keys that are modifiers, the
/// layout in use and the locks on.
struct Now {
    keyboard: Keyboard,
    keys: ModifierKeys,
    group: usize,
    locked: u16,
}

impl Typist {
    /// Type `text` where the caret is. False when it could not be: a
    /// character is on no key of the layout, or the keys are Auri's no more.
    pub fn text(&self, text: &str) -> bool {
        let Some(now) = self.now() else { return false };
        let Some(presses) = text_presses(&now.keyboard.layout, &now.keys, text, now.group, now.locked) else { return false };
        presses.iter().all(|p| self.press(p))
    }

    /// Press `key` (a character, or a key's name) with the modifiers named.
    pub fn key(&self, key: &str, modifiers: &[&str]) -> bool {
        let Some(now) = self.now() else { return false };
        let Some(presses) = key_presses(&now.keyboard.layout, &now.keys, key, modifiers, now.group, now.locked) else { return false };
        self.press(&presses)
    }

    /// The same, for one who may not run every command (Auri Agent): a key
    /// that is bound to a command `may` refuses is not pressed, as the
    /// server would hand it to Auri like the keyboard's own.
    pub fn key_when(&self, key: &str, modifiers: &[&str], may: &dyn Fn(&str) -> bool) -> bool {
        let chord = modifiers.iter().copied().chain([key]).collect::<Vec<_>>().join("+");
        let keymap = self.0.keymap.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let bound = crate::gesture::Gesture::parse(&chord).and_then(|gesture| keymap.command(&gesture).map(str::to_string));
        if bound.is_some_and(|id| !may(&id)) {
            return false;
        }
        self.key(key, modifiers)
    }

    fn now(&self) -> Option<Now> {
        let shared = &self.0;
        if shared.stop.load(std::sync::atomic::Ordering::SeqCst) {
            return None;
        }
        let state = shared.conn.xkb_get_state(USE_CORE_KBD).ok()?;
        let mods = shared.conn.get_modifier_mapping().ok()?;
        let keyboard = Keyboard::read(&shared.conn)?;
        let state = state.reply().ok()?;
        let mods = mods.reply().ok()?;
        let code_of =
            |syms: &[u32]| -> u8 { keyboard.names.iter().position(|s| syms.contains(s)).map_or(0, |i| keyboard.min.saturating_add(i as u8)) };
        let level3 = code_of(&[keysym::ISO_LEVEL3_SHIFT, MODE_SWITCH]);
        let width = usize::from(mods.keycodes_per_modifier()).max(1);
        let level3_bit = mods.keycodes.chunks(width).position(|row| level3 != 0 && row.contains(&level3)).map_or(0, |i| 1u16 << i);
        let keys = ModifierKeys {
            shift: code_of(&[keysym::SHIFT_L, keysym::SHIFT_R]),
            control: code_of(&[keysym::CONTROL_L, keysym::CONTROL_R]),
            alt: code_of(&[keysym::ALT_L, keysym::META_L]),
            super_: code_of(&[keysym::SUPER_L, keysym::SUPER_R]),
            level3,
            level3_bit,
            auri: code_of(&shared.auri_syms),
        };
        // Caps Lock and Num Lock as they are locked now.
        let locked = u16::from(state.locked_mods) & (crate::layout::LOCK | keyboard.num_lock);
        Some(Now { group: usize::from(u8::from(state.locked_group)), keyboard, keys, locked })
    }

    /// The keys down in order, then up in the reverse order.
    fn press(&self, presses: &Presses) -> bool {
        let conn = &self.0.conn;
        let root = self.0.root;
        let mut sent = true;
        for code in &presses.codes {
            sent &= conn.xtest_fake_input(KEY_PRESS_EVENT, *code, 0, root, 0, 0, 0).is_ok();
        }
        for code in presses.codes.iter().rev() {
            sent &= conn.xtest_fake_input(KEY_RELEASE_EVENT, *code, 0, root, 0, 0, 0).is_ok();
        }
        sent && conn.flush().is_ok()
    }
}
