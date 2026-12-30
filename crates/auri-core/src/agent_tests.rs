use super::*;
use auri_ax::{Outline, Rect, StateSet};

fn node(n: u32) -> NodeId {
    NodeId { app: ":1.7".into(), path: format!("/node/{n}").into(), generation: 0 }
}

fn seen(role: Role, name: &str, text: Option<&str>) -> review::Seen {
    let states = StateSet::of(&[State::Showing]);
    review::Seen {
        outline: Outline {
            node: node(1),
            role,
            name: name.into(),
            states,
            rect: Some(Rect::new(10, 20, 100, 30)),
            children: Vec::new(),
            more_children: false,
            has_text: text.is_some(),
            clips: false,
            value: None,
            label_for: Vec::new(),
        },
        depth: 2,
        text: text.map(String::from),
    }
}

#[test]
fn the_agent_runs_auris_commands_but_not_those_that_end_or_silence_it_or_its_own() {
    for id in ["read.focus", "read.window-title", "speech.stop", "ocr.recognize"] {
        assert!(agent_runs(id), "{id}");
    }
    for id in ["auri.quit", "auri.restart", "auri.restart-debug", "app.sleep", "screen-curtain.toggle", "resources.layer", "agent.chat", "agent.stop", "remote.connect", "addons.open", "no.such-command"] {
        assert!(!agent_runs(id), "{id}");
    }
}

#[test]
fn commands_are_found_by_every_word_asked_for() {
    let found = agent_commands("window title");
    assert!(found.iter().any(|(id, _, _)| id == "read.window-title"), "{found:?}");
    assert!(found.len() <= MOST_COMMANDS);
    assert!(agent_commands("zzzz qqqq").is_empty());
    // None the agent may not run is offered to it.
    assert!(agent_commands("quit").iter().all(|(id, _, _)| id != "auri.quit"));
    assert!(agent_commands("agent").iter().all(|(id, _, _)| !id.starts_with("agent.")));
}

#[test]
fn an_object_is_told_with_its_role_in_english_and_what_it_holds() {
    let told = object_of(seen(Role::Entry, "Display  name", Some("Deniz")), None);
    assert_eq!((told.role.as_str(), told.name.as_str(), told.value.as_deref()), ("entry", "Display name", Some("Deniz")));
    assert_eq!((told.depth, told.secret, told.focused), (2, false, false));
    // Text that only repeats the name is not told twice.
    assert_eq!(object_of(seen(Role::Label, "Saved", Some("Saved")), None).value, None);
    assert!(object_of(seen(Role::Button, "OK", None), Some(&node(1))).focused);
}

#[test]
fn what_a_password_field_holds_is_never_told() {
    let told = object_of(seen(Role::PasswordEntry, "Password", Some("hunter2")), None);
    assert!(told.secret);
    assert_eq!(told.value, None);
    // A field that shows only what stands for hidden characters is one too, whatever it calls itself.
    let masked = object_of(seen(Role::Entry, "PIN", Some("\u{2022}\u{2022}\u{2022}\u{2022}")), None);
    assert!(masked.secret);
    assert_eq!(masked.value, None);
}

#[test]
fn a_key_is_pressed_by_auris_name_for_it_however_the_model_writes_it() {
    for (written, auris) in [
        ("Ctrl+S", "control+s"),
        ("page-down", "pagedown"),
        ("Page Down", "pagedown"),
        ("Return", "enter"),
        ("Esc", "escape"),
        ("alt+F4", "alt+f4"),
        ("shift+tab", "shift+tab"),
        ("Cmd+Shift+ArrowLeft", "super+shift+left"),
        ("control++", "control++"),
        ("-", "-"),
        ("ctrl+-", "control+-"),
        ("Menu", "applications"),
    ] {
        assert_eq!(keys_as_auri_names(written), auris, "{written}");
        assert!(addons::keys_of(&keys_as_auri_names(written)).is_some(), "{written}");
    }
    // The Auri key runs Auri's commands: the agent presses it no more than an add-on does.
    assert_eq!(addons::keys_of(&keys_as_auri_names("auri+q")), None);
}
