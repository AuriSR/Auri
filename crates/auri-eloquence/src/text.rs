//! A text as Eloquence reads it: in the character set of its language, with
//! nothing in it that Eloquence would take for a command.

use crate::languages::Written;
use auri_speech::Mark;
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// What a message is made of, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Text(Vec<u8>),
    Mark(u32),
}

/// `text` with its `marks`. `tags`: a backquote begins one of Eloquence's
/// own annotations, as the user allows; else it is a blank.
pub(crate) fn pieces(text: &str, marks: &[Mark], written: Written, tags: bool) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut from = 0;
    let said = |from: usize, to: usize, out: &mut Vec<Piece>| {
        if from < to {
            out.push(Piece::Text(encoded(&text[from..to], written, tags)));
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
    out
}

/// `text` in the character set `written`. A letter it does not have is the
/// nearest it has (without its accents); what has none there is a blank,
/// which is not spoken: Eloquence would read its place as the end of a question.
pub(crate) fn encoded(text: &str, written: Written, tags: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for c in text.nfc() {
        match c {
            '`' if !tags => out.push(b' '),
            '\n' | '\t' => out.push(c as u8),
            c if c.is_control() => out.push(b' '),
            c if c.is_ascii() => out.push(c as u8),
            c if lays_out(c) => {}
            c => match bytes_of(c, written) {
                Some(bytes) => out.extend(bytes),
                None => instead(c, written, &mut out),
            },
        }
    }
    out
}

/// Characters that only lay text out: nothing is said of them.
fn lays_out(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200c}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}' | '\u{fe0e}' | '\u{fe0f}')
}

/// `c` in the character set `written`; `None` when it is not in it.
fn bytes_of(c: char, written: Written) -> Option<Vec<u8>> {
    let mut utf8 = [0u8; 4];
    let text = c.encode_utf8(&mut utf8);
    let set = match written {
        Written::Western => encoding_rs::WINDOWS_1252,
        Written::Japanese => encoding_rs::SHIFT_JIS,
        Written::Utf8 => return Some(text.as_bytes().to_vec()),
    };
    let (bytes, _, missing) = set.encode(text);
    (!missing).then(|| bytes.into_owned())
}

/// What is said for a character that is not in the character set.
fn instead(c: char, written: Written, out: &mut Vec<u8>) {
    let words = match c {
        '\u{2010}' | '\u{2011}' | '\u{2012}' => "-",
        '\u{2015}' => " - ",
        '\u{201b}' => "'",
        '\u{201f}' => "\"",
        '\u{2024}' => ".",
        '\u{2025}' | '…' => "...",
        '\u{2028}' | '\u{2029}' => "\n",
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
            match nearest(c, written) {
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
fn nearest(c: char, written: Written) -> Option<Vec<u8>> {
    let mut parts: Vec<char> = std::iter::once(c).nfd().collect();
    if parts.len() < 2 || !parts[1..].iter().all(|p| is_combining_mark(*p)) {
        return None;
    }
    while parts.len() > 1 {
        parts.pop();
        let composed: String = parts.iter().copied().nfc().collect();
        if composed.is_ascii() {
            return Some(composed.into_bytes());
        }
        let each: Option<Vec<Vec<u8>>> = composed.chars().map(|c| bytes_of(c, written)).collect();
        if let Some(each) = each {
            return Some(each.concat());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn western(text: &str) -> String {
        encoding_rs::WINDOWS_1252.decode(&encoded(text, Written::Western, false)).0.into_owned()
    }

    #[test]
    fn a_text_is_handed_over_in_the_characters_of_its_language() {
        assert_eq!(encoded("Straße 5 €", Written::Western, false), b"Stra\xdfe 5 \x80");
        assert_eq!(encoded("日本", Written::Japanese, false), [0x93, 0xfa, 0x96, 0x7b]);
        assert_eq!(encoded("żółw", Written::Utf8, false), "żółw".as_bytes());
        // A letter and its accent apart are the letter.
        assert_eq!(western("u\u{308}ber"), "über");
    }

    #[test]
    fn what_the_characters_do_not_have_is_the_nearest_or_a_blank() {
        assert_eq!(western("Işık İğne şarkı"), "Isik Igne sarki");
        assert_eq!(western("ǚ ﬁn ｆｕｌｌ"), "ü fin full");
        assert_eq!(western("a\u{202f}b \u{4f60}\u{597d} c"), "a b    c");
        assert_eq!(western("co\u{ad}op\u{200b}er"), "coop er");
        assert_eq!(western("one\u{2028}two\u{1}three"), "one\ntwo three");
    }

    #[test]
    fn a_backquote_is_a_blank_unless_tags_are_allowed() {
        assert_eq!(encoded("a `vs200 b", Written::Western, false), b"a  vs200 b");
        assert_eq!(encoded("a `vs200 b", Written::Western, true), b"a `vs200 b");
        assert_eq!(encoded("\u{ff40}vs200", Written::Western, true), b" vs200", "nor one made of another character");
    }

    #[test]
    fn marks_are_where_they_were_in_the_text() {
        let text = |t: &str| Piece::Text(t.as_bytes().to_vec());
        assert_eq!(
            pieces("ab cd", &[(0, 1), (3, 2), (5, 3)], Written::Western, false),
            [Piece::Mark(1), text("ab "), Piece::Mark(2), text("cd"), Piece::Mark(3)]
        );
        assert_eq!(pieces("", &[(0, 1)], Written::Western, false), [Piece::Mark(1)]);
        // One inside a character is none of Auri's.
        assert_eq!(pieces("ş", &[(1, 1)], Written::Western, false), [text("s")]);
    }
}
