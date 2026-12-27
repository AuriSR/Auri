//! The methods of the windows of the configuration profiles, and the
//! commands of the profiles, against the files of a directory of their own:
//! what NVDA's dialogs do, on Auri's side.
use super::super::tests::{dir_for, fixture_in, Fixture};
use auri_control::{Configurator as _, ProfileAnswer, ProfileCommand, ProfileNews, Profiles as _};
use auri_protocol::{
    ConfigDescription, KeymapDescription, KeymapPreviewResult, KeymapSetResult, ProfileOutcome, ProfileProblem, ProfilesDescription,
};
use serde_json::{json, Value as Json};
use std::path::PathBuf;

const NORMAL: &str = "[speech]\nrate = 30\n";
const GEDIT: &str = "[speech]\nrate = 60\n";
/// A shortcut no command has.
const KEY: &str = "auri+control+shift+9";

/// The profiles Gedit (rate 60, triggered by the application gedit, with
/// the user's shortcut for its command) and Work (empty).
fn with_profiles(name: &str, safe: bool) -> Fixture {
    let dir = dir_for(&format!("profile-methods-{name}"), Some(NORMAL));
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(dir.join("profiles/Gedit.toml"), GEDIT).unwrap();
    std::fs::write(dir.join("profiles/Work.toml"), "").unwrap();
    std::fs::write(dir.join("profile-triggers.toml"), "schema_version = 1\n[triggers]\n\"app:gedit\" = \"Gedit\"\n").unwrap();
    fixture_in(dir, None, safe)
}

fn outcome(name: Option<&str>, problem: Option<ProfileProblem>) -> ProfileOutcome {
    ProfileOutcome { name: name.map(str::to_string), problem }
}

impl Fixture {
    fn config(&self) -> PathBuf {
        self.dir.join("config.toml")
    }
    fn exists(&self, name: &str) -> bool {
        self.dir.join("profiles").join(format!("{name}.toml")).exists()
    }
    fn triggers(&self) -> Vec<(String, String)> {
        auri_config::load_triggers(&self.config()).triggers
    }
    fn shortcuts(&self) -> String {
        std::fs::read_to_string(self.dir.join("keymap.toml")).unwrap_or_default()
    }
    fn active(&self) -> Vec<String> {
        self.configure.profiles.lock().engine.stack().to_vec()
    }
    async fn describe(&self) -> ProfilesDescription {
        self.call("profiles.describe", Json::Null).await
    }
    /// The state owner's rate last told; `None`: nothing was told.
    fn told_rate(&self) -> Option<Option<i8>> {
        self.core.lock().unwrap().last().map(|s| s.speech.rate)
    }
    /// Gives the command of `profile` the user's shortcut [`KEY`].
    async fn give_key(&self, profile: &str) {
        let set: KeymapSetResult = self.call("keymap.set", json!({"entries": [{"gesture": KEY, "command": format!("profile:{profile}")}]})).await;
        assert!(set.applied && set.saved, "{set:?}");
    }
}

#[tokio::test]
async fn the_dialog_is_told_the_profiles_their_states_the_triggers_and_the_application() {
    let f = with_profiles("describe", false);
    let d = f.describe().await;
    assert_eq!(d.profiles.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Gedit", "Work"]);
    assert!(d.normal_editing && d.editing.is_none() && !d.triggers_disabled && d.writable && d.application.is_none());
    assert_eq!(serde_json::to_value(&d.triggers).unwrap(), json!([{"spec": "app:gedit", "profile": "Gedit"}]));
    f.configure.application("gedit");
    f.configure.application("auri-ui");
    let d = f.describe().await;
    let gedit = &d.profiles[0];
    assert!(gedit.editing && gedit.triggered && !gedit.manual, "{gedit:?}");
    assert_eq!(
        (d.editing.as_deref(), d.normal_editing, d.application.as_deref()),
        (Some("Gedit"), false, Some("gedit")),
        "the application before Auri's window"
    );
    // The settings window names the profile it edits, and the categories that are the whole of Auri's.
    let c: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert_eq!(
        (c.profile.as_deref(), c.base_only_categories),
        (Some("Gedit"), vec!["general".to_string(), "remote".to_string(), "agent".to_string()])
    );
}

#[tokio::test]
async fn a_new_profile_is_an_empty_file_and_its_trigger_takes_the_place_of_another_profile_s() {
    let f = with_profiles("create", false);
    let made: ProfileOutcome = f.call("profiles.create", json!({"name": "Notes"})).await;
    assert_eq!(made, outcome(Some("Notes"), None));
    assert_eq!(std::fs::read_to_string(f.dir.join("profiles/Notes.toml")).unwrap(), "");
    assert_eq!(f.triggers(), [("app:gedit".to_string(), "Gedit".to_string())], "no trigger: manual activation");
    // Say all, with what no file name can hold replaced (NVDA's filterFileName).
    let made: ProfileOutcome = f.call("profiles.create", json!({"name": "Say all: <slow>", "trigger": "sayAll"})).await;
    assert_eq!(made, outcome(Some("Say all_ _slow_"), None));
    assert!(f.exists("Say all_ _slow_"));
    // The application's trigger had a profile: it has the new one now, and triggers are enabled again.
    f.configure.switch(|engine| engine.disable_triggers()).await;
    let made: ProfileOutcome = f.call("profiles.create", json!({"name": "Editor", "trigger": "app:gedit"})).await;
    assert_eq!(made, outcome(Some("Editor"), None));
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(f.triggers(), [pair("app:gedit", "Editor"), pair("sayAll", "Say all_ _slow_")]);
    assert!(!f.describe().await.triggers_disabled);
    assert!(f.active().is_empty(), "the profile is entered when the focus comes to the application");
    assert_eq!(f.configure.application("gedit").and_then(|s| s.speech.rate), None, "Editor is empty: the normal rate stays");
    assert_eq!(f.active(), ["Editor"]);
}

#[tokio::test]
async fn a_name_that_is_empty_or_taken_or_a_trigger_that_is_none_makes_no_profile() {
    let f = with_profiles("create-refused", false);
    let empty: ProfileOutcome = f.call("profiles.create", json!({"name": ""})).await;
    assert_eq!(empty, outcome(None, Some(ProfileProblem::EmptyName)));
    let taken: ProfileOutcome = f.call("profiles.create", json!({"name": "Gedit", "trigger": "sayAll"})).await;
    assert_eq!(taken, outcome(None, Some(ProfileProblem::Exists)));
    assert_eq!(f.triggers().len(), 1, "the trigger was not mapped");
    let long: ProfileOutcome = f.call("profiles.create", json!({"name": "x".repeat(300)})).await;
    assert_eq!(long, outcome(None, Some(ProfileProblem::CannotCreate)));
    let bad = f.configure.call("profiles.create", json!({"name": "Bad", "trigger": "app:a\nb"})).await;
    assert!(bad.is_err() && !f.exists("Bad"));
    assert_eq!(f.describe().await.profiles.len(), 2);
}

#[tokio::test]
async fn a_renamed_profile_keeps_its_place_its_triggers_its_shortcuts_and_what_a_command_changed_in_it() {
    let f = with_profiles("rename", false);
    f.give_key("Gedit").await;
    f.configure.application("gedit");
    // A command changes the rate in the edited profile; it is written after the rename, not before.
    let _ = f.configure.profiles.remember("speech.rate", auri_control::SettingValue::Integer(80));
    let renamed: ProfileOutcome = f.call("profiles.rename", json!({"name": "Gedit", "new_name": "Text editor"})).await;
    assert_eq!(renamed, outcome(Some("Text editor"), None));
    assert!(!f.exists("Gedit") && f.exists("Text editor"));
    assert!(std::fs::read_to_string(f.dir.join("profiles/Text editor.toml")).unwrap().contains("rate = 80"));
    assert_eq!(f.triggers(), [("app:gedit".to_string(), "Text editor".to_string())]);
    assert_eq!(f.active(), ["Text editor"], "still active, under its new name");
    assert!(f.shortcuts().contains("profile:Text editor") && !f.shortcuts().contains("profile:Gedit"), "{}", f.shortcuts());
    assert_eq!(f.configure.state.lock().await.user[0].command, "profile:Text editor");
    // The same name is nothing; another profile's is taken; an empty one is no name.
    let same: ProfileOutcome = f.call("profiles.rename", json!({"name": "Work", "new_name": "Work"})).await;
    assert_eq!(same, outcome(Some("Work"), None));
    let taken: ProfileOutcome = f.call("profiles.rename", json!({"name": "Work", "new_name": "Text editor"})).await;
    assert_eq!(taken, outcome(None, Some(ProfileProblem::Exists)));
    let empty: ProfileOutcome = f.call("profiles.rename", json!({"name": "Work", "new_name": ""})).await;
    assert_eq!(empty, outcome(None, Some(ProfileProblem::EmptyName)));
    let gone: ProfileOutcome = f.call("profiles.rename", json!({"name": "Nothing", "new_name": "Else"})).await;
    assert_eq!(gone, outcome(None, Some(ProfileProblem::CannotRename)));
    assert!(f.exists("Work"));
}

#[tokio::test]
async fn a_deleted_profile_leaves_the_active_ones_its_triggers_and_its_shortcuts() {
    let f = with_profiles("delete", false);
    f.give_key("Gedit").await;
    f.configure.application("gedit");
    assert!(f.configure.switch(|engine| engine.activate(Some("Gedit")).unwrap_or(false)).await);
    assert_eq!(f.active(), ["Gedit", "Gedit"]);
    f.core.lock().unwrap().clear();
    let deleted: ProfileOutcome = f.call("profiles.delete", json!({"name": "Gedit"})).await;
    assert_eq!(deleted, outcome(Some("Gedit"), None));
    assert!(!f.exists("Gedit") && f.triggers().is_empty() && f.active().is_empty());
    assert_eq!(f.told_rate(), Some(Some(30)), "the state owner works by the normal configuration again");
    assert!(!f.shortcuts().contains("profile:Gedit") && f.configure.state.lock().await.user.is_empty(), "{}", f.shortcuts());
    // The trigger's exit does nothing now.
    assert_eq!(f.configure.application("Firefox"), None);
    // A profile Auri does not know is refused.
    let again: ProfileOutcome = f.call("profiles.delete", json!({"name": "Gedit"})).await;
    assert_eq!(again, outcome(None, Some(ProfileProblem::CannotDelete)));
}

#[tokio::test]
async fn the_dialog_lists_the_profiles_folder_as_it_is_now() {
    let f = with_profiles("relist", false);
    f.configure.application("gedit");
    assert_eq!(f.active(), ["Gedit"]);
    // Put there and taken away by hand while Auri runs: one readable, one not, and the active one gone.
    std::fs::write(f.dir.join("profiles/Copied.toml"), "[speech]\nrate = 70\n").unwrap();
    std::fs::write(f.dir.join("profiles/Broken.toml"), "rate = [").unwrap();
    std::fs::remove_file(f.dir.join("profiles/Gedit.toml")).unwrap();
    f.core.lock().unwrap().clear();
    let d = f.describe().await;
    assert_eq!(d.profiles.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Broken", "Copied", "Work"]);
    assert!(f.active().is_empty(), "the profile whose file went leaves the profiles active");
    assert_eq!(f.told_rate(), Some(Some(30)), "and the state owner works by the normal configuration again");
    assert_eq!(f.triggers(), [("app:gedit".to_string(), "Gedit".to_string())], "its trigger stays, as the file has it");
    let copied: ProfileOutcome = f.call("profiles.activate", json!({"name": "Copied"})).await;
    assert_eq!((copied, f.told_rate()), (outcome(None, None), Some(Some(70))), "what came is read");
    let broken: ProfileOutcome = f.call("profiles.activate", json!({"name": "Broken"})).await;
    assert_eq!(broken, outcome(None, Some(ProfileProblem::CannotActivate)), "listed, never active");
    // A name taken by a file that came is said to be taken.
    let taken: ProfileOutcome = f.call("profiles.create", json!({"name": "Copied"})).await;
    assert_eq!(taken, outcome(None, Some(ProfileProblem::Exists)));
}

#[tokio::test]
async fn a_profile_whose_file_went_can_be_deleted() {
    let f = with_profiles("delete-gone", false);
    let _ = f.describe().await;
    // Gone after the dialog listed it: the dialog's Delete still takes it away.
    std::fs::remove_file(f.dir.join("profiles/Work.toml")).unwrap();
    let deleted: ProfileOutcome = f.call("profiles.delete", json!({"name": "Work"})).await;
    assert_eq!(deleted, outcome(Some("Work"), None));
    assert_eq!(f.describe().await.profiles.len(), 1);
}

#[tokio::test]
async fn a_rename_or_a_delete_whose_files_could_not_be_written_says_so() {
    let f = with_profiles("not-saved", false);
    f.give_key("Gedit").await;
    // The shortcuts file cannot be understood any more: it is not written over.
    std::fs::write(f.dir.join("keymap.toml"), "bind = [").unwrap();
    let renamed: ProfileOutcome = f.call("profiles.rename", json!({"name": "Gedit", "new_name": "Editor"})).await;
    assert_eq!(renamed, outcome(Some("Editor"), Some(ProfileProblem::CannotRename)), "renamed, and its shortcut is not in the file");
    let deleted: ProfileOutcome = f.call("profiles.delete", json!({"name": "Editor"})).await;
    assert_eq!(deleted, outcome(Some("Editor"), Some(ProfileProblem::CannotDelete)), "deleted, and its shortcut is still in the file");
    // The profile's file cannot be understood any more: it is not written under its new name either.
    std::fs::write(f.dir.join("profiles/Work.toml"), "rate = [").unwrap();
    let renamed: ProfileOutcome = f.call("profiles.rename", json!({"name": "Work", "new_name": "Office"})).await;
    assert_eq!(renamed, outcome(Some("Office"), Some(ProfileProblem::CannotRename)));
    assert_eq!(std::fs::read_to_string(f.dir.join("profiles/Office.toml")).unwrap(), "rate = [", "moved, never written over");
}

#[tokio::test]
async fn manual_activation_puts_the_profile_in_force_and_deactivation_takes_it_away() {
    let f = with_profiles("activate", false);
    let on: ProfileOutcome = f.call("profiles.activate", json!({"name": "Gedit"})).await;
    assert_eq!((on, f.active(), f.told_rate()), (outcome(None, None), vec!["Gedit".to_string()], Some(Some(60))));
    assert!(f.describe().await.profiles[0].manual);
    // Another one takes its place.
    let _: ProfileOutcome = f.call("profiles.activate", json!({"name": "Work"})).await;
    assert_eq!((f.active(), f.told_rate()), (vec!["Work".to_string()], Some(Some(30))));
    let off: ProfileOutcome = f.call("profiles.activate", json!({})).await;
    assert_eq!((off, f.active()), (outcome(None, None), Vec::<String>::new()));
    let none: ProfileOutcome = f.call("profiles.activate", json!({"name": "Nothing"})).await;
    assert_eq!(none, outcome(None, Some(ProfileProblem::CannotActivate)));
}

#[tokio::test]
async fn the_triggers_dialog_maps_and_unmaps_triggers_and_names_only_profiles_there_are() {
    let f = with_profiles("set-triggers", false);
    let set: ProfileOutcome = f
        .call(
            "profiles.set-triggers",
            json!({"triggers": [{"spec": "app:gedit"}, {"spec": "sayAll", "profile": "Work"}, {"spec": "app:pluma", "profile": "Gedit"}]}),
        )
        .await;
    assert_eq!(set, outcome(None, None));
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(f.triggers(), [pair("sayAll", "Work"), pair("app:pluma", "Gedit")]);
    let refused = f.configure.call("profiles.set-triggers", json!({"triggers": [{"spec": "sayAll", "profile": "Nothing"}]})).await;
    assert!(refused.is_err());
    assert_eq!(f.triggers(), [pair("sayAll", "Work"), pair("app:pluma", "Gedit")], "nothing was changed");
}

#[tokio::test]
async fn disabled_triggers_take_every_triggered_profile_away_until_they_are_enabled() {
    let f = with_profiles("disable", false);
    f.configure.application("gedit");
    let _: ProfileOutcome = f.call("profiles.activate", json!({"name": "Work"})).await;
    let _: ProfileOutcome = f.call("profiles.disable-triggers", json!({"disabled": true})).await;
    assert_eq!(f.active(), ["Work"], "the manual profile stays");
    assert_eq!(f.told_rate(), Some(Some(30)));
    assert!(f.describe().await.triggers_disabled);
    f.configure.application("Firefox");
    assert_eq!(f.configure.application("gedit"), None, "no trigger enters");
    let _: ProfileOutcome = f.call("profiles.disable-triggers", json!({"disabled": false})).await;
    assert_eq!(f.active(), ["Work"], "enabled from the next switch on");
    f.configure.application("Firefox");
    assert!(f.configure.application("gedit").is_some());
}

#[tokio::test]
async fn the_settings_window_has_the_state_owner_say_which_profile_it_edits() {
    let f = with_profiles("say-editing", false);
    let _: ProfileOutcome = f.call("profiles.say-editing", json!({"profile": "Gedit"})).await;
    let _: ProfileOutcome = f.call("profiles.say-editing", json!({})).await;
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    assert_eq!(*f.asked.lock().unwrap(), ["SayProfile(Editing(Some(\"Gedit\")))", "SayProfile(Editing(None))"]);
}

#[tokio::test]
async fn in_safe_mode_the_profiles_can_be_described_and_nothing_is_written() {
    let f = with_profiles("safe", true);
    let d = f.describe().await;
    assert!(!d.writable && d.profiles.is_empty() && d.triggers.is_empty());
    let made: ProfileOutcome = f.call("profiles.create", json!({"name": "Notes"})).await;
    assert_eq!(made, outcome(None, Some(ProfileProblem::CannotCreate)));
    let renamed: ProfileOutcome = f.call("profiles.rename", json!({"name": "Gedit", "new_name": "Other"})).await;
    assert_eq!(renamed, outcome(None, Some(ProfileProblem::CannotRename)));
    let deleted: ProfileOutcome = f.call("profiles.delete", json!({"name": "Gedit"})).await;
    assert_eq!(deleted, outcome(None, Some(ProfileProblem::CannotDelete)));
    let set: ProfileOutcome = f.call("profiles.set-triggers", json!({"triggers": [{"spec": "sayAll", "profile": "Gedit"}]})).await;
    assert_eq!(set, outcome(None, Some(ProfileProblem::CannotSaveTriggers)));
    assert!(f.exists("Gedit") && !f.exists("Notes") && !f.exists("Other"));
    assert_eq!(f.triggers(), [("app:gedit".to_string(), "Gedit".to_string())]);
}

#[tokio::test]
async fn the_commands_of_the_profiles_switch_at_once_as_nvda_s_scripts_do() {
    let f = with_profiles("commands", false);
    let toggled = |news: ProfileNews, rate: Option<Option<i8>>| (news, rate);
    let run = |command: ProfileCommand| {
        let ProfileAnswer { news, settings } = f.configure.command(command);
        toggled(news, settings.map(|s| s.speech.rate))
    };
    assert_eq!(run(ProfileCommand::Toggle("Gedit".into())), (ProfileNews::Activated("Gedit".into()), Some(Some(60))));
    assert_eq!(run(ProfileCommand::Report), (ProfileNews::Active(Some("Gedit".into())), None));
    assert_eq!(run(ProfileCommand::Toggle("Gedit".into())), (ProfileNews::Deactivated("Gedit".into()), Some(Some(30))));
    assert_eq!(run(ProfileCommand::Report), (ProfileNews::Active(None), None));
    // NVDA's quirk: a profile on top only by its trigger is said to be deactivated, and stays.
    f.configure.application("gedit");
    assert_eq!(run(ProfileCommand::Toggle("Gedit".into())), (ProfileNews::Deactivated("Gedit".into()), None));
    assert_eq!(f.active(), ["Gedit"]);
    // The triggers off; on again, the application's trigger is entered again.
    assert_eq!(run(ProfileCommand::ToggleTriggers), (ProfileNews::TriggersDisabled, Some(Some(30))));
    assert_eq!(run(ProfileCommand::ToggleTriggers), (ProfileNews::TriggersEnabled, Some(Some(60))));
    assert_eq!(f.active(), ["Gedit"]);
    // While an Auri window has the focus the active profile cannot be changed.
    f.configure.application("auri-ui");
    assert_eq!(run(ProfileCommand::Toggle("Work".into())), (ProfileNews::Suspended, None));
    f.configure.application("gedit");
    assert_eq!(run(ProfileCommand::Toggle("Gone".into())), (ProfileNews::Missing, None));
    assert!(f.core.lock().unwrap().is_empty(), "the state owner takes what it is given back: it is not asked");
}

#[tokio::test]
async fn the_window_of_input_gestures_lists_a_command_for_each_profile_that_takes_a_shortcut() {
    let f = with_profiles("gestures", false);
    let mut all = Vec::new();
    let mut offset = 0;
    loop {
        let piece: KeymapDescription = f.call("keymap.describe", json!({"offset": offset})).await;
        assert!(piece.categories.iter().any(|c| c.id == "configuration-profiles" && c.label == "Configuration profiles"));
        all.extend(piece.commands);
        match piece.next {
            Some(next) => offset = next,
            None => break,
        }
    }
    assert_eq!(all.len(), auri_core::COMMANDS.len() + 2);
    let work = all.iter().find(|c| c.id == "profile:Work").expect("Work's command is listed");
    assert_eq!(
        (work.category.as_str(), work.description.as_str()),
        ("configuration-profiles", "Activates or deactivates the Work configuration profile")
    );
    assert!(work.listed && work.name == work.description);
    let open = all.iter().find(|c| c.id == "profiles.open").unwrap();
    assert_eq!((open.category.as_str(), open.description.as_str()), ("configuration-profiles", "Shows the Auri Configuration Profiles dialog"));
    assert!(open.listed);
    // Its key is NVDA's, NVDA+Control+P, and can be changed.
    let shown: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert!(shown.bindings.iter().any(|b| b.command == "profiles.open" && b.gesture == "auri+control+p" && b.editable && !b.user));
    // A shortcut for a profile there is; none for one that is not.
    let add = |command: &str| json!({"edit": {"op": "add", "gesture": KEY, "command": command}});
    let given: KeymapPreviewResult = f.call("keymap.preview", add("profile:Work")).await;
    assert_eq!(given.outcome.unwrap().kind, "done");
    assert!(given.bindings.iter().any(|b| b.command == "profile:Work" && b.gesture == KEY && b.user));
    let refused: KeymapPreviewResult = f.call("keymap.preview", add("profile:Nothing")).await;
    assert_eq!(refused.outcome.unwrap().reason.as_deref(), Some("invalid"));
    // Saved, it is read back at the next start.
    f.give_key("Work").await;
    let (user, problems) = super::super::load_user_keymap(&f.dir.join("keymap.toml"), true);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(user.iter().map(|u| u.command.as_str()).collect::<Vec<_>>(), ["profile:Work"]);
}
