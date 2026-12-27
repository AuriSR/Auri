//! What the server says about keys: their names and the modifiers, and for
//! the keys of the groups every symbol a key carries.

use super::USE_CORE_KBD;
use crate::gesture::{keysym, naming_symbol};
use crate::layout::{self, Entry, Key, KeyType, Layout, OutOfRange};
use crate::{AuriKey, InputError};
use std::collections::HashMap;
use std::sync::Arc;
use x11rb::connection::Connection;
use x11rb::cookie::Cookie;
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{ConnectionExt as _, Mapping, ModMask};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

/// What the server says about keys, reloaded when the mapping changes.
pub(super) struct Tables {
    pub(super) min: u8,
    /// The keysym that names each keycode, from `min`.
    pub(super) syms: Vec<u32>,
    pub(super) auri_codes: HashMap<u8, AuriKey>,
    pub(super) numlock: u16,
    /// The modifier Scroll Lock locks, zero where it locks none (as on most keyboards under an X server).
    pub(super) scrolllock: u16,
    pub(super) alt: u16,
    pub(super) super_: u16,
    /// A key that is each of the eight modifiers (Shift first), zero where none is.
    pub(super) modifier_keys: [u8; 8],
}

impl Tables {
    pub(super) fn load(conn: &RustConnection, keys: &[AuriKey]) -> Result<Tables, InputError> {
        let x = |e: &dyn std::fmt::Display| InputError::X11(e.to_string());
        let setup = conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        // Both are asked before the first answer is read: one wait, not two.
        let map = conn.get_keyboard_mapping(min, max - min + 1).map_err(|e| x(&e))?;
        let mods = conn.get_modifier_mapping().map_err(|e| x(&e))?;
        let map = map.reply().map_err(|e| x(&e))?;
        let per = usize::from(map.keysyms_per_keycode).max(1);
        let syms: Vec<u32> = map.keysyms.chunks(per).map(naming_symbol).collect();
        let code_of = |sym: u32| syms.iter().position(|s| *s == sym).map(|i| min + i as u8);

        let mut auri_codes = HashMap::new();
        for key in keys {
            for (i, s) in syms.iter().enumerate() {
                if *s == key.keysym() {
                    auri_codes.insert(min + i as u8, *key);
                }
            }
        }

        let mods = mods.reply().map_err(|e| x(&e))?;
        let width = usize::from(mods.keycodes_per_modifier()).max(1);
        let mask_of = |codes: &[Option<u8>]| -> u16 {
            mods.keycodes
                .chunks(width)
                .enumerate()
                .find(|(_, row)| row.iter().any(|c| *c != 0 && codes.contains(&Some(*c))))
                .map(|(i, _)| 1u16 << i)
                .unwrap_or(0)
        };
        let or_default = |m: u16, d: ModMask| if m == 0 { u16::from(d) } else { m };
        let mut modifier_keys = [0u8; 8];
        for (row, key) in mods.keycodes.chunks(width).zip(modifier_keys.iter_mut()) {
            *key = row.iter().copied().find(|c| *c != 0).unwrap_or(0);
        }
        Ok(Tables {
            min,
            auri_codes,
            numlock: mask_of(&[code_of(0xff7f)]),
            scrolllock: mask_of(&[code_of(keysym::SCROLL_LOCK)]),
            alt: or_default(mask_of(&[code_of(keysym::ALT_L), code_of(keysym::META_L)]), ModMask::M1),
            super_: or_default(mask_of(&[code_of(keysym::SUPER_L), code_of(keysym::SUPER_R)]), ModMask::M4),
            modifier_keys,
            syms,
        })
    }

    pub(super) fn sym(&self, code: u8) -> u32 {
        code.checked_sub(self.min).and_then(|i| self.syms.get(usize::from(i))).copied().unwrap_or(0)
    }

    /// True when a key event's modifiers choose another level of the key
    /// than Shift and Caps Lock do: the level-3 modifier (AltGr) or another
    /// that is no shortcut and no lock is held. No gesture names that level:
    /// the key types what is there, and runs no command.
    pub(super) fn another_level(&self, state: u16) -> bool {
        let named = u16::from(ModMask::SHIFT) | u16::from(ModMask::LOCK) | u16::from(ModMask::CONTROL) | self.alt | self.super_ | self.numlock;
        state & 0xff & !named != 0
    }

    /// The modifiers of a key event that make a shortcut of a key (Shift,
    /// Control, Alt, Super), each with a key that is that modifier.
    pub(super) fn shortcut_modifiers(&self, state: u16) -> Vec<(u16, u8)> {
        let bits = [u16::from(ModMask::SHIFT), u16::from(ModMask::CONTROL), self.alt, self.super_];
        bits.into_iter()
            .filter(|bit| state & bit != 0)
            .filter_map(|bit| Some((bit, *self.modifier_keys.get(bit.trailing_zeros() as usize).filter(|code| **code != 0)?)))
            .collect()
    }
}

/// What is needed of the keyboard to take the keys of a group.
#[derive(Debug, Default)]
pub(super) struct Keyboard {
    pub min: u8,
    /// The symbol that names each keycode, from `min`.
    pub names: Vec<u32>,
    /// The combinations of lock modifiers (Caps Lock, Num Lock) a key must
    /// be taken with to be taken whatever is locked.
    pub locks: Vec<u16>,
    /// The modifier that Num Lock is.
    pub num_lock: u16,
    /// The modifier that Alt is.
    pub alt: u16,
    /// The modifiers that make a shortcut of a key that types.
    pub shortcut: u16,
    /// Shared with whoever reads what a key that was taken typed.
    pub layout: Arc<Layout>,
}

impl Keyboard {
    pub(super) fn read(conn: &RustConnection) -> Option<Keyboard> {
        let setup = conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        // All three are asked before the first answer is read: a key that
        // arrives meanwhile waits for one answer of the server, not three.
        let map = conn.get_keyboard_mapping(min, max - min + 1).ok()?;
        let mods = conn.get_modifier_mapping().ok()?;
        let described = ask_xkb(conn);
        let map = map.reply().ok()?;
        let per = usize::from(map.keysyms_per_keycode).max(1);
        let names: Vec<u32> = map.keysyms.chunks(per).map(naming_symbol).collect();
        let mods = mods.reply().ok()?;
        let width = usize::from(mods.keycodes_per_modifier()).max(1);
        // The modifier that the key named by one of these symbols is.
        let modifier = |symbols: &[u32], default: ModMask| -> u16 {
            let codes: Vec<u8> = names.iter().enumerate().filter(|(_, s)| symbols.contains(s)).map(|(i, _)| min + i as u8).collect();
            mods.keycodes
                .chunks(width)
                .enumerate()
                .find(|(_, row)| row.iter().any(|c| *c != 0 && codes.contains(c)))
                .map_or(u16::from(default), |(i, _)| 1u16 << i)
        };
        let num_lock = modifier(&[keysym::NUM_LOCK], ModMask::M2);
        let alt = modifier(&[keysym::ALT_L], ModMask::M1);
        let super_ = modifier(&[keysym::SUPER_L, keysym::SUPER_R], ModMask::M4);
        let layout = match described.and_then(|answer| answer.reply().ok()).and_then(xkb_layout) {
            Some(l) => l,
            None => {
                tracing::debug!("the keyboard extension did not describe the keyboard: the core mapping is used");
                let level3 = modifier(&[keysym::ISO_LEVEL3_SHIFT, 0xff7e], ModMask::M5);
                Layout::from_core(min, per, &map.keysyms, level3, num_lock)
            }
        };
        Some(Keyboard {
            min,
            names,
            locks: vec![0, layout::LOCK, num_lock, layout::LOCK | num_lock],
            num_lock,
            alt,
            shortcut: layout::CONTROL | alt | super_,
            layout: Arc::new(layout),
        })
    }
}

/// What an event says of the keyboard: nothing (`None`), that it changed,
/// or (`true`) that it has a new description as a whole.
pub(super) fn keyboard_notice(event: &Event) -> Option<bool> {
    match event {
        Event::XkbNewKeyboardNotify(_) => Some(true),
        // The buttons of the pointer are no part of the keyboard.
        Event::MappingNotify(m) if m.request == Mapping::POINTER => None,
        Event::XkbMapNotify(_) | Event::MappingNotify(_) => Some(false),
        _ => None,
    }
}

/// Ask the keyboard extension for the keyboard: for every key the symbols
/// of each layout and the type that chooses among them.
fn ask_xkb(conn: &RustConnection) -> Option<Cookie<'_, RustConnection, xkb::GetMapReply>> {
    let none = xkb::VMod::from(0u16);
    let parts = xkb::MapPart::KEY_TYPES | xkb::MapPart::KEY_SYMS;
    conn.xkb_get_map(USE_CORE_KBD, parts, xkb::MapPart::from(0u16), 0, 0, 0, 0, 0, 0, 0, 0, none, 0, 0, 0, 0, 0, 0).ok()
}

/// The keyboard as the keyboard extension describes it.
fn xkb_layout(reply: xkb::GetMapReply) -> Option<Layout> {
    if reply.first_type != 0 {
        return None;
    }
    let types = reply.map.types_rtrn?.into_iter().map(key_type).collect();
    let keys = reply.map.syms_rtrn?.into_iter().map(key).collect();
    Some(Layout { min: reply.first_key_sym, types, keys })
}

fn key_type(t: xkb::KeyType) -> KeyType {
    let preserve = |i: usize| t.preserve.get(i).map_or(0, |p| u16::from(p.mask));
    let map = t.map.iter().enumerate().filter(|(_, e)| e.active).map(|(i, e)| Entry {
        mods: u16::from(e.mods_mask),
        level: e.level,
        preserve: preserve(i),
    });
    KeyType { mask: u16::from(t.mods_mask), map: map.collect() }
}

fn key(k: xkb::KeySymMap) -> Key {
    let (count, width) = (usize::from(k.group_info & 0x0f).min(4), usize::from(k.width));
    let groups = (0..count).map(|g| (usize::from(k.kt_index[g]), k.syms.iter().skip(g * width).take(width).copied().collect())).collect();
    let out_of_range = match k.group_info & 0xc0 {
        0x80 => OutOfRange::Redirect((k.group_info >> 4) & 3),
        0x40 => OutOfRange::Clamp,
        _ => OutOfRange::Wrap,
    };
    Key { groups, out_of_range }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_3_modifier_chooses_another_level_and_shift_and_the_locks_do_not() {
        // Mod1 is Alt, Mod2 Num Lock, Mod4 Super, Mod5 the level-3 modifier.
        let tables = Tables {
            min: 8,
            syms: Vec::new(),
            auri_codes: HashMap::new(),
            numlock: u16::from(ModMask::M2),
            scrolllock: 0,
            alt: u16::from(ModMask::M1),
            super_: u16::from(ModMask::M4),
            modifier_keys: [0; 8],
        };
        let m = |mask: ModMask| u16::from(mask);
        assert!(!tables.another_level(0));
        assert!(!tables.another_level(m(ModMask::SHIFT) | m(ModMask::LOCK) | m(ModMask::M2)));
        assert!(!tables.another_level(m(ModMask::CONTROL) | m(ModMask::M1) | m(ModMask::M4)));
        assert!(tables.another_level(m(ModMask::M5)));
        assert!(tables.another_level(m(ModMask::M5) | m(ModMask::SHIFT)));
        // The group a layout is in is no modifier.
        assert!(!tables.another_level(1 << 13));
    }
}
