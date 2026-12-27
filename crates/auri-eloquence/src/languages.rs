//! The languages Eloquence has, and its voices.

/// One of Eloquence's languages.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Language {
    /// Its number in the engine.
    pub id: u32,
    /// What its voice is listed as.
    pub name: &'static str,
    pub tag: &'static str,
    /// What the names of its dictionary files begin with (`enumain.dic`), as Eloquence's users have them.
    pub code: &'static str,
    pub written: Written,
}

/// What a language's text is handed over as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Written {
    /// Letters, in Windows' Western European characters.
    Western,
    /// The same, with the letters of Turkish spelled as English comes nearest to them: this language has no rule for them.
    British,
    /// The sounds of the text, which `auri-eloquence-turkish` finds.
    Turkish,
}

const fn language(id: u32, name: &'static str, tag: &'static str, code: &'static str, written: Written) -> Language {
    Language { id, name, tag, code, written }
}

/// All there are; an installation may have fewer. The first is spoken where nothing says otherwise.
pub(crate) static LANGUAGES: [Language; 11] = [
    language(0x10000, "US English", "en-US", "enu", Written::Western),
    language(0x10001, "British English", "en-GB", "eng", Written::British),
    language(0x20000, "Castilian Spanish", "es-ES", "esp", Written::Western),
    language(0x20001, "Latin American Spanish", "es-MX", "esm", Written::Western),
    language(0x30000, "French", "fr-FR", "fra", Written::Western),
    language(0x30001, "Canadian French", "fr-CA", "frc", Written::Western),
    language(0x40000, "German", "de-DE", "deu", Written::Western),
    language(0x50000, "Italian", "it-IT", "ita", Written::Western),
    language(0x70000, "Brazilian Portuguese", "pt-BR", "ptb", Written::Western),
    language(0x90000, "Finnish", "fi-FI", "fin", Written::Western),
    language(0x11_0000, "Turkish", "tr-TR", "trk", Written::Turkish),
];

/// The voices each language has, in the engine's order (its voices 1 to 8),
/// by the names Eloquence's users know them by. They are the variants of the
/// language's voice: another language is spoken by the same one.
pub(crate) const PRESETS: [&str; 8] = ["Reed", "Shelley", "Bobby", "Rocko", "Glen", "Sandy", "Grandma", "Grandpa"];

pub(crate) fn by_id(id: u32) -> Option<&'static Language> {
    LANGUAGES.iter().find(|l| l.id == id)
}

/// The number of the voice `name`, counted from 1; the first for any other name.
pub(crate) fn preset(name: Option<&str>) -> u32 {
    let at = name.and_then(|name| PRESETS.iter().position(|p| p.eq_ignore_ascii_case(name.trim())));
    at.map_or(1, |at| at as u32 + 1)
}
