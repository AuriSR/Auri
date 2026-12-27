//! The settings of NVDA's Math panel.

/// How formulas are said, shown and copied, in MathCAT's words, or `auto`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathSettings {
    /// A language MathCAT has words for, or `auto`: the one around the formula.
    pub language: String,
    pub speech_style: String,
    pub speech_verbosity: String,
    pub navigation_mode: String,
    pub navigation_verbosity: String,
    pub auto_zoom_out: bool,
    /// `MathML`, `LaTeX`, `ASCIIMath` or `Speech`.
    pub copy_as: String,
    /// A braille code of MathCAT's, or `auto`: the one of Auri's language.
    pub braille_code: String,
}

impl MathSettings {
    /// The braille code NVDA takes by itself where `language` is spoken.
    pub fn braille_code_for(language: &str) -> &'static str {
        match language.split(['-', '_']).next().unwrap_or_default() {
            "af" | "en" | "ga" | "mn" | "ro" => "UEB",
            "an" | "ca" | "es" | "gl" | "pt" => "CMU",
            "da" | "de" | "nb" | "nn" => "LaTeX",
            "sv" => "Swedish",
            "vi" => "Vietnam",
            _ => "ASCIIMath",
        }
    }
}

impl Default for MathSettings {
    fn default() -> Self {
        MathSettings {
            language: "auto".into(),
            speech_style: "ClearSpeak".into(),
            speech_verbosity: "Medium".into(),
            navigation_mode: "Enhanced".into(),
            navigation_verbosity: "Medium".into(),
            auto_zoom_out: true,
            copy_as: "MathML".into(),
            braille_code: "auto".into(),
        }
    }
}
