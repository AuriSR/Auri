//! What a key types: every symbol of every key, and the choice among them.
//!
//! A key carries a row of symbols for each layout ("group") the keyboard
//! has, and each row has levels: the plain one, the one with Shift, those
//! with the level-3 modifier (AltGr). Which level the modifiers held choose
//! is said by the *type* of the row: letters answer Caps Lock, digits do
//! not, the keypad answers Num Lock. This is the keyboard extension's own
//! description, and the choice here follows its rules.
//!
//! Used only for the keys Auri holds for itself while a group that takes
//! the keys that type is on: to know which keys those are, and what one of
//! them typed. The symbol that *names* a key for a binding is another
//! matter (`gesture::naming_symbol`).

use crate::keysyms;

pub const SHIFT: u16 = 1;
pub const LOCK: u16 = 1 << 1;
pub const CONTROL: u16 = 1 << 2;

/// How the modifiers held choose a level.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyType {
    /// The modifiers that matter to this type.
    pub mask: u16,
    /// Exactly these modifiers (of those that matter) choose this level.
    /// Anything not listed chooses the first.
    pub map: Vec<Entry>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub mods: u16,
    /// From zero.
    pub level: u8,
    /// Modifiers that chose the level and still apply to the symbol found
    /// (Caps Lock at the third level of a letter key).
    pub preserve: u16,
}

/// What a key does with a layout it has no row for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutOfRange {
    #[default]
    Wrap,
    Clamp,
    Redirect(u8),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Key {
    /// For each layout: the type (a place in `Layout::types`) and the symbols by level.
    pub groups: Vec<(usize, Vec<u32>)>,
    pub out_of_range: OutOfRange,
}

/// The keyboard: every symbol of every key from keycode `min` on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub min: u8,
    pub types: Vec<KeyType>,
    pub keys: Vec<Key>,
}

/// The layout a key event was made in: bits 13 and 14 of its state.
pub fn group_of(state: u16) -> usize {
    usize::from((state >> 13) & 3)
}

impl KeyType {
    /// The level the modifiers choose, and those of them that are used up by the choice.
    fn level(&self, state: u16) -> (usize, u16) {
        let held = state & self.mask;
        match self.map.iter().find(|e| e.mods == held) {
            Some(e) => (usize::from(e.level), self.mask & !e.preserve),
            None => (0, self.mask),
        }
    }
}

impl Layout {
    fn key(&self, code: u8) -> Option<&Key> {
        self.keys.get(usize::from(code.checked_sub(self.min)?))
    }

    /// The symbol a key gives with this state (modifiers and layout), and
    /// whether Caps Lock still applies to it.
    pub fn symbol(&self, code: u8, state: u16) -> (u32, bool) {
        let Some(key) = self.key(code) else { return (0, false) };
        let (count, wanted) = (key.groups.len(), group_of(state));
        if count == 0 {
            return (0, false);
        }
        let group = match key.out_of_range {
            _ if wanted < count => wanted,
            OutOfRange::Wrap => wanted % count,
            OutOfRange::Clamp => count - 1,
            OutOfRange::Redirect(to) => Some(usize::from(to)).filter(|g| *g < count).unwrap_or(0),
        };
        let (kind, symbols) = &key.groups[group];
        let Some(kind) = self.types.get(*kind) else { return (symbols.first().copied().unwrap_or(0), false) };
        let (level, used) = kind.level(state);
        (symbols.get(level).copied().unwrap_or(0), state & LOCK & !used != 0)
    }

    /// The character a key types with this state, if it types one.
    pub fn character(&self, code: u8, state: u16) -> Option<char> {
        let (symbol, capital) = self.symbol(code, state);
        let c = keysyms::to_char(symbol)?;
        if !capital {
            return Some(c);
        }
        // A capital that is one character; ß stays what it is.
        let mut upper = c.to_uppercase();
        Some(match (upper.next(), upper.next()) {
            (Some(u), None) => u,
            _ => c,
        })
    }

    /// Every (keycode, modifiers) that types a character or begins one (a
    /// dead key) in some layout of the keyboard, for taking those keys.
    /// `locks` are the combinations of lock modifiers each is to be taken
    /// with; a key whose character depends on a lock (the keypad) is listed
    /// only with the combinations in which it types. Nothing with a modifier
    /// of `never` (Control, Alt, Super: shortcuts, not text) is listed.
    pub fn typing_keys(&self, locks: &[u16], never: u16, but: &str) -> Vec<(u8, u16)> {
        let lock_bits = locks.iter().fold(0, |all, l| all | l);
        let mut out: Vec<(u8, u16)> = Vec::new();
        for (i, key) in self.keys.iter().enumerate() {
            let Ok(code) = u8::try_from(usize::from(self.min) + i) else { break };
            // A combination comes up more than once only for its own key (two
            // of its layouts, or two entries of its type, give the same):
            // every other key has another keycode. So it is looked for
            // among those of this key, not among all.
            let own = out.len();
            for (group, (kind, _)) in key.groups.iter().enumerate() {
                let Some(kind) = self.types.get(*kind) else { continue };
                // The plain key, and every combination its type knows.
                let mut bases: Vec<u16> = vec![0];
                bases.extend(kind.map.iter().map(|e| e.mods & !lock_bits));
                for base in bases.into_iter().filter(|b| b & never == 0) {
                    for lock in locks {
                        let grab = (code, base | lock);
                        let (symbol, _) = self.symbol(code, grab.1 | (group as u16) << 13);
                        let ours = keysyms::to_char(symbol).map_or_else(|| keysyms::begins_a_composition(symbol), |c| !but.contains(c));
                        if ours && !out[own..].contains(&grab) {
                            out.push(grab);
                        }
                    }
                }
            }
        }
        out
    }

    /// The keyboard as the core protocol tells it, for a server without the
    /// keyboard extension: rows of `per` symbols, in the order first layout
    /// levels 1 and 2, second layout levels 1 and 2, first layout levels 3
    /// and 4, second layout levels 3 and 4. (With the extension this order
    /// cannot be relied on: where the third level of the second layout is
    /// depends on how many levels the first one has, which the row does not
    /// say. The extension is asked instead.) Types are those the core
    /// protocol implies: Shift for the second level, Caps Lock for letters,
    /// Num Lock for the keypad, `level3` for the third and fourth.
    pub fn from_core(min: u8, per: usize, symbols: &[u32], level3: u16, num_lock: u16) -> Layout {
        let mut layout = Layout { min, ..Layout::default() };
        for row in symbols.chunks(per.max(1)) {
            let at = |i: usize| row.get(i).copied().unwrap_or(0);
            let mut key = Key::default();
            for columns in [[0, 1, 4, 5], [2, 3, 6, 7]] {
                let mut levels: Vec<u32> = columns.iter().map(|c| at(*c)).collect();
                while levels.last() == Some(&0) {
                    levels.pop();
                }
                if levels.is_empty() {
                    break;
                }
                layout.types.push(core_type(&levels, level3, num_lock));
                key.groups.push((layout.types.len() - 1, levels));
            }
            layout.keys.push(key);
        }
        layout
    }
}

/// The type the core protocol implies for one row of levels.
fn core_type(levels: &[u32], level3: u16, num_lock: u16) -> KeyType {
    let entry = |mods: u16, level: u8, preserve: u16| Entry { mods, level, preserve };
    let second = levels.get(1).copied().unwrap_or(0);
    let letter = matches!(
        (levels.first().and_then(|s| keysyms::to_char(*s)), keysyms::to_char(second)),
        (Some(small), Some(capital)) if small.is_lowercase() && capital.is_uppercase()
    );
    match levels.len() {
        0 | 1 => KeyType::default(),
        2 if (0xff80..=0xffbd).contains(&second) => KeyType { mask: SHIFT | num_lock, map: vec![entry(SHIFT, 1, 0), entry(num_lock, 1, 0)] },
        2 if letter => KeyType { mask: SHIFT | LOCK, map: vec![entry(SHIFT, 1, 0), entry(LOCK, 1, 0)] },
        2 => KeyType { mask: SHIFT, map: vec![entry(SHIFT, 1, 0)] },
        _ => {
            let mut map = vec![entry(SHIFT, 1, 0), entry(level3, 2, 0), entry(SHIFT | level3, 3, 0)];
            if letter {
                map.extend([entry(LOCK, 1, 0), entry(LOCK | level3, 2, LOCK), entry(SHIFT | LOCK | level3, 3, LOCK)]);
            }
            KeyType { mask: SHIFT | level3 | if letter { LOCK } else { 0 }, map }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NUM: u16 = 1 << 4;
    const L3: u16 = 1 << 7;
    const GROUP_2: u16 = 1 << 13;

    fn entry(mods: u16, level: u8, preserve: u16) -> Entry {
        Entry { mods, level, preserve }
    }

    /// The keysyms of these characters (Latin-1 as it is, anything else as a
    /// Unicode keysym); `_` is no symbol.
    fn symbols(text: &str) -> Vec<u32> {
        let symbol = |c: char| match c as u32 {
            0x5f => 0,
            code @ 0..=0xff => code,
            code => 0x0100_0000 + code,
        };
        text.chars().map(symbol).collect()
    }

    /// The types of a real keyboard description, and Turkish Q keys beside
    /// American ones: keycode 8 is the key of q, 9 of ı (i on the American
    /// layout), 10 of i (the apostrophe there), 11 of 1, 12 of ü, 13 keypad 1.
    fn keyboard() -> Layout {
        let two_level = KeyType { mask: SHIFT, map: vec![entry(SHIFT, 1, 0)] };
        let alphabetic = KeyType { mask: SHIFT | LOCK, map: vec![entry(SHIFT, 1, 0), entry(LOCK, 1, 0)] };
        let four_level = KeyType { mask: SHIFT | L3, map: vec![entry(SHIFT, 1, 0), entry(L3, 2, 0), entry(SHIFT | L3, 3, 0)] };
        let semi_alphabetic = KeyType {
            mask: SHIFT | LOCK | L3,
            map: vec![
                entry(SHIFT, 1, 0),
                entry(LOCK, 1, 0),
                entry(L3, 2, 0),
                entry(SHIFT | L3, 3, 0),
                entry(LOCK | L3, 2, LOCK),
                entry(SHIFT | LOCK | L3, 3, LOCK),
            ],
        };
        let keypad = KeyType { mask: SHIFT | NUM, map: vec![entry(SHIFT, 1, 0), entry(NUM, 1, 0)] };
        let key = |groups: Vec<(usize, Vec<u32>)>| Key { groups, out_of_range: OutOfRange::Wrap };
        let c = symbols;
        Layout {
            min: 8,
            types: vec![two_level, alphabetic, four_level, semi_alphabetic, keypad],
            keys: vec![
                key(vec![(1, c("qQ")), (3, c("qQ@Ω"))]),
                key(vec![(1, c("iI")), (3, vec![0x2b9, 'I' as u32, 'î' as u32, 'Î' as u32])]),
                key(vec![(0, c("'\"")), (3, vec!['i' as u32, 0x2a9, '\'' as u32, 0xfe5a])]),
                key(vec![(0, c("1!")), (2, c("1!>¡"))]),
                key(vec![(0, c("]}")), (3, vec![0xfc, 0xdc, '~' as u32, 0xfe54])]),
                key(vec![(4, vec![0xff9c, 0xffb1])]),
                key(vec![(0, vec![0xff09, 0xfe20])]),
            ],
        }
    }

    #[test]
    fn shift_caps_lock_and_the_level_3_modifier_choose_the_level() {
        let k = keyboard();
        let typed = |code: u8, state: u16| k.character(code, state);
        // A letter: Shift or Caps Lock make the capital, both together do not.
        assert_eq!([typed(8, 0), typed(8, SHIFT), typed(8, LOCK), typed(8, SHIFT | LOCK)], [Some('q'), Some('Q'), Some('Q'), Some('q')]);
        // A digit: Shift gives the sign above it, Caps Lock changes nothing.
        assert_eq!([typed(11, 0), typed(11, SHIFT), typed(11, LOCK), typed(11, SHIFT | LOCK)], [Some('1'), Some('!'), Some('1'), Some('!')]);
        // Modifiers that do not matter to the key do not disturb the choice.
        assert_eq!(typed(8, SHIFT | NUM), Some('Q'));
        assert_eq!(typed(11, NUM | L3), Some('1'), "the American layout has no third level");
        // The keypad types with Num Lock, and with Shift instead of it.
        assert_eq!([typed(13, 0), typed(13, NUM), typed(13, SHIFT), typed(13, SHIFT | NUM)], [None, Some('1'), Some('1'), None]);
        // Tab types nothing at any level; a keycode that is no key, neither.
        assert_eq!([typed(14, 0), typed(14, SHIFT), typed(7, 0), typed(200, 0)], [None; 4]);
    }

    #[test]
    fn the_layout_of_the_event_chooses_the_row() {
        let k = keyboard();
        let typed = |code: u8, state: u16| k.character(code, state);
        // The same key is i on the first layout and ı on the second: I is the capital of both.
        assert_eq!([typed(9, 0), typed(9, SHIFT), typed(9, GROUP_2), typed(9, GROUP_2 | SHIFT)], [Some('i'), Some('I'), Some('ı'), Some('I')]);
        // The Turkish i: its capital is İ, with Shift and with Caps Lock.
        assert_eq!([typed(10, GROUP_2), typed(10, GROUP_2 | SHIFT), typed(10, GROUP_2 | LOCK)], [Some('i'), Some('İ'), Some('İ')]);
        assert_eq!(typed(12, GROUP_2 | LOCK), Some('Ü'));
        // The third level: what AltGr types, on the layout that has one.
        assert_eq!([typed(8, GROUP_2 | L3), typed(8, GROUP_2 | L3 | SHIFT), typed(8, L3)], [Some('@'), Some('Ω'), Some('q')]);
        assert_eq!([typed(11, GROUP_2 | L3), typed(12, GROUP_2 | L3)], [Some('>'), Some('~')]);
        // Caps Lock still applies to a letter of the third level, and not to a sign.
        assert_eq!([typed(9, GROUP_2 | L3), typed(9, GROUP_2 | L3 | LOCK), typed(8, GROUP_2 | L3 | LOCK)], [Some('î'), Some('Î'), Some('@')]);
        // A dead key types nothing by itself.
        assert_eq!(typed(12, GROUP_2 | L3 | SHIFT), None);
        // A layout the key has no row for: around again, the last one, or the one it names.
        let mut k = keyboard();
        assert_eq!(k.character(13, GROUP_2 | NUM), Some('1'));
        assert_eq!(k.character(9, 2 << 13), Some('i'), "the third layout of two is the first");
        k.keys[1].out_of_range = OutOfRange::Clamp;
        assert_eq!(k.character(9, 3 << 13), Some('ı'));
        k.keys[1].out_of_range = OutOfRange::Redirect(1);
        assert_eq!(k.character(9, 2 << 13), Some('ı'));
        k.keys[1].out_of_range = OutOfRange::Redirect(3);
        assert_eq!(k.character(9, 2 << 13), Some('i'));
    }

    #[test]
    fn caps_lock_makes_a_capital_of_a_letter_whose_type_does_not_know_it() {
        // ß and its capital sign, on a key that answers only Shift.
        let k = Layout {
            min: 8,
            types: vec![KeyType { mask: SHIFT, map: vec![entry(SHIFT, 1, 0)] }],
            keys: vec![
                Key { groups: vec![(0, vec![0xe4, '?' as u32])], ..Key::default() },
                Key { groups: vec![(0, vec![0xdf, '?' as u32])], ..Key::default() },
                Key { groups: vec![(7, vec!['x' as u32])], ..Key::default() },
            ],
        };
        assert_eq!([k.character(8, 0), k.character(8, LOCK), k.character(8, SHIFT | LOCK)], [Some('ä'), Some('Ä'), Some('?')]);
        assert_eq!(k.character(9, LOCK), Some('ß'), "no single capital: it stays");
        assert_eq!(k.character(10, SHIFT), Some('x'), "a type that is missing chooses the first level");
    }

    #[test]
    fn the_keys_that_type_are_listed_with_the_modifiers_they_type_with() {
        let k = keyboard();
        let locks = [0, LOCK, NUM, LOCK | NUM];
        let keys = k.typing_keys(&locks, CONTROL | 1 << 3 | 1 << 6, "");
        let with = |code: u8| -> Vec<u16> {
            let mut m: Vec<u16> = keys.iter().filter(|g| g.0 == code).map(|g| g.1).collect();
            m.sort_unstable();
            m
        };
        let all = |bases: &[u16]| -> Vec<u16> {
            let mut m: Vec<u16> = bases.iter().flat_map(|b| locks.iter().map(move |l| b | l)).collect();
            m.sort_unstable();
            m
        };
        // q: plain and with Shift, and with AltGr because the Turkish layout types @ and Ω there.
        assert_eq!(with(8), all(&[0, SHIFT, L3, SHIFT | L3]));
        // ü: its fourth level is a dead key, which is taken too (and swallowed).
        assert_eq!(with(12), all(&[0, SHIFT, L3, SHIFT | L3]));
        // Keypad 1: only where it types — Num Lock without Shift, Shift without Num Lock.
        assert_eq!(with(13), vec![SHIFT, SHIFT | LOCK, NUM, LOCK | NUM]);
        // Tab types nothing.
        assert_eq!(with(14), Vec::<u16>::new());
        assert!(keys.iter().all(|g| g.1 & (CONTROL | 1 << 3 | 1 << 6) == 0));
        // A layout with one row a key and no third level: no AltGr combination at all.
        let american = Layout::from_core(8, 4, &['q' as u32, 'Q' as u32, 'q' as u32, 'Q' as u32], L3, NUM);
        let keys = american.typing_keys(&locks, CONTROL, "");
        assert_eq!(keys.len(), 8);
        assert!(keys.iter().all(|g| g.1 & L3 == 0));
        // A type that takes Control into account is not followed there.
        let odd = Layout {
            min: 8,
            types: vec![KeyType { mask: CONTROL, map: vec![entry(CONTROL, 1, 0)] }],
            keys: vec![Key { groups: vec![(0, vec![0xff51, 'x' as u32])], ..Key::default() }],
        };
        assert_eq!(odd.typing_keys(&[0], CONTROL, ""), Vec::new());
    }

    /// The same list made the long way: every combination is looked for
    /// among all that were listed before it.
    fn listed_one_by_one(k: &Layout, locks: &[u16], never: u16) -> Vec<(u8, u16)> {
        let lock_bits = locks.iter().fold(0, |all, l| all | l);
        let mut out: Vec<(u8, u16)> = Vec::new();
        for (i, key) in k.keys.iter().enumerate() {
            let code = k.min + i as u8;
            for (group, (kind, _)) in key.groups.iter().enumerate() {
                let Some(kind) = k.types.get(*kind) else { continue };
                let bases = std::iter::once(0).chain(kind.map.iter().map(|e| e.mods & !lock_bits));
                for base in bases.filter(|b| b & never == 0) {
                    for lock in locks {
                        let grab = (code, base | lock);
                        let (symbol, _) = k.symbol(code, grab.1 | (group as u16) << 13);
                        let ours = keysyms::to_char(symbol).is_some() || keysyms::begins_a_composition(symbol);
                        if ours && !out.contains(&grab) {
                            out.push(grab);
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn a_key_that_types_is_listed_once_and_the_keys_in_their_order() {
        let locks = [0, LOCK, NUM, LOCK | NUM];
        // The same rows on two hundred keys: what one key lists, another lists with its own keycode.
        let mut large = keyboard();
        large.keys = large.keys.iter().cycle().take(200).cloned().collect();
        let mut rows = symbols("qQqQ@Ω@_");
        rows.extend(symbols("1!1!>¡>_"));
        let core = Layout::from_core(8, 8, &rows, L3, NUM);
        for (k, never) in [(keyboard(), CONTROL | 1 << 3 | 1 << 6), (large, CONTROL), (core, 0)] {
            let keys = k.typing_keys(&locks, never, "");
            assert!(!keys.is_empty());
            assert_eq!(keys, listed_one_by_one(&k, &locks, never), "the same keys in the same order");
            let mut once = keys.clone();
            once.sort_unstable();
            once.dedup();
            assert_eq!(once.len(), keys.len(), "none twice");
        }
    }

    #[test]
    fn the_rows_of_the_core_protocol_are_read_by_its_rules() {
        let c = symbols;
        // Turkish Q alone: both layouts the same, levels 3 and 4 after them.
        let mut rows = c("qQqQ@Ω@_");
        rows.extend([0x2b9, 'I' as u32, 0x2b9, 'I' as u32, 'î' as u32, 'Î' as u32, 'î' as u32, 0]);
        rows.extend(['i' as u32, 0x2a9, 'i' as u32, 0x2a9, '\'' as u32, 0xfe5a, '\'' as u32, 0]);
        rows.extend(c("1!1!>¡>_"));
        rows.extend([0xff9c, 0xffb1, 0xff9c, 0xffb1, 0, 0, 0, 0]);
        rows.extend([0xffe1, 0, 0xffe1, 0, 0, 0, 0, 0]);
        rows.extend([0; 8]);
        let k = Layout::from_core(8, 8, &rows, L3, NUM);
        assert_eq!(k.keys.len(), 7);
        let typed = |code: u8, state: u16| k.character(code, state);
        assert_eq!(
            [typed(8, 0), typed(8, SHIFT), typed(8, LOCK), typed(8, L3), typed(8, SHIFT | L3)],
            [Some('q'), Some('Q'), Some('Q'), Some('@'), Some('Ω')]
        );
        assert_eq!([typed(9, 0), typed(9, SHIFT), typed(9, LOCK), typed(9, L3 | LOCK)], [Some('ı'), Some('I'), Some('I'), Some('Î')]);
        assert_eq!(
            [typed(10, 0), typed(10, SHIFT), typed(10, LOCK), typed(10, L3), typed(10, SHIFT | L3)],
            [Some('i'), Some('İ'), Some('İ'), Some('\''), None]
        );
        assert_eq!(
            [typed(11, 0), typed(11, SHIFT), typed(11, LOCK), typed(11, L3), typed(11, L3 | LOCK)],
            [Some('1'), Some('!'), Some('1'), Some('>'), Some('>')]
        );
        assert_eq!([typed(12, 0), typed(12, NUM), typed(12, SHIFT | NUM)], [None, Some('1'), None]);
        assert_eq!([typed(13, 0), typed(13, SHIFT), typed(14, 0)], [None; 3]);
        // The second layout has its own columns.
        let k = Layout::from_core(8, 4, &['i' as u32, 'I' as u32, 0x2b9, 'I' as u32], L3, NUM);
        assert_eq!([k.character(8, 0), k.character(8, GROUP_2), k.character(8, GROUP_2 | SHIFT)], [Some('i'), Some('ı'), Some('I')]);
        assert_eq!(group_of(GROUP_2 | SHIFT), 1);
        assert_eq!(group_of(3 << 13), 3);
    }
}
