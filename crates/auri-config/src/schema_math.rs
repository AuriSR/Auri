//! The settings of mathematics: those of NVDA's Math panel that change what
//! is said, shown and copied. Their values are MathCAT's own words, but for
//! `auto`.

use super::{Fixed, Kind, Spec};

const fn spec(key: &'static str, kind: Kind, default: Fixed, description: &'static str) -> Spec {
    Spec { key, kind, default, description }
}

const VERBOSITY: Kind = Kind::Choice(&["Terse", "Medium", "Verbose"]);

pub(super) const SPECS: &[Spec] = &[
    spec(
        "math.language",
        Kind::Choice(&["auto", "de", "el", "en", "es", "fi", "fr", "hu", "id", "nb", "pl", "pt", "ru", "sv", "vi", "zh"]),
        Fixed::Text("auto"),
        "The language formulas are said in. auto: the language of the text around them, or English where there are no words of mathematics in it.",
    ),
    spec(
        "math.speech_style",
        Kind::Choice(&["ClearSpeak", "SimpleSpeak"]),
        Fixed::Text("ClearSpeak"),
        "How formulas are put into words: as they are read in a classroom (ClearSpeak), or shorter, with where a part ends said only where it is unclear (SimpleSpeak).",
    ),
    spec("math.speech_verbosity", VERBOSITY, Fixed::Text("Medium"), "How many words are used for a formula."),
    spec(
        "math.navigation_mode",
        Kind::Choice(&["Enhanced", "Simple", "Character"]),
        Fixed::Text("Enhanced"),
        "What the arrows go by in a formula: its parts as they belong together (Enhanced), its characters but for fractions, roots and the like (Simple), or every character (Character).",
    ),
    spec("math.navigation_verbosity", VERBOSITY, Fixed::Text("Medium"), "How much is said of where the arrows go in a formula."),
    spec(
        "math.auto_zoom_out",
        Kind::Bool,
        Fixed::Bool(true),
        "Whether the arrows go out of a fraction, a root, a script or a table at its end by themselves; otherwise only Up does.",
    ),
    spec(
        "math.copy_as",
        Kind::Choice(&["MathML", "LaTeX", "ASCIIMath", "Speech"]),
        Fixed::Text("MathML"),
        "What Control+C copies the part of a formula you are on as.",
    ),
    spec(
        "math.braille_code",
        Kind::Choice(&["auto", "Nemeth", "UEB", "ASCIIMath", "LaTeX", "CMU", "French", "Russian", "Swedish", "Vietnam"]),
        Fixed::Text("auto"),
        "The braille code formulas are shown in. auto: the one used where Auri's language is spoken.",
    ),
];
