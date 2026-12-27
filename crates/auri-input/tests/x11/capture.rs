//! Asking for the next shortcut the user presses, and changing the keys of
//! the groups while the backend runs, against the isolated X server.

use crate::support::*;
use auri_input::x11::Captured;
use auri_input::{AuriKey, Gesture, Keymap};
use std::time::Duration;

const LONG: Duration = Duration::from_secs(5);

#[test]
fn the_next_shortcut_is_captured_runs_nothing_and_reaches_no_application() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.app_presses();
    seen(&rx);

    // A chord with the Auri key that is bound to a command: captured, not run.
    let capture = backend.capture().expect("the keyboard can be held");
    assert!(backend.capture().is_err(), "one shortcut is asked for at a time");
    let waiting = std::thread::spawn(move || capture.wait(LONG));
    std::thread::sleep(Duration::from_millis(100));
    w.chord(INSERT, &['t' as u32]);
    assert_eq!(waiting.join().unwrap(), Some(Captured::Gesture(Gesture::parse("auri+t").unwrap())));
    assert_eq!(w.app_presses(), Vec::<u32>::new(), "the application saw neither key");
    assert!(!seen(&rx).iter().any(|e| e.starts_with("command")), "the shortcut that was pressed ran nothing");

    // Keys that only modify are waited through; the key with them is the shortcut.
    let capture = backend.capture().expect("the keyboard can be held again");
    let waiting = std::thread::spawn(move || capture.wait(LONG));
    std::thread::sleep(Duration::from_millis(100));
    w.tap(SHIFT_L);
    w.with(&[CONTROL_L, SHIFT_L], &['j' as u32]);
    assert_eq!(waiting.join().unwrap(), Some(Captured::Gesture(Gesture::parse("control+shift+j").unwrap())));
    assert!(!w.app_presses().contains(&('j' as u32)));

    // Escape alone gives up.
    let capture = backend.capture().expect("the keyboard can be held again");
    let waiting = std::thread::spawn(move || capture.wait(LONG));
    std::thread::sleep(Duration::from_millis(100));
    w.tap(ESCAPE);
    assert_eq!(waiting.join().unwrap(), Some(Captured::Cancelled));
    assert_eq!(w.app_presses(), Vec::<u32>::new());

    // Afterwards everything is as before: keys reach the application, chords run commands.
    seen(&rx);
    w.tap('a' as u32);
    assert_eq!(w.app_presses(), vec!['a' as u32]);
    w.chord(INSERT, &['t' as u32]);
    assert!(seen(&rx).contains(&"command read.window-title x1".to_string()));
}

#[test]
fn a_shortcut_that_does_not_come_in_time_gives_the_keyboard_back() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.app_presses();
    let capture = backend.capture().expect("the keyboard can be held");
    assert_eq!(capture.wait(Duration::from_millis(150)), None);
    // Given up once it is let go.
    drop(capture);
    seen(&rx);
    w.tap('a' as u32);
    assert_eq!(w.app_presses(), vec!['a' as u32], "the keyboard is the application's again");
    // And another shortcut can be asked for.
    let capture = backend.capture().expect("the keyboard can be held again");
    assert_eq!(capture.wait(Duration::from_millis(50)), None);
}

#[test]
fn a_shortcut_asked_for_and_then_dropped_gives_the_keyboard_back_and_only_its_own() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.app_presses();
    // Dropped without being waited for.
    drop(backend.capture().expect("the keyboard can be held"));
    seen(&rx);
    w.tap('a' as u32);
    assert_eq!(w.app_presses(), vec!['a' as u32], "the keyboard is the application's again");
    // One whose shortcut came, dropped only after another was asked for, leaves that one alone.
    let first = backend.capture().expect("the keyboard can be held again");
    std::thread::sleep(Duration::from_millis(100));
    w.chord(INSERT, &['t' as u32]);
    std::thread::sleep(Duration::from_millis(100));
    let second = backend.capture().expect("the first shortcut came: another can be asked for");
    drop(first);
    let waiting = std::thread::spawn(move || second.wait(LONG));
    std::thread::sleep(Duration::from_millis(100));
    w.tap('j' as u32);
    assert_eq!(waiting.join().unwrap(), Some(Captured::Gesture(Gesture::parse("j").unwrap())));
    assert_eq!(w.app_presses(), Vec::<u32>::new(), "the application saw none of the keys");
    backend.stop();
}

#[test]
fn the_keys_of_the_commands_change_while_the_backend_runs() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    assert!(layer.set_mask(TYPING));
    w.app_presses();
    seen(&rx);
    // The user gave the letter H to another command and took Auri+T away.
    let user = [
        auri_input::user::UserBinding {
            gesture: Gesture::parse("h").unwrap(),
            command: "nav.slider.next".into(),
            layout: None,
            layer: Some(1),
            unbind: false,
        },
        auri_input::user::UserBinding {
            gesture: Gesture::parse("auri+t").unwrap(),
            command: "read.window-title".into(),
            layout: None,
            layer: None,
            unbind: true,
        },
        auri_input::user::UserBinding {
            gesture: Gesture::parse("auri+k").unwrap(),
            command: "read.window-title".into(),
            layout: None,
            layer: None,
            unbind: false,
        },
    ];
    let bindings = auri_input::user::effective(auri_input::Layout::Desktop, &user);
    backend.set_keymap(bindings.chords);
    assert!(backend.set_layers(bindings.layers), "the keys of the group that is on are taken as the new bindings say");
    w.tap('h' as u32);
    w.chord(INSERT, &['t' as u32]);
    w.chord(INSERT, &['k' as u32]);
    let ours: Vec<String> = seen(&rx).into_iter().filter(|e| e.starts_with("command") || e == "unbound").collect();
    assert_eq!(ours, ["command nav.slider.next x1", "unbound", "command read.window-title x1"]);
    assert_eq!(w.app_presses(), Vec::<u32>::new());
    // Back to the built-in keys.
    backend.set_keymap(Keymap::defaults());
    assert!(backend.set_layers(Keymap::layers()));
    w.tap('h' as u32);
    assert!(seen(&rx).contains(&"command nav.heading.next x1".to_string()));
}
