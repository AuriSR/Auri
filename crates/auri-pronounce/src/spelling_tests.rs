use super::*;
use crate::symbols::SymbolLevel;

fn said(p: &Pronouncer, text: &str) -> Vec<String> {
    p.spell(text, None, false).into_iter().map(|s| s.text).collect()
}

#[test]
fn a_character_is_spelled_by_the_name_of_its_symbol_whatever_the_level() {
    // NVDA's English names, at the level of no symbols at all.
    let p = Pronouncer::new(SymbolLevel::None, "en");
    assert_eq!(said(&p, "a.b!"), ["a", "dot", "b", "bang"]);
    assert_eq!(said(&p, ";?'_<#"), ["semi", "question", "tick", "line", "less", "number"]);
    assert_eq!(said(&p, " "), ["space"], "a text of blanks only is spelled");
    assert_eq!(said(&p, "a  "), ["a"], "blanks at the end are not");
    assert_eq!(said(&p, "\n"), ["line feed"]);
    assert!(said(&p, "").is_empty(), "nothing: blank is the caller's to say");
    // NVDA's Turkish ones, and in another language where the text says so.
    let p = Pronouncer::new(SymbolLevel::Some, "tr");
    assert_eq!(said(&p, ".,"), ["nokta", "virgül"]);
    assert_eq!(p.spell("#", Some("en-US"), false)[0].text, "number");
}

#[test]
fn the_letters_of_a_language_have_no_english_names_in_it() {
    // Arabic letters, their marks and digits: the voice's to say, but in English, which has no way to.
    for tag in ["ar", "fa", "ckb", "ur"] {
        let p = Pronouncer::new(SymbolLevel::Some, tag);
        assert_eq!(said(&p, "ا"), ["ا"], "{tag}");
        let named = p.computed_symbols(tag).into_iter().filter(|s| s.replacement.starts_with("alef") || s.replacement == "sukun").count();
        assert_eq!(named, 0, "{tag}");
    }
    assert_eq!(said(&Pronouncer::new(SymbolLevel::Some, "en"), "ا"), ["alef"]);
    assert_eq!(said(&Pronouncer::new(SymbolLevel::Some, "de"), "⮚"), ["right arrowhead"]);
}

#[test]
fn a_capital_is_told_as_one_and_said_as_it_is() {
    let p = Pronouncer::new(SymbolLevel::Some, "en");
    let spelled = p.spell("aB1İ", None, false);
    assert_eq!(spelled.iter().map(|s| (s.text.as_str(), s.capital)).collect::<Vec<_>>(), [("a", false), ("B", true), ("1", false), ("İ", true)]);
    assert!(spelled.iter().all(|s| !s.normalized));
}

#[test]
fn words_stand_for_the_characters_that_have_one() {
    let p = Pronouncer::new(SymbolLevel::Some, "en");
    let spelled = p.spell("Aa.", None, true);
    assert_eq!(spelled.iter().map(|s| (s.text.as_str(), s.capital)).collect::<Vec<_>>(), [("Alfa", true), ("Alfa", false), ("dot", false)]);
    // In the language the text is in, where it is another than the voice's.
    assert_eq!(p.spell("ş", Some("tr"), true)[0].text, "Şırnak");
}

#[test]
fn letters_written_as_one_in_indic_languages_are_spelled_as_one() {
    // NVDA's conjuncts: the longest run of characters that has a word is one item.
    let mut p = Pronouncer::new(SymbolLevel::Some, "hi");
    let words = p.spell("क्षकA", None, true);
    assert_eq!(words.len(), 3);
    assert_eq!((words[0].text.as_str(), words[2].text.as_str(), words[2].capital), ("क्षमा", "Alfa", true));
    // Also where no words are asked for; normalizing, NVDA says the characters of it.
    assert_eq!(said(&p, "क्षक").len(), 4);
    p.set_normalization(false);
    assert_eq!(said(&p, "क्षक"), ["क्ष", "क"]);
    // No other language has them.
    let mut p = Pronouncer::new(SymbolLevel::Some, "en");
    p.set_normalization(false);
    assert_eq!(said(&p, "क्षक").len(), 4);
}

#[test]
fn what_is_another_way_of_writing_something_is_spelled_as_that_and_told_normalized() {
    let mut p = Pronouncer::new(SymbolLevel::Some, "en");
    // A ligature: its letters; a letter and its mark written after it: the one letter they are.
    assert_eq!(p.spell("ﬁ", None, false), [Spelled { text: "f i".into(), capital: false, normalized: true }]);
    assert_eq!(p.spell("e\u{301}", None, false), [Spelled { text: "é".into(), capital: false, normalized: true }]);
    assert_eq!(p.spell("Ⓐ", None, false), [Spelled { text: "A".into(), capital: true, normalized: true }]);
    // A symbol keeps its own name: it is looked up first.
    assert_eq!(said(&p, "²"), ["superscript 2"]);
    // An emoji of several characters is one, by the name of the Unicode Consortium; its selector is not heard.
    assert_eq!(said(&p, "👍"), ["thumbs up"]);
    assert_eq!(said(&p, "❤\u{fe0f}"), ["red heart"]);
    // Without normalization, each character as it is.
    p.set_normalization(false);
    assert_eq!(p.spell("ﬁ", None, false), [Spelled { text: "ﬁ".into(), capital: false, normalized: false }]);
    assert_eq!(said(&p, "e\u{301}").len(), 2);
}

#[test]
fn what_is_spoken_is_normalized_after_its_symbols() {
    let mut p = Pronouncer::new(SymbolLevel::Some, "en");
    assert_eq!(p.process("ﬁne ｆｕｌｌ 🅒", None), "fine full C");
    assert_eq!(normalized("🅰🅱🅲"), "🅰🅱C", "the squared letters that are emoji stay");
    p.set_normalization(false);
    assert_eq!(p.process("ﬁne", None), "ﬁne");
}
