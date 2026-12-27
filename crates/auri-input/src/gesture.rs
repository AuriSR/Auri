//! Normalized key chords.

use auri_braille::key_names;
use std::fmt;

/// A display's keys are shortcuts by BrlAPI's code of their command, which no key symbol reaches.
const DISPLAY_KEYS: u32 = 0x2000_0000;

/// X keysym values used by Auri.
pub mod keysym {
    pub const BACKSPACE: u32 = 0xff08;
    pub const DELETE: u32 = 0xffff;
    pub const KP_ENTER: u32 = 0xff8d;
    /// Keypad 5 without Num Lock.
    pub const KP_BEGIN: u32 = 0xff9d;
    pub const KP_5: u32 = 0xffb5;
    /// The keys of the keypad as they are named without Num Lock: 7, 4, 8, 6, 2, 9, 3, 1 and the decimal key.
    pub const KP_HOME: u32 = 0xff95;
    pub const KP_LEFT: u32 = 0xff96;
    pub const KP_UP: u32 = 0xff97;
    pub const KP_RIGHT: u32 = 0xff98;
    pub const KP_DOWN: u32 = 0xff99;
    pub const KP_PAGE_UP: u32 = 0xff9a;
    pub const KP_PAGE_DOWN: u32 = 0xff9b;
    pub const KP_END: u32 = 0xff9c;
    pub const KP_DELETE: u32 = 0xff9f;
    pub const KP_MULTIPLY: u32 = 0xffaa;
    pub const KP_ADD: u32 = 0xffab;
    pub const KP_SEPARATOR: u32 = 0xffac;
    pub const KP_SUBTRACT: u32 = 0xffad;
    pub const KP_DECIMAL: u32 = 0xffae;
    pub const KP_DIVIDE: u32 = 0xffaf;
    pub const KP_0: u32 = 0xffb0;
    pub const TAB: u32 = 0xff09;
    pub const ISO_LEFT_TAB: u32 = 0xfe20;
    pub const RETURN: u32 = 0xff0d;
    pub const ESCAPE: u32 = 0xff1b;
    pub const SPACE: u32 = 0x20;
    pub const HOME: u32 = 0xff50;
    pub const LEFT: u32 = 0xff51;
    pub const UP: u32 = 0xff52;
    pub const RIGHT: u32 = 0xff53;
    pub const DOWN: u32 = 0xff54;
    pub const PAGE_UP: u32 = 0xff55;
    pub const PAGE_DOWN: u32 = 0xff56;
    pub const END: u32 = 0xff57;
    pub const INSERT: u32 = 0xff63;
    pub const KP_INSERT: u32 = 0xff9e;
    /// The Applications key, which opens the context menu.
    pub const MENU: u32 = 0xff67;
    pub const PRINT: u32 = 0xff61;
    pub const PAUSE: u32 = 0xff13;
    /// The keys of multimedia keyboards that play music (XF86AudioPlay and the rest).
    pub const AUDIO_PLAY: u32 = 0x1008_ff14;
    pub const AUDIO_STOP: u32 = 0x1008_ff15;
    pub const AUDIO_PREV: u32 = 0x1008_ff16;
    pub const AUDIO_NEXT: u32 = 0x1008_ff17;
    /// The volume keys: XF86AudioLowerVolume, XF86AudioMute, XF86AudioRaiseVolume.
    pub const VOLUME_KEYS: std::ops::RangeInclusive<u32> = 0x1008_ff11..=0x1008_ff13;
    pub const F1: u32 = 0xffbe;
    pub const SHIFT_L: u32 = 0xffe1;
    pub const SHIFT_R: u32 = 0xffe2;
    pub const CONTROL_L: u32 = 0xffe3;
    pub const CONTROL_R: u32 = 0xffe4;
    pub const CAPS_LOCK: u32 = 0xffe5;
    pub const META_L: u32 = 0xffe7;
    pub const ALT_L: u32 = 0xffe9;
    pub const ALT_R: u32 = 0xffea;
    pub const SUPER_L: u32 = 0xffeb;
    pub const SUPER_R: u32 = 0xffec;
    pub const NUM_LOCK: u32 = 0xff7f;
    pub const SCROLL_LOCK: u32 = 0xff14;
    pub const ISO_LEVEL3_SHIFT: u32 = 0xfe03;

    /// Keys that only modify other keys.
    pub fn is_modifier(sym: u32) -> bool {
        (SHIFT_L..=0xffee).contains(&sym) || matches!(sym, NUM_LOCK | SCROLL_LOCK | ISO_LEVEL3_SHIFT)
    }
}

/// Modifiers held with a key. The Auri modifier is one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    pub auri: bool,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_: bool,
}

/// One normalized key chord. Keys are identified by keysym, with letters lower-cased.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Gesture {
    pub mods: Mods,
    pub key: u32,
}

const NAMED: &[(&str, u32)] = &[
    ("tab", keysym::TAB),
    ("enter", keysym::RETURN),
    ("escape", keysym::ESCAPE),
    ("space", keysym::SPACE),
    ("home", keysym::HOME),
    ("end", keysym::END),
    ("left", keysym::LEFT),
    ("right", keysym::RIGHT),
    ("up", keysym::UP),
    ("down", keysym::DOWN),
    ("pageup", keysym::PAGE_UP),
    ("pagedown", keysym::PAGE_DOWN),
    ("kp5", keysym::KP_BEGIN),
    ("kpenter", keysym::KP_ENTER),
    // The other keys of the keypad, by the digit on them whatever Num Lock is.
    ("kp0", keysym::KP_INSERT),
    ("kp1", keysym::KP_END),
    ("kp2", keysym::KP_DOWN),
    ("kp3", keysym::KP_PAGE_DOWN),
    ("kp4", keysym::KP_LEFT),
    ("kp6", keysym::KP_RIGHT),
    ("kp7", keysym::KP_HOME),
    ("kp8", keysym::KP_UP),
    ("kp9", keysym::KP_PAGE_UP),
    ("kpdelete", keysym::KP_DELETE),
    ("kpminus", keysym::KP_SUBTRACT),
    ("kpplus", keysym::KP_ADD),
    ("kpdivide", keysym::KP_DIVIDE),
    ("kpmultiply", keysym::KP_MULTIPLY),
    ("period", 0x2e),
    ("semicolon", 0x3b),
    ("backspace", keysym::BACKSPACE),
    ("delete", keysym::DELETE),
    ("comma", 0x2c),
    ("equal", 0x3d),
    ("applications", keysym::MENU),
    ("insert", keysym::INSERT),
    ("printscreen", keysym::PRINT),
    ("pause", keysym::PAUSE),
    ("playpause", keysym::AUDIO_PLAY),
    ("stop", keysym::AUDIO_STOP),
    ("previoustrack", keysym::AUDIO_PREV),
    ("nexttrack", keysym::AUDIO_NEXT),
];

impl Gesture {
    pub fn new(mods: Mods, key: u32) -> Self {
        Gesture { mods, key: normalize_key(key) }
    }

    /// The name of the braille display's key this is (BRLTTY's command,
    /// whose code is the key: above every key symbol), when it is one.
    pub fn display_key(&self) -> Option<&'static str> {
        (self.key >= DISPLAY_KEYS && self.mods == Mods::default()).then(|| key_names::name(self.key)).flatten()
    }

    /// Parse the text form: modifiers and one key joined by `+`, in any order
    /// and case, for example `auri+shift+tab` or `Auri+Q`; or a key of a
    /// braille display, as NVDA writes it: `br(brltty):fwinlt`.
    pub fn parse(text: &str) -> Option<Gesture> {
        let lowered = text.trim().to_ascii_lowercase();
        if lowered.starts_with(key_names::SOURCE) {
            let name = key_names::of_gesture(&lowered)?;
            return Some(Gesture { mods: Mods::default(), key: key_names::code(name)? });
        }
        let mut mods = Mods::default();
        let mut key = None;
        for part in text.split('+').map(|p| p.trim().to_ascii_lowercase()) {
            match part.as_str() {
                "auri" => mods.auri = true,
                "control" | "ctrl" => mods.control = true,
                "alt" => mods.alt = true,
                "shift" => mods.shift = true,
                "super" => mods.super_ = true,
                "" => return None,
                other => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(key_from_name(other)?);
                }
            }
        }
        Some(Gesture { mods, key: key? })
    }
}

/// One of NVDA's command keys (its `shouldReportAsCommand`), whose name is
/// said when command keys are spoken: `sym` pressed with `mods`, or `None`.
/// Not a key that types a character, by itself or with Shift (Space is
/// one); not a key that only modifies, nor a lock, which is said when it
/// switches, nor a volume key; and not a key Auri has no name for, which is
/// not said by a code.
pub fn command_key(mods: Mods, sym: u32) -> Option<Gesture> {
    let gesture = Gesture::new(mods, sym);
    let key = gesture.key;
    let types = key == keysym::SPACE || (0x21..0xfd00).contains(&key) || (0x0100_0000..=0x0110_ffff).contains(&key);
    let shortcut = mods.auri || mods.control || mods.alt || mods.super_;
    if key == 0 || keysym::is_modifier(key) || keysym::VOLUME_KEYS.contains(&key) || (types && !shortcut) {
        return None;
    }
    gesture.has_name().then_some(gesture)
}

impl Gesture {
    /// Whether its key has a name of its own in the text form, not a code.
    fn has_name(&self) -> bool {
        NAMED.iter().any(|(_, s)| *s == self.key)
            || (keysym::F1..keysym::F1 + 12).contains(&self.key)
            || char::from_u32(self.key).is_some_and(|c| c.is_ascii_graphic())
    }
}

pub(crate) fn key_from_name(name: &str) -> Option<u32> {
    if let Some((_, sym)) = NAMED.iter().find(|(n, _)| *n == name) {
        return Some(*sym);
    }
    if let Some(n) = name.strip_prefix('f').and_then(|d| d.parse::<u32>().ok()).filter(|n| (1..=12).contains(n)) {
        return Some(keysym::F1 + n - 1);
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_graphic() => Some(c.to_ascii_lowercase() as u32),
        _ => None,
    }
}

/// The symbol that names a key, given every symbol the key carries (all
/// layouts and levels, in the server's order). The first one does — unless
/// the first layout is not Latin: then a Latin letter from another layout of
/// the same key names it, so that letter bindings work whichever layout is
/// active. Function and navigation keys (0xfd00 to 0xffff) name themselves;
/// the Unicode keysyms far above them are letters of other scripts.
pub fn naming_symbol(symbols: &[u32]) -> u32 {
    let latin = |s: &u32| (0x20..0x7f).contains(s);
    let first = symbols.first().copied().unwrap_or(0);
    if first == 0 || latin(&first) || (0xfd00..=0xffff).contains(&first) {
        return first;
    }
    symbols.iter().copied().find(latin).unwrap_or(first)
}

/// Letters are matched without regard to case; Shift+Tab's own keysym is Tab.
pub fn normalize_key(sym: u32) -> u32 {
    match sym {
        0x41..=0x5a => sym + 0x20,
        keysym::ISO_LEFT_TAB => keysym::TAB,
        keysym::KP_5 => keysym::KP_BEGIN,
        // A key of the keypad is one key, whether it is named by its digit or by what it does without Num Lock.
        keysym::KP_0..=0xffb9 => {
            use keysym::*;
            [KP_INSERT, KP_END, KP_DOWN, KP_PAGE_DOWN, KP_LEFT, KP_BEGIN, KP_RIGHT, KP_HOME, KP_UP, KP_PAGE_UP][(sym - KP_0) as usize]
        }
        keysym::KP_DECIMAL | keysym::KP_SEPARATOR => keysym::KP_DELETE,
        other => other,
    }
}

impl fmt::Display for Gesture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(name) = self.display_key() {
            return write!(f, "{}", key_names::gesture(name));
        }
        for (on, name) in [
            (self.mods.auri, "auri"),
            (self.mods.control, "control"),
            (self.mods.alt, "alt"),
            (self.mods.shift, "shift"),
            (self.mods.super_, "super"),
        ] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        if let Some((name, _)) = NAMED.iter().find(|(_, s)| *s == self.key) {
            return write!(f, "{name}");
        }
        if (keysym::F1..keysym::F1 + 12).contains(&self.key) {
            return write!(f, "f{}", self.key - keysym::F1 + 1);
        }
        match char::from_u32(self.key).filter(|c| c.is_ascii_graphic()) {
            Some(c) => write!(f, "{c}"),
            None => write!(f, "key-{:#x}", self.key),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_named_by_its_latin_letter_whatever_the_first_layout_is() {
        // Function and navigation keys name themselves.
        assert_eq!(naming_symbol(&[keysym::TAB, 0]), keysym::TAB);
        assert_eq!(naming_symbol(&[0x71, 0x51]), 0x71);
        // Cyrillic (an old keysym), Armenian and Devanagari (Unicode keysyms)
        // first, a Latin letter on another layout of the same key.
        assert_eq!(naming_symbol(&[0x6ca, 0x6ea, 0x71, 0x51]), 0x71);
        assert_eq!(naming_symbol(&[0x0100_0561, 0x0100_0531, 0x71, 0x51]), 0x71);
        assert_eq!(naming_symbol(&[0x0100_094b, 0x0100_0913, 0x74, 0x54]), 0x74);
        // No Latin letter anywhere on the key: the first symbol is all there is.
        assert_eq!(naming_symbol(&[0x0100_0561, 0x0100_0531]), 0x0100_0561);
        assert_eq!(naming_symbol(&[]), 0);
        assert_eq!(naming_symbol(&[0, 0x71]), 0);
    }

    #[test]
    fn command_keys_are_nvda_s_keys_that_type_no_character() {
        let plain = Mods::default();
        let shift = Mods { shift: true, ..plain };
        let control = Mods { control: true, ..plain };
        let named = |mods, sym| command_key(mods, sym).map(|g| g.to_string());
        // Characters, with Shift too, and Space: not command keys.
        assert_eq!(named(plain, 0x61), None);
        assert_eq!(named(shift, 0x41), None);
        assert_eq!(named(plain, keysym::SPACE), None);
        assert_eq!(named(plain, 0x0100_011f), None, "a Unicode letter");
        // A key with a longer name, and a character with a modifier other than Shift.
        assert_eq!(named(plain, keysym::DOWN).as_deref(), Some("down"));
        assert_eq!(named(shift, keysym::ISO_LEFT_TAB).as_deref(), Some("shift+tab"));
        assert_eq!(named(control, 0x63).as_deref(), Some("control+c"));
        assert_eq!(named(control, keysym::SPACE).as_deref(), Some("control+space"));
        assert_eq!(named(plain, keysym::F1 + 4).as_deref(), Some("f5"));
        assert_eq!(named(plain, keysym::INSERT).as_deref(), Some("insert"));
        assert_eq!(named(Mods { auri: true, ..plain }, 0x74).as_deref(), Some("auri+t"));
        // Modifiers, locks and volume keys are not; nor a key with no name.
        for sym in [keysym::SHIFT_L, keysym::CAPS_LOCK, keysym::NUM_LOCK, 0x1008_ff12, 0, 0xff6b] {
            assert_eq!(named(plain, sym), None, "{sym:#x}");
        }
        assert_eq!(named(control, 0x0100_011f), None, "a letter Auri has no name for");
    }

    #[test]
    fn text_form_round_trips_and_is_order_and_case_insensitive() {
        let g = Gesture::parse("Shift+AURI+Tab").unwrap();
        assert_eq!(g.to_string(), "auri+shift+tab");
        assert_eq!(Gesture::parse("auri+shift+tab"), Some(g));
        assert_eq!(Gesture::parse("auri+Q").unwrap().to_string(), "auri+q");
        assert_eq!(Gesture::parse("auri+f12").unwrap().to_string(), "auri+f12");
        assert_eq!(Gesture::parse("Delete").map(|g| (g.key, g.to_string())), Some((keysym::DELETE, "delete".to_string())));
        // The keys of the keypad have names of their own, by the digit on them.
        for name in [
            "kp0",
            "kp1",
            "kp2",
            "kp3",
            "kp4",
            "kp5",
            "kp6",
            "kp7",
            "kp8",
            "kp9",
            "kpenter",
            "kpdelete",
            "kpminus",
            "kpplus",
            "kpdivide",
            "kpmultiply",
        ] {
            let chord = format!("auri+shift+{name}");
            assert_eq!(Gesture::parse(&chord).map(|g| g.to_string()), Some(chord), "{name}");
        }
        assert_eq!(Gesture::parse("kpdelete").map(|g| g.key), Some(keysym::KP_DELETE), "not the Delete key");
        assert_eq!(Gesture::parse("auri+period").unwrap().to_string(), "auri+period");
        assert_eq!(Gesture::parse("auri+.").unwrap().to_string(), "auri+period");
        assert_eq!(Gesture::parse("auri+[").unwrap().to_string(), "auri+[");
        // The key that opens the context menu, by the name the established Windows screen reader gives it.
        assert_eq!(Gesture::parse("shift+applications").map(|g| (g.key, g.to_string())), Some((keysym::MENU, "shift+applications".to_string())));
    }

    #[test]
    fn invalid_text_is_rejected() {
        for bad in ["", "auri+", "auri+a+b", "auri+nosuchkey", "auri+f13"] {
            assert_eq!(Gesture::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn keys_are_normalized() {
        assert_eq!(Gesture::new(Mods::default(), 'Q' as u32), Gesture::new(Mods::default(), 'q' as u32));
        assert_eq!(normalize_key(keysym::ISO_LEFT_TAB), keysym::TAB);
        // A key of the keypad is the same key with Num Lock on and off.
        assert_eq!(normalize_key(0xffb7), keysym::KP_HOME);
        assert_eq!(normalize_key(0xffb0), keysym::KP_INSERT);
        assert_eq!(normalize_key(keysym::KP_5), keysym::KP_BEGIN);
        assert_eq!(normalize_key(keysym::KP_DECIMAL), keysym::KP_DELETE);
        assert_eq!(normalize_key(keysym::KP_SUBTRACT), keysym::KP_SUBTRACT);
        assert!(keysym::is_modifier(keysym::SHIFT_R) && keysym::is_modifier(keysym::NUM_LOCK));
        assert!(!keysym::is_modifier(keysym::TAB) && !keysym::is_modifier('a' as u32));
    }
}
