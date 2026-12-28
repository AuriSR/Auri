//! A text as Eloquence reads it: in the character set of its language, with
//! nothing in it that Eloquence would take for a command.

use crate::languages::Written;
use auri_speech::{EloquenceSettings, Mark, ShortenPauses};
use std::borrow::Cow;
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// What a message is made of, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Text(Vec<u8>),
    Mark(u32),
}

/// Makes the pause at the punctuation after it short, and that at the end of
/// the text. Eloquence spells a word a command follows without a blank.
const SHORT_PAUSE: &[u8] = b" `p1";

/// `text` with its `marks`. Where `own` allows it, a backquote begins one of
/// Eloquence's own commands; else it is a blank.
pub(crate) fn pieces(text: &str, marks: &[Mark], written: Written, own: &EloquenceSettings) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut from = 0;
    let said = |from: usize, to: usize, out: &mut Vec<Piece>| {
        let bytes = handed(&text[from..to], written, own);
        if !bytes.is_empty() {
            out.push(Piece::Text(bytes));
        }
    };
    for (at, mark) in marks {
        let at = (*at).clamp(from, text.len());
        if !text.is_char_boundary(at) {
            continue;
        }
        said(from, at, &mut out);
        out.push(Piece::Mark(*mark));
        from = at;
    }
    said(from, text.len(), &mut out);
    if own.shorten_pauses != ShortenPauses::Never {
        let last = out.iter_mut().rev().find_map(|piece| match piece {
            Piece::Text(bytes) if !bytes.trim_ascii().is_empty() => Some(bytes),
            _ => None,
        });
        // After punctuation that ends the text, its pause is as long as it is there.
        if let Some(last) = last.filter(|bytes| !ends_in_punctuation(bytes)) {
            last.extend(SHORT_PAUSE);
            last.push(b' ');
        }
    }
    out
}

/// A part of a text as Eloquence is handed it: its commands as they are, the rest as its language reads it.
fn handed(text: &str, written: Written, own: &EloquenceSettings) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 1);
    let mut rest = text;
    while !rest.is_empty() {
        let command = if own.voice_tags { rest.find('`').unwrap_or(rest.len()) } else { rest.len() };
        let (read, after) = rest.split_at(command);
        let read = match written {
            Written::Western => encoded(&apart_from_digits(read)),
            Written::British => encoded(&apart_from_digits(&turkish_letters(read))),
            Written::Turkish => turkish(read),
        };
        out.extend(if own.shorten_pauses == ShortenPauses::Always { with_short_pauses(&read, own.abbreviations) } else { read });
        // A command is a backquote and all until a blank.
        let (command, after) = after.split_at(after.find(char::is_whitespace).unwrap_or(after.len()));
        if !command.is_empty() {
            out.push(b' ');
            out.extend(command.bytes().filter(u8::is_ascii_graphic));
            out.push(b' ');
        }
        rest = after;
    }
    out
}

/// Turkish, as its sounds. Each part begins with a blank: two words of sounds without one between them are spelled.
fn turkish(text: &str) -> Vec<u8> {
    let sounds = auri_eloquence_turkish::to_eci(text);
    if sounds.is_empty() {
        return Vec::new();
    }
    [b" ", sounds.as_bytes()].concat()
}

/// Whether what is heard of a text ends in punctuation Eloquence pauses at.
fn ends_in_punctuation(text: &[u8]) -> bool {
    let closing = |c: &u8| c.is_ascii_whitespace() || matches!(c, b')' | b'"' | b'\'' | b'}' | 0x92 | 0x94 | 0xbb);
    text.iter().rev().find(|c| !closing(c)).is_some_and(|c| matches!(c, b'.' | b',' | b';' | b':' | b'!' | b'?' | b'-' | 0x96 | 0x97))
}

/// The pause at each punctuation mark after a word or a number made short. A
/// command after a bracket would have that read, and one before the period of
/// an abbreviation that is written out (`abbreviations`) would hide it.
fn with_short_pauses(text: &[u8], abbreviations: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 16);
    let end = text.trim_ascii_end().len();
    for (at, c) in text.iter().enumerate() {
        let before = at.checked_sub(1).map(|before| text[before]);
        let after_word = before.is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b']' | b'"' | 0xc0..));
        let last = at + 1 >= end;
        let ends = last || text[at + 1].is_ascii_whitespace();
        if after_word && ends && (matches!(c, b',' | b';' | b':' | b'!' | b'?') || (*c == b'.' && (last || !abbreviations))) {
            out.extend(SHORT_PAUSE);
        }
        out.push(*c);
    }
    out
}

/// A blank between a word and the digits right after it ("Windows11"): with
/// none, Eloquence spells the word. Not after one letter ("A4") nor after
/// capitals ("COVID19"), which are spelled as well where they stand alone.
fn apart_from_digits(text: &str) -> Cow<'_, str> {
    let mut out = String::new();
    let (mut kept, mut letters, mut capitals) = (0, 0, true);
    for (at, c) in text.char_indices() {
        if c.is_ascii_digit() && letters >= 2 && !capitals {
            out += &text[kept..at];
            out.push(' ');
            kept = at;
        }
        if c.is_alphabetic() {
            capitals = c.is_uppercase() && (capitals || letters == 0);
            letters += 1;
        } else {
            letters = 0;
        }
    }
    if kept == 0 {
        return text.into();
    }
    (out + &text[kept..]).into()
}

/// The letters of Turkish that English does not have, inside words, as British
/// English comes nearest to them: "göz" is "goaz". By itself a letter keeps its
/// name.
fn turkish_letters(text: &str) -> Cow<'_, str> {
    if !text.contains(['ç', 'Ç', 'ö', 'Ö', 'ü', 'Ü', 'â', 'Â', 'î', 'Î', 'û', 'Û']) {
        return text.into();
    }
    let vowel = |c: char| "aeiouAEIOUöüÖÜâîûÂÎÛıİ".contains(c);
    let letters: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 8);
    for (at, &c) in letters.iter().enumerate() {
        let before = at.checked_sub(1).map(|b| letters[b]);
        let after = letters.get(at + 1).copied();
        let beside = |of: fn(char) -> bool| before.is_some_and(of) || after.is_some_and(of);
        let first_vowel = || !letters[..at].iter().rev().take_while(|c| c.is_alphabetic()).any(|c| vowel(*c));
        let spelled = match c {
            _ if !beside(char::is_alphanumeric) => None,
            // One s at the end of a word is read as z.
            'ç' | 'Ç' if !after.is_some_and(char::is_alphabetic) => Some("ss"),
            'ç' | 'Ç' => Some("s"),
            'ö' | 'Ö' => Some("oa"),
            // After a vowel "u" would be one sound with it.
            'ü' | 'Ü' if first_vowel() || before.is_some_and(vowel) => Some("oo"),
            'ü' | 'Ü' | 'û' | 'Û' => Some("u"),
            'â' | 'Â' => Some("a"),
            'î' | 'Î' => Some("i"),
            _ => None,
        };
        match spelled {
            None => out.push(c),
            Some(s) if c.is_lowercase() => out += s,
            Some(s) if beside(char::is_uppercase) => out += &s.to_ascii_uppercase(),
            Some(s) => {
                out += &s[..1].to_ascii_uppercase();
                out += &s[1..];
            }
        }
    }
    out.into()
}

/// `text` in Windows' Western European characters. A letter they do not have
/// is the nearest there is (without its accents); what has none there is a
/// blank, which is not spoken: Eloquence would read its place as the end of a
/// question.
fn encoded(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for c in text.nfc() {
        match c {
            '`' => out.push(b' '),
            '\n' | '\t' => out.push(c as u8),
            c if c.is_control() => out.push(b' '),
            c if c.is_ascii() => out.push(c as u8),
            // Eloquence takes one that does not break a line for a part of the word before it, and spells that.
            c if c.is_whitespace() => out.push(if matches!(c, '\u{2028}' | '\u{2029}') { b'\n' } else { b' ' }),
            c if lays_out(c) => {}
            c => match western(c) {
                Some(byte) => out.push(byte),
                None => instead(c, &mut out),
            },
        }
    }
    out
}

/// Characters that only lay text out: nothing is said of them.
fn lays_out(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\u{fe0e}' | '\u{fe0f}')
}

/// `c` in the Western European characters; `None` when it is not one of them.
fn western(c: char) -> Option<u8> {
    let mut utf8 = [0u8; 4];
    let (bytes, _, missing) = encoding_rs::WINDOWS_1252.encode(c.encode_utf8(&mut utf8));
    bytes.first().copied().filter(|_| !missing)
}

/// What is said for a character that is not in the character set.
fn instead(c: char, out: &mut Vec<u8>) {
    let words = match c {
        '\u{2010}' | '\u{2011}' | '\u{2012}' => "-",
        '\u{2015}' => " - ",
        '\u{201b}' => "'",
        '\u{201f}' => "\"",
        '\u{2024}' => ".",
        '\u{2025}' | '…' => "...",
        'ı' => "i",
        'ẞ' => "SS",
        '\u{fb00}' => "ff",
        '\u{fb01}' => "fi",
        '\u{fb02}' => "fl",
        '\u{fb03}' => "ffi",
        '\u{fb04}' => "ffl",
        '\u{fb05}' | '\u{fb06}' => "st",
        // Full-width ASCII, but for the backquote.
        '\u{ff01}'..='\u{ff5e}' if c != '\u{ff40}' => {
            out.extend(char::from_u32(c as u32 - 0xfee0).map(|c| c as u8));
            return;
        }
        _ => {
            match nearest(c) {
                Some(bytes) => out.extend(bytes),
                None => out.push(b' '),
            }
            return;
        }
    };
    out.extend(words.as_bytes());
}

/// The letter `c` with as few of its accents taken off as make it one the
/// character set has: `ǚ` is `ü`, `ş` is `s`.
fn nearest(c: char) -> Option<Vec<u8>> {
    let mut parts: Vec<char> = std::iter::once(c).nfd().collect();
    if parts.len() < 2 || !parts[1..].iter().all(|p| is_combining_mark(*p)) {
        return None;
    }
    while parts.len() > 1 {
        parts.pop();
        let composed: String = parts.iter().copied().nfc().collect();
        // A backquote is a letter's only in name.
        if let Some(bytes) = composed.chars().map(western).collect::<Option<Vec<u8>>>().filter(|b| !b.contains(&b'`')) {
            return Some(bytes);
        }
    }
    None
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
