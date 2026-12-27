//! NVDA's spelling of text (`speech.getSpellingSpeech`): each character said
//! by itself, by the name its symbol has whatever the symbol level, a
//! capital told as one; and NVDA's Unicode normalization
//! (`textUtils.unicodeNormalize`), which says a character that is another
//! way of writing a letter or a digit as that letter or digit.

use crate::descriptions::{joined, joins, words};
use crate::locale::locale_of;
use crate::pronouncer::Pronouncer;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

/// What NVDA puts between the words of one character.
const IDEOGRAPHIC_COMMA: &str = "、";

/// NVDA's supplement to the normalization: the capital letters in a black
/// circle and in a black square, which the standard leaves as they are. Of
/// the squared ones, A, B, O and P are emoji (blood types, parking) and stay.
fn supplement(c: char) -> char {
    let letter = |from: u32| char::from_u32(u32::from('A') + (c as u32 - from)).unwrap_or(c);
    match c as u32 {
        0x1F150..=0x1F169 => letter(0x1F150),
        0x1F170 | 0x1F171 | 0x1F17E | 0x1F17F => c,
        0x1F170..=0x1F189 => letter(0x1F170),
        _ => c,
    }
}

/// `text` as NVDA's Unicode normalization makes it: its supplement, then
/// the compatibility composition of the standard (NFKC).
pub fn normalized(text: &str) -> String {
    // Most of what is spoken is ASCII, which is as it is normalized.
    if text.is_ascii() {
        return text.to_string();
    }
    text.chars().map(supplement).nfkc().collect()
}

/// One character of a text that is spelled, as it is said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spelled {
    /// What is said for it: its name as a symbol, its word where words are
    /// asked for, or the character itself. Empty: nothing is said for it.
    pub text: String,
    /// It is a capital: told by the pitch, the word or the beep of the user's choice.
    pub capital: bool,
    /// It is said as Unicode normalization made it ("normalized" may be said after it).
    pub normalized: bool,
}

/// Python's `str.isupper`: a capital among its letters, and no small one.
fn is_upper(text: &str) -> bool {
    text.chars().any(char::is_uppercase) && !text.chars().any(char::is_lowercase)
}

/// The selectors of text or emoji presentation are never heard, and the
/// names of the Unicode Consortium are of the characters without them.
fn without_selectors(item: &str) -> String {
    let bare: String = item.chars().filter(|c| !matches!(c, '\u{fe0e}' | '\u{fe0f}')).collect();
    if bare.is_empty() {
        item.to_string()
    } else {
        bare
    }
}

impl Pronouncer {
    /// All the words that stand for a character in the voice's language, as
    /// NVDA says them of a character alone. `None`: it has none.
    pub fn description(&self, character: &str) -> Option<String> {
        words(self.default_locale(), character).map(|words| words.join(IDEOGRAPHIC_COMMA))
    }

    /// `text` spelled, as NVDA spells it (`_getSpellingSpeechWithoutCharMode`),
    /// in the language `tag` (`None`: the voice's): each character with what
    /// is said for it. Nothing for an empty text ("blank" is the caller's to
    /// say). Blanks at the end are not spelled, unless the text is blanks
    /// only. With `in_words` a character is said by the word that stands for
    /// it (NVDA's character descriptions: Alfa, Bravo), a character alone by
    /// all of its words; one without any is said as when none are asked for.
    /// Unicode normalization, where it is in force and no words are asked
    /// for, has a character that is another way of writing something said as
    /// that. In languages whose letters are written joined to one, those that
    /// have a word together are one item.
    pub fn spell(&self, text: &str, tag: Option<&str>, in_words: bool) -> Vec<Spelled> {
        let locale = tag.map_or_else(|| self.default_locale().to_string(), locale_of);
        let normalization = self.normalization() && !in_words;
        let text = if text.chars().all(char::is_whitespace) { text } else { text.trim_end() };
        // Several characters that are one once normalized (a letter and its mark) are spelled as that one.
        let composed = Some(normalized(text)).filter(|n| normalization && text.chars().nth(1).is_some() && n.chars().count() == 1);
        let composition = composed.is_some();
        let text = composed.as_deref().unwrap_or(text);
        let name = |item: &str| self.symbol_name(&without_selectors(item), tag);
        // Normalizing, a character is what is seen as one: a letter with the marks written after it, an emoji of several.
        let items: Vec<String> = if joins(&locale) {
            joined(&locale, text)
        } else if normalization && !composition {
            text.graphemes(true).map(str::to_string).collect()
        } else {
            text.chars().map(String::from).collect()
        };
        let alone = text.chars().nth(1).is_none();
        let mut out = Vec::new();
        for item in items.iter().map(String::as_str) {
            let capital = is_upper(item);
            let mut say = |text: String, normalized: bool| out.push(Spelled { text, capital, normalized });
            let description = if in_words { words(&locale, item) } else { None };
            if let Some(words) = description {
                say(if alone { words.join(IDEOGRAPHIC_COMMA) } else { words[0].to_string() }, composition);
            } else if let Some(symbol) = name(item) {
                say(symbol, composition);
            } else if normalization && !composition {
                let plain = normalized(item);
                if plain != item {
                    // What it is another way of writing, each character by its name.
                    let names: Vec<String> = plain.chars().map(|c| name(c.encode_utf8(&mut [0; 4])).unwrap_or_else(|| c.to_string())).collect();
                    say(names.join(" "), true);
                } else {
                    // What is seen as one character and is not written otherwise: each of its characters.
                    for c in item.chars() {
                        let c = c.to_string();
                        say(name(&c).unwrap_or(c), false);
                    }
                }
            } else {
                say(item.to_string(), composition);
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "spelling_tests.rs"]
mod tests;
