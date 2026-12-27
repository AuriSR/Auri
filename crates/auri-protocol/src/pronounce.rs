//! The speech dictionaries and the symbols of pronunciation, as Auri's
//! windows ask for and change them (NVDA's dictionary dialogs and its
//! "Punctuation/symbol pronunciation" dialog).

use serde::{Deserialize, Serialize};

/// One entry of a dictionary.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct DictionaryEntryInfo {
    pub pattern: String,
    pub replacement: String,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub case_sensitive: bool,
    /// How the pattern matches: `anywhere`, `word`, `part-of-word`,
    /// `start-of-word`, `end-of-word`, `regex`, `unix`.
    pub kind: String,
}

/// `dictionary.describe` parameters: which dictionary, `default`, `voice`,
/// `temporary` or `application` (of the application the user was in last,
/// outside Auri's own windows). The entries come in pieces that fit a message.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct DictionaryDescribe {
    pub which: String,
    #[serde(default)]
    pub offset: usize,
}

/// Result of `dictionary.describe`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct DictionaryDescription {
    pub which: String,
    /// Whose dictionary it is: the voice's key, the application's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    pub entries: Vec<DictionaryEntryInfo>,
    /// Where the next piece starts, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
}

/// `dictionary.set` parameters: every entry of the dictionary, replacing
/// those there were. `owner` is the one the description gave. A dictionary
/// that does not fit a message is sent in pieces: `offset` is how many
/// entries were sent before this piece, and only the last one (`done`)
/// changes the dictionary.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DictionarySet {
    pub which: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    pub entries: Vec<DictionaryEntryInfo>,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "yes")]
    pub done: bool,
}

fn yes() -> bool {
    true
}

/// Result of `dictionary.set`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct DictionarySetResult {
    /// False when an entry was refused (a pattern that is no pattern): then nothing was changed.
    pub applied: bool,
    #[serde(default)]
    pub saved: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

/// One symbol, as the symbols window shows and changes it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SymbolInfo {
    pub identifier: String,
    #[serde(default)]
    pub display_name: String,
    pub replacement: String,
    /// `none`, `some`, `most`, `all`, `char`.
    pub level: String,
    /// `never`, `always`, `norep`.
    pub preserve: String,
    /// One of the language's own (it cannot be taken away, only changed).
    #[serde(default)]
    pub builtin: bool,
}

/// `symbols.describe` parameters. The symbols come in pieces that fit a message.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SymbolsDescribe {
    #[serde(default)]
    pub offset: usize,
}

/// Result of `symbols.describe`: the symbols of the language of Auri's speech.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SymbolsDescription {
    /// The language: `en`, `tr`.
    pub locale: String,
    pub symbols: Vec<SymbolInfo>,
    /// Where the next piece starts, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
}

/// `symbols.set` parameters: the symbols changed or added, and the user's
/// own symbols taken away, of the language the description gave.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SymbolsSet {
    pub locale: String,
    #[serde(default)]
    pub changed: Vec<SymbolInfo>,
    #[serde(default)]
    pub removed: Vec<String>,
}

/// Result of `symbols.set`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SymbolsSetResult {
    pub applied: bool,
    #[serde(default)]
    pub saved: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}
