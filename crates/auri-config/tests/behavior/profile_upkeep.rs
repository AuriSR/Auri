//! What the Configuration Profiles dialog does to profiles while it has the
//! focus (renaming, resetting, a profile whose file was taken away), the
//! triggers that could not be written, and what an edit says to write.
use auri_config::{is_trigger, Overlay, Profiles, Settings, Value, INTERFACE, SAY_ALL};

fn overlay(pairs: &[(&'static str, Value)]) -> Overlay {
    pairs.iter().cloned().collect()
}

/// Gedit (rate 20) is the profile of gedit, Work (rate 40) is activated by hand.
fn engine() -> Profiles {
    let mut p = Profiles::new(Settings::default());
    p.insert("Gedit", Some(overlay(&[("speech.rate", Value::Integer(20))])));
    p.insert("Work", Some(overlay(&[("speech.rate", Value::Integer(40))])));
    assert!(p.set_trigger("app:gedit", Some("Gedit")));
    p
}

fn stack(p: &Profiles) -> Vec<&str> {
    p.stack().iter().map(String::as_str).collect()
}

#[test]
fn a_profile_renamed_from_auris_window_leaves_with_the_application() {
    let mut p = engine();
    p.application("gedit");
    // The dialog has the focus: the exit of gedit waits.
    p.application(INTERFACE);
    p.rename("Gedit", "Editor").unwrap();
    assert_eq!((stack(&p), p.editing()), (vec!["Editor"], Some("Editor")));
    // Leaving for another application replays the exit, which takes the renamed profile off.
    assert!(p.application("firefox"));
    assert!(stack(&p).is_empty());
    assert_eq!(p.effective().speech_rate, 0);
}

#[test]
fn an_exit_that_waited_through_a_reset_takes_nothing_away() {
    let mut p = engine();
    p.application("gedit");
    p.application(INTERFACE);
    assert!(p.reset(Settings::default()));
    assert!(stack(&p).is_empty());
    p.application("firefox");
    assert!(stack(&p).is_empty());
    // A profile activated by hand after the reset, while the exit waited, stays.
    let mut p = engine();
    p.application("gedit");
    p.application(INTERFACE);
    p.reset(Settings::default());
    p.activate(Some("Gedit")).unwrap();
    p.application("firefox");
    assert_eq!((stack(&p), p.effective().speech_rate), (vec!["Gedit"], 20));
}

#[test]
fn a_profile_whose_file_was_taken_away_is_forgotten_and_its_triggers_stay() {
    let mut p = engine();
    p.application("gedit");
    p.activate(Some("Gedit")).unwrap();
    assert_eq!(stack(&p), ["Gedit", "Gedit"]);
    assert!(p.forget("Gedit"));
    assert!(!p.forget("Gedit"));
    assert_eq!((stack(&p), p.names(), p.effective().speech_rate), (vec![], vec!["Work".to_string()], 0));
    assert_eq!(p.triggers(), [("app:gedit".to_string(), "Gedit".to_string())]);
    // Back in the folder: triggered again, and the exit that was entered before takes nothing away.
    p.insert("Gedit", Some(overlay(&[("speech.rate", Value::Integer(20))])));
    p.set_trigger(SAY_ALL, Some("Gedit"));
    p.say_all(true);
    p.application("firefox");
    assert_eq!(stack(&p), ["Gedit"]);
    p.say_all(false);
    p.application("gedit");
    assert_eq!(stack(&p), ["Gedit"]);
}

#[test]
fn a_trigger_the_file_could_not_give_back_is_refused() {
    let mut p = engine();
    let long = format!("app:{}", "x".repeat(509));
    for spec in ["app:with\nline", "", long.as_str()] {
        assert!(!is_trigger(spec, "Gedit"), "{spec:?}");
        assert!(!p.set_trigger(spec, Some("Gedit")), "{spec:?}");
    }
    for profile in ["", "a/b", &"x".repeat(231)] {
        assert!(!p.set_trigger(SAY_ALL, Some(profile)), "{profile:?}");
    }
    assert!(is_trigger(&format!("app:{}", "x".repeat(508)), &"x".repeat(230)));
    assert_eq!(p.triggers(), [("app:gedit".to_string(), "Gedit".to_string())]);
    // The dialog's Close says when one of its rows was refused; the others are set.
    assert!(!p.set_triggers([(SAY_ALL, Some("Work")), ("app:\u{7}", Some("Work")), ("app:gedit", None)]));
    assert_eq!(p.triggers(), [(SAY_ALL.to_string(), "Work".to_string())]);
    // No more than the file is read with: a trigger mapped again still is.
    let mut p = Profiles::new(Settings::default());
    for i in 0..2000 {
        assert!(p.set_trigger(&format!("app:{i}"), Some("Work")));
    }
    assert!(!p.set_trigger("app:one-more", Some("Work")));
    assert!(p.set_trigger("app:7", Some("Gedit")));
    assert_eq!(p.triggers().len(), 2000);
}

#[test]
fn an_edit_says_which_settings_it_wrote_into_the_profile() {
    let mut p = engine();
    p.application("gedit");
    let edit = p.edit(&[
        ("speech.pitch", Value::Integer(5)),
        ("speech.rate", Value::Integer(20)),
        ("general.language", Value::Text("tr".into())),
        ("speech.volume", Value::Integer(70)),
        ("speech.pitch", Value::Integer(6)),
    ]);
    // The unchanged rate and the setting for the whole of Auri are not among them; the pitch is there once.
    assert_eq!(edit.profile_keys, ["speech.pitch", "speech.volume"]);
    assert_eq!(edit.profile.map(|(name, held)| (name, held.len())), Some(("Gedit".to_string(), 3)));
    // Written into the normal configuration: no profile keys.
    let mut p = engine();
    assert!(p.edit(&[("speech.rate", Value::Integer(9))]).profile_keys.is_empty());
}
