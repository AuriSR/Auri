//! The keys of a braille display, as BRLTTY gives them: its commands, of
//! which Auri takes those bound to its commands (by default those NVDA's
//! BRLTTY driver binds: panning, the line keys, the routing keys, and
//! those of NVDA's commands Auri has) and leaves the rest to BRLTTY, which
//! handles them itself; and the dots typed on its braille keyboard, with
//! the Backspace and Enter BRLTTY makes of dot 7 and dot 8, for Auri to
//! read back as NVDA's braille input does.

use crate::input::Modifier;
use crate::key_names;

/// A key code's type: a BRLTTY command.
const TYPE_CMD: u64 = 0x2000_0000;
const TYPE_MASK: u64 = 0xE000_0000;
const CODE_MASK: u64 = 0x1FFF_FFFF;
const BLOCK_MASK: u64 = 0x1FFF_0000;
const ARGUMENT_MASK: u64 = 0x0000_FFFF;
/// The modifier flags of a key code: any of them is the same command here.
const FLAGS_MASK: u64 = 0xFFFF_FFFF_0000_0000;

const fn command(block: u64, argument: u64) -> u64 {
    TYPE_CMD | (block << 16) | argument
}

// The values of brlapi_constants.h.
const LINE_UP: u64 = command(0, 0x01);
const LINE_DOWN: u64 = command(0, 0x02);
const PAN_LEFT: u64 = command(0, 0x17);
const PAN_RIGHT: u64 = command(0, 0x18);
const LEARN: u64 = command(0, 0x33);
const PREFERENCES_MENU: u64 = command(0, 0x34);
const SAY_LINE: u64 = command(0, 0x3F);
const SAY_BELOW: u64 = command(0, 0x41);
const TIME: u64 = command(0, 0x51);
/// The block of the routing keys: the argument is the cell, from 0.
const ROUTE_BLOCK: u64 = 1;
/// The block of the dots typed (PASSDOTS): the argument is the dots, and the space bar.
const DOTS_BLOCK: u64 = 0x22;
/// The space bar pressed with the dots (BRLAPI_DOTC).
const DOT_SPACE: u64 = 0x100;
/// Key symbols (the type 0) BRLTTY makes of keys of a braille keyboard.
const SYM_BACKSPACE: u64 = 0xFF08;
const SYM_LINEFEED: u64 = 0xFF0D;
/// The modifier flags, above the code (BRLAPI_KEY_FLG_*).
const FLAG_SHIFT: u64 = 0x01 << 32;
const FLAG_UPPER: u64 = 0x02 << 32;
const FLAG_CONTROL: u64 = 0x04 << 32;
const FLAG_META: u64 = 0x08 << 32;
const FLAG_GUI: u64 = 0x20 << 32;

/// The modifiers BRLTTY held for a key of the braille keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Held(u64);

impl Held {
    pub fn modifiers(self) -> Vec<Modifier> {
        let mut out = Vec::new();
        for (flag, modifier) in [(FLAG_CONTROL, Modifier::Control), (FLAG_META, Modifier::Alt), (FLAG_GUI, Modifier::Super)] {
            if self.0 & flag != 0 {
                out.push(modifier);
            }
        }
        if self.0 & (FLAG_SHIFT | FLAG_UPPER) != 0 {
            out.push(Modifier::Shift);
        }
        out.sort();
        out
    }
}

/// What a key of the display asks for: NVDA's command bound to it in its BRLTTY driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// Scroll back (BRLTTY's FWINLT, NVDA's braille_scrollBack).
    PanBack,
    /// Scroll forward (FWINRT, braille_scrollForward).
    PanForward,
    /// The line before (LNUP, braille_previousLine).
    LineUp,
    /// The line after (LNDN, braille_nextLine).
    LineDown,
    /// The routing key over this cell of the display, from 0 (ROUTE, braille_routeTo).
    Route(u16),
    /// Input help (LEARN, toggleInputHelp).
    InputHelp,
    /// Auri's menu (PREFMENU, showGui).
    Menu,
    /// The time and the date (TIME, dateTime).
    Time,
    /// The line of the Auri Cursor said (SAY_LINE, review_currentLine).
    SayLine,
    /// Reading on from the Auri Cursor (SAY_BELOW, review_sayAll).
    SayBelow,
    /// Dots typed on the braille keyboard (PASSDOTS: NVDA's `bk:dots`),
    /// with the space bar or alone; no dots is the space bar alone.
    Dots { dots: u8, space: bool, held: Held },
    /// Backspace, which BRLTTY makes of dot 7 (NVDA's `bk:dot7`).
    Backspace(Held),
    /// Enter, which BRLTTY makes of dot 8 (NVDA's `bk:dot8`).
    Enter(Held),
    /// Another of BRLTTY's commands, by its name: one bound to a command of
    /// Auri's, or one pressed for the window of input gestures.
    Command(&'static str),
    /// The same for one that tells a cell of the display, from 0.
    AtCell(&'static str, u16),
}

impl Key {
    /// The key's name among BRLTTY's commands (its gesture is
    /// `br(brltty):` and the name); `None` for one of the braille keyboard.
    pub fn name(self) -> Option<&'static str> {
        Some(match self {
            Key::PanBack => "fwinlt",
            Key::PanForward => "fwinrt",
            Key::LineUp => "lnup",
            Key::LineDown => "lndn",
            Key::Route(_) => "route",
            Key::InputHelp => "learn",
            Key::Menu => "prefmenu",
            Key::Time => "time",
            Key::SayLine => "say_line",
            Key::SayBelow => "say_below",
            Key::Command(name) | Key::AtCell(name, _) => name,
            Key::Dots { .. } | Key::Backspace(_) | Key::Enter(_) => return None,
        })
    }

    /// The cell of the display the key is over, from 0.
    pub fn cell(self) -> Option<u16> {
        match self {
            Key::Route(cell) | Key::AtCell(_, cell) => Some(cell),
            _ => None,
        }
    }
}

/// The commands the display's keys run until the user changes them: NVDA's
/// BRLTTY driver's gesture map, by the key's name; and the keys BRLTTY has
/// for describing a character and for selecting text, which that map leaves out.
pub const BUILT_IN: &[(&str, &str)] = &[
    ("fwinlt", "braille.scroll-back"),
    ("fwinrt", "braille.scroll-forward"),
    ("lnup", "braille.previous-line"),
    ("lndn", "braille.next-line"),
    ("route", "braille.route-to"),
    ("descchar", "braille.report-formatting"),
    ("txtsel_start", "braille.select-from"),
    ("txtsel_set", "braille.select-to"),
    ("learn", "help.input"),
    ("prefmenu", "menu.open"),
    ("time", "read.time"),
    ("say_line", "review.current-line"),
    ("say_below", "review.say-all"),
];

const COMMANDS: [(u64, Key); 9] = [
    (PAN_LEFT, Key::PanBack),
    (PAN_RIGHT, Key::PanForward),
    (LINE_UP, Key::LineUp),
    (LINE_DOWN, Key::LineDown),
    (LEARN, Key::InputHelp),
    (PREFERENCES_MENU, Key::Menu),
    (TIME, Key::Time),
    (SAY_LINE, Key::SayLine),
    (SAY_BELOW, Key::SayBelow),
];

/// The key a BrlAPI key code is, when it is one Auri takes.
pub fn decode(code: u64) -> Option<Key> {
    let held = Held(code & FLAGS_MASK);
    match code & !FLAGS_MASK {
        SYM_BACKSPACE => return Some(Key::Backspace(held)),
        SYM_LINEFEED => return Some(Key::Enter(held)),
        _ => {}
    }
    if code & TYPE_MASK != TYPE_CMD {
        return None;
    }
    let command = code & !FLAGS_MASK & (TYPE_MASK | CODE_MASK);
    if command & BLOCK_MASK == ROUTE_BLOCK << 16 {
        return Some(Key::Route((command & ARGUMENT_MASK) as u16));
    }
    if command & BLOCK_MASK == DOTS_BLOCK << 16 {
        let argument = command & ARGUMENT_MASK;
        return Some(Key::Dots { dots: (argument & 0xFF) as u8, space: argument & DOT_SPACE != 0 || argument & 0xFF == 0, held });
    }
    if let Some((_, key)) = COMMANDS.iter().find(|(c, _)| *c == command) {
        return Some(*key);
    }
    if command & BLOCK_MASK == 0 {
        return key_names::name(command as u32).map(Key::Command);
    }
    // A command of a block is named without its argument.
    key_names::name((command & !ARGUMENT_MASK) as u32).map(|name| Key::AtCell(name, (command & ARGUMENT_MASK) as u16))
}

/// The ranges of key codes Auri takes from BRLTTY, first and last of each:
/// the keys named `bound` with any modifier (a command with an argument,
/// such as the routing keys, for every argument), or (`every`) all of
/// BRLTTY's commands, while a key is asked for; and always the dots typed,
/// with the Backspace and Enter of the braille keyboard.
pub fn accepted(bound: &[&str], every: bool) -> Vec<(u64, u64)> {
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    if every {
        ranges.push((TYPE_CMD, TYPE_CMD | CODE_MASK | FLAGS_MASK));
    }
    for name in bound.iter().filter(|_| !every) {
        let Some(code) = key_names::code(name).map(u64::from) else { continue };
        let last = if key_names::takes_argument(name) { code | ARGUMENT_MASK } else { code };
        ranges.push((code, last | FLAGS_MASK));
    }
    let dots = command(DOTS_BLOCK, 0);
    ranges.push((dots, dots | ARGUMENT_MASK | FLAGS_MASK));
    for sym in [SYM_BACKSPACE, SYM_LINEFEED] {
        ranges.push((sym, sym | FLAGS_MASK));
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brltty_s_commands_are_the_keys_nvda_binds() {
        // The values of brlapi_constants.h.
        assert_eq!(decode(0x2000_0017), Some(Key::PanBack));
        assert_eq!(decode(0x2000_0018), Some(Key::PanForward));
        assert_eq!(decode(0x2000_0001), Some(Key::LineUp));
        assert_eq!(decode(0x2000_0002), Some(Key::LineDown));
        assert_eq!(decode(0x2000_0051), Some(Key::Time));
        assert_eq!(decode(0x2000_0034), Some(Key::Menu));
        assert_eq!(decode(0x2001_0000), Some(Key::Route(0)));
        assert_eq!(decode(0x2001_0027), Some(Key::Route(39)));
        // With a modifier flag, the same command.
        assert_eq!(decode(0x0000_0004_2000_0018), Some(Key::PanForward));
        // A key symbol (a typed letter, Tab); another command, by its name (BRLTTY's home key, a cut).
        assert_eq!(decode(0x0000_0061), None);
        assert_eq!(decode(0xFF09), None);
        assert_eq!(decode(0x2000_001D), Some(Key::Command("home")));
        assert_eq!(decode(0x2002_0004), Some(Key::AtCell("cutbegin", 4)));
        assert_eq!(decode(0x2009_0007).map(|key| (key.name(), key.cell())), Some((Some("descchar"), Some(7))));
        assert_eq!(decode(0x2000_001D).and_then(Key::name), Some("home"));
        assert_eq!(decode(0x2001_0003).and_then(Key::name), Some("route"));
        // BRLTTY matches a range by its code, low half, between the two,
        // and its flags, high half, holding the first's and within the last's.
        let names: Vec<&str> = BUILT_IN.iter().map(|(name, _)| *name).collect();
        let taken = |key: u64| {
            accepted(&names, false).iter().any(|(first, last)| {
                let (code, flags) = (key & 0xFFFF_FFFF, key >> 32);
                (first & 0xFFFF_FFFF..=last & 0xFFFF_FFFF).contains(&code) && flags & (first >> 32) == first >> 32 && flags & !(last >> 32) == 0
            })
        };
        // Dots 1 and 2; the space bar with dot 1; the space bar alone; dot 1 with Control.
        let none = Held::default();
        assert_eq!(decode(0x2022_0003), Some(Key::Dots { dots: 3, space: false, held: none }));
        assert_eq!(decode(0x2022_0101), Some(Key::Dots { dots: 1, space: true, held: none }));
        assert_eq!(decode(0x2022_0000), Some(Key::Dots { dots: 0, space: true, held: none }));
        let Some(Key::Dots { held, .. }) = decode(0x0000_0004_2022_0001) else { panic!("dots") };
        assert_eq!(held.modifiers(), [Modifier::Control]);
        assert_eq!(decode(0xFF08), Some(Key::Backspace(none)));
        let Some(Key::Enter(held)) = decode(0x0000_0021_0000_FF0D) else { panic!("enter") };
        assert_eq!(held.modifiers(), [Modifier::Shift, Modifier::Super]);
        for key in [0x2000_0017, 0x2001_0005, 0x0000_0008_2000_0001, 0x2022_0105, 0xFF08, 0x0000_0004_0000_FF0D] {
            assert!(taken(key), "{key:x}");
        }
        for key in [0x2000_001D, 0x2000_0019, 0x0000_0061, 0xFF09] {
            assert!(!taken(key), "{key:x}");
        }
    }

    #[test]
    fn while_a_key_is_asked_for_every_command_comes() {
        let taken = |key: u64, ranges: &[(u64, u64)]| {
            ranges.iter().any(|(first, last)| {
                let (code, flags) = (key & 0xFFFF_FFFF, key >> 32);
                (first & 0xFFFF_FFFF..=last & 0xFFFF_FFFF).contains(&code) && flags & (first >> 32) == first >> 32 && flags & !(last >> 32) == 0
            })
        };
        let every = accepted(&[], true);
        for key in [0x2000_001D, 0x2002_0004, 0x0000_0004_2000_0017, 0x2022_0001, 0xFF08] {
            assert!(taken(key, &every), "{key:x}");
        }
        assert!(!taken(0x0000_0061, &every));
        // Bound to nothing: only the braille keyboard.
        let none = accepted(&[], false);
        assert!(!taken(0x2000_0017, &none) && taken(0x2022_0001, &none));
        // The home key, once bound.
        assert!(taken(0x2000_001D, &accepted(&["home"], false)));
    }
}
