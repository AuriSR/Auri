//! The shortcuts: described in pieces that fit a message, changed and tried
//! before they are kept, the braille display's keys, the shortcuts file.

use super::*;

fn add(gesture: &str, command: &str, reassign: bool) -> KeymapEdit {
    KeymapEdit::Add { gesture: gesture.into(), command: command.into(), layout: None, reassign }
}

async fn piece_categories(f: &Fixture) -> Vec<auri_protocol::Labelled> {
    let piece: auri_protocol::KeymapDescription = f.call("keymap.describe", json!({"offset": 0})).await;
    piece.categories
}

#[tokio::test]
async fn the_commands_are_described_in_pieces_that_fit_a_message() {
    let f = fixture("commands", Some("[general]\nlanguage = \"tr\"\n"));
    let mut all = Vec::new();
    let mut offset = 0;
    loop {
        let piece: auri_protocol::KeymapDescription = f.call("keymap.describe", json!({"offset": offset})).await;
        assert!(serde_json::to_string(&piece).unwrap().len() < MAX_LINE - 1024);
        assert_eq!((piece.layout.as_str(), piece.language.as_str()), ("desktop", "tr"));
        assert!(piece.categories.iter().any(|c| c.id == "browse-mode" && c.label == "Tarama kipi"));
        assert!(piece.categories.iter().any(|c| c.id == "text-review" && c.label == "Metin incelemesi"));
        all.extend(piece.commands);
        match piece.next {
            Some(next) => offset = next,
            None => break,
        }
    }
    assert_eq!(all.len(), auri_core::COMMANDS.len());
    assert_eq!(all.iter().find(|c| c.id == "read.status-bar").unwrap().name, "Durum çubuğunu oku");
    // The window of input gestures leaves out what moves with the arrows of a mode, as NVDA's
    // lists none of the keys of its caret; a table's keys and Auri's chords stay.
    let listed = |id: &str| all.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("{id}")).listed;
    for hidden in [
        "browse.next",
        "browse.previous",
        "browse.next-character",
        "browse.top",
        "browse.next-page",
        "select.next-line",
        "modal.next",
        "touch.next-of-kind",
    ] {
        assert!(!listed(hidden), "{hidden} is shown");
    }
    for shown in [
        "read.status-bar",
        "table.next-row",
        "browse.activate",
        "nav.heading.next",
        "remote.switch-control",
        "remote.mute",
        "touch.next",
        "review.next-line",
        "review.next-mode",
    ] {
        assert!(listed(shown), "{shown} is not shown");
    }
    // The commands of office documents, with their keys, in NVDA's words.
    for shown in ["read.formatting", "read.comment", "read.formula", "table.set-column-headers", "table.set-row-headers", "table.spreadsheet-row"] {
        assert!(listed(shown), "{shown} is not shown");
    }
    assert_eq!(all.iter().find(|c| c.id == "read.formula").unwrap().name, "Geçerli hücre için formülü sun");
    // Every category of Remote Access has its words.
    assert!(piece_categories(&f).await.iter().any(|c| c.id == "remote-access" && c.label == "Uzaktan erişim"));
    // Every built-in shortcut fits one message too.
    let shown: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert!(shown.entries.is_empty() && shown.outcome.is_none());
    assert!(serde_json::to_string(&shown).unwrap().len() < MAX_LINE / 2);
    assert!(shown.bindings.iter().any(|b| b.command == "menu.open" && b.gesture == "auri+n" && b.editable && !b.user));
    assert!(shown.bindings.iter().any(|b| b.command == "modal.cancel" && b.layer.as_deref() == Some("modal") && !b.editable));
}

#[tokio::test]
async fn a_change_to_the_shortcuts_is_tried_without_being_put_in_force_and_kept_on_request() {
    let f = fixture("keymap", None);
    let outcome = |r: &KeymapPreviewResult| r.outcome.clone().map(|o| (o.kind, o.command, o.reason)).unwrap();
    // A free shortcut is added to the list that was sent, not to what is saved.
    let tried: KeymapPreviewResult = f
        .call(
            "keymap.preview",
            serde_json::to_value(KeymapPreview { entries: Some(Vec::new()), edit: Some(add("auri+f6", "settings.open", false)) }).unwrap(),
        )
        .await;
    assert_eq!(outcome(&tried), ("done".into(), None, None));
    assert_eq!(tried.entries, [KeymapChange { gesture: "auri+f6".into(), command: "settings.open".into(), ..Default::default() }]);
    assert!(tried.bindings.iter().any(|b| b.command == "settings.open" && b.gesture == "auri+f6" && b.user));
    let saved: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert!(saved.entries.is_empty(), "nothing was kept");
    // One that another command has is reported, and moved only when that is asked for.
    let taken: KeymapPreviewResult = f
        .call(
            "keymap.preview",
            serde_json::to_value(KeymapPreview { entries: Some(tried.entries.clone()), edit: Some(add("auri+t", "settings.open", false)) }).unwrap(),
        )
        .await;
    assert_eq!(outcome(&taken), ("taken".into(), Some("read.window-title".into()), None));
    assert_eq!(taken.entries, tried.entries);
    let moved: KeymapPreviewResult = f
        .call(
            "keymap.preview",
            serde_json::to_value(KeymapPreview { entries: Some(tried.entries.clone()), edit: Some(add("auri+t", "settings.open", true)) }).unwrap(),
        )
        .await;
    assert_eq!(outcome(&moved), ("done".into(), None, None));
    assert!(!moved.bindings.iter().any(|b| b.command == "read.window-title"));
    // Refusals say why.
    for (gesture, command, why) in [
        ("auri+f6", "settings.open", "same-command"),
        ("k", "settings.open", "needs-auri"),
        ("f6", "modal.accept", "read-only"),
        ("nonsense", "settings.open", "invalid"),
    ] {
        let r: KeymapPreviewResult = f
            .call(
                "keymap.preview",
                serde_json::to_value(KeymapPreview { entries: Some(tried.entries.clone()), edit: Some(add(gesture, command, true)) }).unwrap(),
            )
            .await;
        assert_eq!(outcome(&r), ("refused".into(), None, Some(why.into())), "{gesture} for {command}");
    }
    // Kept: written to the file, and what is saved from now on.
    let kept: KeymapSetResult = f.call("keymap.set", serde_json::to_value(KeymapSet { entries: moved.entries.clone() }).unwrap()).await;
    assert_eq!(kept, KeymapSetResult { applied: true, saved: true, problems: Vec::new() });
    assert!(
        f.keymap().contains("[[bind]]\ngesture = \"auri+t\"\ncommand = \"settings.open\"")
            && f.keymap().contains("[[unbind]]\ngesture = \"auri+t\"\ncommand = \"read.window-title\"")
    );
    let saved: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert_eq!(saved.entries, moved.entries);
    // What was written is what a start reads.
    let (user, problems) = load_user_keymap(&f.dir.join("keymap.toml"), false);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(effective(Layout::Desktop, &user).chords.command(&auri_input::Gesture::parse("auri+t").unwrap()), Some("settings.open"));
    // A list with an entry that cannot be one is refused whole.
    let bad = KeymapSet { entries: vec![KeymapChange { gesture: "k".into(), command: "auri.quit".into(), ..Default::default() }] };
    let refused: KeymapSetResult = f.call("keymap.set", serde_json::to_value(bad).unwrap()).await;
    assert!(!refused.applied && !refused.problems.is_empty());
    // Reset: the file holds no change any more.
    let reset: KeymapSetResult = f.call("keymap.reset", Json::Null).await;
    assert!(reset.applied && reset.saved);
    assert!(!f.keymap().contains("\n[["));
    // Without a keyboard nothing can be asked of it.
    let captured: auri_protocol::KeymapCaptured = f.call("keymap.capture", json!({"timeout_ms": 10})).await;
    assert_eq!(captured.outcome, "unavailable");
}

#[tokio::test]
async fn a_key_of_the_braille_display_is_a_shortcut_for_every_layout_in_force_and_in_the_file() {
    let f = fixture("display-keys", None);
    // Given to a command from the window: for every layout, whatever was asked, and the command it had loses it.
    let add = KeymapEdit::Add { gesture: "br(brltty):lndn".into(), command: "read.time".into(), layout: Some("laptop".into()), reassign: true };
    let r: KeymapPreviewResult = f.call("keymap.preview", serde_json::to_value(KeymapPreview { entries: None, edit: Some(add) }).unwrap()).await;
    assert_eq!(r.outcome.as_ref().map(|o| o.kind.as_str()), Some("done"));
    assert!(r.bindings.iter().any(|b| b.gesture == "br(brltty):lndn" && b.command == "read.time" && b.layout.is_none() && b.user));
    assert!(!r.bindings.iter().any(|b| b.gesture == "br(brltty):lndn" && b.command == "braille.next-line"));
    // Kept: in force for the display at once, and in the file.
    let kept: KeymapSetResult = f.call("keymap.set", serde_json::to_value(KeymapSet { entries: r.entries.clone() }).unwrap()).await;
    assert!(kept.applied && kept.saved, "{kept:?}");
    assert_eq!(f.configure.display_keys.command("lndn").as_deref(), Some("read.time"));
    assert!(f.keymap().contains("gesture = \"br(brltty):lndn\"\ncommand = \"read.time\""), "{}", f.keymap());
    let (user, problems) = load_user_keymap(&f.dir.join("keymap.toml"), false);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(effective(Layout::Desktop, &user).display.contains(&("lndn".to_string(), "read.time".to_string())));
    // In a file, a layout or a group for one is refused.
    std::fs::write(f.dir.join("bad.toml"), "[[bind]]\ngesture = \"br(brltty):home\"\ncommand = \"read.time\"\nlayer = \"letters\"\n").unwrap();
    let (user, problems) = load_user_keymap(&f.dir.join("bad.toml"), true);
    assert!(user.is_empty() && problems.len() == 1 && problems[0].contains("braille display"), "{problems:?}");
}

#[tokio::test]
async fn the_shortcuts_window_takes_away_only_the_changes_it_had() {
    let f = fixture("kept", None);
    let path = f.dir.join("keymap.toml");
    let at_start = "[[bind]]\ngesture = \"auri+f6\"\ncommand = \"read.line\"\n\n[[bind]]\ngesture = \"auri+j\"\ncommand = \"from.a.newer.auri\"\n";
    std::fs::write(&path, at_start).unwrap();
    f.configure.state.lock().await.user = load_user_keymap(&path, false).0;
    // Written by hand while Auri runs.
    std::fs::write(&path, format!("{at_start}\n[[unbind]]\ngesture = \"auri+t\"\ncommand = \"read.window-title\"\n")).unwrap();
    let change = |gesture: &str| KeymapChange { gesture: gesture.into(), command: "read.line".into(), ..Default::default() };
    let set: KeymapSetResult = f.call("keymap.set", serde_json::to_value(KeymapSet { entries: vec![change("auri+f10")] }).unwrap()).await;
    assert!(set.applied && set.saved, "{set:?}");
    let (user, problems) = load_user_keymap(&path, true);
    let gestures: Vec<String> = user.iter().map(|u| u.gesture.to_string()).collect();
    assert_eq!(gestures, ["auri+f10", "auri+t"], "the one taken away is gone; the one written by hand stays");
    assert!(problems.len() == 1 && problems[0].contains("from.a.newer.auri"), "the one this Auri cannot use stays: {problems:?}");
    // A reset takes away every change this Auri knows, and only those.
    let reset: KeymapSetResult = f.call("keymap.reset", Json::Null).await;
    assert!(reset.saved);
    assert!(load_user_keymap(&path, true).0.is_empty() && f.keymap().contains("from.a.newer.auri"), "{}", f.keymap());
}

#[tokio::test]
async fn shortcuts_of_commands_auri_has_no_more_are_left_out_without_a_word_and_leave_the_file() {
    let f = fixture("removed", None);
    let path = f.dir.join("keymap.toml");
    // Flat review's toggle and an earlier cursor gave way to NVDA's review cursor.
    let old = "[[bind]]\ngesture = \"auri+f6\"\ncommand = \"review.toggle\"\n\n[[bind]]\ngesture = \"auri+f10\"\ncommand = \"auri-cursor.start\"\n";
    std::fs::write(&path, old).unwrap();
    let (user, problems) = load_user_keymap(&path, true);
    assert!(user.is_empty() && problems.is_empty(), "{problems:?}");
    let change = KeymapChange { gesture: "auri+f11".into(), command: "read.line".into(), ..Default::default() };
    let set: KeymapSetResult = f.call("keymap.set", serde_json::to_value(KeymapSet { entries: vec![change] }).unwrap()).await;
    assert!(set.applied && set.saved, "{set:?}");
    assert!(!f.keymap().contains("review.toggle") && !f.keymap().contains("auri-cursor"), "{}", f.keymap());
}

#[test]
fn entries_of_the_shortcuts_file_that_cannot_be_used_are_left_out_and_said() {
    let dir = std::env::temp_dir().join(format!("auri-configure-{}-entries", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("keymap.toml");
    let text = "[[bind]]\ngesture = \"auri+f6\"\ncommand = \"read.line\"\n[[bind]]\ngesture = \"auri+j\"\ncommand = \"no.such\"\n[[bind]]\ngesture = \"j\"\ncommand = \"nav.heading.next\"\nlayer = \"letters\"\n[[bind]]\ngesture = \"j\"\ncommand = \"auri.quit\"\nlayer = \"letters\"\n[[bind]]\ngesture = \"f6\"\ncommand = \"modal.accept\"\nlayer = \"modal\"\n[[bind]]\ngesture = \"auri+nokey\"\ncommand = \"read.line\"\n[[unbind]]\ngesture = \"h\"\ncommand = \"nav.heading.next\"\nlayer = \"letters\"\nlayout = \"tablet\"\n";
    std::fs::write(&path, text).unwrap();
    let (user, problems) = load_user_keymap(&path, true);
    assert_eq!(
        user.iter().map(|u| (u.gesture.to_string(), u.command.clone(), u.layer)).collect::<Vec<_>>(),
        [("auri+f6".into(), "read.line".into(), None), ("j".into(), "nav.heading.next".into(), Some(1))]
    );
    assert_eq!(problems.len(), 5, "{problems:?}");
    // Each is named by its place in the file.
    assert!(problems[0].starts_with("bind 2 (auri+j for no.such): "), "{problems:?}");
    assert!(problems[4].starts_with("unbind 1 (h for nav.heading.next): "), "{problems:?}");
    assert!(path.exists(), "looking does not move the file");
    // A file a start would not read is said, not taken for one without problems.
    std::fs::write(&path, b"[[bind]]\ngesture = \"auri+\xff\"\n").unwrap();
    let (user, problems) = load_user_keymap(&path, true);
    assert!(user.is_empty() && problems.len() == 1 && problems[0].contains("not text"), "{problems:?}");
    assert!(path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn auri_keys_that_could_not_be_taken_stay_out_of_the_settings_and_the_file_and_that_is_said() {
    let old = Settings::default();
    let mut changes = vec![("keyboard.auri_keys", Value::List(vec!["capslock".into()])), ("keyboard.echo", Value::Text("words".into()))];
    let mut new = old.with(&changes);
    let told = keep_keys(&old, &mut new, &mut changes, "the Auri keys could not be taken: no key");
    assert_eq!((&new.auri_keys, new.keyboard_enabled, new.echo), (&old.auri_keys, true, auri_config::Echo::Words), "the rest is changed");
    assert_eq!(changes, [("keyboard.echo", Value::Text("words".into()))], "the keys are not saved");
    assert_eq!(
        told,
        [SettingProblem { key: "keyboard.auri_keys".into(), message: "the Auri keys could not be taken: no key; it stays as it was".into() }]
    );
    // Keys switched on that could not be taken stay off.
    let old = old.with(&[("keyboard.enabled", Value::Bool(false))]);
    let mut changes = vec![("keyboard.enabled", Value::Bool(true))];
    let mut new = old.with(&changes);
    let told = keep_keys(&old, &mut new, &mut changes, "no");
    assert!(!new.keyboard_enabled && changes.is_empty() && told.len() == 1 && told[0].key == "keyboard.enabled");
}

/// A German Auri is not read out by an English voice where nothing says which one is to speak.
#[test]
fn without_a_voice_and_a_language_set_the_synthesizer_is_asked_for_auris_own_language() {
    let asked = |set: &[(&'static str, Value)]| speech_settings(&Settings::default().with(set)).language;
    let auri = |code: &str| ("general.language", Value::Text(code.into()));
    assert_eq!(asked(&[auri("de")]).as_deref(), Some("de"));
    assert_eq!((asked(&[auri("pt_BR")]).as_deref(), asked(&[auri("nb_NO")]).as_deref()), (Some("pt-BR"), Some("nb")));
    assert_eq!(asked(&[auri("de"), ("speech.language", Value::Text("fr".into()))]).as_deref(), Some("fr"));
    assert_eq!(asked(&[auri("de"), ("speech.voice", Value::Text("Anna".into()))]), None);
    assert_eq!(asked(&[auri("en")]), None, "English says nothing of the user's language: the speech server is left as it is set up");
}

#[test]
fn settings_that_mean_as_the_server_is_set_up_are_not_sent_to_it() {
    let s = SpeechSettings { stand_ins: Vec::new(), ..speech_settings(&Settings::default()) };
    // Automatic language switching is on by default, as NVDA has it; it is Auri's, not the server's.
    // The server says no punctuation: Auri says the symbols itself, at NVDA's symbol level.
    assert_eq!(s, SpeechSettings { auto_language: true, punctuation: Some("none".into()), ..SpeechSettings::default() });
    let s = speech_settings(&Settings::default().with(&[("speech.volume", Value::Integer(50))]));
    assert_eq!((s.volume, s.rate), (Some(50), None));
}

#[test]
fn keys_that_are_no_command_in_browse_mode_reach_the_page_when_they_are_not_trapped() {
    let letters = auri_input::user::layer_index("letters").unwrap();
    let takes_typing = |s: &Settings| keyboard_setup(s, &[]).bindings.layers[letters].characters;
    assert!(takes_typing(&Settings::default()), "kept from the page by default, as NVDA keeps them");
    let free = Settings::default().with(&[("browse.trap_keys", Value::Bool(false))]);
    assert!(!takes_typing(&free));
    assert_eq!(
        bindings_of(&free, &[]).layers[letters].keymap,
        bindings_of(&Settings::default(), &[]).layers[letters].keymap,
        "the letters stay commands"
    );
}

/// The window of input gestures shows a command by its name: short, and enough to tell it from the others of its category.
#[tokio::test]
async fn the_commands_of_a_category_are_told_apart_by_their_names() {
    for language in ["en", "tr"] {
        let f = fixture(&format!("names-{language}"), Some(&format!("[general]\nlanguage = \"{language}\"\n")));
        let mut named: std::collections::BTreeMap<(String, String), Vec<String>> = Default::default();
        let mut offset = Some(0);
        while let Some(from) = offset {
            let piece: auri_protocol::KeymapDescription = f.call("keymap.describe", json!({"offset": from})).await;
            for c in piece.commands.into_iter().filter(|c| c.listed) {
                assert!((1..=70).contains(&c.name.chars().count()) && !c.name.ends_with('.'), "{language} {}: {:?}", c.id, c.name);
                named.entry((c.category, c.name.to_lowercase())).or_default().push(c.id);
            }
            offset = piece.next;
        }
        if std::env::var_os("SHOW_NAMES").is_some() {
            named.iter().for_each(|((category, name), ids)| println!("{language}|{category}|{name}|{}", ids.join(" ")));
        }
        let alike: Vec<_> = named.iter().filter(|(_, ids)| ids.len() > 1).collect();
        assert!(alike.is_empty(), "{language}: {alike:?}");
    }
}
