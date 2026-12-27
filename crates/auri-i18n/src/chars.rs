//! The words a capital and a normalized character are told with. What a
//! character is called, and the word that stands for it, is NVDA's data to
//! say (`auri-pronounce`).

use crate::Language;

/// A capital that is spelled, said with the word for one before it (NVDA's "cap %s").
pub fn capital(language: Language, said: &str) -> String {
    match language {
        Language::English => format!("cap {said}"),
        Language::Turkish => format!("büyük {said}"),
    }
}

/// A character that is spelled as Unicode normalization made it (NVDA's "%s normalized").
pub fn normalized(language: Language, said: &str) -> String {
    match language {
        Language::English => format!("{said} normalized"),
        Language::Turkish => format!("{said} normal"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capital_and_what_was_normalized_are_told_in_nvdas_words() {
        assert_eq!((capital(Language::English, "A"), capital(Language::Turkish, "A")), ("cap A".into(), "büyük A".into()));
        assert_eq!((normalized(Language::English, "f i"), normalized(Language::Turkish, "f i")), ("f i normalized".into(), "f i normal".into()));
    }
}
