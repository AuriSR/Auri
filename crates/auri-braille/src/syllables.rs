//! Where a word may be divided between two rows of a display: between its
//! syllables, by the patterns TeX divides words with. A word of a language
//! without patterns is not divided.

use hypher::Lang;

/// The most characters of a word that are looked at: what a display shows
/// of a longer one (an address, a key) is cut anywhere.
const LONGEST: usize = 200;

/// A language whose words can be divided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language(Lang);

impl Language {
    /// The language of a tag such as `tr`, `en_GB` or `pt-BR`; none when there are no patterns of it.
    pub fn of(tag: &str) -> Option<Language> {
        let code: [u8; 2] = tag.split(['-', '_']).next()?.to_ascii_lowercase().as_bytes().try_into().ok()?;
        Lang::from_iso(code).map(Language)
    }
}

/// The characters of `word` a syllable starts at, but its first. What is
/// around letters (quotes, a hyphen, a comma) is no part of a syllable.
pub fn breaks(word: &str, language: Language) -> Vec<usize> {
    let mut out = Vec::new();
    let mut at = 0;
    let word: String = word.chars().take(LONGEST).collect();
    for part in word.split_inclusive(|c: char| !c.is_alphabetic()) {
        let letters = part.trim_end_matches(|c: char| !c.is_alphabetic());
        let mut place = at;
        for syllable in hypher::hyphenate(letters, language.0) {
            if place > at {
                out.push(place);
            }
            place += syllable.chars().count();
        }
        at += part.chars().count();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn divided(word: &str, tag: &str) -> String {
        let breaks = breaks(word, Language::of(tag).expect("a language with patterns"));
        word.chars().enumerate().flat_map(|(i, c)| breaks.contains(&i).then_some('-').into_iter().chain([c])).collect()
    }

    #[test]
    fn a_word_is_divided_as_its_language_divides_it() {
        assert_eq!(divided("extensive", "en_GB"), "ex-ten-sive");
        assert_eq!(divided("bilgisayarlar", "tr"), "bil-gi-sa-yar-lar");
        assert_eq!(divided("(extensive),", "en"), "(ex-ten-sive),");
        assert_eq!(divided("öğretmen", "tr-TR"), "öğ-ret-men");
        assert!(Language::of("ja").is_none() && Language::of("").is_none() && Language::of("tlh").is_none());
    }
}
