//! Letters: made small as Turkish has it, their kinds and their names.
//!
//! All else here works on the small letters made here: the 29 of the Turkish alphabet, â, î, û, and q, w, x. Accented
//! Latin letters become the nearest Turkish one; letters of other alphabets are left out.

/// "İ" in two parts: I and this dot.
const COMBINING_DOT: char = '\u{0307}';
/// "â" in two parts.
const COMBINING_CIRCUMFLEX: char = '\u{0302}';
/// "ğ" in two parts.
const COMBINING_BREVE: char = '\u{0306}';
/// "ç" and "ş" in two parts.
const COMBINING_CEDILLA: char = '\u{0327}';
/// "ö" and "ü" in two parts.
const COMBINING_DIAERESIS: char = '\u{0308}';

/// The small letter of a character (I to ı, İ to i), and the second one where it is two (ß). `None`: it is no letter known here.
fn fold_char(c: char) -> Option<(char, Option<char>)> {
    let folded = match c {
        'a'..='z' => c,
        'I' => 'ı',
        'A'..='Z' => c.to_ascii_lowercase(),
        'ç' | 'Ç' => 'ç',
        'ğ' | 'Ğ' => 'ğ',
        'ı' => 'ı',
        'İ' => 'i',
        'ö' | 'Ö' => 'ö',
        'ş' | 'Ş' => 'ş',
        'ü' | 'Ü' => 'ü',
        'â' | 'Â' => 'â',
        'î' | 'Î' => 'î',
        'û' | 'Û' => 'û',
        // Other accented Latin letters: the nearest Turkish sound.
        'á' | 'à' | 'ã' | 'å' | 'ā' | 'Á' | 'À' | 'Ã' | 'Å' | 'Ā' => 'a',
        'ă' | 'ą' | 'Ă' | 'Ą' => 'a',
        'ä' | 'Ä' | 'é' | 'è' | 'ê' | 'ë' | 'ē' | 'É' | 'È' | 'Ê' | 'Ë' | 'Ē' | 'æ' | 'Æ' => 'e',
        'ę' | 'ě' | 'ė' | 'ĕ' | 'Ę' | 'Ě' | 'Ė' | 'Ĕ' => 'e',
        'í' | 'ì' | 'ï' | 'ī' | 'Í' | 'Ì' | 'Ï' | 'Ī' => 'i',
        'į' | 'ĩ' | 'ĭ' | 'Į' | 'Ĩ' | 'Ĭ' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ō' | 'ø' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ō' | 'Ø' => 'o',
        'œ' | 'Œ' | 'ő' | 'Ő' => 'ö',
        'ú' | 'ù' | 'ū' | 'Ú' | 'Ù' | 'Ū' => 'u',
        'ů' | 'ų' | 'ũ' | 'ŭ' | 'Ů' | 'Ų' | 'Ũ' | 'Ŭ' => 'u',
        'ű' | 'Ű' => 'ü',
        'ñ' | 'Ñ' | 'ń' | 'Ń' | 'ň' | 'Ň' | 'ņ' | 'Ņ' => 'n',
        // The last two are the Romanian s with a comma.
        'ś' | 'Ś' | 'š' | 'Š' | 'ș' | 'Ș' => 'ş',
        'č' | 'Č' | 'ć' | 'Ć' => 'ç',
        'ț' | 'Ț' | 'ţ' | 'Ţ' | 'ť' | 'Ť' => 't',
        'ž' | 'Ž' => 'j',
        'ż' | 'Ż' | 'ź' | 'Ź' => 'z',
        'ý' | 'Ý' | 'ÿ' | 'Ÿ' => 'y',
        'ł' | 'Ł' | 'ľ' | 'Ľ' | 'ĺ' | 'Ĺ' | 'ļ' | 'Ļ' => 'l',
        'đ' | 'Đ' | 'ď' | 'Ď' => 'd',
        'ř' | 'Ř' | 'ŕ' | 'Ŕ' => 'r',
        'ķ' | 'Ķ' => 'k',
        'ģ' | 'Ģ' => 'g',
        'ß' => return Some(('s', Some('s'))),
        _ => return None,
    };
    Some((folded, None))
}

/// Add the small letter of `c` to `out`; false, and nothing added, where it is no letter.
pub(crate) fn fold_into(c: char, out: &mut Vec<char>) -> bool {
    let Some((first, second)) = fold_char(c) else {
        return false;
    };
    out.push(first);
    out.extend(second);
    true
}

/// What is passed over inside a word without dividing it: combining marks, the soft hyphen, blanks of no width.
pub(crate) fn is_ignorable(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}' | '\u{00AD}' | '\u{200B}'..='\u{200D}' | '\u{FEFF}')
}

pub(crate) fn is_letter(c: char) -> bool {
    fold_char(c).is_some()
}

/// The letters of a word made small. A dot, hat, breve, cedilla or diaeresis that comes apart is put to the letter before it;
/// other combining marks are left out.
pub(crate) fn fold_word(original: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(original.len());
    for &c in original {
        match c {
            COMBINING_DOT => {
                if let Some(last) = out.last_mut().filter(|c| **c == 'ı') {
                    *last = 'i';
                }
            }
            COMBINING_CIRCUMFLEX => {
                if let Some(last) = out.last_mut() {
                    *last = match *last {
                        'a' => 'â',
                        'i' | 'ı' => 'î',
                        'u' => 'û',
                        other => other,
                    };
                }
            }
            COMBINING_BREVE => {
                if let Some(last) = out.last_mut().filter(|c| **c == 'g') {
                    *last = 'ğ';
                }
            }
            COMBINING_CEDILLA => {
                if let Some(last) = out.last_mut() {
                    *last = match *last {
                        'c' => 'ç',
                        's' => 'ş',
                        other => other,
                    };
                }
            }
            COMBINING_DIAERESIS => {
                if let Some(last) = out.last_mut() {
                    *last = match *last {
                        'o' => 'ö',
                        'u' => 'ü',
                        'a' => 'e',
                        other => other,
                    };
                }
            }
            _ if is_ignorable(c) => {}
            _ => {
                fold_into(c, &mut out);
            }
        }
    }
    out
}

#[cfg(test)]
pub(crate) fn to_lower_tr(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    fold_word(&chars).into_iter().collect()
}

pub(crate) fn is_vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'ı' | 'i' | 'o' | 'ö' | 'u' | 'ü' | 'â' | 'î' | 'û')
}

/// Said in the front of the mouth.
pub(crate) fn is_front(c: char) -> bool {
    matches!(c, 'e' | 'i' | 'ö' | 'ü' | 'î')
}

pub(crate) fn is_rounded(c: char) -> bool {
    matches!(c, 'o' | 'ö' | 'u' | 'ü' | 'û')
}

/// Without voice ("fıstıkçı şahap").
pub(crate) fn is_voiceless(c: char) -> bool {
    matches!(c, 'ç' | 'f' | 'h' | 'k' | 'p' | 's' | 'ş' | 't')
}

/// Without its hat, for the dictionary and the harmony of vowels.
pub(crate) fn plain(c: char) -> char {
    match c {
        'â' => 'a',
        'î' => 'i',
        'û' => 'u',
        other => other,
    }
}

/// The high vowel (ı, i, u, ü) that goes with the vowel before it.
pub(crate) fn harmonic_high(prev_vowel: char) -> char {
    match (is_front(prev_vowel), is_rounded(prev_vowel)) {
        (false, false) => 'ı',
        (true, false) => 'i',
        (false, true) => 'u',
        (true, true) => 'ü',
    }
}

/// The low vowel (a, e) that goes with the vowel before it.
pub(crate) fn harmonic_low(prev_vowel: char) -> char {
    if is_front(prev_vowel) {
        'e'
    } else {
        'a'
    }
}

pub(crate) fn last_vowel(word: &[char]) -> Option<char> {
    word.iter().rev().copied().find(|&c| is_vowel(c))
}

/// The vowels of a word: in Turkish as many as its syllables.
pub(crate) fn vowel_count(word: &[char]) -> usize {
    word.iter().filter(|&&c| is_vowel(c)).count()
}

/// The Turkish name of a letter; one of more than one word has blanks.
pub(crate) fn letter_name(c: char) -> &'static str {
    match c {
        'a' => "a",
        'b' => "be",
        'c' => "ce",
        'ç' => "çe",
        'd' => "de",
        'e' => "e",
        'f' => "fe",
        'g' => "ge",
        'ğ' => "yumuşak ge",
        'h' => "he",
        'ı' => "ı",
        'i' => "i",
        'j' => "je",
        'k' => "ke",
        'l' => "le",
        'm' => "me",
        'n' => "ne",
        'o' => "o",
        'ö' => "ö",
        'p' => "pe",
        'r' => "re",
        's' => "se",
        'ş' => "şe",
        't' => "te",
        'u' => "u",
        'ü' => "ü",
        'v' => "ve",
        'y' => "ye",
        'z' => "ze",
        'q' => "kü",
        'w' => "çift ve",
        'x' => "iks",
        'â' => "şapkalı a",
        'î' => "şapkalı i",
        'û' => "şapkalı u",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotted_and_dotless_i_fold_turkish_way() {
        assert_eq!(to_lower_tr("IŞIK"), "ışık");
        assert_eq!(to_lower_tr("İSTANBUL"), "istanbul");
        assert_eq!(to_lower_tr("Iğdır"), "ığdır");
        assert_eq!(to_lower_tr("ÇÖĞÜŞ"), "çöğüş");
    }

    #[test]
    fn decomposed_capital_i_with_dot_becomes_i() {
        assert_eq!(to_lower_tr("I\u{0307}zmir"), "izmir");
    }

    #[test]
    fn combining_circumflex_makes_long_vowel() {
        assert_eq!(to_lower_tr("ka\u{0302}r"), "kâr");
        assert_eq!(to_lower_tr("KÂĞIT"), "kâğıt");
    }

    #[test]
    fn decomposed_turkish_letters_are_composed() {
        assert_eq!(to_lower_tr("go\u{0308}ru\u{0308}ntu\u{0308}"), "görüntü");
        assert_eq!(to_lower_tr("s\u{0327}is\u{0327}e"), "şişe");
        assert_eq!(to_lower_tr("dag\u{0306}"), "dağ");
        assert_eq!(to_lower_tr("C\u{0327}ay"), "çay");
        assert_eq!(to_lower_tr("a\u{0308}b\u{0327}n\u{0306}"), "ebn");
        // A mark without a letter before it is left out.
        assert_eq!(to_lower_tr("\u{0306}\u{0327}\u{0308}a"), "a");
    }

    #[test]
    fn foreign_accents_map_to_nearest_letter() {
        assert_eq!(to_lower_tr("Dvořák"), "dvorak");
        assert_eq!(to_lower_tr("Wałęsa"), "walesa");
        assert_eq!(to_lower_tr("Erdős"), "erdös");
        assert_eq!(to_lower_tr("Șerban"), "şerban");
        assert_eq!(to_lower_tr("Café"), "cafe");
        assert_eq!(to_lower_tr("Straße"), "strasse");
        assert_eq!(to_lower_tr("Müller"), "müller");
    }

    #[test]
    fn unknown_letters_are_dropped() {
        assert_eq!(to_lower_tr("abcЖд"), "abc");
        assert!(!is_letter('Ж'));
        assert!(!is_letter('`'));
        assert!(!is_letter('\u{0307}'));
        assert!(is_letter('ş'));
        assert!(is_ignorable('\u{0307}'));
    }

    #[test]
    fn vowel_harmony_helpers() {
        assert_eq!(harmonic_high('a'), 'ı');
        assert_eq!(harmonic_high('e'), 'i');
        assert_eq!(harmonic_high('o'), 'u');
        assert_eq!(harmonic_high('ö'), 'ü');
        assert_eq!(harmonic_low('ı'), 'a');
        assert_eq!(harmonic_low('ü'), 'e');
    }

    #[test]
    fn every_letter_has_a_name() {
        for c in "abcçdefgğhıijklmnoöprsştuüvyzqwxâîû".chars() {
            assert!(!letter_name(c).is_empty(), "{c}");
        }
        assert_eq!(letter_name('ğ'), "yumuşak ge");
        assert_eq!(letter_name('w'), "çift ve");
    }
}
