//! What a key is where no X server says: the symbol that names it, the
//! modifier it is, and what it types with Shift, the level-3 modifier
//! (AltGr) and the locks.
//!
//! The key helper gives the codes of the kernel, which say where a key is
//! and nothing of what is printed on it. The layout's description is
//! compiled once with libxkbcommon and read out into a table; the key
//! thread then only looks things up, and nothing of libxkbcommon outlives
//! the reading (its objects may not leave the thread that made them).

use super::XkbNames;
use crate::gesture::{keysym, naming_symbol};
use crate::keysyms;
use auri_inputd_proto::keys;
use xkbcommon::xkb;

/// The modifier a key is, as far as Auri tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    Shift,
    Control,
    Alt,
    Super,
    /// The level-3 modifier (AltGr): it chooses what a key types.
    Level3,
    /// A key that locks (Caps Lock, Num Lock, Scroll Lock).
    Lock,
}

/// What chooses among the symbols of a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Level {
    pub(super) shift: bool,
    pub(super) level3: bool,
    pub(super) caps: bool,
    pub(super) num: bool,
}

impl Level {
    const ALL: usize = 16;

    fn index(self) -> usize {
        usize::from(self.shift) | usize::from(self.level3) << 1 | usize::from(self.caps) << 2 | usize::from(self.num) << 3
    }

    fn of(index: usize) -> Level {
        Level { shift: index & 1 != 0, level3: index & 2 != 0, caps: index & 4 != 0, num: index & 8 != 0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Key {
    /// The symbol that names the key for a binding (`gesture::naming_symbol`).
    name: u32,
    /// What the key gives with each choice of [`Level`].
    symbols: [u32; Level::ALL],
}

/// The keyboard in one layout: every key by its code in the kernel.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Keyboard {
    keys: Vec<Key>,
}

/// The modifier a symbol is: the keys `gesture::keysym::is_modifier` names.
fn kind_of(symbol: u32) -> Option<Kind> {
    Some(match symbol {
        keysym::SHIFT_L | keysym::SHIFT_R => Kind::Shift,
        keysym::CONTROL_L | keysym::CONTROL_R => Kind::Control,
        // Meta is what Alt is called on some keyboards.
        keysym::ALT_L | keysym::ALT_R | keysym::META_L | 0xffe8 => Kind::Alt,
        keysym::SUPER_L | keysym::SUPER_R | 0xffed | 0xffee => Kind::Super,
        keysym::ISO_LEVEL3_SHIFT => Kind::Level3,
        other if keysym::is_modifier(other) => Kind::Lock,
        _ => return None,
    })
}

/// The description of a layout, or `None` when it cannot be made.
fn describe(context: &xkb::Context, names: &XkbNames) -> Option<xkb::Keymap> {
    if let Some(given) = &names.given {
        return xkb::Keymap::new_from_string(context, given.text.to_string(), xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS);
    }
    // A name is handed on as a C string: one with a zero byte in it is no name.
    if [&names.rules, &names.model, &names.layout, &names.variant, &names.options].iter().any(|n| n.contains('\0')) {
        return None;
    }
    // No options asked for is the default of the system, as an empty name is.
    let options = Some(names.options.clone()).filter(|o| !o.is_empty());
    xkb::Keymap::new_from_names(context, &names.rules, &names.model, &names.layout, &names.variant, options, xkb::KEYMAP_COMPILE_NO_FLAGS)
}

fn keycode(code: u16) -> xkb::Keycode {
    xkb::Keycode::new(u32::from(code) + u32::from(keys::XKB_OFFSET))
}

/// Every symbol a key carries, in the order an X server lists them, the
/// layout in use before the others: the first two levels of each layout,
/// then the rest.
fn symbols_of(keymap: &xkb::Keymap, code: u16, in_use: u32) -> Vec<u32> {
    let key = keycode(code);
    let one = |layout: u32, level: u32| match keymap.key_get_syms_by_level(key, layout, level) {
        [symbol] => symbol.raw(),
        _ => 0,
    };
    let layouts = keymap.num_layouts_for_key(key);
    let mut out = Vec::new();
    for (from, to) in [(0, 2), (2, u32::MAX)] {
        for layout in (in_use..layouts).chain(0..in_use.min(layouts)) {
            let levels = keymap.num_levels_for_key(key, layout);
            out.extend((from..to.min(levels)).map(|level| one(layout, level)));
        }
    }
    out
}

/// The code of a key that gives `symbol` by itself, if the keyboard has one.
fn key_named(keymap: &xkb::Keymap, last: u16, symbol: u32, in_use: u32) -> Option<u16> {
    // A key that is the same in every layout is described once.
    let layout = |key| if in_use < keymap.num_layouts_for_key(key) { in_use } else { 0 };
    let gives = |key| matches!(keymap.key_get_syms_by_level(key, layout(key), 0), [s] if s.raw() == symbol);
    (1..=last).find(|code| gives(keycode(*code)))
}

/// One of the eight modifiers of the keyboard, as a bit of a state.
fn modifier(keymap: &xkb::Keymap, name: &str) -> u32 {
    1u32.checked_shl(keymap.mod_get_index(name)).unwrap_or(0)
}

impl Keyboard {
    /// Compile the layout these names describe. `None` when the system has
    /// no such layout (or no description of keyboards at all).
    pub(super) fn compile(names: &XkbNames) -> Option<Keyboard> {
        let mut context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        // The library writes what it finds wrong with a layout to standard
        // error; whoever asked says it in Auri's own words.
        context.set_log_level(xkb::LogLevel::Critical);
        let keymap = describe(&context, names)?;
        let in_use = names.given.as_ref().map_or(0, |given| given.in_use).min(keymap.num_layouts().saturating_sub(1));
        // The American layout of the same keyboard: where the layout in use
        // has no Latin letter on a key (Cyrillic, Greek, Arabic), the letter
        // there names the key, as a second layout of an X server does. So
        // the commands on letters work whichever layout is in use.
        let latin =
            describe(&context, &XkbNames { rules: names.rules.clone(), model: names.model.clone(), layout: "us".into(), ..XkbNames::default() });
        let last = u16::try_from(keymap.max_keycode().raw().saturating_sub(u32::from(keys::XKB_OFFSET))).unwrap_or(keys::MAX).min(keys::MAX);

        // The bits Num Lock and the level-3 modifier are in a state: read
        // from what their keys do, since a layout may map them elsewhere.
        let held_by = |symbol: u32, locks: bool| -> Option<u32> {
            let key = keycode(key_named(&keymap, last, symbol, in_use)?);
            let mut state = xkb::State::new(&keymap);
            state.update_mask(0, 0, 0, 0, 0, in_use);
            state.update_key(key, xkb::KeyDirection::Down);
            let held = state.serialize_mods(xkb::STATE_MODS_DEPRESSED);
            state.update_key(key, xkb::KeyDirection::Up);
            Some(if locks { state.serialize_mods(xkb::STATE_MODS_LOCKED) } else { held }).filter(|bits| *bits != 0)
        };
        let shift = modifier(&keymap, xkb::MOD_NAME_SHIFT);
        let caps = modifier(&keymap, xkb::MOD_NAME_CAPS);
        let num = held_by(keysym::NUM_LOCK, true).unwrap_or_else(|| modifier(&keymap, xkb::MOD_NAME_NUM));
        let level3 = held_by(keysym::ISO_LEVEL3_SHIFT, false).unwrap_or_else(|| modifier(&keymap, xkb::MOD_NAME_ISO_LEVEL3_SHIFT));

        let mut table = vec![Key::default(); usize::from(last) + 1];
        let mut state = xkb::State::new(&keymap);
        for index in 0..Level::ALL {
            let level = Level::of(index);
            let bits = |on: bool, bit: u32| if on { bit } else { 0 };
            state.update_mask(bits(level.shift, shift) | bits(level.level3, level3), 0, bits(level.caps, caps) | bits(level.num, num), 0, 0, in_use);
            for (code, key) in (1..=last).zip(table.iter_mut().skip(1)) {
                // One symbol, with Caps Lock applied to it where the key's
                // own type does not know the lock.
                key.symbols[index] = state.key_get_one_sym(keycode(code)).raw();
            }
        }
        for code in 1..=last {
            let mut symbols = symbols_of(&keymap, code, in_use);
            if let Some(latin) = &latin {
                symbols.extend(symbols_of(latin, code, 0).into_iter().take(2));
            }
            table[usize::from(code)].name = naming_symbol(&symbols);
        }
        Some(Keyboard { keys: table })
    }

    fn key(&self, code: u16) -> Option<&Key> {
        self.keys.get(usize::from(code))
    }

    /// The symbol that names a key for a binding; zero where the layout has
    /// no key with this code.
    pub(super) fn name(&self, code: u16) -> u32 {
        self.key(code).map_or(0, |k| k.name)
    }

    /// The modifier this key is, if it is one.
    pub(super) fn kind(&self, code: u16) -> Option<Kind> {
        kind_of(self.symbol(code, Level::default()))
    }

    /// The symbol a key gives with this choice of level.
    pub(super) fn symbol(&self, code: u16, level: Level) -> u32 {
        self.key(code).map_or(0, |k| k.symbols[level.index()])
    }

    /// The character a key types with this choice of level, if it types one.
    pub(super) fn character(&self, code: u16, level: Level) -> Option<char> {
        keysyms::to_char(self.symbol(code, level))
    }

    /// The key and the choice of level that type `c` with the locks as they
    /// are (`caps`, `num`): the fewest modifiers, then the lowest code.
    pub(super) fn typing(&self, c: char, caps: bool, num: bool) -> Option<(u16, Level)> {
        let codes = 1..u16::try_from(self.keys.len()).unwrap_or(u16::MAX);
        [(false, false), (true, false), (false, true), (true, true)].into_iter().find_map(|(shift, level3)| {
            let level = Level { shift, level3, caps, num };
            codes.clone().find(|code| self.character(*code, level) == Some(c)).map(|code| (code, level))
        })
    }

    /// The first key that is the modifier `kind`.
    pub(super) fn modifier_key(&self, kind: Kind) -> Option<u16> {
        (1..u16::try_from(self.keys.len()).unwrap_or(u16::MAX)).find(|code| self.kind(*code) == Some(kind))
    }

    /// The first key that gives `symbol` by itself.
    pub(super) fn key_giving(&self, symbol: u32) -> Option<u16> {
        (1..u16::try_from(self.keys.len()).unwrap_or(u16::MAX)).find(|code| self.symbol(*code, Level::default()) == symbol)
    }
}

#[cfg(test)]
#[path = "keyboard_tests.rs"]
pub(crate) mod tests;
