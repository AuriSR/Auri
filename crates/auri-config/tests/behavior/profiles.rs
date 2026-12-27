//! NVDA's configuration profiles in memory: the order of the stack, what
//! is read from it and written into it, triggers, suspension, and what
//! renaming, deleting and resetting do to what is active.
use auri_config::{base_only_sections, is_base_only, specs, Edit, Overlay, ProfileError, Profiles, Settings, Toggled, Value, INTERFACE, SAY_ALL};

fn int(i: i64) -> Value {
    Value::Integer(i)
}

fn overlay(pairs: &[(&'static str, Value)]) -> Overlay {
    pairs.iter().cloned().collect()
}

/// The normal configuration speaks at rate 10. Gedit holds rate 20 and
/// pitch 5, "Say all" rate 30, Work rate 40 and volume 60. Gedit is the
/// profile of the application gedit, "Say all" that of say all.
fn engine() -> Profiles {
    let mut p = Profiles::new(Settings::default().with(&[("speech.rate", int(10))]));
    p.insert("Gedit", Some(overlay(&[("speech.rate", int(20)), ("speech.pitch", int(5))])));
    p.insert("Say all", Some(overlay(&[("speech.rate", int(30))])));
    p.insert("Work", Some(overlay(&[("speech.rate", int(40)), ("speech.volume", int(60))])));
    p.set_trigger("app:gedit", Some("Gedit"));
    p.set_trigger(SAY_ALL, Some("Say all"));
    p
}

fn stack(p: &Profiles) -> Vec<&str> {
    p.stack().iter().map(String::as_str).collect()
}

/// Rate, pitch and volume in force.
fn voice(p: &Profiles) -> (i8, i8, i8) {
    let s = p.effective();
    (s.speech_rate, s.speech_pitch, s.speech_volume)
}

/// Each profile with its states: editing, manual, triggered.
fn states(p: &Profiles) -> Vec<(String, bool, bool, bool)> {
    p.describe().profiles.into_iter().map(|s| (s.name, s.editing, s.manual, s.triggered)).collect()
}

fn state(p: &Profiles, name: &str) -> (bool, bool, bool) {
    let s = p.describe().profiles.into_iter().find(|s| s.name == name).unwrap();
    (s.editing, s.manual, s.triggered)
}

#[test]
fn a_setting_comes_from_the_highest_profile_that_holds_it() {
    let mut p = engine();
    assert_eq!((stack(&p), p.editing(), voice(&p)), (vec![], None, (10, 0, 100)));
    assert!(p.application("gedit"));
    assert_eq!((stack(&p), voice(&p)), (vec!["Gedit"], (20, 5, 100)));
    // Triggers stack in the order they entered: say all in gedit.
    assert!(p.say_all(true));
    assert_eq!(stack(&p), ["Gedit", "Say all"]);
    // Say all's rate, Gedit's pitch, the normal configuration's volume.
    assert_eq!(voice(&p), (30, 5, 100));
    assert_eq!(p.editing(), Some("Say all"));
    assert!(p.say_all(false));
    assert_eq!((stack(&p), p.editing()), (vec!["Gedit"], Some("Gedit")));
    assert!(p.application("firefox"));
    assert_eq!((stack(&p), voice(&p)), (vec![], (10, 0, 100)));
}

#[test]
fn a_profile_activated_by_hand_stays_on_top_and_a_trigger_enters_below_it() {
    let mut p = engine();
    assert!(p.activate(Some("Work")).unwrap());
    assert!(p.application("gedit"));
    assert_eq!(stack(&p), ["Gedit", "Work"]);
    // Work's keys win, Gedit's show through, and changes go into Work.
    assert_eq!((voice(&p), p.editing()), ((40, 5, 60), Some("Work")));
    p.say_all(true);
    assert_eq!(stack(&p), ["Gedit", "Say all", "Work"]);
    // Another one activated by hand takes the place of the first.
    assert!(p.activate(Some("Gedit")).unwrap());
    assert_eq!(stack(&p), ["Gedit", "Say all", "Gedit"]);
    assert_eq!(states(&p), [("Gedit".into(), true, true, true), ("Say all".into(), false, false, true), ("Work".into(), false, false, false)]);
    // Deactivating leaves the most recently triggered one on top.
    assert!(p.activate(None).unwrap());
    assert_eq!((stack(&p), p.editing()), (vec!["Gedit", "Say all"], Some("Say all")));
    // With none activated by hand, deactivating takes nothing away.
    assert!(!p.activate(None).unwrap());
    assert_eq!(stack(&p), ["Gedit", "Say all"]);
    assert!(matches!(p.activate(Some("Nothing")), Err(ProfileError::Missing)));
}

#[test]
fn a_profile_triggered_and_activated_is_there_twice_and_an_exit_takes_the_lower_copy() {
    let mut p = engine();
    p.application("gedit");
    p.activate(Some("Gedit")).unwrap();
    assert_eq!(stack(&p), ["Gedit", "Gedit"]);
    p.application("firefox");
    assert_eq!(stack(&p), ["Gedit"]);
    assert_eq!(state(&p, "Gedit"), (true, true, false));
    // The profile of say all, activated by hand to edit it, as NVDA's guide says.
    let mut p = engine();
    p.activate(Some("Say all")).unwrap();
    p.say_all(true);
    assert_eq!(stack(&p), ["Say all", "Say all"]);
    p.say_all(false);
    assert_eq!((stack(&p), state(&p, "Say all")), (vec!["Say all"], (true, true, false)));
}

#[test]
fn two_triggers_of_one_profile_share_its_flag_as_nvda_has_it() {
    let mut p = engine();
    p.set_trigger(SAY_ALL, Some("Gedit"));
    p.application("gedit");
    p.say_all(true);
    assert_eq!((stack(&p), state(&p, "Gedit")), (vec!["Gedit", "Gedit"], (true, false, true)));
    p.say_all(false);
    // Still in the stack for gedit, yet no more said to be triggered.
    assert_eq!((stack(&p), state(&p, "Gedit")), (vec!["Gedit"], (true, false, false)));
}

#[test]
fn a_change_is_written_only_where_and_when_it_changes_something() {
    let mut p = engine();
    // Nothing above the normal configuration: the change goes there.
    let edit = p.edit(&[("speech.rate", int(15))]);
    assert_eq!(edit, Edit { normal: vec![("speech.rate", int(15))], changed: true, ..Edit::default() });
    assert_eq!(p.normal().speech_rate, 15);
    p.application("gedit");
    // What is in force already is written nowhere: a profile keeps only what was changed in it.
    assert_eq!(p.edit(&[("speech.rate", int(20)), ("speech.pitch", int(5)), ("speech.volume", int(100))]), Edit::default());
    let tr = Value::Text("tr".into());
    let keys = Value::List(vec!["capslock".into()]);
    let edit = p.edit(&[
        ("speech.rate", int(0)),
        ("general.language", tr.clone()),
        ("keyboard.auri_keys", keys.clone()),
        ("speech.nothing", int(1)),
        ("speech.voice", Value::Unset),
    ]);
    // The default rate stays in the profile: it undoes the normal configuration's 15.
    let gedit = overlay(&[("speech.rate", int(0)), ("speech.pitch", int(5))]);
    // Settings for the whole of Auri go to the normal configuration; an unset voice is in force already.
    assert_eq!(
        edit,
        Edit {
            normal: vec![("general.language", tr), ("keyboard.auri_keys", keys)],
            profile: Some(("Gedit".into(), gedit.clone())),
            profile_keys: vec!["speech.rate"],
            changed: true
        }
    );
    assert_eq!(p.overlay("Gedit"), Some(&gedit));
    assert_eq!((p.effective().speech_rate, p.normal().speech_rate, p.effective().auri_keys.clone()), (0, 15, vec!["capslock".to_string()]));
    // A value equal to the default is in force through the profile, and stays when written again.
    assert_eq!(p.edit(&[("speech.rate", int(0))]), Edit::default());
}

#[test]
fn the_settings_for_the_whole_of_auri_are_general_updates_remote_access_the_screen_curtain_the_agent_and_the_keys_auri_takes() {
    assert_eq!(base_only_sections(), ["general", "update", "remote", "screen_curtain", "agent"]);
    let others: Vec<&str> =
        specs().iter().map(|s| s.key).filter(|k| is_base_only(k) && !base_only_sections().contains(&k.split('.').next().unwrap())).collect();
    // And the general setting that shows the speech viewer as Auri starts.
    assert_eq!(others, ["speech_viewer.show_at_startup", "keyboard.enabled", "keyboard.auri_keys"]);
    assert!(is_base_only("general.language") && is_base_only("remote.host") && is_base_only("agent.provider"));
    assert!(!is_base_only("keyboard.echo") && !is_base_only("speech.rate"));
}

#[test]
fn settings_for_the_whole_of_auri_never_come_from_a_profile() {
    let mut p = Profiles::new(Settings::default());
    let keys = Value::List(vec!["capslock".into()]);
    p.insert("Keys", Some(overlay(&[("keyboard.auri_keys", keys), ("general.language", Value::Text("tr".into())), ("speech.rate", int(70))])));
    assert_eq!(p.overlay("Keys"), Some(&overlay(&[("speech.rate", int(70))])));
    p.activate(Some("Keys")).unwrap();
    // A list is one value: the normal configuration's, whole.
    assert_eq!((p.effective().speech_rate, p.effective().auri_keys.clone()), (70, vec!["insert".to_string(), "kp-insert".to_string()]));
    assert_eq!(p.effective().language, auri_config::Language::English);
}

#[test]
fn while_auri_has_the_focus_the_profile_of_the_application_stays_and_is_edited() {
    let mut p = engine();
    p.set_trigger("app:firefox", Some("Work"));
    p.application("gedit");
    let before = p.generation();
    assert!(!p.application(INTERFACE));
    assert!(p.suspended());
    assert_eq!((stack(&p), p.editing()), (vec!["Gedit"], Some("Gedit")));
    let edit = p.edit(&[("speech.rate", int(25))]);
    assert_eq!(edit.profile.map(|(name, _)| name).as_deref(), Some("Gedit"));
    // Leaving for another application replays what waited, as one switch.
    assert!(p.application("firefox"));
    assert!(!p.suspended());
    assert_eq!((stack(&p), voice(&p)), (vec!["Work"], (40, 0, 60)));
    assert_eq!(p.generation(), before + 2);
    // Back to the application it came from: nothing changed in all.
    p.application("gedit");
    assert!(!p.application(INTERFACE));
    assert!(!p.application("gedit"));
    assert_eq!(stack(&p), ["Gedit"]);
}

#[test]
fn while_suspended_enters_and_exits_wait_in_order_and_an_exit_cancels_its_waiting_enter() {
    let mut p = engine();
    p.suspend();
    assert!(!p.enter("app:gedit"));
    assert!(!p.exit("app:gedit"));
    assert!(!p.enter(SAY_ALL));
    assert!(!p.enter("app:gedit"));
    assert!(stack(&p).is_empty());
    assert!(p.resume());
    assert_eq!(stack(&p), ["Say all", "Gedit"]);
    // An exit of a trigger entered before waits too.
    p.suspend();
    p.exit(SAY_ALL);
    assert_eq!(stack(&p), ["Say all", "Gedit"]);
    // A new say all begins while the end of the last one waits: both are replayed.
    p.enter(SAY_ALL);
    p.resume();
    assert_eq!(stack(&p), ["Gedit", "Say all"]);
    // Resuming when nothing is suspended changes nothing.
    assert!(!p.resume());
}

#[test]
fn the_command_of_a_profile_activates_or_deactivates_it_as_nvda_does() {
    let mut p = engine();
    p.application("gedit");
    // On top only because it is triggered: "deactivated", and nothing changes (NVDA's quirk).
    assert_eq!(p.toggle("Gedit").unwrap(), (Toggled::Deactivated, false));
    assert_eq!(stack(&p), ["Gedit"]);
    assert_eq!(p.toggle("Work").unwrap(), (Toggled::Activated, true));
    assert_eq!(stack(&p), ["Gedit", "Work"]);
    assert_eq!(p.toggle("Work").unwrap(), (Toggled::Deactivated, true));
    assert_eq!(stack(&p), ["Gedit"]);
    p.application(INTERFACE);
    assert_eq!(p.toggle("Work").unwrap(), (Toggled::Refused, false));
    p.application("gedit");
    assert!(matches!(p.toggle("Nothing"), Err(ProfileError::Missing)));
}

#[test]
fn disabled_triggers_leave_the_stack_and_are_ignored_until_enabled_and_entered_again() {
    let mut p = engine();
    p.activate(Some("Work")).unwrap();
    p.application("gedit");
    p.say_all(true);
    assert_eq!(stack(&p), ["Gedit", "Say all", "Work"]);
    assert!(p.disable_triggers());
    assert!(!p.disable_triggers());
    assert_eq!((stack(&p), p.triggers_enabled()), (vec!["Work"], false));
    assert_eq!((state(&p, "Gedit"), state(&p, "Work")), ((false, false, false), (true, true, false)));
    p.say_all(false);
    p.application("firefox");
    p.application("gedit");
    assert_eq!(stack(&p), ["Work"]);
    // Enabling only sets the flag; the next application switch enters again.
    p.enable_triggers();
    assert_eq!(stack(&p), ["Work"]);
    p.application("firefox");
    p.application("gedit");
    assert_eq!(stack(&p), ["Gedit", "Work"]);
    // What waited is dropped.
    p.application("firefox");
    p.suspend();
    p.enter("app:gedit");
    p.disable_triggers();
    p.enable_triggers();
    p.resume();
    assert_eq!(stack(&p), ["Work"]);
}

#[test]
fn the_toggle_command_enters_the_application_it_is_in_again() {
    let mut p = engine();
    p.application("gedit");
    assert_eq!(p.toggle_triggers(), (false, true));
    assert!(stack(&p).is_empty());
    assert_eq!(p.toggle_triggers(), (true, true));
    assert_eq!(stack(&p), ["Gedit"]);
    // That trigger is the one left with the application.
    assert!(p.application("firefox"));
    assert!(stack(&p).is_empty());
}

#[test]
fn a_renamed_profile_stays_active_with_its_triggers_and_is_written_under_its_new_name() {
    let mut p = engine();
    p.application("gedit");
    p.rename("Gedit", "Editor").unwrap();
    assert_eq!((stack(&p), p.editing()), (vec!["Editor"], Some("Editor")));
    assert_eq!(p.triggers(), [("app:gedit".to_string(), "Editor".to_string()), (SAY_ALL.into(), "Say all".into())]);
    assert_eq!(p.edit(&[("speech.rate", int(22))]).profile.map(|(name, _)| name).as_deref(), Some("Editor"));
    assert!(!p.contains("Gedit"));
    assert!(matches!(p.rename("Gedit", "Other"), Err(ProfileError::Missing)));
    assert!(matches!(p.rename("Editor", "Work"), Err(ProfileError::Exists)));
    assert!(p.rename("Editor", "Editor").is_ok());
    // Leaving gedit takes the renamed profile off.
    p.application("firefox");
    assert!(stack(&p).is_empty());
}

#[test]
fn a_deleted_profile_leaves_the_stack_with_its_triggers_and_what_waited_for_it() {
    let mut p = engine();
    p.application("gedit");
    p.activate(Some("Gedit")).unwrap();
    assert!(p.delete("Gedit").unwrap());
    assert_eq!((stack(&p), p.editing()), (vec![], None));
    assert_eq!(p.triggers(), [(SAY_ALL.to_string(), "Say all".to_string())]);
    assert_eq!(p.names(), ["Say all", "Work"]);
    assert!(!p.application("firefox"));
    assert!(matches!(p.delete("Gedit"), Err(ProfileError::Missing)));
    // An enter that waited for it is dropped, even when a new profile of its name comes.
    p.create("Gedit").unwrap();
    p.set_trigger("app:gedit", Some("Gedit"));
    p.suspend();
    p.enter("app:gedit");
    p.delete("Gedit").unwrap();
    p.create("Gedit").unwrap();
    p.set_trigger("app:gedit", Some("Gedit"));
    p.resume();
    assert!(stack(&p).is_empty());
}

#[test]
fn a_reset_deactivates_every_profile_until_its_trigger_enters_again() {
    let mut p = engine();
    p.activate(Some("Work")).unwrap();
    p.application("gedit");
    assert!(p.reset(Settings::default()));
    assert_eq!((stack(&p), voice(&p), p.normal().speech_rate), (vec![], (0, 0, 100), 0));
    assert!(states(&p).iter().all(|(_, editing, manual, triggered)| !editing && !manual && !triggered));
    assert_eq!(p.triggers().len(), 2);
    // Say all puts Gedit on the stack; leaving gedit does not take it off.
    p.set_trigger(SAY_ALL, Some("Gedit"));
    p.say_all(true);
    p.application("firefox");
    assert_eq!(stack(&p), ["Gedit"]);
    p.say_all(false);
    p.application("gedit");
    assert_eq!(stack(&p), ["Gedit"]);
}

#[test]
fn a_trigger_exits_the_profile_it_entered_as_it_was_mapped_then() {
    let mut p = engine();
    p.application("gedit");
    p.set_trigger("app:gedit", Some("Work"));
    p.application("firefox");
    assert!(stack(&p).is_empty());
    // Entered with no profile: its exit takes nothing away, whatever was mapped since.
    p.application("kate");
    p.set_trigger("app:kate", Some("Work"));
    p.activate(Some("Work")).unwrap();
    p.application("firefox");
    assert_eq!(stack(&p), ["Work"]);
}

#[test]
fn a_profile_that_could_not_be_read_or_is_not_there_is_never_active() {
    let mut p = engine();
    p.insert("Broken", None);
    p.set_trigger("app:broken", Some("Broken"));
    p.set_trigger("app:gone", Some("Gone"));
    assert!(matches!(p.activate(Some("Broken")), Err(ProfileError::Unreadable(_))));
    assert!(!p.application("broken"));
    assert!(!p.application("gone"));
    assert!(stack(&p).is_empty());
    let problems = p.take_problems();
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("Broken") && problems[1].contains("Gone"), "{problems:?}");
    assert!(p.take_problems().is_empty());
    assert!(!p.application("firefox"));
    assert!(p.names().contains(&"Broken".to_string()));
    // Read again after all, it can be activated.
    p.insert("Broken", Some(Overlay::new()));
    assert!(p.activate(Some("Broken")).is_ok());
}

#[test]
fn the_dialog_lists_profiles_by_name_and_triggers_in_file_order() {
    let mut p = Profiles::new(Settings::default());
    for name in ["beta", "Alpha", "gamma", "alpha"] {
        p.create(name).unwrap();
    }
    assert!(matches!(p.create("beta"), Err(ProfileError::Exists)));
    assert!(matches!(p.create(""), Err(ProfileError::EmptyName)));
    assert_eq!(p.names(), ["Alpha", "alpha", "beta", "gamma"]);
    p.set_trigger(SAY_ALL, Some("beta"));
    p.set_trigger("app:b", Some("gamma"));
    p.set_trigger("app:a", Some("Alpha"));
    // A trigger mapped again keeps its place; one mapped to nothing goes.
    p.set_triggers([(SAY_ALL, Some("gamma")), ("app:b", None)]);
    let description = p.describe();
    assert_eq!(description.triggers, [(SAY_ALL.to_string(), "gamma".to_string()), ("app:a".into(), "Alpha".into())]);
    assert!(description.triggers_enabled && !description.suspended && description.editing.is_none());
    // The current application is the one the focus was in before Auri's window.
    p.application(" gedit ");
    p.application(INTERFACE);
    let description = p.describe();
    assert_eq!((description.application.as_deref(), description.suspended), (Some("gedit"), true));
    assert_eq!(p.current_application(), Some(INTERFACE));
    p.application("");
    assert_eq!(p.describe().application, None);
}

#[test]
fn a_switch_that_changes_no_setting_says_so() {
    let mut p = engine();
    let before = p.generation();
    assert!(!p.application("firefox"));
    assert!(!p.application("firefox"));
    p.create("Empty").unwrap();
    p.set_trigger("app:empty", Some("Empty"));
    assert!(!p.application("empty"));
    assert_eq!((stack(&p), p.editing(), p.generation()), (vec!["Empty"], Some("Empty"), before));
    assert!(p.activate(Some("Work")).unwrap());
    assert_eq!(p.generation(), before + 1);
}
