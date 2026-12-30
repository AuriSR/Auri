//! The table of a layout, against the layouts the system describes.

use super::*;
use crate::helper::codes as c;
use crate::helper::GivenKeymap;

pub(crate) fn layout(layout: &str, variant: &str) -> Keyboard {
    let names = XkbNames { rules: "evdev".into(), model: "pc105".into(), layout: layout.into(), variant: variant.into(), ..XkbNames::default() };
    Keyboard::compile(&names).unwrap_or_else(|| panic!("the system describes the layout {layout}({variant})"))
}

const PLAIN: Level = Level { shift: false, level3: false, caps: false, num: false };
const SHIFT: Level = Level { shift: true, ..PLAIN };
const ALTGR: Level = Level { level3: true, ..PLAIN };
const CAPS: Level = Level { caps: true, ..PLAIN };
const NUM: Level = Level { num: true, ..PLAIN };

#[test]
fn the_american_layout_names_its_keys_and_types_with_shift_and_the_locks() {
    let k = layout("us", "");
    assert_eq!(k.name(c::Q), 'q' as u32);
    assert_eq!(k.name(c::TAB), keysym::TAB);
    assert_eq!(k.name(c::INSERT), keysym::INSERT);
    assert_eq!(k.name(c::KP_0), keysym::KP_INSERT);
    assert_eq!(k.name(c::CAPS_LOCK), keysym::CAPS_LOCK);
    assert_eq!(k.name(0), 0, "no key has the code zero");
    assert_eq!(k.name(keys::MAX), 0);
    assert_eq!(k.name(u16::MAX), 0, "a code the keyboard does not have names nothing");
    assert_eq!([PLAIN, SHIFT, CAPS, Level { shift: true, ..CAPS }].map(|l| k.character(c::Q, l)), [Some('q'), Some('Q'), Some('Q'), Some('q')]);
    // Caps Lock makes capitals of letters and leaves the digits alone.
    assert_eq!([PLAIN, SHIFT, CAPS].map(|l| k.character(c::N1, l)), [Some('1'), Some('!'), Some('1')]);
    // The keypad types its digits with Num Lock, and navigates without.
    assert_eq!(k.character(c::KP_7, PLAIN), None);
    assert_eq!(k.symbol(c::KP_7, PLAIN), keysym::KP_HOME);
    assert_eq!(k.character(c::KP_7, NUM), Some('7'));
    assert_eq!(k.character(c::KP_0, NUM), Some('0'));
    assert_eq!(k.symbol(c::KP_0, PLAIN), keysym::KP_INSERT);
    // Keys that type nothing.
    for code in [c::TAB, c::ENTER, c::ESC, c::LEFT_SHIFT, c::F2, c::DOWN, c::INSERT] {
        assert_eq!(k.character(code, PLAIN), None, "{code}");
    }
    assert_eq!(k.character(c::SPACE, SHIFT), Some(' '));
}

#[test]
fn the_modifiers_are_told_apart_by_what_the_layout_makes_of_their_keys() {
    let us = layout("us", "");
    assert_eq!(us.kind(c::LEFT_SHIFT), Some(Kind::Shift));
    assert_eq!(us.kind(c::RIGHT_SHIFT), Some(Kind::Shift));
    assert_eq!(us.kind(c::LEFT_CTRL), Some(Kind::Control));
    assert_eq!(us.kind(c::RIGHT_CTRL), Some(Kind::Control));
    assert_eq!(us.kind(c::LEFT_ALT), Some(Kind::Alt));
    assert_eq!(us.kind(c::LEFT_META), Some(Kind::Super));
    assert_eq!(us.kind(c::CAPS_LOCK), Some(Kind::Lock));
    assert_eq!(us.kind(c::NUM_LOCK), Some(Kind::Lock));
    assert_eq!(us.kind(c::Q), None);
    assert_eq!(us.kind(c::INSERT), None);
    // The right Alt is an Alt on the American layout, and the level-3
    // modifier where the layout has a third level.
    assert_eq!(us.kind(c::RIGHT_ALT), Some(Kind::Alt));
    assert_eq!(layout("tr", "").kind(c::RIGHT_ALT), Some(Kind::Level3));
    assert_eq!(layout("de", "").kind(c::RIGHT_ALT), Some(Kind::Level3));
}

#[test]
fn the_turkish_q_layout_types_its_letters() {
    let k = layout("tr", "");
    let typed = |code: u16| [PLAIN, SHIFT, CAPS].map(|l| k.character(code, l).unwrap_or('?'));
    assert_eq!(typed(c::LEFT_BRACE), ['ğ', 'Ğ', 'Ğ']);
    assert_eq!(typed(c::RIGHT_BRACE), ['ü', 'Ü', 'Ü']);
    assert_eq!(typed(c::SEMICOLON), ['ş', 'Ş', 'Ş']);
    assert_eq!(typed(c::COMMA), ['ö', 'Ö', 'Ö']);
    assert_eq!(typed(c::DOT), ['ç', 'Ç', 'Ç']);
    // The dotless i and the dotted one are two keys: each has its own capital.
    assert_eq!(typed(c::I), ['ı', 'I', 'I']);
    assert_eq!(typed(c::APOSTROPHE), ['i', 'İ', 'İ']);
    // Shift undoes Caps Lock for a letter.
    assert_eq!(k.character(c::APOSTROPHE, Level { shift: true, ..CAPS }), Some('i'));
    assert_eq!(k.character(c::I, Level { shift: true, ..CAPS }), Some('ı'));
    // The third level: what AltGr types.
    assert_eq!(k.character(c::Q, ALTGR), Some('@'));
    assert_eq!(k.character(c::E, ALTGR), Some('€'));
    // The key of the dotless i is named by the capital it has, as an X
    // server names it: the commands on the letter i are on both keys.
    assert_eq!(crate::gesture::normalize_key(k.name(c::I)), 'i' as u32);
    assert_eq!(k.name(c::APOSTROPHE), 'i' as u32);
}

#[test]
fn the_turkish_f_layout_types_its_letters() {
    let k = layout("tr", "f");
    let typed = |code: u16| [PLAIN, SHIFT, CAPS].map(|l| k.character(code, l).unwrap_or('?'));
    assert_eq!(k.name(c::Q), 'f' as u32);
    assert_eq!(typed(c::E), ['ğ', 'Ğ', 'Ğ']);
    assert_eq!(typed(c::R), ['ı', 'I', 'I']);
    assert_eq!(typed(c::S), ['i', 'İ', 'İ']);
    assert_eq!(typed(c::G), ['ü', 'Ü', 'Ü']);
    assert_eq!(typed(c::APOSTROPHE), ['ş', 'Ş', 'Ş']);
    assert_eq!(k.character(c::S, Level { shift: true, ..CAPS }), Some('i'));
}

#[test]
fn a_key_without_a_latin_letter_is_named_by_the_one_of_the_american_layout() {
    let k = layout("ru", "");
    assert_eq!(k.character(c::Q, PLAIN), Some('й'));
    assert_eq!(k.character(c::Q, SHIFT), Some('Й'));
    assert_eq!(k.name(c::Q), 'q' as u32);
    assert_eq!(k.name(c::H), 'h' as u32);
    // A key that names itself is not renamed.
    assert_eq!(k.name(c::TAB), keysym::TAB);
    assert_eq!(k.name(c::N1), '1' as u32);
}

#[test]
fn the_description_of_the_compositor_is_read_in_the_layout_that_is_in_use() {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let three =
        xkb::Keymap::new_from_names(&context, "evdev", "pc105", "us,tr,ru", ",f,", None, xkb::KEYMAP_COMPILE_NO_FLAGS).expect("the three layouts");
    let text: std::sync::Arc<str> = three.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1).into();
    let given = |text: &std::sync::Arc<str>, in_use| XkbNames { given: Some(GivenKeymap { text: text.clone(), in_use }), ..XkbNames::default() };
    let with = |in_use| Keyboard::compile(&given(&text, in_use)).expect("what the compositor gives is a layout");
    let q = |in_use| (with(in_use).character(c::Q, PLAIN), with(in_use).character(c::Q, SHIFT), with(in_use).name(c::Q));
    assert_eq!(q(0), (Some('q'), Some('Q'), 'q' as u32));
    assert_eq!(q(1), (Some('f'), Some('F'), 'f' as u32));
    assert_eq!(q(2), (Some('й'), Some('Й'), 'q' as u32), "named by a layout that has a Latin letter there");
    // Num Lock and the keys that are the same in every layout are still found.
    assert_eq!(with(2).kind(c::NUM_LOCK), with(0).kind(c::NUM_LOCK));
    assert_eq!(with(2).name(c::TAB), keysym::TAB);
    // A place the description does not have: its last layout.
    assert_eq!(q(9), q(2));
    assert!(Keyboard::compile(&given(&"no layout".into(), 0)).is_none());
}

#[test]
fn a_layout_the_system_does_not_have_is_not_compiled() {
    let names = |layout: &str| XkbNames { layout: layout.into(), ..XkbNames::default() };
    assert!(Keyboard::compile(&names("no-such-layout")).is_none());
    assert!(Keyboard::compile(&names("u\0s")).is_none());
    // Empty names are the default of the system.
    assert!(Keyboard::compile(&XkbNames::default()).is_some());
}

#[test]
fn a_character_is_typed_by_its_key_with_the_fewest_modifiers() {
    let k = layout("tr", "");
    assert_eq!(k.typing('q', false, false), Some((c::Q, PLAIN)));
    assert_eq!(k.typing('Q', false, false), Some((c::Q, SHIFT)));
    // Caps Lock on: the capital takes no Shift, the small letter does.
    assert_eq!(k.typing('Q', true, false), Some((c::Q, CAPS)));
    assert_eq!(k.typing('q', true, false), Some((c::Q, Level { shift: true, ..CAPS })));
    // The row of digits, not the keypad; @ with AltGr on the Turkish Q layout.
    assert_eq!(k.typing('1', false, true), Some((c::N1, NUM)));
    assert_eq!(k.typing('@', false, false), Some((c::Q, ALTGR)));
    assert_eq!(k.typing('\u{2603}', false, false), None);
    assert_eq!(k.modifier_key(Kind::Shift), Some(c::LEFT_SHIFT));
    assert_eq!(k.key_giving(keysym::RETURN), Some(c::ENTER));
}
