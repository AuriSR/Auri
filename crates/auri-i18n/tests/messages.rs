//! Wording per language: whole messages, counts, character names, casing.
use auri_i18n::{command_description, command_name, lowercase, text, uppercase, Language, Message};

const EN: Language = Language::English;
const TR: Language = Language::Turkish;

#[test]
fn a_message_is_one_whole_sentence_in_each_language() {
    assert_eq!(text(EN, &Message::Ready), "Auri ready");
    assert_eq!(text(TR, &Message::Ready), "Auri hazır");
    assert_eq!(text(EN, &Message::CapsLock { on: true }), "Caps Lock on");
    assert_eq!(text(TR, &Message::CapsLock { on: false }), "Büyük harf kilidi kapalı");
    assert_eq!(text(EN, &Message::NumLock { on: false }), "Num Lock off");
    assert_eq!(text(TR, &Message::NumLock { on: true }), "Numara kilidi açık");
    assert_eq!(text(EN, &Message::ScrollLock { on: true }), "Scroll Lock on");
}

#[test]
fn counts_take_the_form_the_language_needs() {
    assert_eq!(text(EN, &Message::Deleted { count: 1 }), "1 character deleted");
    assert_eq!(text(EN, &Message::Deleted { count: 4 }), "4 characters deleted");
    // Turkish does not mark the plural after a number.
    assert_eq!(text(TR, &Message::Deleted { count: 1 }), "1 karakter silindi");
    assert_eq!(text(TR, &Message::Deleted { count: 4 }), "4 karakter silindi");
    assert_eq!(text(EN, &Message::ConfigurationProblems { count: 1 }), "The configuration file has 1 problem. Run auri config check to hear it");
    assert_eq!(text(EN, &Message::ConfigurationProblems { count: 3 }), "The configuration file has 3 problems. Run auri config check to hear them");
    assert_eq!(text(TR, &Message::HiddenCount { count: 6 }), "gizli, 6 karakter");
}

#[test]
fn a_value_put_into_a_message_stands_alone() {
    // Turkish suffixes depend on the word they attach to: no message attaches one to a value.
    assert_eq!(text(TR, &Message::NotResponding { application: Some("Dosyalar") }), "Dosyalar yanıt vermiyor");
    assert_eq!(text(TR, &Message::NotResponding { application: None }), "Uygulama yanıt vermiyor");
    assert_eq!(text(EN, &Message::Selected { text: "two words" }), "two words selected");
    assert_eq!(text(TR, &Message::Selected { text: "iki sözcük" }), "iki sözcük seçildi");
    assert_eq!(text(TR, &Message::Unselected { text: "iki sözcük" }), "iki sözcük seçili değil");
    assert_eq!(text(TR, &Message::SelectionIs { text: "iki sözcük" }), "iki sözcük seçili");
}

#[test]
fn containers_are_called_what_nvda_calls_them() {
    assert_eq!(text(EN, &Message::Container { kind: "landmark-main" }), "main landmark");
    assert_eq!(text(TR, &Message::Container { kind: "landmark-main" }), "ana sınır imi");
    assert_eq!(text(EN, &Message::Container { kind: "block-quote" }), "block quote");
    assert_eq!(text(TR, &Message::Container { kind: "block-quote" }), "alıntı");
    assert_eq!(text(EN, &Message::Container { kind: "edit" }), "edit multi line");
    assert_eq!(text(TR, &Message::Container { kind: "edit" }), "yazı alanı çok satırlı");
    assert_eq!(text(EN, &Message::OutOf { kind: "list" }), "out of list");
    assert_eq!(text(TR, &Message::OutOf { kind: "list" }), "liste dışı");
    assert_eq!(text(EN, &Message::OutOf { kind: "edit" }), "out of edit");
    assert_eq!(text(TR, &Message::OutOf { kind: "landmark-navigation" }), "dolaşım sınır imi dışı");
    assert_eq!(text(TR, &Message::ScreenLayout { on: false }), "Ekran düzenini kullan, kapalı");
}

#[test]
fn every_message_has_a_stable_key_and_text_in_every_language() {
    let all = Message::samples();
    let mut keys: Vec<&str> = all.iter().map(Message::key).collect();
    let count = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), count, "keys are unique");
    for m in &all {
        assert!(m.key().bytes().all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'-'), "{}", m.key());
        for language in [EN, TR] {
            assert!(!text(language, m).trim().is_empty(), "{} in {language:?}", m.key());
        }
        // No Turkish message is the English one left in place; one only puts two given words side by side.
        if m.key() != "setting.now" {
            assert_ne!(text(EN, m), text(TR, m), "{}", m.key());
        }
    }
}

#[test]
fn every_message_is_among_the_samples() {
    // The keys as the source gives them, one for each message.
    let source = include_str!("../src/messages_keys.rs");
    let keys = &source[source.find("pub fn key(").expect("the keys")..];
    let named: Vec<&str> = keys.split("=> \"").skip(1).filter_map(|rest| rest.split('"').next()).collect();
    assert!(named.len() > 100, "{} keys found in the source", named.len());
    let sampled: Vec<&str> = Message::samples().iter().map(Message::key).collect();
    let missing: Vec<&&str> = named.iter().filter(|key| !sampled.contains(key)).collect();
    assert!(missing.is_empty(), "not among the samples: {missing:?}");
}

#[test]
fn casing_follows_the_language() {
    assert_eq!(uppercase(TR, "ilgi ışık"), "İLGİ IŞIK");
    assert_eq!(lowercase(TR, "İLGİ IŞIK"), "ilgi ışık");
    assert_eq!(uppercase(EN, "ilgi"), "ILGI");
    assert_eq!(lowercase(EN, "TITLE"), "title");
}

#[test]
fn a_language_is_known_by_its_code() {
    assert_eq!(Language::from_code("tr"), Some(TR));
    assert_eq!(Language::from_code("en"), Some(EN));
    assert_eq!(Language::from_code("xx"), None);
    assert_eq!(TR.code(), "tr");
}

#[test]
fn quick_navigation_without_a_key_speaks_nvdas_words() {
    let no_next = |language, element| text(language, &Message::NoNext { element });
    let no_previous = |language, element| text(language, &Message::NoPrevious { element });
    assert_eq!(no_next(EN, "clickable"), "No next clickable element");
    assert_eq!(no_next(TR, "clickable"), "ileride tıklanabilir öge yok");
    assert_eq!(no_previous(TR, "clickable"), "geride tıklanabilir öge yok");
    assert_eq!(no_next(EN, "vertical-paragraph"), "No next vertically aligned paragraph");
    assert_eq!(no_next(TR, "vertical-paragraph"), "ileride dik hizalanmış paragraf yok");
    assert_eq!(no_next(EN, "same-style"), "No next same style text");
    assert_eq!(no_next(TR, "same-style"), "İleride aynı biçimde metin yok");
    assert_eq!(no_previous(TR, "same-style"), "Geride aynı biçimde metin yok");
    assert_eq!(no_next(TR, "different-style"), "İleride farklı biçimde metin yok");
    assert_eq!(no_previous(EN, "different-style"), "No previous different style text");
    assert_eq!(no_next(TR, "reference"), "ileride referans yok");
    assert_eq!(text(TR, &Message::NotSupportedInDocument), "Bu belge için desteklenmiyor");
    assert_eq!(text(TR, &Message::NoLongDescription), "Uzun tarif mevcut değil");
    assert_eq!(text(EN, &Message::LayoutTables { on: true }), "layout tables on");
    assert_eq!(text(TR, &Message::LayoutTables { on: false }), "düzen tabloları kapalı");
    assert_eq!(text(TR, &Message::NativeSelectionUnsupported), "Yerel seçim kipi bu tarama kipi belgesinde desteklenmiyor");
    assert_eq!(command_name(TR, "Next clickable element"), "Sonraki tıklanabilir öge");
    assert_eq!(command_description(TR, "In a document: moves to the next text written in the same style."), "Belgede: sonraki aynı biçimdeki metne gider.");
    assert_eq!(
        command_description(TR, "Switches on and off whether tables that only lay a page out are tables in browse mode."),
        "Tarama kipinde düzen tablolarının dahil edilip edilmemesiyle ilgili ayarı açıp kapatır."
    );
}
