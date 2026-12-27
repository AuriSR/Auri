//! The endings of nouns: whether the letters after a stem of the dictionary are nothing but endings (Ankara+da, masa+lar+ı).
//!
//! They have to go with the vowel before them and the consonant before them, so that another word that begins like the
//! stem is not taken for it ("dünya" is not dün+ya).
//!
//! In a pattern `A` is a low vowel (a, e), `I` a high one (ı, i, u, ü), `D` d or t, `C` c or ç; other letters are themselves.

use crate::letters::{harmonic_high, harmonic_low, is_voiceless, is_vowel, plain};

const PLURAL: &[&str] = &["lAr", "lArI", "lArIn"];
const POSSESSIVE: &[&str] = &["Im", "m", "In", "n", "I", "sI", "ImIz", "mIz", "InIz", "nIz"];
const CASE: &[&str] = &["yI", "nI", "yA", "A", "nA", "DA", "nDA", "DAn", "nDAn", "nIn", "ylA", "lA", "CA", "nCA"];
/// Endings that make words, and -ki.
const DERIVATIONAL: &[&str] = &["ki", "kü", "lI", "lIk", "lIğ", "sIz", "CI", "CIk", "CIğ"];
/// The copula and its persons.
const COPULA: &[&str] = &["DIr", "ydI", "DI", "ymIş", "mIş", "ysA", "sA", "yken", "ken", "yIm", "sIn", "yIz", "Iz", "sInIz"];
const TEMPLATES: &[&[&str]] = &[PLURAL, POSSESSIVE, CASE, DERIVATIONAL, COPULA];

/// The most letters of endings one after the other: where the search ends.
const MAX_CHAIN: usize = 32;

/// The letter of a pattern, by the vowel and the letter before it.
fn expand(template: char, prev_vowel: char, prev_char: char) -> char {
    match template {
        'A' => harmonic_low(prev_vowel),
        'I' => harmonic_high(prev_vowel),
        'D' if is_voiceless(prev_char) => 't',
        'D' => 'd',
        'C' if is_voiceless(prev_char) => 'ç',
        'C' => 'c',
        other => other,
    }
}

/// How many letters `pattern` takes at the beginning of `rest`, if it is there, with the last vowel and the last letter for what
/// comes next.
fn match_prefix(template: &str, rest: &[char], mut prev_vowel: char, mut prev_char: char) -> Option<(usize, char, char)> {
    let mut letters = rest.iter();
    for t in template.chars() {
        let c = expand(t, prev_vowel, prev_char);
        if letters.next() != Some(&c) {
            return None;
        }
        if is_vowel(c) {
            prev_vowel = c;
        }
        prev_char = c;
    }
    Some((rest.len() - letters.len(), prev_vowel, prev_char))
}

/// Whether `rest` is nothing but endings after a stem whose last vowel and last letter these are. Nothing at all is.
pub(crate) fn is_suffix_chain(rest: &[char], prev_vowel: char, prev_char: char) -> bool {
    if rest.len() > MAX_CHAIN {
        return false;
    }
    let mut failed = Vec::new();
    chain_from(rest, 0, plain(prev_vowel), prev_char, &mut failed)
}

/// Whether `rest` is one of `patterns`, after a stem whose last vowel and last letter these are.
pub(crate) fn is_one_of(rest: &[char], prev_vowel: char, prev_char: char, templates: &[&str]) -> bool {
    templates.iter().any(|t| match_prefix(t, rest, plain(prev_vowel), prev_char).is_some_and(|(length, ..)| length == rest.len()))
}

/// Whether `rest[pos..]` is nothing but endings. What was tried in vain is kept in `failed`, so that the search stays linear.
fn chain_from(rest: &[char], pos: usize, prev_vowel: char, prev_char: char, failed: &mut Vec<(usize, char, char)>) -> bool {
    if pos == rest.len() {
        return true;
    }
    if failed.contains(&(pos, prev_vowel, prev_char)) {
        return false;
    }
    for template in TEMPLATES.iter().flat_map(|list| list.iter()) {
        let Some((length, next_vowel, next_char)) = match_prefix(template, &rest[pos..], prev_vowel, prev_char) else {
            continue;
        };
        if chain_from(rest, pos + length, next_vowel, next_char, failed) {
            return true;
        }
    }
    failed.push((pos, prev_vowel, prev_char));
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(stem: &str, rest: &str) -> bool {
        let s: Vec<char> = stem.chars().collect();
        let r: Vec<char> = rest.chars().collect();
        let v = s.iter().rev().copied().find(|&c| is_vowel(c)).unwrap();
        is_suffix_chain(&r, v, *s.last().unwrap())
    }

    #[test]
    fn case_and_plural_suffixes_are_accepted() {
        assert!(chain("ankara", "da"));
        assert!(chain("ankara", "dan"));
        assert!(chain("istanbul", "da"));
        assert!(chain("masa", "lar"));
        assert!(chain("masa", "ları"));
        assert!(chain("masa", "larımızda"));
        assert!(chain("nasıl", "sınız"));
        assert!(chain("bugün", "kü"));
        assert!(chain("sonra", "dan"));
        assert!(chain("şimdi", "lik"));
    }

    #[test]
    fn devoicing_is_checked() {
        assert!(chain("türk", "çe"));
        assert!(chain("sokak", "ta"));
        assert!(!chain("sokak", "da"));
    }

    #[test]
    fn harmony_is_checked() {
        assert!(!chain("dün", "ya"));
        assert!(!chain("masa", "ler"));
        assert!(!chain("pasta", "ne"));
    }

    #[test]
    fn non_suffixes_are_rejected() {
        assert!(!chain("masa", "j"));
        assert!(!chain("masa", "l"));
        assert!(!chain("kasa", "p"));
        assert!(!chain("tamam", "lamak"));
    }

    #[test]
    fn single_templates_follow_harmony_and_devoicing() {
        let r = |s: &str| s.chars().collect::<Vec<_>>();
        assert!(is_one_of(&r("sanız"), 'u', 'r', &["sAnIz"]));
        assert!(is_one_of(&r("ti"), 'e', 'k', &["DI"]));
        assert!(is_one_of(&r("dı"), 'ı', 'r', &["DI"]));
        assert!(!is_one_of(&r("di"), 'ı', 'r', &["DI"]));
        assert!(!is_one_of(&r("sese"), 'e', 'r', &["sA"]));
        assert!(!is_one_of(&r(""), 'e', 'r', &["sA"]));
    }

    #[test]
    fn empty_rest_is_accepted() {
        assert!(chain("masa", ""));
    }

    #[test]
    fn ambiguous_long_chains_finish_quickly() {
        // "ın" is "In" or "I" and "n": with a bad end every way would be tried.
        let rest = format!("{}x", "ın".repeat(15));
        assert!(!chain("nasıl", &rest));
        assert!(!chain("nasıl", &"ın".repeat(100)));
    }
}
