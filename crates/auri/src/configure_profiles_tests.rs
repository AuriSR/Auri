//! NVDA's configuration profiles while Auri runs: a trigger switches them
//! and puts their settings in force before the state owner speaks, changes
//! go into the profile edited then, and the files hold what was written.
use super::super::tests::{dir_for, fixture_in, Fixture};
use super::Later;
use auri_control::{Profiles as _, SettingValue};
use auri_protocol::{ConfigDescription, ConfigSetResult};
use serde_json::{json, Value as Json};
use std::time::Duration;

const NORMAL: &str = "[speech]\nrate = 30\n";
const GEDIT: &str = "[speech]\nrate = 60\npitch = 10\n";

/// A configuration whose normal rate is 30, with the profile Gedit (rate
/// 60, pitch 10) that the application gedit triggers.
fn with_gedit(name: &str, safe: bool) -> Fixture {
    let dir = dir_for(name, Some(NORMAL));
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(dir.join("profiles/Gedit.toml"), GEDIT).unwrap();
    std::fs::write(dir.join("profile-triggers.toml"), "schema_version = 1\n[triggers]\n\"app:gedit\" = \"Gedit\"\n").unwrap();
    fixture_in(dir, None, safe)
}

impl Fixture {
    fn profile(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.join("profiles").join(format!("{name}.toml"))).unwrap_or_default()
    }
    async fn value(&self, key: &str) -> Json {
        let d: ConfigDescription = self.call("config.describe", Json::Null).await;
        d.settings.into_iter().find(|s| s.key == key).unwrap().value
    }
    async fn set(&self, values: Json) -> ConfigSetResult {
        self.call("config.set", json!({ "values": values })).await
    }
    fn later(&self) -> Vec<Later> {
        let mut later = self.later.lock().unwrap();
        std::iter::from_fn(|| later.try_recv().ok()).collect()
    }
    fn stack(&self) -> Vec<String> {
        self.configure.profiles.lock().engine.stack().to_vec()
    }
}

#[tokio::test]
async fn an_application_s_profile_is_in_force_for_the_state_owner_and_the_speech_queue_at_once() {
    let f = with_gedit("profiles-app-switch", false);
    // Another application: nothing changes, nothing is told.
    assert_eq!(f.configure.application("Firefox"), None);
    let told = f.configure.application("gedit").expect("gedit's profile changes the settings");
    assert_eq!((told.speech.rate, told.speech.pitch, told.keyboard, told.announce_reset), (Some(60), Some(10), None, false));
    tokio::time::sleep(Duration::from_millis(50)).await;
    let spoken = f.speech.settings();
    assert_eq!(spoken.last().map(|s| (s.rate, s.pitch)), Some((Some(60), Some(10))), "the speech queue was told without waiting for anyone");
    assert_eq!(f.value("speech.rate").await, json!(60), "the settings window sees what is in force");
    // The same application again is no switch.
    assert_eq!(f.configure.application("gedit"), None);
    // Leaving it, the normal configuration is in force again.
    let back = f.configure.application("Firefox").unwrap();
    assert_eq!((back.speech.rate, back.speech.pitch), (Some(30), None));
    assert!(f.core.lock().unwrap().is_empty(), "the state owner takes what the trigger returns; it is not asked anything");
    assert!(f.later().is_empty(), "no key and no synthesizer changed");
    // Nothing was written by a switch.
    assert_eq!((f.file(), f.profile("Gedit")), (NORMAL.to_string(), GEDIT.to_string()));
}

#[tokio::test]
async fn a_switch_that_changes_the_keys_or_the_synthesizer_leaves_that_to_follow() {
    let dir = dir_for("profiles-later", Some(NORMAL));
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(dir.join("profiles/Reading.toml"), "[keyboard]\nlayout = \"laptop\"\n[speech]\nmodule = \"espeak-ng\"\n").unwrap();
    std::fs::write(dir.join("profile-triggers.toml"), "[triggers]\nsayAll = \"Reading\"\n").unwrap();
    let f = fixture_in(dir, None, false);
    let told = f.configure.say_all(true).unwrap();
    assert_eq!(told.speech.output_module.as_deref(), Some("espeak-ng"));
    assert_eq!(f.later(), [Later::Keyboard, Later::Voices]);
    assert!(f.configure.say_all(false).is_some());
    assert_eq!(f.later(), [Later::Keyboard, Later::Voices]);
}

#[tokio::test]
async fn a_change_while_a_profile_is_active_goes_into_that_profile_and_a_base_only_one_into_the_normal_configuration() {
    let f = with_gedit("profiles-into", false);
    f.configure.application("gedit");
    let done = f.set(json!({"speech.rate": 70, "general.language": "tr"})).await;
    assert_eq!(done, ConfigSetResult { applied: true, saved: true, problems: Vec::new() });
    assert_eq!(f.profile("Gedit"), "schema_version = 1\n[speech]\nrate = 70\npitch = 10\n");
    assert_eq!(f.file(), "schema_version = 1\n[speech]\nrate = 30\n\n[general]\nlanguage = \"tr\"\n", "the language is the whole of Auri's");
    let core = f.core.lock().unwrap().last().cloned().unwrap();
    assert_eq!((core.speech.rate, core.language.as_str()), (Some(70), "tr"));
    // Back in the normal configuration, its own values are in force.
    f.configure.application("Firefox");
    assert_eq!((f.value("speech.rate").await, f.value("speech.pitch").await), (json!(30), json!(0)));
    // A value equal to the default is kept in a profile: it undoes what is below it.
    f.configure.application("gedit");
    let _: ConfigSetResult = f.set(json!({"speech.pitch": 0})).await;
    assert_eq!(f.profile("Gedit"), "schema_version = 1\n[speech]\nrate = 70\npitch = 0\n");
}

#[tokio::test]
async fn a_value_that_is_in_force_already_is_written_nowhere() {
    let f = with_gedit("profiles-unchanged", false);
    let done = f.set(json!({"speech.rate": 30})).await;
    assert!(done.applied && done.saved, "{done:?}");
    assert_eq!(f.file(), NORMAL, "the file was not touched");
    f.configure.application("gedit");
    let _: ConfigSetResult = f.set(json!({"speech.pitch": 10, "speech.rate": 30})).await;
    assert_eq!(f.profile("Gedit"), "schema_version = 1\n[speech]\nrate = 30\npitch = 10\n", "only what changed is written");
    assert_eq!(f.file(), NORMAL);
}

#[tokio::test]
async fn a_setting_a_command_changed_goes_into_the_profile_edited_then() {
    let f = with_gedit("profiles-remember", false);
    f.configure.application("gedit");
    f.configure.remember("browse.screen_layout", SettingValue::Bool(false)).await;
    assert_eq!(f.profile("Gedit"), "schema_version = 1\n[speech]\nrate = 60\npitch = 10\n\n[browse]\nscreen_layout = false\n");
    assert_eq!(f.file(), NORMAL);
    assert!(f.core.lock().unwrap().is_empty(), "the state owner made the change: it is not told it again");
    // The change is made when the command makes it: a switch before the file is written does not take it elsewhere.
    let write = f.configure.profiles.remember("speech.rate", SettingValue::Integer(80)).unwrap();
    f.configure.application("Firefox");
    f.configure.write(&f.dir.join("config.toml"), write).await.unwrap();
    assert!(f.profile("Gedit").contains("rate = 80") && f.file() == NORMAL, "{}", f.profile("Gedit"));
    assert_eq!(f.value("browse.screen_layout").await, json!(true), "out of gedit");
}

#[tokio::test]
async fn what_was_written_into_a_profile_by_hand_while_auri_ran_stays_when_a_change_is_written() {
    let f = with_gedit("profiles-by-hand", false);
    f.configure.application("gedit");
    // By hand, while Auri holds the profile as it read it (rate 60).
    std::fs::write(f.dir.join("profiles/Gedit.toml"), "[speech]\nrate = 90 # mine\npitch = 10\n").unwrap();
    f.configure.remember("speech.pitch", SettingValue::Integer(20)).await;
    assert_eq!(f.profile("Gedit"), "schema_version = 1\n[speech]\nrate = 90 # mine\npitch = 20\n", "only the pitch was written");
    // The same from the settings window.
    let done = f.set(json!({"speech.volume": 80})).await;
    assert!(done.applied && done.saved, "{done:?}");
    assert_eq!(f.profile("Gedit"), "schema_version = 1\n[speech]\nrate = 90 # mine\npitch = 20\nvolume = 80\n");
}

#[tokio::test]
async fn a_reset_deactivates_every_profile_and_leaves_their_files() {
    let f = with_gedit("profiles-reset", false);
    f.configure.application("gedit");
    assert!(f.configure.switch(|engine| engine.activate(Some("Gedit")).unwrap_or(false)).await);
    assert_eq!(f.stack(), ["Gedit", "Gedit"], "triggered, and manually activated");
    let done: ConfigSetResult = f.call("config.reset", Json::Null).await;
    assert!(done.applied && done.saved);
    assert!(f.stack().is_empty());
    assert_eq!((f.file(), f.profile("Gedit")), ("schema_version = 1\n".to_string(), GEDIT.to_string()));
    let core = f.core.lock().unwrap().last().cloned().unwrap();
    assert!(core.announce_reset && core.speech.rate.is_none());
    // The trigger enters again at the next switch to the application.
    f.configure.application("Firefox");
    assert_eq!(f.configure.application("gedit").unwrap().speech.rate, Some(60));
}

#[tokio::test]
async fn a_switch_from_the_profiles_window_tells_the_state_owner_and_one_it_missed_is_told_again() {
    let f = with_gedit("profiles-switch", false);
    assert!(f.configure.switch(|engine| engine.activate(Some("Gedit")).unwrap_or(false)).await);
    assert_eq!(f.core.lock().unwrap().last().unwrap().speech.rate, Some(60));
    // Nothing changed: nothing is told.
    let told = f.core.lock().unwrap().len();
    assert!(f.configure.switch(|_| false).await);
    assert_eq!(f.core.lock().unwrap().len(), told);
    // A trigger switched after the state owner was told the settings of a change: it is told what is in force now.
    let seen = f.configure.profiles.lock().engine.generation();
    f.configure.say_all(true);
    assert!(f.configure.converge(seen).await);
    assert_eq!(f.core.lock().unwrap().len(), told, "no trigger here changed the settings");
    assert!(f.configure.switch(|engine| engine.activate(None).unwrap_or(false)).await);
    let seen = f.configure.profiles.lock().engine.generation();
    f.configure.application("gedit");
    assert!(f.configure.converge(seen).await);
    assert_eq!(f.core.lock().unwrap().last().unwrap().speech.rate, Some(60));
}

#[tokio::test]
async fn the_command_line_stays_over_a_switch_until_the_user_changes_that_setting() {
    let f = with_gedit("profiles-line", false);
    f.configure.profiles.lock().line.speech_rate = Some(20);
    assert_eq!(f.configure.application("gedit").unwrap().speech.rate, Some(20), "the pitch is gedit's, the rate the command line's");
    let _: ConfigSetResult = f.set(json!({"speech.rate": 45})).await;
    assert_eq!(f.value("speech.rate").await, json!(45));
    assert!(f.profile("Gedit").contains("rate = 45"));
    f.configure.application("Firefox");
    assert_eq!(f.value("speech.rate").await, json!(30), "the normal configuration's own rate");
}

#[tokio::test]
async fn in_safe_mode_there_are_no_profiles_and_nothing_is_written() {
    let f = with_gedit("profiles-safe", true);
    assert_eq!(f.configure.application("gedit"), None);
    let done = f.set(json!({"speech.rate": 70})).await;
    assert!(done.applied && !done.saved);
    assert_eq!(f.value("speech.rate").await, json!(70), "in force all the same");
    f.configure.remember("browse.screen_layout", SettingValue::Bool(false)).await;
    assert_eq!((f.file(), f.profile("Gedit")), (NORMAL.to_string(), GEDIT.to_string()));
    assert!(!f.dir.join("keymap.toml").exists());
}
