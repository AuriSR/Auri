//! The names of keys, and how a keyboard shortcut is shown to the user.
//!
//! A shortcut is known in code by its text form (`auri+shift+up`), which is
//! never localized. Here it becomes what is shown and read: "Auri+Shift+Up
//! arrow". The Turkish key names are those of NVDA's Turkish catalog.

use crate::catalog::{get, get_in};
use crate::say;
use crate::Language;

/// Names of keys that are not said as they are written:
/// (name in a shortcut's text form, English). A new key is added as a row
/// at the end.
pub(crate) const KEYS: &[(&str, &str)] = &[
    ("auri", "Auri"),
    ("control", "Control"),
    ("alt", "Alt"),
    ("shift", "Shift"),
    ("super", "Super"),
    ("tab", "Tab"),
    ("enter", "Enter"),
    ("escape", "Escape"),
    ("space", "Space"),
    ("home", "Home"),
    ("end", "End"),
    ("left", "Left arrow"),
    ("right", "Right arrow"),
    ("up", "Up arrow"),
    ("down", "Down arrow"),
    ("pageup", "Page up"),
    ("pagedown", "Page down"),
    ("backspace", "Backspace"),
    ("delete", "Delete"),
    ("comma", "Comma"),
    ("equal", "Equals"),
    ("kpenter", "Numpad enter"),
    ("kp5", "Numpad 5"),
    ("insert", "Insert"),
    ("kp-insert", "Numpad insert"),
    ("capslock", "Caps lock"),
    ("kp0", "Numpad 0"),
    ("kp1", "Numpad 1"),
    ("kp2", "Numpad 2"),
    ("kp3", "Numpad 3"),
    ("kp4", "Numpad 4"),
    ("kp6", "Numpad 6"),
    ("kp7", "Numpad 7"),
    ("kp8", "Numpad 8"),
    ("kp9", "Numpad 9"),
    ("kpdelete", "Numpad delete"),
    ("kpminus", "Numpad minus"),
    ("kpplus", "Numpad plus"),
    ("kpdivide", "Numpad divide"),
    ("kpmultiply", "Numpad multiply"),
    // Keys that type a mark, named in words: a mark by itself is not said at every punctuation level.
    ("period", "Period"),
    ("semicolon", "Semicolon"),
    ("[", "Left bracket"),
    ("]", "Right bracket"),
    ("applications", "Applications"),
    ("printscreen", "Print screen"),
    ("pause", "Pause"),
    ("playpause", "Play pause"),
    ("stop", "Stop"),
    ("previoustrack", "Previous track"),
    ("nexttrack", "Next track"),
    // By the names NVDA's symbols have for it.
    ("-", "Dash"),
];

/// The name of one key of a shortcut's text form. A key without a row is
/// shown as it is written, in capitals ("f7" is "F7"). A letter is a
/// capital of the language, as on its keyboards: in Turkish the key i is
/// İ, for I is the capital of ı, which is another key.
pub fn key_name(language: Language, name: &str) -> String {
    match KEYS.iter().find(|(key, _)| *key == name) {
        Some((_, english)) => get_in(language, "key", english).to_string(),
        None => crate::uppercase(language, name),
    }
}

/// A shortcut as it is shown: its keys by name, joined with `+`.
pub fn gesture_display(language: Language, gesture: &str) -> String {
    // A key of a braille display is said by its name, as NVDA says it (`fwinlt`).
    if let Some(name) = gesture.strip_prefix(DISPLAY_SOURCE).and_then(|g| g.strip_prefix(':')) {
        return name.to_string();
    }
    gesture.split('+').map(|part| key_name(language, part.trim())).collect::<Vec<_>>().join("+")
}

/// How a braille display's key's gesture starts: NVDA's source of BRLTTY's.
const DISPLAY_SOURCE: &str = "br(brltty)";

/// What a shortcut that is a key of a braille display is for: the
/// display's driver, as NVDA's window of input gestures names it.
pub fn display_source(gesture: &str) -> Option<&'static str> {
    gesture.starts_with(DISPLAY_SOURCE).then_some("BRLTTY")
}

/// Which keyboards a shortcut is for: one layout ("desktop keyboard"), or
/// all of them. An unknown layout is said by its name.
pub fn gesture_source(language: Language, layout: Option<&str>) -> String {
    let fixed = |text| get(language, text).to_string();
    match layout {
        None => fixed("keyboard, all layouts"),
        Some("desktop") => fixed("desktop keyboard"),
        Some("laptop") => fixed("laptop keyboard"),
        Some(layout) => say!(language, "{layout} keyboard", layout),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn a_shortcut_is_shown_with_the_names_of_its_keys() {
        assert_eq!(gesture_display(English, "auri+shift+up"), "Auri+Shift+Up arrow");
        assert_eq!(gesture_display(Turkish, "auri+shift+up"), "Auri+şift+yukarı ok");
        assert_eq!(gesture_display(English, "auri+f7"), "Auri+F7");
        assert_eq!(gesture_display(Turkish, "br(brltty):fwinlt"), "fwinlt");
        assert_eq!(display_source("br(brltty):route"), Some("BRLTTY"));
        assert_eq!(display_source("auri+t"), None);
        assert_eq!(gesture_display(Turkish, "auri+control+k"), "Auri+kontrol+K");
        assert_eq!(gesture_display(English, "h"), "H");
        assert_eq!(gesture_display(Turkish, "shift+comma"), "şift+virgül");
        assert_eq!(gesture_display(English, "auri+shift+kpdelete"), "Auri+Shift+Numpad delete");
        assert_eq!(gesture_display(Turkish, "kpplus"), "numaratör artı");
        assert_eq!(gesture_display(Turkish, "auri+period"), "Auri+nokta");
        assert_eq!(gesture_display(English, "auri+control+]"), "Auri+Control+Right bracket");
        assert_eq!(gesture_display(Turkish, "shift+applications"), "şift+uygulama");
    }

    #[test]
    fn a_letter_is_written_in_capitals_by_the_rules_of_the_language() {
        // In Turkish the capital of i is İ: I is the capital of ı, another key.
        assert_eq!(gesture_display(Turkish, "auri+i"), "Auri+İ");
        assert_eq!(gesture_display(Turkish, "shift+i"), "şift+İ");
        assert_eq!(gesture_display(English, "auri+i"), "Auri+I");
        assert_eq!(gesture_display(Turkish, "auri+f12"), "Auri+F12");
    }

    /// The shortcuts in a source of the keymap: the first text of every row
    /// of its tables (`("auri+kp7", …`), before its tests.
    fn shortcuts_written_in(source: &str) -> Vec<&str> {
        let code = source.split("#[cfg(test)]").next().unwrap_or_default();
        code.split("(\"")
            .skip(1)
            .filter_map(|after| after.split('"').next())
            .filter(|text| !text.is_empty() && text.chars().all(|c| c.is_ascii_graphic() && c != '{' && c != '}'))
            .collect()
    }

    #[test]
    fn every_key_of_the_built_in_shortcuts_has_a_name_in_every_language() {
        // This crate depends on no other, so the keymap is read as it is
        // written: the keys Auri knows by name, and the built-in shortcuts.
        let sources = [
            include_str!("../../auri-input/src/gesture.rs"),
            include_str!("../../auri-input/src/keymap.rs"),
            include_str!("../../auri-input/src/keymap_review.rs"),
        ];
        let written: Vec<&str> = sources.iter().flat_map(|source| shortcuts_written_in(source)).collect();
        for known in ["kpmultiply", "auri+space", "shift+comma", "auri+kp7", "auri+["] {
            assert!(written.contains(&known), "{known} is not found: the keymap is written differently now");
        }
        // A letter, a digit and a function key are said as they are written.
        let said_as_written = |key: &str| {
            matches!(key.as_bytes(), [c] if c.is_ascii_alphanumeric())
                || key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=12).contains(&n))
        };
        let mut unnamed: Vec<&str> = written
            .iter()
            .flat_map(|shortcut| shortcut.split('+'))
            .filter(|key| !said_as_written(key) && !KEYS.iter().any(|(name, _)| name == key))
            .collect();
        unnamed.sort_unstable();
        unnamed.dedup();
        assert!(unnamed.is_empty(), "keys without a name: {unnamed:?}");
    }

    #[test]
    fn the_keyboards_a_shortcut_is_for_are_named_as_the_catalog_names_them() {
        assert_eq!(gesture_source(Turkish, None), "klavye, tüm düzenler");
        assert_eq!(gesture_source(Turkish, Some("laptop")), "dizüstü klavye");
        assert_eq!(gesture_source(English, Some("desktop")), "desktop keyboard");
        assert_eq!(gesture_source(English, None), "keyboard, all layouts");
    }
}
