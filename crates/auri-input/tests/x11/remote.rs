//! The keys of this computer while they go to another one, and keys typed
//! for another computer (Remote Access), against the isolated X server.

use crate::support::*;
use auri_input::AuriKey;
use std::time::Duration;

const ALT_L: u32 = 0xffe9;

#[test]
fn every_key_goes_to_the_other_computer_but_the_one_that_brings_it_back() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.app_presses();
    seen(&rx);
    assert!(backend.remote().send_keys(true), "the keyboard can be held");

    // A letter: reported by where it is, pressed and released, and kept from the application.
    w.tap('a' as u32);
    let told = seen(&rx);
    assert!(told.contains(&"remote key 30 pressed=true".to_string()), "{told:?}");
    assert!(told.contains(&"remote key 30 pressed=false".to_string()), "{told:?}");
    assert_eq!(w.app_presses(), Vec::<u32>::new());
    // A chord of the Auri key goes there too, and runs nothing here.
    w.chord(INSERT, &['t' as u32]);
    let told = seen(&rx);
    assert!(told.contains(&"remote key 110 pressed=true".to_string()) && told.contains(&"remote key 20 pressed=true".to_string()), "{told:?}");
    assert!(!told.iter().any(|e| e.starts_with("command")), "{told:?}");
    // Auri+Alt+Tab stays here: it gives the keyboard back.
    w.with(&[INSERT, ALT_L], &[TAB]);
    let told = seen(&rx);
    assert!(told.contains(&"command remote.switch-control x1".to_string()), "{told:?}");
    assert!(!told.contains(&"remote key 15 pressed=true".to_string()), "Tab did not go: {told:?}");

    assert!(backend.remote().send_keys(false));
    std::thread::sleep(Duration::from_millis(100));
    seen(&rx);
    w.tap('a' as u32);
    assert_eq!(w.app_presses(), vec!['a' as u32], "the keyboard is the application's again");
    assert!(!seen(&rx).iter().any(|e| e.starts_with("remote key")));
}

#[test]
fn a_key_from_the_other_computer_is_typed_as_the_keyboard_would() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.app_presses();
    seen(&rx);
    let remote = backend.remote();
    assert!(remote.type_key(30, true) && remote.type_key(30, false));
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(w.app_presses(), vec!['a' as u32], "the application has the key");
    // Auri's own keys work from there: Insert+T runs the command here.
    for (code, pressed) in [(110, true), (20, true), (20, false), (110, false)] {
        assert!(remote.type_key(code, pressed));
        std::thread::sleep(Duration::from_millis(40));
    }
    std::thread::sleep(Duration::from_millis(150));
    assert!(seen(&rx).contains(&"command read.window-title x1".to_string()));
    assert_eq!(w.app_presses(), Vec::<u32>::new(), "the chord was Auri's");
}

#[test]
fn the_letters_a_key_from_the_other_computer_is_found_by_follow_the_layout_in_use() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = World::new();
    let (backend, _rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let remote = backend.remote();
    // The key where an American keyboard has Q.
    assert_eq!(remote.letters().and_then(|l| l.get(&16).copied()), Some('q'));
    let keyboard = Keyboard::set(&mut w, "us,fr");
    keyboard.second_layout(true);
    assert_eq!(remote.letters().and_then(|l| l.get(&16).copied()), Some('a'), "the French layout is in use");
    keyboard.second_layout(false);
    assert_eq!(remote.letters().and_then(|l| l.get(&16).copied()), Some('q'));
}
