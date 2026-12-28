//! The keys that switch a lock (Caps Lock, Num Lock): what is said of them,
//! and when.

use crate::support::*;
use auri_input::{AuriKey, InputEvent};
use std::sync::mpsc::Receiver;

/// What is said of the locks since the last call.
fn locks(rx: &Receiver<InputEvent>) -> Vec<String> {
    seen(rx).into_iter().filter(|e| e.contains("lock on=")).collect()
}

#[test]
fn a_lock_is_said_when_its_key_goes_down_and_once() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    w.caps_lock(false);
    w.num_lock(false);
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    for (key, name) in [(CAPS, "capslock"), (NUM_LOCK, "numlock")] {
        // Switched on, off and on again, with the key held as a finger holds it.
        for on in [true, false, true, false] {
            w.key(true, key);
            assert_eq!(locks(&rx), vec![format!("{name} on={on}")], "{name} is said while its key is still down");
            w.key(false, key);
            assert_eq!(locks(&rx), Vec::<String>::new(), "and not again when it is let go of");
        }
    }
    // As fast as fingers are.
    for _ in 0..4 {
        w.tap(CAPS);
    }
    let on = |on| format!("capslock on={on}");
    assert_eq!(locks(&rx), vec![on(true), on(false), on(true), on(false)]);
    backend.stop();
}

#[test]
fn a_lock_another_program_switched_is_known_at_the_next_press() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    w.caps_lock(false);
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    // As a program that sets the lock itself does: nobody pressed a key, and nothing is said.
    w.set_caps_lock(true);
    assert_eq!(locks(&rx), Vec::<String>::new());
    w.tap(CAPS);
    assert_eq!(locks(&rx), vec!["capslock on=false"]);
    assert!(!w.lock_on());
    backend.stop();
}

#[test]
fn shift_with_num_lock_is_not_num_lock_where_it_moves_the_pointer_with_keys() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = World::new();
    w.num_lock(false);
    {
        let w = Keyboard::with_option(&mut w, "us", "keypad:pointerkeys");
        let (backend, rx) = start(vec![AuriKey::Insert]);
        let backend = backend.expect("backend starts");
        w.with(&[SHIFT_L], &[NUM_LOCK]);
        w.with(&[SHIFT_L], &[NUM_LOCK]);
        assert!(!locks(&rx).contains(&"numlock on=true".to_string()), "Num Lock stayed off");
        w.tap(NUM_LOCK);
        assert_eq!(locks(&rx), vec!["numlock on=true"]);
        w.tap(NUM_LOCK);
        backend.stop();
    }
}
