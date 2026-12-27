//! Keys between computers. The protocol names a key as the Windows
//! keyboard hook does: a virtual-key code, a scan code (PC set 1) and
//! whether it is extended. Linux names it by its evdev code (an X key code
//! less 8), which is where the key is: the scan code and the extended flag
//! follow from it. The virtual-key code does too, outside the block of
//! letters and digits, where Windows takes it from the layout: there it is
//! the letter or digit the key types on its first level, as Windows layouts
//! assign them, and the key of a US layout otherwise.
//!
//! The tables are those of the Windows keyboard hook, as NVDA reads keys on
//! Linux. A key Auri gets is typed by its virtual-key code, as Windows'
//! SendInput types it: a letter is the key that types that letter here.

/// Windows virtual-key codes used here.
pub mod vk {
    pub const SHIFT: u32 = 0x10;
    pub const CONTROL: u32 = 0x11;
    pub const MENU: u32 = 0x12;
    pub const NUMPAD0: u32 = 0x60;
    pub const F1: u32 = 0x70;
    pub const F13: u32 = 0x7C;
    pub const LSHIFT: u32 = 0xA0;
    pub const RSHIFT: u32 = 0xA1;
    pub const LCONTROL: u32 = 0xA2;
    pub const RCONTROL: u32 = 0xA3;
    pub const LMENU: u32 = 0xA4;
    pub const RMENU: u32 = 0xA5;
    pub const LWIN: u32 = 0x5B;
    pub const RWIN: u32 = 0x5C;
    pub const NONE: u32 = 0xFF;
}

/// The scan code Windows gives the left Control it reports with AltGr.
pub const ALTGR_CONTROL_SCAN: u32 = 0x21D;

/// evdev code, set 1 scan code, extended, virtual-key code: keys whose code is where they are.
const FIXED: &[(u16, u32, bool, u32)] = &[
    (1, 0x01, false, 0x1B),
    (14, 0x0E, false, 0x08),
    (15, 0x0F, false, 0x09),
    (28, 0x1C, false, 0x0D),
    (29, 0x1D, false, vk::LCONTROL),
    (42, 0x2A, false, vk::LSHIFT),
    (54, 0x36, false, vk::RSHIFT),
    (55, 0x37, false, 0x6A),
    (56, 0x38, false, vk::LMENU),
    (57, 0x39, false, 0x20),
    (58, 0x3A, false, 0x14),
    // The Windows hook reports Num Lock as extended and Pause as not, though the scan codes say otherwise.
    (69, 0x45, true, 0x90),
    (70, 0x46, false, 0x91),
    (74, 0x4A, false, 0x6D),
    (78, 0x4E, false, 0x6B),
    (87, 0x57, false, vk::F1 + 10),
    (88, 0x58, false, vk::F1 + 11),
    (96, 0x1C, true, 0x0D),
    (97, 0x1D, true, vk::RCONTROL),
    (98, 0x35, true, 0x6F),
    (99, 0x37, true, 0x2C),
    (100, 0x38, true, vk::RMENU),
    (102, 0x47, true, 0x24),
    (103, 0x48, true, 0x26),
    (104, 0x49, true, 0x21),
    (105, 0x4B, true, 0x25),
    (106, 0x4D, true, 0x27),
    (107, 0x4F, true, 0x23),
    (108, 0x50, true, 0x28),
    (109, 0x51, true, 0x22),
    (110, 0x52, true, 0x2D),
    (111, 0x53, true, 0x2E),
    (113, 0x20, true, 0xAD),
    (114, 0x2E, true, 0xAE),
    (115, 0x30, true, 0xAF),
    (119, 0x45, false, 0x13),
    (121, 0x7E, false, 0x6C),
    (125, 0x5B, true, vk::LWIN),
    (126, 0x5C, true, vk::RWIN),
    (127, 0x5D, true, 0x5D),
    (128, 0x68, true, 0xA9),
    (140, 0x21, true, 0xB7),
    (142, 0x5F, true, 0x5F),
    (155, 0x6C, true, 0xB4),
    (156, 0x66, true, 0xAB),
    (157, 0x6B, true, 0xB6),
    (158, 0x6A, true, 0xA6),
    (159, 0x69, true, 0xA7),
    (163, 0x19, true, 0xB0),
    (164, 0x22, true, 0xB3),
    (165, 0x10, true, 0xB1),
    (166, 0x24, true, 0xB2),
    (172, 0x32, true, 0xAC),
    (173, 0x67, true, 0xA8),
    (200, 0x22, true, 0xB3),
    (201, 0x22, true, 0xB3),
    (217, 0x65, true, 0xAA),
    (226, 0x6D, true, 0xB5),
];

/// Scan codes of F13 to F24, evdev codes 183 to 194.
const F13_SCANS: [u32; 12] = [0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E, 0x76];

/// The keypad: evdev code, scan code, code with Num Lock on, code with it off. Never extended.
const NUMPAD: &[(u16, u32, u32, u32)] = &[
    (71, 0x47, vk::NUMPAD0 + 7, 0x24),
    (72, 0x48, vk::NUMPAD0 + 8, 0x26),
    (73, 0x49, vk::NUMPAD0 + 9, 0x21),
    (75, 0x4B, vk::NUMPAD0 + 4, 0x25),
    (76, 0x4C, vk::NUMPAD0 + 5, 0x0C),
    (77, 0x4D, vk::NUMPAD0 + 6, 0x27),
    (79, 0x4F, vk::NUMPAD0 + 1, 0x23),
    (80, 0x50, vk::NUMPAD0 + 2, 0x28),
    (81, 0x51, vk::NUMPAD0 + 3, 0x22),
    (82, 0x52, vk::NUMPAD0, 0x2D),
    (83, 0x53, 0x6E, 0x2E),
];

/// The block of letters and digits: evdev code, scan code, the code a US layout gives the key.
const LAYOUT: &[(u16, u32, u32)] = &[
    (2, 0x02, b'1' as u32),
    (3, 0x03, b'2' as u32),
    (4, 0x04, b'3' as u32),
    (5, 0x05, b'4' as u32),
    (6, 0x06, b'5' as u32),
    (7, 0x07, b'6' as u32),
    (8, 0x08, b'7' as u32),
    (9, 0x09, b'8' as u32),
    (10, 0x0A, b'9' as u32),
    (11, 0x0B, b'0' as u32),
    (12, 0x0C, 0xBD),
    (13, 0x0D, 0xBB),
    (16, 0x10, b'Q' as u32),
    (17, 0x11, b'W' as u32),
    (18, 0x12, b'E' as u32),
    (19, 0x13, b'R' as u32),
    (20, 0x14, b'T' as u32),
    (21, 0x15, b'Y' as u32),
    (22, 0x16, b'U' as u32),
    (23, 0x17, b'I' as u32),
    (24, 0x18, b'O' as u32),
    (25, 0x19, b'P' as u32),
    (26, 0x1A, 0xDB),
    (27, 0x1B, 0xDD),
    (30, 0x1E, b'A' as u32),
    (31, 0x1F, b'S' as u32),
    (32, 0x20, b'D' as u32),
    (33, 0x21, b'F' as u32),
    (34, 0x22, b'G' as u32),
    (35, 0x23, b'H' as u32),
    (36, 0x24, b'J' as u32),
    (37, 0x25, b'K' as u32),
    (38, 0x26, b'L' as u32),
    (39, 0x27, 0xBA),
    (40, 0x28, 0xDE),
    (41, 0x29, 0xC0),
    (43, 0x2B, 0xDC),
    (44, 0x2C, b'Z' as u32),
    (45, 0x2D, b'X' as u32),
    (46, 0x2E, b'C' as u32),
    (47, 0x2F, b'V' as u32),
    (48, 0x30, b'B' as u32),
    (49, 0x31, b'N' as u32),
    (50, 0x32, b'M' as u32),
    (51, 0x33, 0xBC),
    (52, 0x34, 0xBE),
    (53, 0x35, 0xBF),
    (86, 0x56, 0xE2),
    (89, 0x73, 0xC1),
];

/// A key as the protocol names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireKey {
    pub vk: u32,
    pub scan: u32,
    pub extended: bool,
}

/// What the layout in use types on a key, on its first level: the
/// character, when it is one. Asked of the alphanumeric block only.
pub trait Layout {
    fn first_level(&self, evdev: u16) -> Option<char>;
}

/// A US layout: the codes of the table as they are.
pub struct UsLayout;

impl Layout for UsLayout {
    fn first_level(&self, _evdev: u16) -> Option<char> {
        None
    }
}

/// The code Windows gives a key of the letter block in this layout: its
/// letter, or a digit on its first level (as on the French number row,
/// whose digits are shifted, Windows still names the key by the digit: a
/// layout that does not say gives the US code).
fn layout_vk(evdev: u16, us_vk: u32, layout: &dyn Layout) -> u32 {
    match layout.first_level(evdev) {
        Some(c) if c.is_ascii_alphabetic() => u32::from(c.to_ascii_uppercase()),
        Some(c) if c.is_ascii_digit() => u32::from(c),
        _ => us_vk,
    }
}

/// The key with this evdev code, as the protocol names it, with Num Lock
/// on or off. `vk::NONE` for a key Windows has no code for.
pub fn from_evdev(evdev: u16, num_lock: bool, layout: &dyn Layout) -> WireKey {
    if let Some(&(_, scan, extended, vk)) = FIXED.iter().find(|k| k.0 == evdev) {
        return WireKey { vk, scan, extended };
    }
    if (59..69).contains(&evdev) {
        return WireKey { vk: vk::F1 + u32::from(evdev - 59), scan: 0x3B + u32::from(evdev - 59), extended: false };
    }
    if (183..195).contains(&evdev) {
        let i = usize::from(evdev - 183);
        return WireKey { vk: vk::F13 + i as u32, scan: F13_SCANS[i], extended: false };
    }
    if let Some(&(_, scan, on, off)) = NUMPAD.iter().find(|k| k.0 == evdev) {
        return WireKey { vk: if num_lock { on } else { off }, scan, extended: false };
    }
    if let Some(&(_, scan, us)) = LAYOUT.iter().find(|k| k.0 == evdev) {
        return WireKey { vk: layout_vk(evdev, us, layout), scan, extended: false };
    }
    WireKey { vk: vk::NONE, scan: u32::from(evdev & 0xFF), extended: false }
}

/// The key to press here for a key the protocol names: found by its code,
/// as Windows' SendInput types it (a letter is the key that types that
/// letter in the layout in use). `None` for a key that is typed as nothing:
/// Windows' "no key" (sent so that a modifier is not taken as pressed
/// alone), the left Control Windows reports with AltGr (right Alt alone is
/// AltGr here, and with Control the next letter would be a shortcut), and a
/// code no key has.
pub fn to_evdev(key: WireKey, layout: &dyn Layout) -> Option<u16> {
    if key.vk == vk::NONE || key.vk == 0 {
        return None;
    }
    if key.vk == vk::LCONTROL && key.scan == ALTGR_CONTROL_SCAN {
        return None;
    }
    // A modifier named without its side is its left one.
    let code = match key.vk {
        vk::SHIFT => vk::LSHIFT,
        vk::CONTROL => vk::LCONTROL,
        vk::MENU => vk::LMENU,
        other => other,
    };
    if let Some(found) = FIXED.iter().find(|k| k.3 == code && k.2 == key.extended) {
        return Some(found.0);
    }
    if (vk::F1..vk::F1 + 10).contains(&code) {
        return u16::try_from(code - vk::F1 + 59).ok();
    }
    if (vk::F13..vk::F13 + 12).contains(&code) {
        return u16::try_from(code - vk::F13 + 183).ok();
    }
    if !key.extended {
        if let Some(found) = NUMPAD.iter().find(|k| k.2 == code || k.3 == code) {
            return Some(found.0);
        }
    }
    if let Some(found) = FIXED.iter().find(|k| k.3 == code) {
        return Some(found.0);
    }
    LAYOUT.iter().find(|k| layout_vk(k.0, k.2, layout) == code).map(|k| k.0)
}

/// True for the modifier keys, by code.
pub fn is_modifier(vk: u32) -> bool {
    matches!(vk, vk::SHIFT | vk::CONTROL | vk::MENU | vk::LSHIFT..=vk::RMENU | vk::LWIN | vk::RWIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layout whose first level of the letter block is French: A and Q, Z and W swapped.
    struct French;
    impl Layout for French {
        fn first_level(&self, evdev: u16) -> Option<char> {
            match evdev {
                16 => Some('a'),
                30 => Some('q'),
                17 => Some('z'),
                44 => Some('w'),
                // The number row types symbols unshifted.
                2 => Some('&'),
                _ => None,
            }
        }
    }

    #[test]
    fn keys_are_named_as_the_windows_hook_names_them() {
        assert_eq!(from_evdev(30, false, &UsLayout), WireKey { vk: b'A' as u32, scan: 0x1E, extended: false });
        assert_eq!(from_evdev(28, false, &UsLayout), WireKey { vk: 0x0D, scan: 0x1C, extended: false });
        assert_eq!(from_evdev(96, false, &UsLayout), WireKey { vk: 0x0D, scan: 0x1C, extended: true });
        assert_eq!(from_evdev(103, false, &UsLayout), WireKey { vk: 0x26, scan: 0x48, extended: true });
        assert_eq!(from_evdev(110, false, &UsLayout), WireKey { vk: 0x2D, scan: 0x52, extended: true });
        assert_eq!(from_evdev(59, false, &UsLayout), WireKey { vk: 0x70, scan: 0x3B, extended: false });
        assert_eq!(from_evdev(88, false, &UsLayout).vk, 0x7B);
        assert_eq!(from_evdev(183, false, &UsLayout), WireKey { vk: 0x7C, scan: 0x64, extended: false });
    }

    #[test]
    fn the_keypad_is_named_by_num_lock() {
        assert_eq!(from_evdev(72, true, &UsLayout).vk, vk::NUMPAD0 + 8);
        assert_eq!(from_evdev(72, false, &UsLayout).vk, 0x26);
        assert!(!from_evdev(72, false, &UsLayout).extended);
    }

    #[test]
    fn a_letter_key_is_named_by_the_letter_it_types() {
        assert_eq!(from_evdev(16, false, &French).vk, b'A' as u32);
        assert_eq!(from_evdev(30, false, &French).vk, b'Q' as u32);
        // A key that types no letter or digit keeps the US code.
        assert_eq!(from_evdev(2, false, &French).vk, b'1' as u32);
    }

    #[test]
    fn a_key_received_is_typed_by_its_code() {
        let a = WireKey { vk: b'A' as u32, scan: 0x1E, extended: false };
        assert_eq!(to_evdev(a, &UsLayout), Some(30));
        // In French, the A is the key where a US layout has Q.
        assert_eq!(to_evdev(a, &French), Some(16));
        let up = WireKey { vk: 0x26, scan: 0x48, extended: true };
        assert_eq!(to_evdev(up, &UsLayout), Some(103));
        let keypad_up = WireKey { vk: 0x26, scan: 0x48, extended: false };
        assert_eq!(to_evdev(keypad_up, &UsLayout), Some(72));
        assert_eq!(to_evdev(WireKey { vk: 0x0D, scan: 0x1C, extended: true }, &UsLayout), Some(96));
        assert_eq!(to_evdev(WireKey { vk: vk::SHIFT, scan: 0x2A, extended: false }, &UsLayout), Some(42));
        assert_eq!(to_evdev(WireKey { vk: vk::F1 + 4, scan: 0x3F, extended: false }, &UsLayout), Some(63));
    }

    #[test]
    fn what_types_nothing_is_not_typed() {
        assert_eq!(to_evdev(WireKey { vk: vk::NONE, scan: 0, extended: false }, &UsLayout), None);
        assert_eq!(to_evdev(WireKey { vk: vk::LCONTROL, scan: ALTGR_CONTROL_SCAN, extended: false }, &UsLayout), None);
        assert_eq!(to_evdev(WireKey { vk: 0x07, scan: 0, extended: false }, &UsLayout), None);
    }

    #[test]
    fn every_key_named_from_here_is_typed_back_as_itself() {
        for evdev in 1u16..=226 {
            for num_lock in [false, true] {
                let key = from_evdev(evdev, num_lock, &UsLayout);
                if key.vk == vk::NONE {
                    continue;
                }
                let back = to_evdev(key, &UsLayout).unwrap_or_else(|| panic!("evdev {evdev}"));
                // Keys that share a code type as the first of them (the media keys 164, 200, 201).
                assert_eq!(from_evdev(back, num_lock, &UsLayout).vk, key.vk, "evdev {evdev}");
            }
        }
    }
}
