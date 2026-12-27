//! The files of the configuration profiles and of their triggers: where
//! they are, what names they can have, what is read from them and written
//! to them, and that a file that cannot be read is never written over.
use auri_config::{
    create_profile, delete_profile, list_profiles, load_profile, load_triggers, open_profiles, profile_name, profile_path, profiles_dir,
    rename_profile, render, render_profile, save_profile, save_profile_keys, save_triggers, triggers_path, Overlay, ProblemKind, ProfileError,
    SaveError, Settings, Value,
};
use std::path::{Path, PathBuf};

/// A directory of its own for one test, removed when the test ends.
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("auri-config-profiles-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
    /// The configuration file the profiles are beside.
    fn config(&self) -> PathBuf {
        self.0.join("config.toml")
    }
    fn write(&self, relative: &str, content: &[u8]) -> PathBuf {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }
    fn read(&self, relative: &str) -> String {
        std::fs::read_to_string(self.0.join(relative)).unwrap()
    }
    fn names(&self, relative: &str) -> Vec<String> {
        let mut v: Vec<String> =
            std::fs::read_dir(self.0.join(relative)).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn int(i: i64) -> Value {
    Value::Integer(i)
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn the_files_are_beside_the_configuration_file() {
    let config = Path::new("/home/u/.config/auri/config.toml");
    assert_eq!(profiles_dir(config), Path::new("/home/u/.config/auri/profiles"));
    assert_eq!(profile_path(config, "Say all"), Path::new("/home/u/.config/auri/profiles/Say all.toml"));
    assert_eq!(triggers_path(config), Path::new("/home/u/.config/auri/profile-triggers.toml"));
}

#[test]
fn a_name_is_filtered_as_nvda_filters_a_file_name() {
    assert_eq!(profile_name(r#"a:b?c*d\e|f<g>h/i"j"#).unwrap(), "a_b_c_d_e_f_g_h_i_j");
    assert_eq!(profile_name("tab\there\u{7f}").unwrap(), "tab_here_");
    // Not trimmed; letters of every language kept.
    assert_eq!(profile_name(" ").unwrap(), " ");
    assert_eq!(profile_name("Türkçe şarkı").unwrap(), "Türkçe şarkı");
    // Empty is looked at before filtering: ":" is a name.
    assert!(matches!(profile_name(""), Err(ProfileError::EmptyName)));
    assert_eq!(profile_name(":").unwrap(), "_");
    // A name too long for a file.
    assert_eq!(profile_name(&"x".repeat(230)).unwrap().len(), 230);
    assert!(matches!(profile_name(&"x".repeat(231)), Err(ProfileError::BadName)));
    assert!(matches!(profile_name(&"ş".repeat(116)), Err(ProfileError::BadName)));
}

#[test]
fn the_profiles_are_the_toml_files_of_their_directory_sorted_by_name() {
    let dir = Dir::new("list");
    let config = dir.config();
    assert!(list_profiles(&config).unwrap().is_empty());
    for file in ["beta.toml", "Alpha.toml", "alpha.toml", "gamma.toml", "notes.txt", ".x.toml.12.partial", ".toml", "Say all.toml.broken-1"] {
        dir.write(&format!("profiles/{file}"), b"");
    }
    std::fs::create_dir_all(dir.0.join("profiles/folder.toml")).unwrap();
    assert_eq!(list_profiles(&config).unwrap(), ["Alpha", "alpha", "beta", "gamma"]);
}

#[test]
fn a_profile_holds_only_what_its_file_sets_and_never_a_setting_for_the_whole_of_auri() {
    let dir = Dir::new("load");
    let config = dir.config();
    let text = "schema_version = 1\n[speech]\nrate = 0\nvoice = \"\"\nmodule = \"bad module\"\n[general]\nlanguage = \"tr\"\n[keyboard]\nenabled = false\necho = \"words\"\n";
    dir.write("profiles/Gedit.toml", text.as_bytes());
    let loaded = load_profile(&config, "Gedit").unwrap();
    // The default rate is held; an empty voice is the voice unset.
    let expected: Overlay =
        [("speech.rate", int(0)), ("speech.voice", Value::Unset), ("keyboard.echo", Value::Text("words".into()))].into_iter().collect();
    assert_eq!(loaded.overlay, expected);
    let mut problems: Vec<(&str, ProblemKind)> = loaded.problems.iter().map(|p| (p.key.as_str(), p.kind)).collect();
    problems.sort();
    assert_eq!(
        problems,
        [("general.language", ProblemKind::Invalid), ("keyboard.enabled", ProblemKind::Invalid), ("speech.module", ProblemKind::Invalid)]
    );
    assert!(matches!(load_profile(&config, "Missing"), Err(ProfileError::Missing)));
    assert!(matches!(load_profile(&config, "../config"), Err(ProfileError::BadName)));
}

#[test]
fn a_profile_that_cannot_be_read_is_left_as_it_is_and_never_written_over() {
    let dir = Dir::new("broken");
    let config = dir.config();
    for (name, content) in [("Broken", &b"[speech\nrate = "[..]), ("Binary", &b"rate = \xff\xfe"[..])] {
        let path = dir.write(&format!("profiles/{name}.toml"), content);
        assert!(matches!(load_profile(&config, name), Err(ProfileError::Unreadable(_))), "{name}");
        let saved = save_profile(&config, name, &[("speech.rate", int(5))].into_iter().collect());
        assert!(matches!(saved, Err(SaveError::NotUnderstood(_))), "{name}: {saved:?}");
        assert_eq!(std::fs::read(&path).unwrap(), content, "{name}");
    }
    assert_eq!(dir.names("profiles"), ["Binary.toml", "Broken.toml"]);
}

#[test]
fn a_profile_is_written_with_its_defaults_and_what_a_person_wrote_in_it() {
    let dir = Dir::new("save");
    let config = dir.config();
    let content: Overlay =
        [("speech.rate", int(0)), ("speech.voice", Value::Unset), ("speech.pitch", int(30)), ("general.language", Value::Text("tr".into()))]
            .into_iter()
            .collect();
    save_profile(&config, "New", &content).unwrap();
    assert_eq!(dir.read("profiles/New.toml"), "schema_version = 1\n\n[speech]\nrate = 0\nvoice = \"\"\npitch = 30\n");
    let back = load_profile(&config, "New").unwrap();
    assert!(back.problems.is_empty(), "{:?}", back.problems);
    assert_eq!(back.overlay, content.iter().filter(|(k, _)| **k != "general.language").map(|(k, v)| (*k, v.clone())).collect::<Overlay>());
    // The configuration file drops a default; a profile keeps it.
    assert_eq!(render(None, &[("speech.rate", int(0))]).unwrap(), "schema_version = 1\n");
    assert!(render_profile(None, &[("speech.rate", int(0))].into_iter().collect()).unwrap().contains("rate = 0"));
    // Comments and order stay; a file first written gets its schema version.
    dir.write("profiles/Mine.toml", b"# mine\n[speech]\nrate = 5 # slow\n");
    save_profile(&config, "Mine", &[("speech.rate", int(-20)), ("speech.volume", int(80))].into_iter().collect()).unwrap();
    let text = dir.read("profiles/Mine.toml");
    assert!(
        text.contains("# mine\n") && text.contains("rate = -20 # slow\n") && text.contains("volume = 80") && text.contains("schema_version = 1"),
        "{text}"
    );
}

#[test]
fn profiles_are_made_renamed_and_deleted_without_writing_over_another() {
    let dir = Dir::new("manage");
    let config = dir.config();
    create_profile(&config, "Work").unwrap();
    assert_eq!(dir.read("profiles/Work.toml"), "");
    assert!(matches!(create_profile(&config, "Work"), Err(ProfileError::Exists)));
    assert!(matches!(create_profile(&config, "a/b"), Err(ProfileError::BadName)));
    assert!(matches!(create_profile(&config, ""), Err(ProfileError::EmptyName)));
    rename_profile(&config, "Work", "Office").unwrap();
    assert_eq!(dir.names("profiles"), ["Office.toml"]);
    rename_profile(&config, "Office", "Office").unwrap();
    create_profile(&config, "Home").unwrap();
    std::fs::write(dir.0.join("profiles/Home.toml"), "[speech]\nrate = 9\n").unwrap();
    assert!(matches!(rename_profile(&config, "Office", "Home"), Err(ProfileError::Exists)));
    assert_eq!(dir.read("profiles/Home.toml"), "[speech]\nrate = 9\n");
    // Only the case changes: an ordinary rename on Linux.
    rename_profile(&config, "Office", "office").unwrap();
    assert_eq!(dir.names("profiles"), ["Home.toml", "office.toml"]);
    assert!(matches!(rename_profile(&config, "Gone", "Here"), Err(ProfileError::Missing)));
    delete_profile(&config, "office").unwrap();
    // Already gone (taken away by hand): what was asked for is so.
    delete_profile(&config, "office").unwrap();
    assert_eq!(list_profiles(&config).unwrap(), ["Home"]);
}

#[test]
fn the_triggers_file_keeps_its_order_and_what_a_person_wrote_in_it() {
    let dir = Dir::new("triggers");
    let config = dir.config();
    assert_eq!(load_triggers(&config), Default::default());
    let triggers = pairs(&[("app:gedit", "Gedit"), ("sayAll", "Say all"), ("app:kate", "Kate")]);
    save_triggers(&config, &triggers).unwrap();
    let text = dir.read("profile-triggers.toml");
    assert!(text.ends_with("schema_version = 1\n\n[triggers]\n\"app:gedit\" = \"Gedit\"\nsayAll = \"Say all\"\n\"app:kate\" = \"Kate\"\n"), "{text}");
    let loaded = load_triggers(&config);
    assert_eq!((loaded.triggers, loaded.problems), (triggers, vec![]));
    // What a person wrote stays; a trigger left out goes; a new one comes last.
    dir.write(
        "profile-triggers.toml",
        b"# mine\nschema_version = 1\n\n[triggers]\n# for writing\n\"app:gedit\" = \"Gedit\" # mine too\nsayAll = \"Say all\"\n",
    );
    save_triggers(&config, &pairs(&[("app:gedit", "Editor"), ("app:firefox", "Web")])).unwrap();
    let text = dir.read("profile-triggers.toml");
    assert!(
        text.starts_with("# mine\n") && text.contains("# for writing\n\"app:gedit\" = \"Editor\" # mine too\n") && !text.contains("sayAll"),
        "{text}"
    );
    assert_eq!(load_triggers(&config).triggers, pairs(&[("app:gedit", "Editor"), ("app:firefox", "Web")]));
    // Entries that are wrong are reported and left out.
    dir.write("profile-triggers.toml", b"schema_version = 9\nother = 1\n[triggers]\n\"app:a\" = \"A\"\n\"app:b\" = 3\n\"app:c\" = \"\"\n");
    let loaded = load_triggers(&config);
    assert_eq!(loaded.triggers, pairs(&[("app:a", "A")]));
    let kinds: Vec<(&str, ProblemKind)> = loaded.problems.iter().map(|p| (p.key.as_str(), p.kind)).collect();
    assert_eq!(
        kinds,
        [("schema_version", ProblemKind::Newer), ("other", ProblemKind::Unknown), ("app:b", ProblemKind::Invalid), ("app:c", ProblemKind::Invalid)]
    );
}

#[test]
fn a_triggers_file_that_cannot_be_read_counts_as_empty_until_triggers_are_saved() {
    let dir = Dir::new("triggers-broken");
    let config = dir.config();
    let path = dir.write("profile-triggers.toml", b"[triggers\n");
    let loaded = load_triggers(&config);
    assert!(loaded.triggers.is_empty());
    assert_eq!(loaded.problems.iter().map(|p| p.kind).collect::<Vec<_>>(), [ProblemKind::Unreadable]);
    assert_eq!(std::fs::read(&path).unwrap(), b"[triggers\n");
    // Saving the triggers moves it aside, never deletes it.
    save_triggers(&config, &pairs(&[("sayAll", "Say all")])).unwrap();
    let names = dir.names("");
    assert!(names.iter().any(|n| n.starts_with("profile-triggers.toml.broken-")), "{names:?}");
    assert_eq!(load_triggers(&config).triggers, pairs(&[("sayAll", "Say all")]));
}

#[test]
fn auri_starts_with_every_profile_and_the_triggers_beside_its_configuration() {
    let dir = Dir::new("open");
    let config = dir.config();
    dir.write("profiles/Gedit.toml", b"[speech]\nrate = 20\n[general]\nlanguage = \"tr\"\n");
    dir.write("profiles/Broken.toml", b"[speech\n");
    save_triggers(&config, &pairs(&[("app:gedit", "Gedit"), ("sayAll", "Broken")])).unwrap();
    let mut opened = open_profiles(&config, Settings::default());
    assert_eq!(opened.profiles.names(), ["Broken", "Gedit"]);
    assert_eq!(opened.problems.len(), 2, "{:?}", opened.problems);
    assert!(opened.problems.iter().any(|p| p.contains("Broken")) && opened.problems.iter().any(|p| p.contains("general.language")));
    assert_eq!(opened.profiles.triggers(), pairs(&[("app:gedit", "Gedit"), ("sayAll", "Broken")]));
    assert!(opened.profiles.application("gedit"));
    assert_eq!(opened.profiles.effective().speech_rate, 20);
    assert!(!opened.profiles.say_all(true));
    assert_eq!(opened.profiles.stack(), ["Gedit"]);
}

#[test]
fn a_profiles_folder_that_cannot_be_read_is_said_to_be_so() {
    let dir = Dir::new("folder");
    let config = dir.config();
    // Something that is not a folder where the folder is.
    dir.write("profiles", b"");
    assert!(list_profiles(&config).is_err());
    let opened = open_profiles(&config, Settings::default());
    assert!(opened.profiles.names().is_empty());
    assert!(opened.problems.iter().any(|p| p.starts_with("The profiles folder could not be read (")), "{:?}", opened.problems);
}

#[test]
fn triggers_saved_keep_what_was_never_read_and_write_nothing_that_cannot_be_read_back() {
    let dir = Dir::new("triggers-kept");
    let config = dir.config();
    let text = "schema_version = 1\n[triggers]\n\"app:gedit\" = \"Gedit\"\n\"app:kate\" = 5\n\"app:vim\" = \"\"\nsayAll = \"Say all\"\n";
    dir.write("profile-triggers.toml", text.as_bytes());
    let loaded = load_triggers(&config);
    assert_eq!(loaded.triggers, pairs(&[("app:gedit", "Gedit"), ("sayAll", "Say all")]));
    // Say all was read and is taken away; kate's and vim's lines were never read and stay as they are.
    let long = format!("app:{}", "x".repeat(600));
    save_triggers(&config, &pairs(&[("app:gedit", "Editor"), ("app:bad\u{1}", "Editor"), (long.as_str(), "Editor")])).unwrap();
    let text = dir.read("profile-triggers.toml");
    assert_eq!(text, "schema_version = 1\n[triggers]\n\"app:gedit\" = \"Editor\"\n\"app:kate\" = 5\n\"app:vim\" = \"\"\n");
    // A trigger mapped where a line that was not read is: the caller set it.
    save_triggers(&config, &pairs(&[("app:gedit", "Editor"), ("app:kate", "Kate")])).unwrap();
    assert_eq!(load_triggers(&config).triggers, pairs(&[("app:gedit", "Editor"), ("app:kate", "Kate")]));
    assert!(dir.read("profile-triggers.toml").contains("\"app:vim\" = \"\""));
}

#[test]
fn a_change_written_into_a_profile_leaves_what_was_written_into_its_file_by_hand() {
    let dir = Dir::new("save-keys");
    let config = dir.config();
    dir.write("profiles/Gedit.toml", b"schema_version = 1\n\n[speech]\nrate = 60\n");
    let mut held = load_profile(&config, "Gedit").unwrap().overlay;
    // The person sets the rate to 90 by hand while Auri runs; a command then changes the pitch.
    dir.write("profiles/Gedit.toml", b"schema_version = 1\n\n[speech]\nrate = 90\n");
    held.insert("speech.pitch", int(-10));
    save_profile_keys(&config, "Gedit", &held, &["speech.pitch", "speech.nothing"]).unwrap();
    assert_eq!(dir.read("profiles/Gedit.toml"), "schema_version = 1\n\n[speech]\nrate = 90\npitch = -10\n");
    // The whole of it is written only when asked for (a profile written under its new name).
    save_profile(&config, "Gedit", &held).unwrap();
    assert_eq!(dir.read("profiles/Gedit.toml"), "schema_version = 1\n\n[speech]\nrate = 60\npitch = -10\n");
}
