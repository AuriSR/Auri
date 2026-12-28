//! What Auri says while typing on a display's braille keyboard, as NVDA's
//! braille input says it. Turkish from NVDA's catalog.

use crate::catalog::get;
use crate::{context, say};
use crate::Language;

/// Something Auri says of braille input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrailleInputMessage<'a> {
    /// A cell that made no text yet, by its dots ("1 2 5").
    Dots(&'a str),
    /// The cells typed make nothing the table knows (NVDA's "Unsupported input").
    Unsupported,
    /// A modifier is held for the next cell: its name, by the key's name in a shortcut (`control`).
    Held(&'a str),
    /// A modifier held is let go.
    Released(&'a str),
    /// In input help, a key of the braille keyboard: its dots ("1 2", none for the
    /// space bar alone), with the space bar or not, and what it does.
    Help { dots: &'a str, space: bool, does: BrailleKeyDoes },
}

/// What a key of the braille keyboard does, as NVDA's input help says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrailleKeyDoes {
    /// `bk:dots`.
    Input,
    /// `bk:dot7`.
    Erase,
    /// `bk:dot8`.
    Enter,
    /// `bk:dot7+dot8`.
    Translate,
}

/// The words for `message` in `language`.
pub fn braille_input_text(language: Language, message: &BrailleInputMessage<'_>) -> String {
    let fixed = |text| get(language, text).to_string();
    match *message {
        BrailleInputMessage::Dots(dots) => say!(language, "dot {dots}", dots),
        BrailleInputMessage::Unsupported => fixed("Unsupported input"),
        BrailleInputMessage::Held(key) => crate::key_name(language, key),
        BrailleInputMessage::Released(key) => say!(language, "{key} released", key = crate::key_name(language, key)),
        BrailleInputMessage::Help { dots, space, does } => format!("{}. {}", key_text(language, dots, space), does_text(language, does)),
    }
}

/// NVDA's words for a key of the braille keyboard in input help (`_makeDisplayText`).
fn key_text(language: Language, dots: &str, space: bool) -> String {
    match (dots.is_empty(), space) {
        (false, true) => say!(language, "space with dot {dots}", dots),
        (false, false) => say!(language, "dot {dots}", dots),
        (true, _) => get(language, context!("braille keyboard", "space")).to_string(),
    }
}

fn does_text(language: Language, does: BrailleKeyDoes) -> &'static str {
    let fixed = |text| get(language, text);
    match does {
        BrailleKeyDoes::Input => fixed("Inputs braille dots via the braille keyboard"),
        BrailleKeyDoes::Erase => fixed("Erases the last entered braille cell or character"),
        BrailleKeyDoes::Enter => fixed("Translates any braille input and presses the enter key"),
        BrailleKeyDoes::Translate => fixed("Translates any braille input"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn nvda_s_words() {
        assert_eq!(braille_input_text(English, &BrailleInputMessage::Dots("3 4 5 6")), "dot 3 4 5 6");
        assert_eq!(braille_input_text(Turkish, &BrailleInputMessage::Dots("1")), "nokta 1");
        assert_eq!(braille_input_text(Turkish, &BrailleInputMessage::Unsupported), "Desteklenmeyen giriş");
        assert_eq!(braille_input_text(English, &BrailleInputMessage::Held("control")), "Control");
        assert_eq!(braille_input_text(Turkish, &BrailleInputMessage::Released("shift")), "şift bırakıldı");
        let help = |dots, space, does| BrailleInputMessage::Help { dots, space, does };
        assert_eq!(braille_input_text(English, &help("1 2", false, BrailleKeyDoes::Input)), "dot 1 2. Inputs braille dots via the braille keyboard");
        assert_eq!(
            braille_input_text(Turkish, &help("1", true, BrailleKeyDoes::Input)),
            "aralıkla birlikte nokta 1. Kabartma klavye üzerinden braille alfabesi girişi yapar"
        );
        assert_eq!(braille_input_text(English, &help("", true, BrailleKeyDoes::Input)), "space. Inputs braille dots via the braille keyboard");
        assert_eq!(braille_input_text(Turkish, &help("7 8", false, BrailleKeyDoes::Translate)), "nokta 7 8. Braille girişini çevirir");
    }
}
