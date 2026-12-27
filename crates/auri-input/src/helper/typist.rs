//! Typing for Auri itself in a Wayland session (braille input, as NVDA's
//! `sendChars` and its emulated gestures): each character pressed on the key
//! of the layout in use that types it, on the helper's virtual keyboard. The
//! keys of that keyboard never come back to Auri: a key that is Auri's here
//! (the Auri key with another, a key of browse mode) runs its command
//! instead of being typed.

use super::keyboard::{Keyboard, Kind, Level};
use super::machine::Meaning;
use super::shared::Shared;
use crate::gesture::{key_from_name, keysym};
use crate::{Gesture, Mods};
use std::sync::Arc;

/// Types for Auri.
#[derive(Clone)]
pub struct Typist(pub(super) Arc<Shared>);

/// The keys down in order, then up in the reverse order.
fn strokes(codes: &[u16]) -> Vec<(u16, bool)> {
    codes.iter().map(|c| (*c, true)).chain(codes.iter().rev().map(|c| (*c, false))).collect()
}

/// The modifier keys a level is chosen with, then the key.
fn with_level(keyboard: &Keyboard, code: u16, level: Level, held: &[u16]) -> Option<Vec<u16>> {
    let mut codes = held.to_vec();
    if level.shift && !held.iter().any(|c| keyboard.kind(*c) == Some(Kind::Shift)) {
        codes.push(keyboard.modifier_key(Kind::Shift)?);
    }
    if level.level3 {
        codes.push(keyboard.modifier_key(Kind::Level3)?);
    }
    codes.push(code);
    Some(codes)
}

/// Whether `key`, a character, is typed with Shift ("H" is shift+h), Caps Lock or not, as NVDA
/// finds the key of a character (VkKeyScanEx): a command is looked for with it.
fn typed_with_shift(keyboard: &Keyboard, key: &str, num: bool) -> bool {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => keyboard.typing(c, false, num).is_some_and(|(_, level)| level.shift),
        _ => false,
    }
}

/// The symbol of a key named as a gesture names it: a character, or a key's name.
fn symbol_of(key: &str) -> Option<u32> {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(match u32::from(c) {
            n @ 0x20..=0x7e | n @ 0xa0..=0xff => n,
            n => 0x0100_0000 + n,
        }),
        _ => key_from_name(key),
    }
}

impl Typist {
    /// Type `text` where the caret is. False when a character is on no key
    /// of the layout, or the helper does not serve Auri. A character whose
    /// key is Auri's now (a key of browse mode, a prompt's) is Auri's.
    pub fn text(&self, text: &str) -> bool {
        if !self.0.captures() {
            return false;
        }
        let (keyboard, caps, num) = self.0.machine().for_typing();
        let mut events = Vec::new();
        for c in text.chars() {
            let codes = match c {
                '\n' | '\r' => keyboard.key_giving(keysym::RETURN).map(|k| vec![k]),
                '\t' => keyboard.key_giving(keysym::TAB).map(|k| vec![k]),
                _ => match keyboard.typing(c, caps, num) {
                    Some((code, level)) => {
                        if self.for_auri(code, level, c, &mut events) {
                            continue;
                        }
                        with_level(&keyboard, code, level, &[])
                    }
                    None => None,
                },
            };
            let Some(codes) = codes else { return false };
            events.extend(strokes(&codes));
        }
        self.0.link.emit(&events);
        true
    }

    /// Whether the key typing `c` is Auri's now: then its command runs or the
    /// character goes to Auri, after what was to be typed before it.
    fn for_auri(&self, code: u16, level: Level, c: char, events: &mut Vec<(u16, bool)>) -> bool {
        let meaning = self.0.machine().for_auri(code, level.shift, level.level3, c);
        match meaning {
            Some(Meaning::Command(id)) => {
                self.0.link.emit(&std::mem::take(events));
                self.0.run(id);
            }
            Some(Meaning::Typed(character)) => {
                self.0.link.emit(&std::mem::take(events));
                self.0.typed(character);
            }
            _ => return false,
        }
        true
    }

    /// Press `key` (a character, or a key's name) with the modifiers named.
    /// One of Auri's runs its command; nothing happens for an Auri chord
    /// that is bound to nothing.
    pub fn key(&self, key: &str, modifiers: &[&str]) -> bool {
        self.key_when(key, modifiers, &|_| true)
    }

    /// The same, for one who may not run every command (Auri Agent): a key
    /// that is bound to a command `may` refuses is not pressed.
    pub fn key_when(&self, key: &str, modifiers: &[&str], may: &dyn Fn(&str) -> bool) -> bool {
        let mut mods = Mods::default();
        for m in modifiers {
            match *m {
                "auri" => mods.auri = true,
                "control" => mods.control = true,
                "alt" => mods.alt = true,
                "shift" => mods.shift = true,
                "super" => mods.super_ = true,
                _ => return false,
            }
        }
        let Some(symbol) = symbol_of(key) else { return false };
        // A character typed with Shift is looked for among Auri's commands with Shift; it is typed as it is (its
        // level gives it Shift where it needs one, and Caps Lock where that is on).
        let mut looked_for = mods;
        {
            let (keyboard, _, num) = self.0.machine().for_typing();
            looked_for.shift |= typed_with_shift(&keyboard, key, num);
        }
        let command = self.0.machine().command_for(&Gesture::new(looked_for, symbol));
        if let Some(id) = command {
            return may(&id) && self.0.run(id);
        }
        if mods.auri {
            return true;
        }
        let (keyboard, caps, num) = self.0.machine().for_typing();
        let kinds = [(mods.control, Kind::Control), (mods.alt, Kind::Alt), (mods.shift, Kind::Shift), (mods.super_, Kind::Super)];
        let mut held = Vec::new();
        for (on, kind) in kinds {
            if on {
                let Some(code) = keyboard.modifier_key(kind) else { return false };
                held.push(code);
            }
        }
        let mut chars = key.chars();
        let codes = match (chars.next(), chars.next()) {
            (Some(c), None) => match keyboard.typing(c, caps, num) {
                // A character by itself, as a typed one: a prompt's, or the application's.
                Some((code, level)) if held.is_empty() && self.0.captures() && self.for_auri(code, level, c, &mut Vec::new()) => return true,
                Some((code, level)) => with_level(&keyboard, code, level, &held),
                None => None,
            },
            _ => keyboard.key_giving(symbol).map(|code| held.iter().copied().chain([code]).collect()),
        };
        let Some(codes) = codes else { return false };
        self.0.captures() && {
            self.0.link.emit(&strokes(&codes));
            true
        }
    }
}

/// Sends every key of this computer to another one, or types keys that
/// came from one (Remote Access), in a Wayland session.
#[derive(Clone)]
pub struct Remote(pub(super) Arc<Shared>);

impl Remote {
    /// Every key goes to the other computer (`true`), or to this one again.
    /// False when the keyboard is not Auri's: the helper let go of it, or a
    /// shortcut is being asked for.
    pub fn send_keys(&self, on: bool) -> bool {
        if !on {
            return self.0.machine().send_keys(false);
        }
        self.0.captures() && self.0.machine().send_keys(true)
    }

    /// Press or release the key with this evdev code, as the keyboard
    /// would: Auri takes it when it is Auri's, and the application gets
    /// the rest. False when it could not be typed.
    pub fn type_key(&self, code: u16, pressed: bool) -> bool {
        self.0.remote_type(code, pressed)
    }

    /// What the keys of the letter block type on their first level in the
    /// layout in use now, by evdev code.
    pub fn letters(&self) -> std::collections::HashMap<u16, char> {
        self.0.machine().letters()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capital_is_its_key_with_shift_and_a_small_letter_or_a_key_s_name_is_not() {
        let us = crate::helper::keyboard::tests::layout("us", "");
        assert!(typed_with_shift(&us, "H", false));
        assert!(typed_with_shift(&us, "!", false));
        assert!(!typed_with_shift(&us, "h", false));
        assert!(!typed_with_shift(&us, "enter", false));
    }
}
