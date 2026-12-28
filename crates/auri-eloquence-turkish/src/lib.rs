//! Turkish for Eloquence: a Turkish text as the phonemes, syllables and stress it is spoken with, in the notation the
//! engine takes in a text. The letter rules of the Turkish pack itself are those of the Finnish one it is made from, and
//! are not used.
//!
//! A word is `` `[.1ha.0va] ``: each syllable begins with a dot and its stress (1 stressed, 2 a second stress, 0 none), a
//! long vowel is `'a:'`, and `. , ; : ? !` come right after the bracket. Words are apart by a blank.
//!
//! Before the particle of a yes or no question (mi and its forms) there is `` `0 `` by itself (`` `[.0gel.1di] `0 `[.0mi]? ``): by
//! it the engine puts the height of the tune on the syllable before the particle. It has to have a blank on both sides,
//! or else the engine spells all of it. These are the only backquotes written; one in the text never gets through.
//!
//! 1. [`normalize`]: numbers, abbreviations, names of letters, punctuation.
//! 2. [`g2p`]: letters to phonemes.
//! 3. [`syllable`].
//! 4. The stress: [`stress`], [`lexicon`], [`suffix`].

#![forbid(unsafe_code)]

mod g2p;
mod letters;
mod lexicon;
mod normalize;
mod numbers;
mod stress;
mod suffix;
mod syllable;

use normalize::{punct_rank, Item, SpokenWord};
use stress::StressMode;

/// A Turkish text in the notation of the Turkish pack: ASCII only, words, blanks and punctuation.
pub fn to_eci(text: &str) -> String {
    let items = normalize::normalize(text);
    let mut out = String::with_capacity(text.len() * 3);
    for (i, item) in items.iter().enumerate() {
        match item {
            Item::Word(w) => {
                let next = match items.get(i + 1) {
                    Some(Item::Word(next)) => Some(next),
                    _ => None,
                };
                let unstressed = is_article(w, next);
                let mut word = String::new();
                if render_word(w, unstressed, &mut word) {
                    if !out.is_empty() {
                        out.push(' ');
                    }
                    if is_question_particle(w) {
                        out.push_str(QUESTION_PARTICLE_MARK);
                        out.push(' ');
                    }
                    out.push_str(&word);
                }
            }
            Item::Punct(p) => push_punct(&mut out, *p),
        }
    }
    out
}

/// Before the particle of a yes or no question (see above).
const QUESTION_PARTICLE_MARK: &str = "`0";

/// The particle written as a word (mi, misin, müydü ...).
fn is_question_particle(w: &SpokenWord) -> bool {
    w.mode == StressMode::Auto && stress::is_question_particle(&w.chars)
}

/// "bir" as an article ("bir ses") has no stress: written as a word, with one after it. As a number it has: written in
/// digits, or before punctuation ("bir, iki") or a word without stress ("bir de", "bir mi?").
fn is_article(w: &SpokenWord, next: Option<&SpokenWord>) -> bool {
    w.mode == StressMode::Auto
        && !w.numeral
        && w.chars == ['b', 'i', 'r']
        && next.is_some_and(|n| n.mode != StressMode::Auto || !stress::is_unstressed_word(&n.chars))
}

/// Punctuation right after the last word: of several the strongest, and none where no word is before it.
fn push_punct(out: &mut String, p: char) {
    match out.chars().last() {
        Some(']') => out.push(p),
        Some(last) if punct_rank(p) > punct_rank(last) && is_kept_punct(last) => {
            out.pop();
            out.push(p);
        }
        _ => {}
    }
}

fn is_kept_punct(c: char) -> bool {
    matches!(c, '.' | ',' | ';' | ':' | '?' | '!')
}

/// Write a word as `` `[.0he.1ce] ``; `unstressed`: without stress. False, and nothing written, where it has no syllable.
fn render_word(w: &SpokenWord, unstressed: bool, out: &mut String) -> bool {
    let t = g2p::transcribe(&w.chars, lexicon::length_only_circumflex(&w.chars));
    let segs = t.segs;
    let ranges = syllable::split(&segs);
    let Some(last) = ranges.len().checked_sub(1) else {
        return false;
    };
    // The stress is found by the vowels as written; two that ğ made one are one syllable.
    let syllable_of = |k: usize| t.vowel_map.get(k).copied().unwrap_or(last).min(last);
    let stressed = if unstressed { None } else { stress::stressed_syllable(&w.chars, w.mode, w.capitalized).map(syllable_of) };
    // From the first to the last, as the vowels are.
    let secondary: Vec<usize> = w.secondary.iter().map(|&k| syllable_of(k)).collect();
    out.push_str("`[");
    for (i, range) in ranges.into_iter().enumerate() {
        out.push('.');
        out.push(if stressed == Some(i) {
            '1'
        } else if secondary.binary_search(&i).is_ok() {
            '2'
        } else {
            '0'
        });
        for seg in &segs[range] {
            seg.write(out);
        }
    }
    out.push(']');
    true
}

#[cfg(test)]
mod tests;
