use super::*;
use crate::dictionary::{Dictionary, Entry, EntryKind};

fn word(pattern: &str, replacement: &str) -> Dictionary {
    Dictionary::new(vec![Entry { pattern: pattern.into(), replacement: replacement.into(), comment: String::new(), case_sensitive: true, kind: EntryKind::WholeWord }])
}

/// Whether a symbol is one of the language's (or English's) and not only the user's.
fn builtin(p: &Pronouncer, locale: &str, identifier: &str) -> bool {
    p.builtin_symbols(locale).iter().any(|s| s.identifier == identifier)
}

#[test]
fn symbols_are_spoken_by_the_level_in_force() {
    let mut p = Pronouncer::new(SymbolLevel::Some, "tr");
    assert!(p.process("a # b", None).contains("diyez"), "{}", p.process("a # b", None));
    assert!(!p.process("Merhaba, dünya.", None).contains("virgül"));
    p.set_level(SymbolLevel::All);
    assert!(p.process("Merhaba, dünya.", None).contains("virgül"), "{}", p.process("Merhaba, dünya.", None));
    p.set_level(SymbolLevel::None);
    assert!(!p.process("a # b", None).contains("diyez"));
    // A text that is one character too (a line that is only a bracket), as NVDA has it.
    assert_eq!(p.process("#", None), "");
    p.set_level(SymbolLevel::Some);
    assert_eq!(p.process("#", None), "diyez");
    assert_eq!(p.process("}", None), "");
    // In English where the text says so.
    assert_eq!(p.process("#", Some("en-US")), "number");
    // At a level asked for, whatever the user's (NVDA's speak with a symbolLevel).
    assert!(p.process_at("Merhaba, dünya.", None, Some(SymbolLevel::All)).contains("virgül"));
    assert_eq!(p.process_at("#", None, Some(SymbolLevel::None)), "");
}

#[test]
fn a_language_without_symbols_of_its_own_is_spoken_with_english_s() {
    let p = Pronouncer::new(SymbolLevel::Some, "tr");
    assert_eq!(p.process("#", Some("eo")), "number");
    assert_eq!(p.character_name('#', None).as_deref(), Some("diyez"));
}

#[test]
fn the_user_s_symbols_come_first() {
    let mut p = Pronouncer::new(SymbolLevel::Some, "tr");
    p.set_user_symbols("tr", SymbolTable::parse("symbols:\n\\#\tkare\n"));
    assert_eq!(p.process("#", None), "kare");
    assert!(builtin(&p, "tr", "#"));
    assert!(!builtin(&p, "tr", "kendi"));
}

#[test]
fn dictionaries_apply_in_nvda_s_order_and_an_application_s_only_in_it() {
    let mut p = Pronouncer::new(SymbolLevel::None, "en");
    p.set_dictionary(Which::Default, word("Auri", "Ory"));
    p.set_dictionary(Which::Temporary, word("Auri", "Auree"));
    assert_eq!(p.process("Auri reads", None), "Auree reads", "the temporary one first");
    p.set_dictionary(Which::Application("Firefox".into()), word("reads", "browses"));
    assert_eq!(p.process("Auri reads", None), "Auree reads", "not outside its application");
    p.set_application(Some("Firefox".into()));
    assert_eq!(p.process("Auri reads", None), "Auree browses");
    p.set_application(Some("gedit".into()));
    assert_eq!(p.process("Auri reads", None), "Auree reads");
    p.set_dictionary(Which::Voice("espeak-ng-default".into()), word("reads", "speaks"));
    p.set_voice(Some("espeak-ng-default".into()));
    assert_eq!(p.process("Auri reads", None), "Auree speaks");
}

#[test]
fn the_user_s_complex_symbols_are_not_read_and_a_symbol_that_cannot_be_matched_leaves_the_language_s() {
    let mut p = Pronouncer::new(SymbolLevel::Some, "en");
    p.set_user_symbols("en", SymbolTable::parse("complexSymbols:\nbroken\t(\n\nsymbols:\n\\#\thash\n"));
    assert!(p.user_symbols("en").complex.is_empty(), "NVDA reads the user's file without complex symbols");
    assert_eq!(p.process("#", None), "hash");
}

#[test]
fn a_symbol_only_turkish_names_has_an_english_name_too() {
    let english = Pronouncer::new(SymbolLevel::All, "en");
    // CLDR's name first, as NVDA's; Auri's own where CLDR's names are not used.
    assert_eq!(english.process("₺", None), "Turkish Lira");
    assert_eq!(english.symbol_name("ب", None).as_deref(), Some("beh"));
    assert_eq!(english.symbol_name("ﺑ", None).as_deref(), Some("beh"), "every form of a letter is the letter");
    // They are the names of what is spelled: at every level a text keeps the characters, as NVDA leaves them.
    assert_eq!(english.process("ab ب ﺑﺑﺑﺑ", None), "ab ب ﺑﺑﺑﺑ".chars().map(|c| if c == 'ﺑ' { 'ب' } else { c }).collect::<String>());
    // Nor is anything of them lent to Turkish, which says these letters from "some" on and drops them below, as NVDA.
    assert_eq!(english.process_at("ab ب", Some("tr"), Some(SymbolLevel::Some)), "ab  be");
    assert_eq!(english.process_at("ab ب", Some("tr"), Some(SymbolLevel::None)), "ab");
    // Every symbol NVDA's Turkish symbols name has an English name.
    let names = |p: &Pronouncer, locale: &str| p.computed_symbols(locale).into_iter().map(|s| s.identifier).collect::<std::collections::HashSet<_>>();
    let (tr, en) = (names(&english, "tr"), names(&english, "en"));
    let missing: Vec<&String> = tr.iter().filter(|i| !en.contains(*i)).collect();
    assert!(missing.is_empty(), "named in Turkish only: {missing:?}");
    // Turkish keeps its own names.
    assert_eq!(Pronouncer::new(SymbolLevel::All, "tr").process("ب", None), "be");
}

#[test]
fn emoji_are_said_by_the_names_the_unicode_consortium_gives_them_whatever_the_level() {
    let mut p = Pronouncer::new(SymbolLevel::None, "en");
    assert_eq!(p.process("Good 😀 morning", None), "Good  grinning face  morning");
    let mut tr = Pronouncer::new(SymbolLevel::None, "tr");
    assert_eq!(tr.process("Günaydın 😀", None), "Günaydın  sırıtan yüz");
    // A sequence by its own name, and with the presentation selector that text carries.
    assert_eq!(p.process("🏳\u{fe0f}\u{200d}🌈", None), "rainbow flag");
    assert_eq!(p.process("👋🏽", None), "waving hand medium skin tone");
    assert_eq!(p.process("❤\u{fe0f}", None), "red heart");
    // The language's own symbols are not taken over.
    assert_eq!(tr.process_at("#", None, Some(SymbolLevel::Some)), "diyez");
    // NVDA's switch: without the dictionary an emoji is left as it is.
    p.set_cldr(false);
    tr.set_cldr(false);
    assert_eq!(p.process("Good 😀 morning", None), "Good 😀 morning");
    assert_eq!(tr.process("😀", None), "😀");
    assert!(!builtin(&p, "en", "😀"));
    p.set_cldr(true);
    assert!(builtin(&p, "en", "😀"));
    assert_eq!(p.character_name('😀', None).as_deref(), Some("grinning face"));
}

#[test]
fn a_language_takes_the_level_of_its_emoji_from_english() {
    let p = Pronouncer::new(SymbolLevel::None, "tr");
    let computed = p.computed_symbols("tr");
    let smile = computed.iter().find(|s| s.identifier == "😀").unwrap();
    assert_eq!((smile.replacement.as_str(), smile.level), ("sırıtan yüz", SymbolLevel::None));
}

#[test]
fn the_symbols_with_the_unicode_consortium_s_names_are_made_ready_in_good_time() {
    let start = std::time::Instant::now();
    let p = Pronouncer::new(SymbolLevel::Some, "tr");
    assert!(!p.process("hazır 😀", None).is_empty());
    assert!(start.elapsed() < std::time::Duration::from_secs(2), "{:?}", start.elapsed());
    // A long line with many symbols is processed quickly once the processor is made.
    let line = "Merhaba, 😀 dünya! 🏳\u{fe0f}\u{200d}🌈 (deneme) ".repeat(200);
    let start = std::time::Instant::now();
    let _ = p.process(&line, None);
    assert!(start.elapsed() < std::time::Duration::from_millis(500), "{:?}", start.elapsed());
}

/// A symbol or a pattern of a language's file that could not be matched
/// would leave the whole language to English.
#[test]
fn the_symbols_of_every_language_can_be_matched() {
    let names: Vec<&str> = crate::locale::all().collect();
    let each = names.len().div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get().min(8)));
    std::thread::scope(|scope| {
        for some in names.chunks(each) {
            scope.spawn(move || {
                for name in some {
                    let p = Pronouncer::new(SymbolLevel::All, name);
                    assert!(p.processor(name).is_some(), "{name}");
                }
            });
        }
    });
}

#[test]
fn only_the_languages_spoken_last_are_kept_ready() {
    let p = Pronouncer::new(SymbolLevel::Some, "tr");
    let ready = || p.processors.lock().unwrap().iter().map(|(of, _)| of.clone()).collect::<Vec<_>>();
    p.process("#", None);
    for tag in ["de", "fr", "es", "it", "eo", "pt-BR"] {
        p.process("#", Some(tag));
        assert_eq!(p.process("#", None), "diyez");
    }
    assert_eq!(ready(), ["de", "fr", "es", "it", "en", "pt_BR", "tr"][1..], "the voice's own stays: it is spoken again and again");
}
