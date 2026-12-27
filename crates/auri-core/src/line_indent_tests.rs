//! NVDA's `getIndentationSpeech`, against its worked cases in both
//! languages, and the names the symbols give.

use super::*;
use auri_i18n::Language::{English, Turkish};
use auri_speech::recording::RecordingBackend;
use auri_testkit::MockProvider;
use LineIndentation::{Off, Speech, SpeechAndTones, Tones};

fn report(indentation: &str, mode: LineIndentation, language: Language) -> IndentSpeech {
    indentation_report(indentation, mode, 40, true, language, |c| whitespace_name(language, c).map(str::to_string))
}

/// The words, and the pitch of the tone to the hundredth of a hertz.
fn told(indentation: &str, mode: LineIndentation, language: Language) -> (Option<String>, Vec<String>) {
    let said = report(indentation, mode, language);
    (said.tone.map(Cue::logged), said.words)
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
}

#[test]
fn indentation_is_said_run_by_run_and_toned_by_its_depth() {
    let beep = |hz: &str| Some(format!("beep {hz}Hz 40ms"));
    for (indentation, said, hz) in [
        ("", &["no indent"][..], "220.00"),
        (" ", &["space"], "226.45"),
        ("    ", &["4 space"], "246.94"),
        ("\t", &["tab"], "246.94"),
        ("\t\t", &["2 tab"], "277.18"),
        ("  \t  ", &["2 space", "tab", "2 space"], "277.18"),
        ("\t    ", &["tab", "4 space"], "277.18"),
        ("    \t", &["4 space", "tab"], "277.18"),
        ("\u{a0}\u{a0}", &["2 space"], "233.08"),
        (" \u{a0} ", &["3 space"], "239.91"),
    ] {
        assert_eq!(told(indentation, Speech, English), (None, words(said)), "{indentation:?} in words");
        assert_eq!(told(indentation, Tones, English), (beep(hz), Vec::new()), "{indentation:?} by a tone");
        assert_eq!(told(indentation, SpeechAndTones, English), (beep(hz), words(said)), "{indentation:?} both");
        assert_eq!(told(indentation, Off, English), (None, Vec::new()));
    }
}

#[test]
fn deeper_than_a_tone_tells_is_said_in_words_even_with_tones_only() {
    let spaces = |n: usize| " ".repeat(n);
    assert_eq!(told(&spaces(72), Speech, English), (None, words(&["72 space"])));
    assert_eq!(told(&spaces(72), Tones, English), (Some("beep 1760.00Hz 40ms".into()), Vec::new()));
    assert_eq!(told(&spaces(73), Tones, English), (None, words(&["73 space"])));
    assert_eq!(told(&spaces(73), SpeechAndTones, English), (None, words(&["73 space"])));
    assert_eq!(told(&"\t".repeat(18), Tones, English), (Some("beep 1760.00Hz 40ms".into()), Vec::new()));
    assert_eq!(told(&"\t".repeat(19), Tones, English), (None, words(&["19 tab"])));
}

#[test]
fn a_character_without_a_name_is_not_said_and_still_raises_the_tone() {
    // Two spaces and an em space: three quarter tones.
    assert_eq!(told("  \u{2003}", SpeechAndTones, English), (Some("beep 239.91Hz 40ms".into()), words(&["2 space"])));
    assert_eq!(told("\u{2003}\u{3000}", Speech, English), (None, Vec::new()));
}

#[test]
fn in_turkish_the_words_are_nvdas_turkish_symbols() {
    assert_eq!(told("", SpeechAndTones, Turkish), (Some("beep 220.00Hz 40ms".into()), words(&["girinti yok"])));
    assert_eq!(told(" ", SpeechAndTones, Turkish).1, words(&["aralık"]));
    assert_eq!(told("    ", SpeechAndTones, Turkish).1, words(&["4 aralık"]));
    assert_eq!(told("\t", Speech, Turkish).1, words(&["sekme"]));
    assert_eq!(told("\t\t", Speech, Turkish).1, words(&["2 sekme"]));
    assert_eq!(told("  \t  ", Speech, Turkish).1, words(&["2 aralık", "sekme", "2 aralık"]));
    assert_eq!(told(&" ".repeat(72), Speech, Turkish).1, words(&["72 aralık"]));
}

#[test]
fn no_tone_is_played_but_in_the_speech_mode_of_talking() {
    let quiet =
        |indentation: &str, mode| indentation_report(indentation, mode, 40, false, English, |c| whitespace_name(English, c).map(str::to_string));
    assert_eq!(quiet("\t", Tones), IndentSpeech::default(), "tones only, on demand: nothing");
    assert_eq!(quiet(&" ".repeat(80), Tones), IndentSpeech::default());
    assert_eq!(quiet("\t", SpeechAndTones), IndentSpeech { tone: None, words: words(&["tab"]) });
    assert_eq!(quiet("", SpeechAndTones), IndentSpeech { tone: None, words: words(&["no indent"]) });
    // The tone is as long as the setting says.
    let long = indentation_report("\t", Tones, 2000, true, English, |_| None);
    assert_eq!(long.tone, Some(Cue::beep(220.0 * 2f64.powf(4.0 / 24.0), 2000)));
}

/// A core whose speech is pronounced with `pronouncer`, in `language`.
fn core_in(language: Language, pronouncer: Option<auri_pronounce::Pronouncer>) -> Core<MockProvider> {
    let (backend, _) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let mut speech = auri_speech::spawn(backend, tx);
    if let Some(p) = pronouncer {
        speech = speech.with_pronouncer(Arc::new(std::sync::RwLock::new(p)));
    }
    let cfg = CoreConfig { language, ..CoreConfig::default() };
    Core::new(Arc::new(MockProvider::new()), Arc::new(EventQueue::new(8)), speech, rx, cfg)
}

#[tokio::test]
async fn the_names_are_the_symbols_of_auris_language_the_users_first() {
    // The voice speaks English: the names are still in Auri's language.
    let mut core = core_in(Turkish, Some(auri_pronounce::Pronouncer::new(auri_pronounce::SymbolLevel::Some, "en")));
    core.cfg.formatting.line_indentation = Speech;
    assert_eq!(core.indentation_speech("  \t").words, words(&["2 aralık", "sekme"]));
    // A name the user gave a symbol is what is said, as NVDA's processSpeechSymbol gives it.
    let pronouncer = core.speech.pronouncer().expect("a pronouncer");
    pronouncer.write().unwrap().set_user_symbols("tr", auri_pronounce::SymbolTable::parse("symbols:\n\\t\tsekme karakteri\n"));
    assert_eq!(core.indentation_speech("\t\t").words, words(&["2 sekme karakteri"]));
    // NVDA+F: words whatever the setting, never a tone, and nothing for none.
    core.cfg.formatting.line_indentation = Tones;
    assert_eq!(core.indentation_words("    "), words(&["4 aralık"]));
    assert!(core.indentation_words("").is_empty());
    assert_eq!(core.indentation_speech("    ").words, Vec::<String>::new());
    // Without a pronouncer, NVDA's names.
    let mut plain = core_in(English, None);
    plain.cfg.formatting.line_indentation = SpeechAndTones;
    plain.cfg.formatting.indent_tone_duration = 100;
    let said = plain.indentation_speech("\t");
    assert_eq!((said.tone.map(Cue::logged), said.words), (Some("beep 246.94Hz 100ms".into()), words(&["tab"])));
}
