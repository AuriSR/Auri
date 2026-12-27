//! The languages there are symbols of, as NVDA has them: a directory for
//! each (`data/locale/<locale>`) with its `symbols.dic`, its `cldr.dic` and
//! the words that stand for its letters (`characterDescriptions.dic`), or
//! some of the three; and which of them a language tag is spoken with.

use crate::descriptions::Descriptions;
use std::io::Read;
use std::sync::OnceLock;

/// The symbols of a language, compressed (see `build.rs`).
pub(crate) struct Locale {
    /// As NVDA names it: `tr`, `pt_BR`.
    name: &'static str,
    symbols: Option<&'static [u8]>,
    cldr: Option<&'static [u8]>,
    descriptions: Option<&'static [u8]>,
    /// The `descriptions`, once they were asked for: those of Chinese are of megabytes.
    words: OnceLock<Descriptions>,
}

impl Locale {
    /// The words that stand for the characters of the language. `None`: NVDA has none of it.
    pub(crate) fn descriptions(&self) -> Option<&Descriptions> {
        let packed = self.descriptions?;
        Some(self.words.get_or_init(|| Descriptions::parse(unpacked(packed))))
    }
}

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

pub(crate) fn find(name: &str) -> Option<&'static Locale> {
    LOCALES.binary_search_by(|l| l.name.cmp(name)).ok().map(|i| &LOCALES[i])
}

/// Whether there are symbols of the language named so (`tr`, `pt_BR`).
pub fn has(name: &str) -> bool {
    find(name).is_some()
}

/// The names of all languages there are symbols of.
pub fn all() -> impl Iterator<Item = &'static str> {
    LOCALES.iter().map(|l| l.name)
}

fn unpacked(packed: &[u8]) -> String {
    let mut text = String::new();
    flate2::read::DeflateDecoder::new(packed).read_to_string(&mut text).expect("compressed from a text as Auri was built");
    // A mark some of the files begin with, which is no part of the text.
    if text.starts_with('\u{feff}') {
        text.drain(..'\u{feff}'.len_utf8());
    }
    text
}

/// The text of a language's `symbols.dic`.
pub(crate) fn symbols(name: &str) -> Option<String> {
    find(name)?.symbols.map(unpacked)
}

/// The text of a language's `cldr.dic`.
pub(crate) fn cldr(name: &str) -> Option<String> {
    find(name)?.cldr.map(unpacked)
}

/// The language a tag without data of its own is spoken with, where NVDA
/// has the language by its countries only, or a synthesizer or a page by
/// another code than NVDA.
fn usual(language: &str, more: &[&str]) -> Option<&'static str> {
    let written = |what: &str| more.iter().any(|m| m.eq_ignore_ascii_case(what));
    Some(match language {
        "af" => "af_ZA",
        "nb" | "no" => "nb_NO",
        "nn" => "nn_NO",
        "pt" => "pt_PT",
        "ku" => "kmr",
        "yue" => "zh_HK",
        "zh" | "cmn" if written("HK") || written("MO") => "zh_HK",
        "zh" | "cmn" if written("Hant") || written("TW") => "zh_TW",
        "zh" | "cmn" => "zh_CN",
        _ => return None,
    })
}

/// The language of symbol data a language tag is spoken with, as NVDA looks
/// it up: the language in its country (`pt-BR` is `pt_BR`), else the
/// language (`tr-TR` is `tr`). A language there is no data of is itself,
/// without its country.
pub fn locale_of(tag: &str) -> String {
    let tag = tag.trim().split(['.', '@']).next().unwrap_or_default();
    let mut parts = tag.split(['-', '_']);
    let language = parts.next().unwrap_or_default().to_ascii_lowercase();
    let more: Vec<&str> = parts.collect();
    let in_country = more.first().map(|country| format!("{language}_{}", country.to_ascii_uppercase())).filter(|name| has(name));
    if let Some(name) = in_country {
        return name;
    }
    match usual(&language, &more) {
        Some(name) if !has(&language) => name.to_string(),
        _ => language,
    }
}

#[cfg(test)]
#[path = "locale_tests.rs"]
mod tests;
