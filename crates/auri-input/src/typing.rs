//! Typing for Auri itself, as the keyboard would type: the characters
//! braille input makes, and the keys it presses (NVDA's `sendChars` and its
//! emulated gestures). Which key types a character is read from the layout
//! in use; the backends press it (XTEST, or the key helper's virtual
//! keyboard). A character no key of the layout types is not typed: the
//! state owner then inserts it through the accessibility interface.

use crate::gesture::{key_from_name, keysym};
use crate::layout::{Layout, SHIFT};

/// The keys that type a character or press a key, in order: down, then up
/// in the reverse order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Presses {
    /// Keycodes (X's: the evdev code plus 8), the modifiers first.
    pub codes: Vec<u8>,
}

/// The keys that are the modifiers, by keycode; zero where there is none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModifierKeys {
    pub shift: u8,
    pub control: u8,
    pub alt: u8,
    pub super_: u8,
    /// The level-3 modifier (AltGr), and its modifier bit.
    pub level3: u8,
    pub level3_bit: u16,
    /// One of Auri's own keys.
    pub auri: u8,
}

impl Layout {
    /// The key that types `c` in the layout `group` with the locks `locked`
    /// on, and the modifiers it is pressed with (Shift, the level-3
    /// modifier `level3`): the fewest modifiers, then the lowest keycode
    /// (the row of digits before the keypad).
    pub fn key_typing(&self, c: char, group: usize, level3: u16, locked: u16) -> Option<(u8, u16)> {
        let group_bits = ((group as u16) & 3) << 13;
        let extras: &[u16] = if level3 == 0 { &[0, SHIFT] } else { &[0, SHIFT, level3, level3 | SHIFT] };
        for extra in extras {
            for i in 0..self.keys.len() {
                let Ok(code) = u8::try_from(usize::from(self.min) + i) else { break };
                if self.character(code, extra | locked | group_bits) == Some(c) {
                    return Some((code, *extra));
                }
            }
        }
        None
    }

    /// The key whose first level in the layout `group` is the symbol `sym`.
    pub fn key_of_symbol(&self, sym: u32, group: usize) -> Option<u8> {
        let group_bits = ((group as u16) & 3) << 13;
        (0..self.keys.len()).find_map(|i| {
            let code = u8::try_from(usize::from(self.min) + i).ok()?;
            (self.symbol(code, group_bits).0 == sym).then_some(code)
        })
    }
}

/// The keys that type `text`, a character at a time; `None` when one of its
/// characters is on no key of the layout.
pub fn text_presses(layout: &Layout, keys: &ModifierKeys, text: &str, group: usize, locked: u16) -> Option<Vec<Presses>> {
    let mut out = Vec::new();
    for c in text.chars() {
        // A line end is Enter, a tab Tab: no layout types them as characters.
        let named = match c {
            '\n' | '\r' => Some(keysym::RETURN),
            '\t' => Some(keysym::TAB),
            _ => None,
        };
        if let Some(sym) = named {
            out.push(Presses { codes: vec![layout.key_of_symbol(sym, group)?] });
            continue;
        }
        let (code, extra) = layout.key_typing(c, group, keys.level3_bit, locked)?;
        let mut codes = Vec::new();
        if extra & SHIFT != 0 {
            codes.push(Some(keys.shift).filter(|k| *k != 0)?);
        }
        if keys.level3_bit != 0 && extra & keys.level3_bit != 0 {
            codes.push(Some(keys.level3).filter(|k| *k != 0)?);
        }
        codes.push(code);
        out.push(Presses { codes });
    }
    Some(out)
}

/// The keys that press `key` (a character, or a key's name: `enter`,
/// `backspace`, `space`) with the modifiers named (`control`, `alt`,
/// `shift`, `super`, `auri`). A character that needs Shift on its key has
/// it added. `None` when a key or a modifier is not on the keyboard.
pub fn key_presses(layout: &Layout, keys: &ModifierKeys, key: &str, modifiers: &[&str], group: usize, locked: u16) -> Option<Presses> {
    let mut codes = Vec::new();
    let mut shift = false;
    for m in modifiers {
        let code = match *m {
            "shift" => {
                shift = true;
                keys.shift
            }
            "control" => keys.control,
            "alt" => keys.alt,
            "super" => keys.super_,
            "auri" => keys.auri,
            _ => return None,
        };
        codes.push(Some(code).filter(|c| *c != 0)?);
    }
    let mut chars = key.chars();
    let code = match (chars.next(), chars.next()) {
        (Some(c), None) => {
            let (code, extra) = layout.key_typing(c, group, keys.level3_bit, locked)?;
            if extra & SHIFT != 0 && !shift {
                codes.push(Some(keys.shift).filter(|k| *k != 0)?);
            }
            if keys.level3_bit != 0 && extra & keys.level3_bit != 0 {
                codes.push(Some(keys.level3).filter(|k| *k != 0)?);
            }
            code
        }
        _ => layout.key_of_symbol(key_from_name(key)?, group)?,
    };
    codes.push(code);
    Some(Presses { codes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Entry, Key, KeyType, OutOfRange, LOCK};

    const L3: u16 = 1 << 7;

    /// An American layout and a Turkish one: keycode 8 is q, 9 is i (ı on
    /// the Turkish layout), 10 is 1, 11 Return, 12 Space, 13 keypad 1, 14 a.
    fn keyboard() -> Layout {
        let entry = |mods, level| Entry { mods, level, preserve: 0 };
        let two_level = KeyType { mask: SHIFT, map: vec![entry(SHIFT, 1)] };
        let alphabetic = KeyType { mask: SHIFT | LOCK, map: vec![entry(SHIFT, 1), entry(LOCK, 1)] };
        let four_level = KeyType { mask: SHIFT | L3, map: vec![entry(SHIFT, 1), entry(L3, 2), entry(SHIFT | L3, 3)] };
        let one_level = KeyType::default();
        let key = |groups: Vec<(usize, Vec<u32>)>| Key { groups, out_of_range: OutOfRange::Wrap };
        let c = |s: &str| s.chars().map(|c| if (c as u32) < 0x100 { c as u32 } else { 0x0100_0000 + c as u32 }).collect::<Vec<_>>();
        Layout {
            min: 8,
            types: vec![two_level, alphabetic, four_level, one_level],
            keys: vec![
                key(vec![(1, c("qQ")), (2, c("qQ@Ω"))]),
                key(vec![(1, c("iI")), (1, c("ıI"))]),
                key(vec![(0, c("1!")), (2, c("1!>¡"))]),
                key(vec![(3, vec![keysym::RETURN])]),
                key(vec![(3, vec![keysym::SPACE])]),
                key(vec![(0, vec![0xff9c, 0xffb1])]),
                key(vec![(1, c("aA"))]),
            ],
        }
    }

    const KEYS: ModifierKeys = ModifierKeys { shift: 50, control: 37, alt: 64, super_: 133, level3: 92, level3_bit: L3, auri: 118 };

    #[test]
    fn each_character_is_typed_by_its_key_with_the_fewest_modifiers() {
        let k = keyboard();
        let codes = |text: &str, group: usize, locked: u16| {
            text_presses(&k, &KEYS, text, group, locked).map(|p| p.into_iter().map(|p| p.codes).collect::<Vec<_>>())
        };
        assert_eq!(codes("qI1!\n", 0, 0), Some(vec![vec![8], vec![50, 9], vec![10], vec![50, 10], vec![11]]));
        // The Turkish layout: ı is a key of its own, @ is AltGr+q.
        assert_eq!(codes("ı@", 1, 0), Some(vec![vec![9], vec![92, 8]]));
        // With Caps Lock on, a capital takes no Shift, and a small letter does.
        assert_eq!(codes("Qq", 0, LOCK), Some(vec![vec![8], vec![50, 8]]));
        // A character no key types.
        assert_eq!(codes("q€", 0, 0), None);
    }

    #[test]
    fn a_key_is_pressed_with_its_modifiers() {
        let k = keyboard();
        let keys = |key: &str, modifiers: &[&str]| key_presses(&k, &KEYS, key, modifiers, 0, 0).map(|p| p.codes);
        assert_eq!(keys("a", &["control"]), Some(vec![37, 14]));
        assert_eq!(keys("enter", &[]), Some(vec![11]));
        assert_eq!(keys("space", &["control", "shift"]), Some(vec![37, 50, 12]));
        // A capital has Shift added; Auri's key makes a command of it.
        assert_eq!(keys("A", &[]), Some(vec![50, 14]));
        assert_eq!(keys("q", &["auri"]), Some(vec![118, 8]));
        assert_eq!(keys("f13", &[]), None);
        assert_eq!(keys("a", &["hyper"]), None);
    }
}
