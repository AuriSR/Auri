use super::*;
use crate::{Pronouncer, SymbolLevel};

#[test]
fn a_tag_is_spoken_with_its_language_in_its_country_then_its_language() {
    for (tag, locale) in [
        ("tr", "tr"),
        ("tr-TR", "tr"),
        ("tr_TR.UTF-8", "tr"),
        ("TR", "tr"),
        ("pt-BR", "pt_BR"),
        ("pt_br", "pt_BR"),
        ("de-ch", "de_CH"),
        ("de-AT", "de"),
        ("es-419", "es"),
        ("en-GB-x-rp", "en"),
        // By countries only, or by another code.
        ("pt", "pt_PT"),
        ("pt-AO", "pt_PT"),
        ("nb", "nb_NO"),
        ("no", "nb_NO"),
        ("nn", "nn_NO"),
        ("af", "af_ZA"),
        ("ku", "kmr"),
        ("zh", "zh_CN"),
        ("zh-Hans-SG", "zh_CN"),
        ("zh-Hant", "zh_TW"),
        ("zh-Hant-HK", "zh_HK"),
        ("cmn", "zh_CN"),
        ("cmn-latn-pinyin", "zh_CN"),
        ("yue", "zh_HK"),
        // No data: itself.
        ("eo", "eo"),
        ("", ""),
    ] {
        assert_eq!(locale_of(tag), locale, "{tag:?}");
    }
    for locale in all() {
        assert_eq!(locale_of(locale), locale, "a language NVDA has is itself");
    }
}

#[test]
fn there_are_the_symbols_of_every_language_nvda_has_them_of() {
    assert_eq!(LOCALES.len(), 72);
    assert_eq!(LOCALES.iter().filter(|l| l.symbols.is_some()).count(), 61, "NVDA's symbols.dic");
    assert_eq!(LOCALES.iter().filter(|l| l.cldr.is_some()).count(), 70, "NVDA's cldr.dic");
    assert_eq!(LOCALES.iter().filter(|l| l.descriptions.is_some()).count(), 67, "NVDA's characterDescriptions.dic");
    assert!(LOCALES.is_sorted_by_key(|l| l.name));
}

#[test]
fn every_language_says_its_symbols_and_emoji_in_its_own_words() {
    let said = |tag: &str, text: &str| Pronouncer::new(SymbolLevel::All, tag).process(text, None);
    for (tag, comma, smile) in [
        ("tr", "virgül", "sırıtan yüz"),
        ("de", "Komma", "grinsendes Gesicht"),
        ("fr", "virgule", "visage rieur"),
        ("es", "coma", "cara sonriendo"),
        ("ru", "запятая", "широко улыбается"),
        ("pt-BR", "vírgula", "rosto risonho"),
    ] {
        assert_eq!(said(tag, ",").trim_end_matches(','), comma, "{tag}");
        assert_eq!(said(tag, "😀"), smile, "{tag}");
    }
    // Only the names of emoji are known in this language: English says the rest, as in NVDA.
    assert_eq!(said("ml", "➔"), "right-pointing arrow");
    assert_ne!(said("ml", "😀"), "grinning face");
}
