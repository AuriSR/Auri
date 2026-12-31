//! The configuration file: what is taken from it, what is refused and why,
//! and that nothing in it can keep Auri from starting.
use auri_config::{load, parse, safe_mode, specs, Echo, Kind, ProblemKind, Settings};
use std::path::PathBuf;

/// A directory of its own for one test, removed when the test ends.
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("auri-config-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
    fn file(&self, content: &str) -> PathBuf {
        let path = self.0.join("config.toml");
        std::fs::write(&path, content).unwrap();
        path
    }
    fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn without_a_file_every_setting_has_its_default() {
    let dir = Dir::new("missing");
    let loaded = load(&dir.0.join("config.toml"));
    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded.problems.is_empty());
    assert!(loaded.from_file.is_empty());
    let s = loaded.settings;
    assert_eq!(s.language, None);
    assert_eq!(s.echo, Echo::Characters);
    assert_eq!(s.auri_keys, vec!["insert", "kp-insert"]);
    assert_eq!(s.layout, "desktop");
    assert!(s.keyboard_enabled && s.context && s.position && s.description && s.announce_start_and_exit);
    assert_eq!((s.speech_rate, s.speech_module, s.speech_language), (0, None, None));
}

#[test]
fn a_file_changes_only_what_it_names() {
    let loaded = parse(
        r#"
        schema_version = 1
        [general]
        language = "tr"
        [keyboard]
        layout = "laptop"
        echo = "words"
        auri_keys = ["capslock"]
        [speech]
        rate = 40
        module = "espeak-ng"
        [presentation]
        position = false
        "#,
    )
    .unwrap();
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
    let s = &loaded.settings;
    assert_eq!(s.language, Some(auri_i18n::Language::Turkish));
    assert_eq!((s.layout.as_str(), s.echo), ("laptop", Echo::Words));
    assert_eq!(s.auri_keys, vec!["capslock"]);
    assert_eq!((s.speech_rate, s.speech_module.as_deref()), (40, Some("espeak-ng")));
    assert!(!s.position);
    // Everything the file does not mention keeps its default.
    assert!(s.context && s.description && s.keyboard_enabled);
    assert_eq!(s.speech_language, None);
    let mut named = loaded.from_file.clone();
    named.sort_unstable();
    assert_eq!(
        named,
        ["general.language", "keyboard.auri_keys", "keyboard.echo", "keyboard.layout", "presentation.position", "speech.module", "speech.rate"]
    );
}

#[test]
fn a_bad_value_costs_only_its_own_setting() {
    let loaded = parse(
        r#"
        [keyboard]
        layout = "sideways"
        echo = "both"
        [speech]
        rate = 400
        [presentation]
        context = "yes"
        description = false
        "#,
    )
    .unwrap();
    let s = &loaded.settings;
    // The bad ones are the defaults; their neighbours are taken.
    assert_eq!(s.layout, "desktop");
    assert_eq!(s.speech_rate, 0);
    assert!(s.context);
    assert_eq!(s.echo, Echo::Both);
    assert!(!s.description);
    let mut bad: Vec<(&str, ProblemKind)> = loaded.problems.iter().map(|p| (p.key.as_str(), p.kind)).collect();
    bad.sort();
    assert_eq!(
        bad,
        [("keyboard.layout", ProblemKind::Invalid), ("presentation.context", ProblemKind::Invalid), ("speech.rate", ProblemKind::Invalid)]
    );
    // Each report says what was wrong and what is used instead.
    let layout = loaded.problems.iter().find(|p| p.key == "keyboard.layout").unwrap();
    assert!(layout.message.contains("sideways") && layout.message.contains("desktop") && layout.message.contains("laptop"), "{}", layout.message);
    assert!(!loaded.from_file.contains(&"keyboard.layout"));
}

#[test]
fn settings_nobody_knows_are_reported_and_harmless() {
    let loaded = parse("[keyboard]\nlayout = \"laptop\"\nsticky = true\n[colours]\nfocus = \"red\"\nstray = 1\n").unwrap();
    assert_eq!(loaded.settings.layout, "laptop");
    let unknown: Vec<&str> = loaded.problems.iter().filter(|p| p.kind == ProblemKind::Unknown).map(|p| p.key.as_str()).collect();
    assert_eq!(unknown, ["colours", "keyboard.sticky"]);
    assert_eq!(loaded.problems.len(), 2);
}

#[test]
fn progress_bars_turned_off_before_nvda_s_output_stay_off_and_are_no_problem() {
    let loaded = parse("[presentation]\nprogress_bars = false\n").unwrap();
    assert_eq!(loaded.settings.progress_bar_output, "off");
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
    assert_eq!(parse("[presentation]\nprogress_bars = true\n").unwrap().settings.progress_bar_output, "speak");
    // The new setting, when the file names it too, is what counts.
    let both = parse("[presentation]\nprogress_bars = false\nprogress_bar_output = \"beep\"\n").unwrap();
    assert_eq!(both.settings.progress_bar_output, "beep");
}

#[test]
fn extra_symbol_dictionaries_may_be_none_and_unknown_ones_are_left_out() {
    let none = parse("[speech]\nsymbol_dictionaries = []\n").unwrap();
    assert!(none.settings.speech_symbol_dictionaries.is_empty(), "none at all is kept: CLDR off survives a restart");
    assert!(none.problems.is_empty(), "{:?}", none.problems);
    let value = auri_config::Value::List(Vec::new());
    assert!(auri_config::check("speech.symbol_dictionaries", &value).is_ok(), "none may be set");
    let mixed = parse("[speech]\nsymbol_dictionaries = [\"cldr\", \"klingon\", \"cldr\"]\n").unwrap();
    assert_eq!(mixed.settings.speech_symbol_dictionaries, ["cldr"]);
    assert_eq!(mixed.problems.len(), 1, "the unknown one is said: {:?}", mixed.problems);
    // Only unknown ones: the default stays, as nothing usable was named.
    let unknown = parse("[speech]\nsymbol_dictionaries = [\"klingon\"]\n").unwrap();
    assert_eq!(unknown.settings.speech_symbol_dictionaries, auri_config::Settings::default().speech_symbol_dictionaries);
}

#[test]
fn the_keys_for_the_auri_modifier_are_checked_one_by_one() {
    let loaded = parse("[keyboard]\nauri_keys = [\"capslock\", \"escape\", \"insert\", \"capslock\"]\n").unwrap();
    // The unknown key is dropped, a repeated one is taken once.
    assert_eq!(loaded.settings.auri_keys, vec!["capslock", "insert"]);
    assert_eq!(loaded.problems.len(), 1);
    assert!(loaded.problems[0].message.contains("escape"), "{}", loaded.problems[0].message);
    // A list that leaves no usable key would leave Auri without a modifier: the default is used.
    let none = parse("[keyboard]\nauri_keys = [\"escape\"]\n").unwrap();
    assert_eq!(none.settings.auri_keys, vec!["insert", "kp-insert"]);
    let empty = parse("[keyboard]\nauri_keys = []\n").unwrap();
    assert_eq!(empty.settings.auri_keys, vec!["insert", "kp-insert"]);
    assert_eq!(empty.problems.len(), 1);
}

#[test]
fn text_that_goes_to_the_speech_server_cannot_carry_commands() {
    // These values are sent on the speech server's line protocol.
    for bad in ["espeak\r\nQUIT", "a b", "", "x".repeat(65).as_str(), "naïve"] {
        let text = format!("[speech]\nmodule = {}\n", toml_string(bad));
        let loaded = parse(&text).unwrap();
        assert_eq!(loaded.settings.speech_module, None, "{bad:?}");
        assert_eq!(loaded.problems.len(), 1, "{bad:?}");
    }
    let ok = parse("[speech]\nmodule = \"espeak-ng\"\nlanguage = \"tr\"\n").unwrap();
    assert_eq!((ok.settings.speech_module.as_deref(), ok.settings.speech_language.as_deref()), (Some("espeak-ng"), Some("tr")));
}

fn toml_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
fn a_file_from_a_newer_auri_is_read_as_far_as_it_is_understood() {
    let loaded = parse("schema_version = 7\n[keyboard]\nlayout = \"laptop\"\n[future]\nthing = 1\n").unwrap();
    assert_eq!(loaded.settings.layout, "laptop");
    assert!(loaded.problems.iter().any(|p| p.kind == ProblemKind::Newer), "{:?}", loaded.problems);
    // A version that is not a positive number is itself a bad value, not a newer file.
    let odd = parse("schema_version = \"one\"\n").unwrap();
    assert!(odd.problems.iter().any(|p| p.key == "schema_version" && p.kind == ProblemKind::Invalid));
}

#[test]
fn a_file_that_cannot_be_parsed_is_set_aside_never_deleted() {
    let dir = Dir::new("broken");
    let content = "[keyboard\nlayout = laptop\n";
    let path = dir.file(content);
    let loaded = load(&path);
    assert_eq!(loaded.settings, Settings::default());
    assert_eq!(loaded.problems.len(), 1);
    assert_eq!(loaded.problems[0].kind, ProblemKind::Unreadable);
    // The file is still there under another name, byte for byte, and its place is free.
    let aside = loaded.set_aside.clone().expect("moved");
    assert_eq!(std::fs::read_to_string(&aside).unwrap(), content);
    assert!(!path.exists());
    let names = dir.names();
    assert_eq!(names.len(), 1);
    assert!(names[0].starts_with("config.toml.broken-"), "{names:?}");
    // Starting again finds no file and no problem.
    assert!(load(&path).problems.is_empty());
}

#[test]
fn a_second_broken_file_does_not_overwrite_the_first() {
    let dir = Dir::new("broken-twice");
    let path = dir.file("first [");
    let first = load(&path).set_aside.unwrap();
    std::fs::write(&path, "second [").unwrap();
    let second = load(&path).set_aside.unwrap();
    assert_ne!(first, second);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "first [");
    assert_eq!(std::fs::read_to_string(&second).unwrap(), "second [");
}

#[test]
fn a_path_that_is_not_a_readable_file_gives_defaults_and_says_so() {
    let dir = Dir::new("directory");
    // A directory where the file should be.
    let loaded = load(&dir.0);
    assert_eq!(loaded.settings, Settings::default());
    assert_eq!(loaded.problems.len(), 1);
    assert_eq!(loaded.problems[0].kind, ProblemKind::Unreadable);
    assert!(loaded.set_aside.is_none());
    assert!(dir.0.is_dir());
}

#[test]
fn a_huge_file_is_not_read() {
    let dir = Dir::new("huge");
    let path = dir.file(&format!("# {}\n[keyboard]\nlayout = \"laptop\"\n", "x".repeat(2 * 1024 * 1024)));
    let loaded = load(&path);
    assert_eq!(loaded.settings, Settings::default());
    assert_eq!(loaded.problems[0].kind, ProblemKind::Unreadable);
    // Too large is not broken: it is left where it is.
    assert!(path.exists());
}

#[test]
fn safe_mode_uses_no_file_at_all() {
    let loaded = safe_mode();
    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded.safe_mode && loaded.problems.is_empty());
}

#[test]
fn every_setting_is_described_and_its_default_is_valid() {
    let mut keys = Vec::new();
    for spec in specs() {
        assert!(spec.key.contains('.') && spec.key.is_ascii(), "{}", spec.key);
        assert!(spec.description.ends_with('.') && spec.description.len() > 20, "{}", spec.key);
        // A setting is described by what it does, not by what another screen reader calls it.
        assert!(!["NVDA", "Orca", "JAWS"].iter().any(|other| spec.description.contains(other)), "{}", spec.key);
        if let Kind::Choice(options) | Kind::Choices(options) | Kind::AnyOf(options) = spec.kind {
            assert!(!options.is_empty(), "{}", spec.key);
        }
        assert!(!keys.contains(&spec.key), "duplicate {}", spec.key);
        keys.push(spec.key);
    }
    // The defaults written out as a file read back as the defaults, with nothing to report.
    let written = auri_config::default_file();
    let loaded = parse(&written).unwrap();
    assert!(loaded.problems.is_empty(), "{:?}\n{written}", loaded.problems);
    assert_eq!(loaded.settings, Settings::default());
    for key in keys {
        assert!(written.contains(key.rsplit('.').next().unwrap()), "{key} missing from the default file");
    }
}

#[test]
fn a_good_file_is_kept_as_the_one_to_go_back_to() {
    let dir = Dir::new("last-good");
    let path = dir.file("[keyboard]\nlayout = \"laptop\"\n");
    let state = dir.0.join("state").join("auri");
    // Even of a file others may read: the copy may hold the key of a session.
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o644)).unwrap();
    let kept = auri_config::keep_last_good(&path, &state).unwrap();
    assert_eq!(kept, state.join("config.last-good.toml"));
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "[keyboard]\nlayout = \"laptop\"\n");
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&kept).unwrap().permissions()) & 0o777, 0o600);
    // A newer good file replaces it, and nothing half written is left behind.
    std::fs::write(&path, "[keyboard]\nlayout = \"desktop\"\n").unwrap();
    auri_config::keep_last_good(&path, &state).unwrap();
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "[keyboard]\nlayout = \"desktop\"\n");
    let names: Vec<String> = std::fs::read_dir(&state).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["config.last-good.toml"]);
}

#[test]
fn looking_at_a_broken_file_reports_it_and_leaves_it_alone() {
    let dir = Dir::new("inspect");
    let path = dir.file("[keyboard\n");
    let looked = auri_config::inspect(&path);
    assert_eq!(looked.settings, Settings::default());
    assert_eq!(looked.problems.len(), 1);
    assert_eq!(looked.problems[0].kind, ProblemKind::Unreadable);
    assert!(looked.problems[0].message.contains("could not be understood"), "{}", looked.problems[0].message);
    assert_eq!(looked.set_aside, None);
    assert_eq!(dir.names(), ["config.toml"]);
    // A good file is read the same way by both.
    let good = dir.file("[keyboard]\nlayout = \"laptop\"\n");
    assert_eq!(auri_config::inspect(&good), load(&good));
}

#[test]
fn every_setting_can_be_shown_as_it_would_be_written() {
    let s = parse("[keyboard]\nlayout = \"laptop\"\nauri_keys = [\"capslock\"]\n[speech]\nrate = -15\n").unwrap().settings;
    let shown = |key: &str| auri_config::show(&s.value(key));
    assert_eq!(shown("keyboard.layout"), "\"laptop\"");
    assert_eq!(shown("keyboard.auri_keys"), "[\"capslock\"]");
    assert_eq!(shown("speech.rate"), "-15");
    assert_eq!(shown("presentation.position"), "true");
    assert_eq!(s.value("speech.module"), auri_config::Value::Unset);
    // Every setting of the schema has a value, and the defaults are the schema's.
    for spec in specs() {
        assert_eq!(Settings::default().value(spec.key), spec.default_value(), "{}", spec.key);
    }
}

#[test]
fn what_auri_keeps_of_each_synthesizer_is_read_written_and_refused_when_it_is_no_list_of_short_texts() {
    let kept = parse("[speech]\noutput_device = \"alsa_output.usb\"\nkept_espeak = [\"voice=Turkish\", \"rate=100\"]\n").unwrap();
    assert!(kept.problems.is_empty(), "{:?}", kept.problems);
    assert_eq!(kept.settings.speech_output_device.as_deref(), Some("alsa_output.usb"));
    assert_eq!(kept.settings.speech_kept["speech.kept_espeak"], ["voice=Turkish", "rate=100"]);
    assert_eq!(kept.settings.value("speech.kept_espeak"), auri_config::Value::List(vec!["voice=Turkish".into(), "rate=100".into()]));
    assert_eq!(kept.settings.value("speech.kept_speech_dispatcher"), auri_config::Value::List(Vec::new()));
    let many = format!("[speech]\nkept_espeak = [{}]\n", "\"a=1\", ".repeat(33));
    for bad in ["[speech]\nkept_espeak = \"voice=Turkish\"\n", "[speech]\nkept_espeak = [1]\n", "[speech]\nkept_espeak = [\"a\\nb\"]\n", &many] {
        let read = parse(bad).unwrap();
        assert_eq!(read.problems.len(), 1, "{bad}");
        assert!(read.settings.speech_kept.values().all(Vec::is_empty), "{bad}");
    }
}
