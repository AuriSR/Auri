//! The texts that stand in the tables of this crate, for the test that
//! writes the catalogs (`crates/auri/src/catalogs.rs`). It finds those in
//! the calls of `say!`, `count!`, `context!`, `fixed` and `get` in the source.

use crate::po::Entry;

/// A text of a table: where it stands, what a translator should know of it,
/// its context and the text.
fn entry(place: &str, explained: String, context: &str, text: &str) -> Entry {
    let explained = if explained.is_empty() { Vec::new() } else { vec![explained] };
    Entry { explained, places: vec![place.to_string()], context: context.to_string(), text: text.to_string(), ..Entry::default() }
}

/// The texts of the tables of this crate.
pub fn tables() -> Vec<Entry> {
    let mut all = Vec::new();
    for (_, next, previous) in crate::messages::NO_MORE {
        for text in [next, previous] {
            all.push(entry("auri-i18n/src/wording.rs", String::new(), "", text));
        }
    }
    for name in crate::terminal::KNOWN_COLUMNS {
        all.push(entry("auri-i18n/src/terminal.rs", "The name of a column of a table that a command writes in a terminal".into(), "terminal column", name));
    }
    for (_, name) in crate::keys::KEYS {
        all.push(entry("auri-i18n/src/keys.rs", "The name of a key, as part of a shortcut".into(), "key", name));
    }
    for name in crate::mouse::shapes() {
        all.push(entry("auri-i18n/src/mouse.rs", "The shape of the mouse pointer: stands in place of {shape} in \"{shape} cursor\"".into(), "mouse pointer", name));
    }
    for name in crate::office::color_words() {
        all.push(entry("auri-i18n/src/office.rs", "The name of a color, or how a color is described".into(), "color", name));
    }
    for (_, name) in crate::settings::SETTING_CATEGORIES.iter().chain(crate::settings::SETTING_GROUPS) {
        all.push(entry("auri-i18n/src/settings.rs", "A category or a group of the settings".into(), "", name));
    }
    for words in crate::settings::rows() {
        all.push(entry("auri-i18n/src/settings.rs", format!("The setting {}", words.key), "", words.label));
    }
    for (key, _, label) in crate::settings::choices() {
        let of = crate::settings::rows().find(|w| w.key == *key).map_or(*key, |w| w.label);
        all.push(entry("auri-i18n/src/settings.rs", format!("A value of the setting \"{of}\""), "", label));
    }
    let spoken = crate::Language::ALL.iter().map(|l| l.english_name());
    let named = crate::languages::NAMES.iter().chain(crate::recognition::RECOGNIZED).map(|(_, name)| *name);
    for name in spoken.chain(named) {
        all.push(entry("auri-i18n/src/languages.rs", "The name of a language".into(), "", name));
    }
    all.retain(|e| !e.text.is_empty());
    all
}
