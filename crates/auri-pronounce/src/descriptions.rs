//! The words that stand for characters where a text is spelled so that no
//! letter can be mistaken for another: NVDA's character descriptions
//! (`characterProcessing.CharacterDescriptions`), in each of its languages
//! (`data/locale/<locale>/characterDescriptions.dic`). Alfa, Bravo in
//! English, Adana, Bolu in Turkish; the Chinese, Japanese and Korean ones
//! tell what a character means, or a word it is in.

use crate::locale::{find, Locale};

/// The languages whose letters are written joined to one, which has a word
/// of its own then (NVDA's `LANGS_WITH_CONJUNCT_CHARS`).
const CONJUNCTS: [&str; 13] = ["hi", "as", "bn", "gu", "kn", "kok", "ml", "mni", "mr", "pa", "te", "ur", "ta"];

/// The words of one language.
pub(crate) struct Descriptions {
    text: String,
    /// Where each character's line begins, where its first tab is and where
    /// the line ends, in the order of the characters.
    entries: Vec<[u32; 3]>,
    /// The bytes of the longest run of characters that has words.
    longest: usize,
}

impl Descriptions {
    /// Read NVDA's file: a line for each character, tabs between it and its
    /// words. A line that begins with # says nothing, nor does one without
    /// a tab, nor one without a word. Of two lines of one character the
    /// last is the one that counts.
    pub(crate) fn parse(text: String) -> Descriptions {
        let mut entries = Vec::new();
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let start = at;
            at += line.len();
            let line = line.trim_end_matches(['\r', '\n']);
            if let Some(tab) = line.find('\t').filter(|_| !line.starts_with('#')) {
                if tab > 0 && !line[tab..].trim().is_empty() {
                    // The largest of NVDA's files are of a few megabytes.
                    entries.push([start, start + tab, start + line.len()].map(|at| at as u32));
                }
            }
        }
        let key = |[start, tab, _]: &[u32; 3]| &text[*start as usize..*tab as usize];
        entries.sort_by(|a, b| key(a).cmp(key(b)));
        let longest = entries.iter().map(|e| key(e).len()).max().unwrap_or(0);
        Descriptions { text, entries, longest }
    }

    /// The words of a character, or of several that are written as one.
    pub(crate) fn get(&self, character: &str) -> Option<impl Iterator<Item = &str>> {
        let key = |[start, tab, _]: &[u32; 3]| &self.text[*start as usize..*tab as usize];
        let after = self.entries.partition_point(|e| key(e) <= character);
        let entry = self.entries[..after].last().filter(|e| key(e) == character)?;
        Some(self.text[entry[1] as usize..entry[2] as usize].split('\t').map(str::trim).filter(|word| !word.is_empty()))
    }
}

/// The words of a language, as NVDA looks for them: those of the language
/// in its country, else of the language. `None`: it has none.
fn table(locale: &str) -> Option<&'static Descriptions> {
    let of = |name: &str| find(name).and_then(Locale::descriptions);
    of(locale).or_else(|| of(locale.split('_').next()?))
}

/// Whether letters of the language are written joined to one.
pub(crate) fn joins(locale: &str) -> bool {
    CONJUNCTS.contains(&locale.split('_').next().unwrap_or_default())
}

/// The small letter of a capital in the language: in Turkish and
/// Azerbaijani İ is the capital of i, and I that of ı.
fn small(locale: &str, character: &str) -> String {
    match (locale.split('_').next(), character) {
        (Some("tr" | "az"), "I") => "ı".into(),
        (Some("tr" | "az"), "İ") => "i".into(),
        _ => character.to_lowercase(),
    }
}

/// The words of `character` as it is written, else its English ones.
fn written(locale: &str, character: &str) -> Option<Vec<&'static str>> {
    [locale, "en"].into_iter().find_map(|name| table(name)?.get(character)).map(Iterator::collect)
}

/// The words that stand for a character in the language, a capital by its
/// small letter; English ones where the language has none. `None`: it has no words.
pub(crate) fn words(locale: &str, character: &str) -> Option<Vec<&'static str>> {
    let joined = if joins(locale) { written(locale, character) } else { None };
    joined.or_else(|| written(locale, &small(locale, character)))
}

/// The items a text of a language with joined letters is spelled in, as
/// NVDA parts it (`getCharDescListFromText`): the longest run of characters
/// from each place on that has words, else the one character there.
pub(crate) fn joined(locale: &str, text: &str) -> Vec<String> {
    let longest = table(locale).map_or(0, |t| t.longest);
    let mut items = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let ends = rest.char_indices().map(|(at, c)| at + c.len_utf8()).take_while(|end| *end <= longest);
        let end = ends.filter(|end| written(locale, &rest[..*end]).is_some()).last().unwrap_or(first.len_utf8());
        items.push(rest[..end].to_string());
        rest = &rest[end..];
    }
    items
}

#[cfg(test)]
#[path = "descriptions_tests.rs"]
mod tests;
