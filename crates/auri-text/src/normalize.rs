//! NVDA's Unicode normalization (`textUtils.unicodeNormalize`): a character
//! that is another way of writing a letter or a digit (a ligature, a letter
//! in a circle, a bold letter of mathematics) becomes that letter or digit,
//! and a letter with its mark written after it becomes the one character.

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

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
    // Most of what is read is ASCII, which is as it is normalized.
    if text.is_ascii() {
        return text.to_string();
    }
    text.chars().map(supplement).nfkc().collect()
}

/// `text` normalized, and for each character of that, which character of
/// `text` it comes from: the first of what is seen as one character.
pub fn normalized_places(text: &str) -> (String, Vec<usize>) {
    let (mut out, mut places) = (String::with_capacity(text.len()), Vec::with_capacity(text.len()));
    let mut at = 0;
    for seen in text.graphemes(true) {
        let count = seen.chars().count();
        let plain = normalized(seen);
        // What stays as many characters stays where they were, one by one.
        let same = plain.chars().count() == count;
        places.extend((0..plain.chars().count()).map(|i| if same { at + i } else { at }));
        out.push_str(&plain);
        at += count;
    }
    (out, places)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_normalized_keeps_where_it_comes_from() {
        // A ligature becomes two letters, a letter and its mark one.
        assert_eq!(normalized_places("aﬁb"), ("afib".to_string(), vec![0, 1, 1, 2]));
        assert_eq!(normalized_places("e\u{301}x"), ("éx".to_string(), vec![0, 2]));
        assert_eq!(normalized_places("a\r\nb"), ("a\r\nb".to_string(), vec![0, 1, 2, 3]));
        assert_eq!(normalized_places("plain"), ("plain".to_string(), vec![0, 1, 2, 3, 4]));
        assert_eq!(normalized("🅰🅱🅲"), "🅰🅱C", "the squared letters that are emoji stay");
    }
}
