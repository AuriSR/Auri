//! The names and descriptions of Auri's commands, and of the categories
//! they are grouped in, per language.
//!
//! English is written where a command is defined; this table holds the
//! other language. A command is known here by its identifier only. The
//! Turkish wording follows NVDA's Turkish catalog wherever NVDA has the
//! same command.

use crate::messages::element_name;
use crate::Language::{self, English, Turkish};

/// The words of a category of commands. An unknown category is said by its key.
pub fn category_name(language: Language, key: &str) -> &str {
    let (english, turkish) = match key {
        "speech" => ("Speech", "Konuşma"),
        "system-focus" => ("System focus", "Sistem odağı"),
        "system-caret" => ("System caret", "Sistem düzenleme imleci"),
        "system-status" => ("System status", "Sistem durumu"),
        "browse-mode" => ("Browse mode", "Tarama kipi"),
        // NVDA's category of its review cursor's commands, which are the Auri Cursor's.
        "text-review" => ("Text review", "Metin incelemesi"),
        "object-navigation" => ("Object navigation", "Nesne dolaşımı"),
        "remote-access" => ("Remote Access", "Uzaktan erişim"),
        "configuration" => ("Configuration", "Konfigürasyon"),
        "configuration-profiles" => ("Configuration profiles", "Konfigürasyon profilleri"),
        "document-formatting" => ("Document formatting", "Belge biçimlendirme"),
        // Auri's own.
        "terminals" => ("Terminals", "Uçbirimler"),
        "tools" => ("Tools", "Araçlar"),
        // Orca's group of its notification commands, and its Turkish.
        "notifications" => ("Notifications", "Bildirimler"),
        "braille" => ("Braille", "Braille"),
        "mouse" => ("Mouse", "Fare"),
        "vision" => ("Vision", "Görsellik"),
        "math" => ("Math navigation", "Matematik dolaşımı"),
        // Auri's own.
        "agent" => ("Auri Agent", "Auri Ajanı"),
        "miscellaneous" => ("Miscellaneous", "Çeşitli"),
        other => (other, other),
    };
    match language {
        English => english,
        Turkish => turkish,
    }
}

#[path = "commands_turkish.rs"]
mod turkish_table;
use turkish_table::TURKISH;

/// The Turkish name and description of a command that moves to the next or
/// previous element of a kind (`nav.<kind>.next`), made from the name of the kind.
fn turkish_movement(id: &str) -> Option<(String, String)> {
    let rest = id.strip_prefix("nav.")?;
    let (element, forward) = match rest.rsplit_once('.')? {
        (element, "next") => (element, true),
        (element, "previous") => (element, false),
        _ => return None,
    };
    let kind = match element.strip_prefix("heading-") {
        Some(level) => format!("{level}. seviye başlık"),
        None => match element_name(element) {
            // The word for something unknown: this kind has no name here.
            (_, "öge") => return None,
            (_, turkish) => turkish.to_string(),
        },
    };
    let which = if forward { ("Sonraki", "sonraki") } else { ("Önceki", "önceki") };
    // The kind stands alone: no suffix is put on it.
    Some((format!("{} {kind}", which.0), format!("Belgede: {} ögeye gider. Öge türü: {kind}.", which.1)))
}

fn turkish(id: &str) -> Option<(String, String)> {
    TURKISH.iter().chain(crate::math::COMMANDS).chain(crate::window_text::COMMANDS).find(|(i, _, _)| *i == id).map(|(_, n, d)| (n.to_string(), d.to_string())).or_else(|| turkish_movement(id))
}

/// True when the command has words of its own in every language but English,
/// which it is written in.
pub fn command_is_translated(id: &str) -> bool {
    turkish(id).is_some()
}

/// The name of a command. `english` is the name it was defined with, which
/// is also what a language that has no words for it falls back to.
pub fn command_name(language: Language, id: &str, english: &str) -> String {
    match language {
        English => english.to_string(),
        Turkish => turkish(id).map_or_else(|| english.to_string(), |(name, _)| name),
    }
}

/// The description of a command; see [`command_name`].
pub fn command_description(language: Language, id: &str, english: &str) -> String {
    match language {
        English => english.to_string(),
        Turkish => turkish(id).map_or_else(|| english.to_string(), |(_, description)| description),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_named_in_turkish_with_the_words_of_the_catalog() {
        assert_eq!(command_name(Turkish, "read.status-bar", "Read status bar"), "Durum çubuğunu oku");
        assert_eq!(command_name(Turkish, "nav.heading.next", "Next heading"), "Sonraki başlık");
        assert_eq!(command_name(Turkish, "nav.heading-2.previous", "x"), "Önceki 2. seviye başlık");
        assert_eq!(command_name(Turkish, "nav.link.previous", "x"), "Önceki link");
        assert!(command_description(Turkish, "nav.button.next", "x").contains("düğme"));
        assert_eq!(command_name(English, "nav.heading.next", "Next heading"), "Next heading");
    }

    #[test]
    fn a_command_without_turkish_words_is_named_in_english_and_reported() {
        assert_eq!(command_name(Turkish, "future.command", "Future"), "Future");
        assert_eq!(command_description(Turkish, "nav.unheard-of.next", "Moves"), "Moves");
        assert!(!command_is_translated("future.command") && command_is_translated("auri.quit"));
    }

    #[test]
    fn no_command_is_listed_twice() {
        for (i, (id, name, description)) in TURKISH.iter().enumerate() {
            assert!(!name.is_empty() && !description.is_empty(), "{id}");
            assert!(TURKISH[i + 1..].iter().all(|(other, _, _)| other != id), "{id} twice");
        }
        assert_eq!(category_name(Turkish, "system-caret"), "Sistem düzenleme imleci");
        assert_eq!(category_name(Turkish, "document-formatting"), "Belge biçimlendirme");
        assert_eq!(category_name(English, "something-new"), "something-new");
    }
}
