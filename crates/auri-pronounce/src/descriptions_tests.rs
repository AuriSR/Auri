use super::*;
use crate::{Pronouncer, SymbolLevel};

fn all(tag: &str, character: &str) -> Option<String> {
    Pronouncer::new(SymbolLevel::Some, tag).description(character)
}

#[test]
fn a_letter_has_its_word_in_the_language_and_nothing_else_has() {
    for (tag, letter, word) in [
        ("en", "a", "Alfa"),
        ("en-GB", "B", "Bravo"),
        ("tr", "a", "Adana"),
        ("tr-TR", "Ş", "Şırnak"),
        ("de", "z", "Zwickau"),
        ("ru", "я", "Яков"),
    ] {
        assert_eq!(all(tag, letter).unwrap_or_default().to_lowercase(), word.to_lowercase(), "{tag} {letter}");
    }
    assert_eq!((all("en", "1"), all("en", "."), all("en", ""), all("en", "ab")), (None, None, None, None));
}

#[test]
fn a_character_a_language_has_no_word_for_has_its_english_one() {
    assert_eq!(all("tr", "q").as_deref(), Some("Quebec"));
    assert_eq!(all("tr", "W"), all("en", "w"));
    // No words of the language at all.
    assert_eq!(all("eo", "a"), all("en", "a"));
    assert_eq!(all("en", "ç"), None);
    // A key without a word after it, and a line without a tab between them.
    assert_eq!((all("as", "ঙ"), all("mk", "Икс")), (None, None));
    assert_eq!(all("ckb", "a"), all("en", "a"));
}

#[test]
fn the_dotted_and_the_dotless_i_of_turkish_never_have_each_other_s_word() {
    let words: Vec<_> = ["I", "ı", "İ", "i"].map(|c| all("tr", c).unwrap()).into();
    assert_eq!(words, ["Isparta", "Isparta", "izmir", "izmir"]);
    assert_eq!(all("en", "I").as_deref(), Some("India"));
}

#[test]
fn a_character_of_several_words_has_all_of_them_alone_and_the_first_in_a_text() {
    let p = Pronouncer::new(SymbolLevel::Some, "zh_TW");
    let several = Descriptions::parse("#x\ty\n\na\tone\ttwo\t\n b\tnot a\nc\tlast\nc\tthe last one\n\td\nno tab\n".into());
    assert_eq!(several.get("a").map(|w| w.collect::<Vec<_>>()), Some(vec!["one", "two"]));
    assert_eq!(several.get("c").map(|w| w.collect::<Vec<_>>()), Some(vec!["the last one"]));
    assert!(several.get("b").is_none() && several.get("no tab").is_none() && several.get("#x").is_none());
    let alone = p.spell("一", None, true)[0].text.clone();
    let within = p.spell("一一", None, true);
    assert!(alone.contains('、') && alone.starts_with(&within[0].text), "{alone} {within:?}");
    assert_eq!((within.len(), p.description("一")), (2, Some(alone)));
}

#[test]
fn there_are_the_words_of_every_language_nvda_has_them_of() {
    let with: Vec<&str> = crate::locale::all().filter(|name| table(name).is_some()).collect();
    assert_eq!(with.len(), 67);
    for name in with {
        assert!(table(name).unwrap().entries.len() > 15, "{name}");
    }
    // The one file that is not written in UTF-8 is read as what it is.
    assert_eq!(all("de_CH", "Ä").as_deref(), Some("Äsch"));
}
