//! Writing the configuration file and the shortcuts file: only what differs
//! from the defaults, what a person wrote kept, never half a file, and
//! never over a file that cannot be understood.
use auri_config::{
    check, load, load_keymap, parse, parse_keymap, render, render_keymap, save, save_keymap, KeymapEntry, ProblemKind, SaveError, Settings, Value,
};
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

/// A directory of its own for one test, removed when the test ends.
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("auri-config-write-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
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
fn only_what_differs_from_the_defaults_is_written() {
    assert_eq!(render(None, &[]).unwrap(), "schema_version = 1\n");
    let text =
        render(None, &[("speech.rate", Value::Integer(30)), ("keyboard.layout", Value::Text("laptop".into())), ("speech.pitch", Value::Integer(0))])
            .unwrap();
    assert_eq!(text, "schema_version = 1\n\n[speech]\nrate = 30\n\n[keyboard]\nlayout = \"laptop\"\n");
    // What is written is read back as the same settings, without a complaint.
    let back = parse(&text).unwrap();
    assert!(back.problems.is_empty());
    assert_eq!(back.settings.speech_rate, 30);
    assert_eq!(back.settings.layout, "laptop");
    assert_eq!(back.from_file, ["keyboard.layout", "speech.rate"]);
}

#[test]
fn every_kind_of_value_survives_being_written_and_read() {
    let changes = [
        ("general.language", Value::Text("tr".into())),
        ("general.announce_start_and_exit", Value::Bool(false)),
        ("speech.module", Value::Text("espeak-ng".into())),
        ("speech.voice", Value::Text("Turkish (Türkiye)".into())),
        ("speech.variant", Value::Text("Auntie".into())),
        ("speech.volume", Value::Integer(-20)),
        ("speech.symbol_level", Value::Text("most".into())),
        ("keyboard.auri_keys", Value::List(vec!["capslock".into()])),
        ("keyboard.multiple_press_timeout", Value::Integer(800)),
    ];
    let back = parse(&render(None, &changes).unwrap()).unwrap();
    assert!(back.problems.is_empty(), "{:?}", back.problems);
    assert_eq!(back.settings, Settings::default().with(&changes));
}

#[test]
fn comments_order_and_unknown_settings_of_an_existing_file_are_kept() {
    let existing =
        "# My settings.\nschema_version = 1\n\n[speech]\n# Faster, please.\nrate = 30 # was 10\nfuture_setting = \"kept\"\n\n[plugin]\nkey = 1\n";
    let text = render(Some(existing), &[("speech.rate", Value::Integer(55)), ("presentation.position", Value::Bool(false))]).unwrap();
    assert_eq!(
        text,
        "# My settings.\nschema_version = 1\n\n[speech]\n# Faster, please.\nrate = 55 # was 10\nfuture_setting = \"kept\"\n\n[plugin]\nkey = 1\n\n[presentation]\nposition = false\n"
    );
}

#[test]
fn a_setting_put_back_to_its_default_leaves_the_file() {
    let existing = "[speech]\nrate = 30\nmodule = \"espeak-ng\"\n\n[keyboard]\nlayout = \"laptop\"\n";
    let text = render(Some(existing), &[("speech.rate", Value::Integer(0)), ("keyboard.layout", Value::Text("desktop".into()))]).unwrap();
    assert_eq!(text, "schema_version = 1\n[speech]\nmodule = \"espeak-ng\"\n");
    // A section with a comment above it stays when it is emptied: the comment is the user's.
    let text = render(Some("# Mine.\n[keyboard]\nlayout = \"laptop\"\n"), &[("keyboard.layout", Value::Text("desktop".into()))]).unwrap();
    assert!(text.contains("# Mine.") && !text.contains("layout"), "{text}");
}

#[test]
fn a_file_that_cannot_be_understood_is_not_written_over() {
    let dir = Dir::new("broken");
    let path = dir.0.join("config.toml");
    std::fs::write(&path, "[speech\nrate = 3").unwrap();
    let refused = save(&path, &[("speech.rate", Value::Integer(30))]);
    assert!(matches!(refused, Err(SaveError::NotUnderstood(_))), "{refused:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "[speech\nrate = 3");
    assert_eq!(dir.names(), ["config.toml"], "nothing is left beside it");
}

#[test]
fn the_file_is_moved_into_place_whole_and_its_directory_is_made() {
    let dir = Dir::new("atomic");
    let path = dir.0.join("auri").join("config.toml");
    save(&path, &[("keyboard.echo", Value::Text("words".into()))]).unwrap();
    assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "no partial file stays");
    let loaded = load(&path);
    assert!(loaded.problems.is_empty());
    assert_eq!(loaded.from_file, ["keyboard.echo"]);
    // Written again with the setting back at its default: the file is replaced, not appended to.
    save(&path, &[("keyboard.echo", Value::Text("characters".into()))]).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "schema_version = 1\n");
}

#[test]
fn a_value_from_the_settings_window_is_checked_like_one_from_a_file_and_refused_when_wrong() {
    assert_eq!(check("speech.rate", &Value::Integer(40)).map(|(s, v)| (s.key, v)), Ok(("speech.rate", Value::Integer(40))));
    assert_eq!(check("speech.rate", &Value::Integer(400)).unwrap_err(), "400 is not between -100 and 100");
    assert_eq!(check("keyboard.layout", &Value::Text("sideways".into())).unwrap_err(), "\"sideways\" is not one of desktop, laptop");
    assert!(check("keyboard.auri_keys", &Value::List(Vec::new())).unwrap_err().contains("is empty"));
    assert!(check("keyboard.auri_keys", &Value::List(vec!["insert".into(), "f13".into()])).is_err(), "one wrong key refuses the list");
    assert_eq!(check("speech.module", &Value::Unset).map(|(_, v)| v), Ok(Value::Unset));
    // An address a key may be sent to is one over https, or this computer; a mistyped one is told when it is set.
    let text = |t: &str| Value::Text(t.to_string());
    for good in ["https://api.example.com/v1", "http://localhost:11434", "http://127.0.0.1:8080/", "HTTP://[::1]"] {
        assert_eq!(check("agent.ollama_address", &text(good)).map(|(_, v)| v), Ok(text(good)), "{good}");
    }
    for bad in ["example.com", "http://example.com", "ftp://localhost", "https://", "http://localhost.example.com"] {
        assert!(check("agent.openai_address", &text(bad)).unwrap_err().contains("https://"), "{bad}");
    }
    // What the user tells the agent is a text of their own: longer than a name, still one line.
    assert!(check("agent.instructions", &text(&"Call me Ada. ".repeat(40))).is_ok());
    assert!(check("agent.instructions", &text(&"x".repeat(1001))).unwrap_err().contains("1000"));
    assert!(check("agent.instructions", &text("one\ntwo")).is_err());
    assert!(check("agent.anthropic_model", &text(&"x".repeat(129))).unwrap_err().contains("128"));
    assert!(check("speech.module", &Value::Text("two words".into())).is_err());
    assert_eq!(check("speech.voice", &Value::Text("English (America)".into())).map(|(_, v)| v), Ok(Value::Text("English (America)".into())));
    assert!(check("speech.voice", &Value::Text("a\nSET SELF RATE 100".into())).is_err(), "a name is one line");
    assert!(check("keyboard.enabled", &Value::Unset).is_err());
    assert!(check("keyboard.enabled", &Value::Text("yes".into())).is_err());
    assert!(check("no.such", &Value::Bool(true)).is_err());
}

fn bind(gesture: &str, command: &str) -> KeymapEntry {
    KeymapEntry { gesture: gesture.into(), command: command.into(), layout: None, layer: None, unbind: false }
}

#[test]
fn the_shortcuts_file_holds_what_was_added_and_what_was_taken_away() {
    let entries = vec![
        bind("auri+k", "read.line"),
        KeymapEntry { layout: Some("laptop".into()), ..bind("auri+j", "read.focus") },
        KeymapEntry { layer: Some("letters".into()), unbind: true, ..bind("h", "nav.heading.next") },
    ];
    let text = render_keymap(None, &entries, |_| false).unwrap();
    assert!(text.starts_with("# Auri keyboard shortcuts"), "{text}");
    assert!(text.contains("[[bind]]\ngesture = \"auri+k\"\ncommand = \"read.line\"\n"), "{text}");
    assert!(text.contains("layout = \"laptop\"") && text.contains("[[unbind]]\ngesture = \"h\"") && text.contains("layer = \"letters\""), "{text}");
    let back = parse_keymap(&text).unwrap();
    assert!(back.problems.is_empty(), "{:?}", back.problems);
    assert_eq!(back.entries, entries);
    // Written again without entries, the lists are gone and the heading stays.
    let empty = render_keymap(Some(&text), &[], |_| false).unwrap();
    assert!(empty.starts_with("# Auri keyboard shortcuts") && !empty.contains("\n[["), "{empty}");
}

#[test]
fn a_wrong_entry_of_the_shortcuts_file_is_reported_and_the_others_are_used() {
    let text = "future = 1\n[[bind]]\ngesture = \"auri+k\"\ncommand = \"read.line\"\n[[bind]]\ngesture = 7\ncommand = \"read.line\"\n[[bind]]\ncommand = \"read.line\"\n[[unbind]]\ngesture = \"auri+t\"\ncommand = \"read.window-title\"\nlayout = \"\"\n[[unbind]]\ngesture = \"auri+t\"\ncommand = \"read.window-title\"\n";
    let loaded = parse_keymap(text).unwrap();
    assert_eq!(loaded.entries, [bind("auri+k", "read.line"), KeymapEntry { unbind: true, ..bind("auri+t", "read.window-title") }]);
    assert_eq!(loaded.places, ["bind 1", "unbind 2"], "the entries that are used are placed as the problems are");
    let keys: Vec<(&str, ProblemKind)> = loaded.problems.iter().map(|p| (p.key.as_str(), p.kind)).collect();
    assert_eq!(
        keys,
        [("bind 2", ProblemKind::Invalid), ("bind 3", ProblemKind::Invalid), ("future", ProblemKind::Unknown), ("unbind 1", ProblemKind::Invalid)]
    );
}

#[test]
fn a_shortcuts_file_that_cannot_be_parsed_is_kept_aside_and_never_written_over() {
    let dir = Dir::new("keymap");
    let path = dir.0.join("keymap.toml");
    assert_eq!(load_keymap(&path).entries, Vec::new());
    std::fs::write(&path, "[[bind\n").unwrap();
    assert!(matches!(save_keymap(&path, &[bind("auri+k", "read.line")], |_| false), Err(SaveError::NotUnderstood(_))));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "[[bind\n");
    let loaded = load_keymap(&path);
    assert!(loaded.entries.is_empty());
    assert_eq!(loaded.problems.len(), 1);
    let aside = loaded.set_aside.expect("moved aside");
    assert!(aside.file_name().unwrap().to_string_lossy().starts_with("keymap.toml.broken-"));
    assert!(!path.exists());
    // With the broken file out of the way, a new one is written.
    save_keymap(&path, &[bind("auri+k", "read.line")], |_| false).unwrap();
    assert_eq!(load_keymap(&path).entries, [bind("auri+k", "read.line")]);
}

#[test]
fn a_save_changes_only_the_settings_it_is_given_and_keeps_what_was_written_since() {
    let dir = Dir::new("since");
    let path = dir.0.join("config.toml");
    // Written by hand while Auri ran, and a value only a newer Auri knows.
    std::fs::write(&path, "[speech]\nrate = 40\n\n[keyboard]\necho = \"future\"\n").unwrap();
    save(&path, &[("speech.pitch", Value::Integer(5)), ("general.language", Value::Text("system".into()))]).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "schema_version = 1\n[speech]\nrate = 40\npitch = 5\n\n[keyboard]\necho = \"future\"\n");
}

#[test]
fn a_file_that_would_not_be_read_is_never_written_over() {
    let dir = Dir::new("unread");
    let path = dir.0.join("config.toml");
    let huge = format!("[speech]\nrate = 30\n# {}\n", "x".repeat(1024 * 1024));
    std::fs::write(&path, &huge).unwrap();
    assert_eq!(load(&path).problems[0].kind, ProblemKind::Unreadable, "it is not read");
    let refused = save(&path, &[("speech.pitch", Value::Integer(5))]);
    assert!(matches!(refused, Err(SaveError::NotRead(_))), "{refused:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), huge);
    let keymap = dir.0.join("keymap.toml");
    std::fs::write(&keymap, &huge).unwrap();
    assert!(matches!(save_keymap(&keymap, &[], |_| false), Err(SaveError::NotRead(_))));
    assert_eq!(std::fs::read_to_string(&keymap).unwrap(), huge);
    // Nor is something that is not a file.
    let not_a_file = dir.0.join("directory");
    std::fs::create_dir(&not_a_file).unwrap();
    assert!(matches!(save(&not_a_file, &[("speech.pitch", Value::Integer(5))]), Err(SaveError::NotRead(_))));
    assert_eq!(dir.names(), ["config.toml", "directory", "keymap.toml"], "nothing is left beside them");
}

#[test]
fn a_file_that_is_a_link_is_written_where_it_leads_and_keeps_who_may_read_it() {
    let dir = Dir::new("link");
    std::fs::create_dir(dir.0.join("dotfiles")).unwrap();
    let target = dir.0.join("dotfiles").join("auri.toml");
    std::fs::write(&target, "[speech]\nrate = 30\n").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600)).unwrap();
    let path = dir.0.join("config.toml");
    std::os::unix::fs::symlink("dotfiles/auri.toml", &path).unwrap();
    save(&path, &[("speech.rate", Value::Integer(55))]).unwrap();
    assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink(), "the link stays a link");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "schema_version = 1\n[speech]\nrate = 55\n");
    assert_eq!(std::fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::read_dir(dir.0.join("dotfiles")).unwrap().count(), 1, "no partial file stays");
    // A link to a file that is not there yet makes that file.
    std::fs::remove_file(&target).unwrap();
    save(&path, &[("speech.rate", Value::Integer(20))]).unwrap();
    assert_eq!(load(&path).settings.speech_rate, 20);
    assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink());
}

#[test]
fn a_new_file_is_its_owner_s_alone_and_one_there_keeps_who_may_read_it() {
    let dir = Dir::new("new-mode");
    let path = dir.0.join("auri").join("config.toml");
    save(&path, &[("remote.key", Value::Text("4711".into()))]).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600, "it may hold the key of a session");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    save(&path, &[("speech.rate", Value::Integer(55))]).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
}

#[test]
fn a_section_written_on_one_line_is_changed_like_any_other() {
    let text = render(Some("speech = { rate = 50, pitch = 3 }\n"), &[("speech.rate", Value::Integer(70))]).unwrap();
    assert_eq!(parse(&text).unwrap().settings.speech_rate, 70, "{text}");
    let text = render(Some(&text), &[("speech.rate", Value::Integer(0)), ("speech.pitch", Value::Integer(0))]).unwrap();
    assert!(!text.contains("speech"), "{text}");
    // A comment above it is the user's: the emptied section stays under it.
    let text = render(Some("# Mine.\nspeech = { rate = 50 }\n"), &[("speech.rate", Value::Integer(0))]).unwrap();
    assert!(text.contains("# Mine.") && !text.contains("rate"), "{text}");
    // Something under the name of a section that is not one is not written over, and that is said.
    let refused = render(Some("speech = 5\n"), &[("speech.rate", Value::Integer(70))]);
    assert!(matches!(refused, Err(SaveError::NotUnderstood(_))), "{refused:?}");
}

#[test]
fn a_setting_auri_has_no_more_is_not_a_problem_and_the_next_save_leaves_it_out() {
    // review.restrict gave way to the review modes of the Auri Cursor.
    let old = "schema_version = 1\n\n[review]\nrestrict = true\n\n[speech]\nrate = 30\n";
    let loaded = parse(old).unwrap();
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
    let saved = render(Some(old), &[("speech.rate", Value::Integer(40))]).unwrap();
    assert!(!saved.contains("restrict") && !saved.contains("[review]"), "{saved}");
    assert!(saved.contains("rate = 40"));
}

#[test]
fn the_punctuation_of_an_old_file_is_its_symbol_level() {
    // The speech server's punctuation modes have the names of NVDA's levels.
    let loaded = parse("[speech]\npunctuation = \"all\"\n").unwrap();
    assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
    assert_eq!(loaded.settings.speech_symbol_level, "all");
    // A file that names a level keeps it; a mode that is no level is left to the default.
    assert_eq!(parse("[speech]\npunctuation = \"all\"\nsymbol_level = \"most\"\n").unwrap().settings.speech_symbol_level, "most");
    assert_eq!(parse("[speech]\npunctuation = \"loud\"\n").unwrap().settings.speech_symbol_level, "some");
}
