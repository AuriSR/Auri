//! The words of mathematics: what is said about going into a formula, the
//! settings of NVDA's Math panel, and the Turkish of the commands, all with
//! the words of NVDA's Turkish catalog where it has them.

use crate::catalog::get;
use crate::settings::Words;
use crate::Language;

/// What is said about a formula besides its own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathMessage {
    /// Asked to go into something that is no formula.
    NotMath,
    /// Nothing here reads formulas.
    NotSupported,
    /// The formula could not be gone into.
    NotStarted,
    /// The formula could not be moved in.
    NotMoved,
}

/// The words for `message` in `language`.
pub fn math_text(language: Language, message: MathMessage) -> &'static str {
    use MathMessage::*;
    let fixed = |text| get(language, text);
    match message {
        NotMath => fixed("Not math"),
        NotSupported => fixed("Math interaction not supported."),
        NotStarted => fixed("Error in starting navigation of math."),
        NotMoved => fixed("Error in navigating math"),
    }
}

const fn words(key: &'static str, label: &'static str) -> Words {
    Words { key, category: "formatting", label }
}

#[rustfmt::skip]
pub(crate) const SETTINGS: &[Words] = &[
    words("math.language", "Language"),
    words("math.speech_style", "Speech style"),
    words("math.speech_verbosity", "Speech verbosity"),
    words("math.navigation_mode", "Default navigation mode"),
    words("math.navigation_verbosity", "Navigation verbosity"),
    words("math.auto_zoom_out", "Automatically zoom out of two-dimensional notation"),
    words("math.copy_as", "Copy math as"),
    words("math.braille_code", "Braille output code"),
];

/// The labels of what the settings can be: (setting, value, English, Turkish).
#[rustfmt::skip]
pub(crate) const CHOICES: &[(&str, &str, &str)] = &[
    ("math.language", "auto", "Automatic"),
    ("math.language", "de", "German"),
    ("math.language", "el", "Greek"),
    ("math.language", "en", "English"),
    ("math.language", "es", "Spanish"),
    ("math.language", "fi", "Finnish"),
    ("math.language", "fr", "French"),
    ("math.language", "hu", "Hungarian"),
    ("math.language", "id", "Indonesian"),
    ("math.language", "nb", "Norwegian"),
    ("math.language", "pl", "Polish"),
    ("math.language", "pt", "Portuguese"),
    ("math.language", "ru", "Russian"),
    ("math.language", "sv", "Swedish"),
    ("math.language", "vi", "Vietnamese"),
    ("math.language", "zh", "Chinese"),
    ("math.speech_verbosity", "Terse", "Terse"),
    ("math.speech_verbosity", "Medium", "Medium"),
    ("math.speech_verbosity", "Verbose", "Verbose"),
    ("math.navigation_verbosity", "Terse", "Terse"),
    ("math.navigation_verbosity", "Medium", "Medium"),
    ("math.navigation_verbosity", "Verbose", "Verbose"),
    ("math.speech_style", "ClearSpeak", "ClearSpeak"),
    ("math.speech_style", "SimpleSpeak", "SimpleSpeak"),
    ("math.navigation_mode", "Enhanced", "Enhanced"),
    ("math.navigation_mode", "Simple", "Simple"),
    ("math.navigation_mode", "Character", "Character"),
    ("math.copy_as", "MathML", "MathML"),
    ("math.copy_as", "LaTeX", "LaTeX"),
    ("math.copy_as", "ASCIIMath", "ASCIIMath"),
    ("math.copy_as", "Speech", "Speech"),
    ("math.braille_code", "auto", "Automatic"),
    ("math.braille_code", "Nemeth", "Nemeth"),
    ("math.braille_code", "UEB", "UEB"),
    ("math.braille_code", "ASCIIMath", "ASCIIMath"),
    ("math.braille_code", "LaTeX", "LaTeX"),
    ("math.braille_code", "CMU", "CMU"),
    ("math.braille_code", "French", "French"),
    ("math.braille_code", "Russian", "Russian"),
    ("math.braille_code", "Swedish", "Swedish"),
    ("math.braille_code", "Vietnam", "Vietnamese"),
];

#[cfg(test)]
mod tests {
    use crate::Language::Turkish;
    use crate::{choice_label, command_name, setting_group_name, setting_label};

    #[test]
    fn mathematics_has_nvdas_turkish_words() {
        assert_eq!(setting_label(Turkish, "math.speech_style"), "Konuşma tarzı");
        assert_eq!(setting_group_name(Turkish, "math.speech_style"), Some("Matematik"));
        assert_eq!(choice_label(Turkish, "math.navigation_mode", "Enhanced"), "Geliştirilmiş");
        assert_eq!(command_name(Turkish, "Math: set placemarker 10"), "Matematik: 10. yer işaretini koy");
    }
}
