//! The names and descriptions of Auri's commands, and of the categories
//! they are grouped in, per language.
//!
//! English is written where a command is defined, and is what the other
//! languages are found by.

use crate::catalog::{get, translated, translated_in};
use crate::Language;

/// The words of a category of commands. An unknown category is said by its key.
pub fn category_name(language: Language, key: &str) -> &str {
    get(
        language,
        match key {
            "speech" => "Speech",
            "system-focus" => "System focus",
            "system-caret" => "System caret",
            "system-status" => "System status",
            "browse-mode" => "Browse mode",
            // NVDA's category of its review cursor's commands, which are the Auri Cursor's.
            "text-review" => "Text review",
            "object-navigation" => "Object navigation",
            "remote-access" => "Remote Access",
            "configuration" => "Configuration",
            "configuration-profiles" => "Configuration profiles",
            "document-formatting" => "Document formatting",
            // Auri's own.
            "terminals" => "Terminals",
            "tools" => "Tools",
            // Orca's group of its notification commands, and its Turkish.
            "notifications" => "Notifications",
            "braille" => "Braille",
            "mouse" => "Mouse",
            "vision" => "Vision",
            "math" => "Math navigation",
            // Auri's own.
            "agent" => "Auri Agent",
            "resource-monitor" => "Resource Monitor",
            "miscellaneous" => "Miscellaneous",
            other => return other,
        },
    )
}

/// The name of a command. `english` is the name it was defined with, which
/// is also what a language that has no words for it falls back to.
pub fn command_name(language: Language, english: &str) -> String {
    translated_in(language, "command", english).to_string()
}

/// The description of a command; see [`command_name`].
pub fn command_description(language: Language, english: &str) -> String {
    translated(language, english).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn commands_are_named_in_turkish_with_the_words_of_the_catalog() {
        assert_eq!(command_name(Turkish, "Read status bar"), "Durum çubuğunu oku");
        assert_eq!(command_name(Turkish, "Next heading"), "Sonraki başlık");
        assert_eq!(command_name(Turkish, "Previous heading at level 2"), "Önceki 2. seviye başlık");
        assert_eq!(command_name(English, "Next heading"), "Next heading");
    }

    #[test]
    fn a_command_without_words_in_the_language_is_named_in_english() {
        assert_eq!(command_name(Turkish, "A future command"), "A future command");
        assert_eq!(command_description(Turkish, "Does what no command does."), "Does what no command does.");
        assert_eq!(category_name(Turkish, "system-caret"), "Sistem düzenleme imleci");
        assert_eq!(category_name(Turkish, "document-formatting"), "Belge biçimlendirme");
        assert_eq!(category_name(English, "something-new"), "something-new");
    }
}
