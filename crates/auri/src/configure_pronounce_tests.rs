//! The dictionaries and the symbols as Auri's windows get and change them:
//! in force at once, in the user's files, the temporary one only in force.

use super::*;
use auri_pronounce::{Pronouncer, SymbolLevel};
use auri_protocol::{DictionaryDescription, DictionaryEntryInfo, DictionarySetResult, SymbolInfo, SymbolsDescription, SymbolsSetResult};

fn with_pronouncer(name: &str) -> (Fixture, auri_speech::Pronouncing) {
    let mut f = fixture(name, None);
    let mut p = Pronouncer::new(SymbolLevel::Some, "tr");
    p.set_voice(Some("espeak-ng-default".into()));
    p.set_user_application(Some("Firefox".into()));
    let pronouncer = Arc::new(std::sync::RwLock::new(p));
    f.configure.speech = f.configure.speech.clone().with_pronouncer(pronouncer.clone());
    (f, pronouncer)
}

fn entry(pattern: &str, replacement: &str, kind: &str) -> DictionaryEntryInfo {
    DictionaryEntryInfo { pattern: pattern.into(), replacement: replacement.into(), comment: "mine".into(), case_sensitive: true, kind: kind.into() }
}

#[tokio::test]
async fn a_dictionary_set_is_in_force_and_in_its_file_and_the_temporary_one_only_in_force() {
    let (f, pronouncer) = with_pronouncer("dictionaries");
    let set: DictionarySetResult = f.call("dictionary.set", json!({"which": "default", "entries": [entry("Auri", "Ory", "word")]})).await;
    assert!(set.applied && set.saved, "{set:?}");
    assert!(std::fs::read_to_string(f.dir.join("dictionaries/default.dic")).unwrap().contains("Auri\tOry\t1\t2"));
    let set: DictionarySetResult = f.call("dictionary.set", json!({"which": "temporary", "entries": [entry("reads", "speaks", "word")]})).await;
    assert!(set.applied && set.saved);
    assert_eq!(pronouncer.read().unwrap().process("Auri reads", None), "Ory speaks");
    // The voice's and the application's: whose they are is said.
    let voice: DictionaryDescription = f.call("dictionary.describe", json!({"which": "voice"})).await;
    assert_eq!(voice.owner.as_deref(), Some("espeak-ng-default"));
    let set: DictionarySetResult = f.call("dictionary.set", json!({"which": "application", "owner": "Firefox", "entries": [entry("page", "sayfa", "anywhere")]})).await;
    assert!(set.applied && set.saved);
    assert!(f.dir.join("dictionaries/applications/Firefox.dic").exists());
    let app: DictionaryDescription = f.call("dictionary.describe", json!({"which": "application"})).await;
    assert_eq!((app.owner.as_deref(), app.entries.len()), (Some("Firefox"), 1));
    let default: DictionaryDescription = f.call("dictionary.describe", json!({"which": "default"})).await;
    assert_eq!(default.entries, vec![entry("Auri", "Ory", "word")]);
    // A pattern that is no pattern: nothing is changed.
    let refused: DictionarySetResult = f.call("dictionary.set", json!({"which": "default", "entries": [entry("(", "x", "regex")]})).await;
    assert!(!refused.applied && !refused.problems.is_empty());
    assert_eq!(pronouncer.read().unwrap().process("Auri", None), "Ory");
}

#[tokio::test]
async fn symbols_come_in_pieces_and_only_what_the_user_changed_is_written() {
    let (f, pronouncer) = with_pronouncer("symbols");
    let mut all: Vec<SymbolInfo> = Vec::new();
    let mut offset = 0;
    loop {
        let piece: SymbolsDescription = f.call("symbols.describe", json!({"offset": offset})).await;
        assert_eq!(piece.locale, "tr");
        all.extend(piece.symbols);
        match piece.next {
            Some(next) if next > offset => offset = next,
            _ => break,
        }
    }
    assert!(all.len() > 150, "{}", all.len());
    let hash = all.iter().find(|s| s.identifier == "#").unwrap().clone();
    assert!(hash.builtin && hash.replacement == "diyez");
    let changed = SymbolInfo { replacement: "kare".into(), ..hash };
    let added = SymbolInfo { identifier: "\u{e000}".into(), display_name: String::new(), replacement: "gülen yüz".into(), level: "some".into(), preserve: "never".into(), builtin: false };
    let set: SymbolsSetResult = f.call("symbols.set", json!({"locale": "tr", "changed": [changed, added]})).await;
    assert!(set.applied && set.saved, "{set:?}");
    let file = std::fs::read_to_string(f.dir.join("symbols-tr.dic")).unwrap();
    assert!(file.contains("\\#\tkare\n") && file.contains("\u{e000}\tgülen yüz\tsome\tnever"), "only the replacement of #: {file}");
    assert_eq!(pronouncer.read().unwrap().process("#", None), "kare");
    // The user's own symbol taken away; the language's changed back.
    let back = SymbolInfo { replacement: "diyez".into(), ..all.iter().find(|s| s.identifier == "#").unwrap().clone() };
    let set: SymbolsSetResult = f.call("symbols.set", json!({"locale": "tr", "changed": [back], "removed": ["\u{e000}"]})).await;
    assert!(set.applied);
    assert!(!f.dir.join("symbols-tr.dic").exists(), "nothing of the user's is left");
    assert_eq!(pronouncer.read().unwrap().process("#", None), "diyez");
}

#[tokio::test]
async fn a_dictionary_comes_and_goes_in_pieces_and_what_would_break_a_file_is_refused() {
    let (f, pronouncer) = with_pronouncer("pieces");
    // More entries than one message holds: described in pieces, set in pieces.
    let many: Vec<DictionaryEntryInfo> = (0..2000).map(|i| entry(&format!("word{i}"), &format!("replacement number {i} of many"), "word")).collect();
    for (offset, part) in [(0, &many[..1000]), (1000, &many[1000..])] {
        let set: DictionarySetResult = f.call("dictionary.set", json!({"which": "default", "entries": part, "offset": offset, "done": offset > 0})).await;
        assert_eq!(set.applied, offset > 0, "only the last piece changes the dictionary: {set:?}");
    }
    let mut seen = Vec::new();
    let mut offset = 0;
    loop {
        let piece: DictionaryDescription = f.call("dictionary.describe", json!({"which": "default", "offset": offset})).await;
        assert!(serde_json::to_string(&piece).unwrap().len() < auri_protocol::MAX_LINE);
        seen.extend(piece.entries);
        match piece.next {
            Some(next) => offset = next,
            None => break,
        }
    }
    assert_eq!(seen, many);
    assert_eq!(pronouncer.read().unwrap().process("word1999", None), "replacement number 1999 of many");
    // A piece out of order is refused, and nothing changes.
    let out: DictionarySetResult = f.call("dictionary.set", json!({"which": "default", "entries": [entry("a", "b", "word")], "offset": 5})).await;
    assert!(!out.applied && !out.problems.is_empty());
    // A tab or a line break would break a line of the file.
    for bad in [entry("a\tb", "c", "word"), entry("a", "b\nc", "word")] {
        let refused: DictionarySetResult = f.call("dictionary.set", json!({"which": "default", "entries": [bad]})).await;
        assert!(!refused.applied && refused.problems[0].contains("tab or a line break"), "{refused:?}");
    }
    let bad_symbol = SymbolInfo { identifier: "☺".into(), display_name: String::new(), replacement: "a\tb".into(), level: "some".into(), preserve: "never".into(), builtin: false };
    let refused: SymbolsSetResult = f.call("symbols.set", json!({"locale": "tr", "changed": [bad_symbol]})).await;
    assert!(!refused.applied, "{refused:?}");
    assert_eq!(pronouncer.read().unwrap().process("word1", None), "replacement number 1 of many", "nothing changed");
}

#[tokio::test]
async fn symbols_of_a_language_auri_has_none_of_are_written_where_they_are_read_again() {
    let (f, _pronouncer) = with_pronouncer("esperanto");
    let added = SymbolInfo { identifier: "☺".into(), display_name: String::new(), replacement: "rideto".into(), level: "some".into(), preserve: "never".into(), builtin: false };
    let set: SymbolsSetResult = f.call("symbols.set", json!({"locale": "eo-XX", "changed": [added]})).await;
    assert!(set.applied && set.saved, "{set:?}");
    assert!(f.dir.join("symbols-eo.dic").exists(), "named by the language, not its region");
    let again = crate::pronounce::load(Some(&f.dir), SymbolLevel::Some, "eo");
    assert_eq!(again.process("☺", None), "rideto");
}

#[tokio::test]
async fn the_symbols_window_shows_the_voice_s_language_or_auri_s_own_as_nvda_s_trust_voice_language_says() {
    // Auri in English, the voice Turkish: NVDA's default trusts the voice.
    let mut f = fixture("trust", Some("[speech]\nlanguage = \"tr\"\n"));
    let p = Pronouncer::new(SymbolLevel::Some, "tr");
    let pronouncer = Arc::new(std::sync::RwLock::new(p));
    f.configure.speech = f.configure.speech.clone().with_pronouncer(pronouncer.clone());
    let described: SymbolsDescription = f.call("symbols.describe", json!({})).await;
    assert_eq!(described.locale, "tr");
    assert_eq!(described.symbols.iter().find(|s| s.identifier == "#").map(|s| s.replacement.as_str()), Some("diyez"));
    // "Trust voice's language" off: the symbols, and the window, are English.
    let set: auri_protocol::ConfigSetResult = f.call("config.set", json!({"values": {"speech.trust_voice_language": false}})).await;
    assert!(set.applied, "{set:?}");
    let described: SymbolsDescription = f.call("symbols.describe", json!({})).await;
    assert_eq!(described.locale, "en");
    assert_eq!(described.symbols.iter().find(|s| s.identifier == "#").map(|s| s.replacement.as_str()), Some("number"));
    assert_eq!(pronouncer.read().unwrap().process("#", None), "number");
}
