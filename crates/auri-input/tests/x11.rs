//! The X11 backend against a real X server.
//!
//! These tests inject keys and change grabs, so they run **only** inside the
//! isolated end-to-end session (`e2e/harness/session.sh`), never on the
//! user's display. Elsewhere they report that they were skipped.
//!
//! Each test holds three connections: an "application" window with keyboard
//! focus, an injector (XTEST), and the backend under test.
//!
//! The tests of the switchable groups of plain keys are in `x11/layers.rs`,
//! those of the characters typed to Auri in `x11/typing.rs`, those of the
//! keys that switch a lock in `x11/locks.rs`, those of the
//! keypad of flat review in `x11/review.rs`, those of the keys passed on to
//! the application in `x11/passing.rs`, those of Remote Access in `x11/remote.rs`; all are part of this one test
//! program, because they share one keyboard.

#[path = "x11/capture.rs"]
mod capture;
#[path = "x11/layers.rs"]
mod layers;
#[path = "x11/locks.rs"]
mod locks;
#[path = "x11/passing.rs"]
mod passing;
#[path = "x11/remote.rs"]
mod remote;
#[path = "x11/review.rs"]
mod review;
#[path = "x11/support.rs"]
mod support;
#[path = "x11/typing.rs"]
mod typing;

use auri_input::capslock::{self, Restored, Who};
use auri_input::{AuriKey, InputError};
use std::time::{Duration, Instant};
use support::*;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::xtest::ConnectionExt as _;

#[test]
fn observes_consumes_and_passes_through() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    assert!(backend.warnings().is_empty());

    // Ordinary keys reach the application and are reported without their identity.
    w.tap('a' as u32);
    assert_eq!(w.app_presses(), vec!['a' as u32]);
    assert_eq!(seen(&rx), vec!["key cancels=true"]);
    w.tap(SHIFT_L);
    w.tap(CONTROL_L);
    assert_eq!(seen(&rx), vec!["key cancels=false", "key cancels=true"]);
    w.app_presses();

    // A chord with the Auri modifier is consumed and becomes a command.
    w.chord(INSERT, &[' ' as u32]);
    assert_eq!(w.app_presses(), Vec::<u32>::new(), "the application must see neither Insert nor the letter");
    assert_eq!(seen(&rx), vec!["command mode.toggle x1"]);

    // Repetitions are counted; an unbound chord is consumed and reported.
    w.chord(INSERT, &[TAB, TAB]);
    w.chord(INSERT, &['z' as u32]);
    assert_eq!(seen(&rx), vec!["command read.focus x1", "command read.focus x2", "unbound"]);
    assert_eq!(w.app_presses(), Vec::<u32>::new());

    // Lock modifiers must make no difference.
    w.num_lock(true);
    seen(&rx);
    w.app_presses();
    w.chord(INSERT, &['q' as u32]);
    assert_eq!(seen(&rx), vec!["command auri.quit x1"]);
    assert_eq!(w.app_presses(), Vec::<u32>::new());
    w.num_lock(false);
    seen(&rx);
    w.app_presses();

    // Shift held with the chord is part of the gesture (auri+shift+a is unbound).
    w.key(true, INSERT);
    w.key(true, SHIFT_L);
    w.tap('a' as u32);
    w.key(false, SHIFT_L);
    w.key(false, INSERT);
    assert_eq!(seen(&rx), vec!["unbound"]);
    w.app_presses();

    // Let the double-press window pass, then: a quick second press goes to the application.
    std::thread::sleep(Duration::from_millis(450));
    w.tap(INSERT);
    assert_eq!(w.app_presses(), Vec::<u32>::new());
    w.tap(INSERT);
    assert_eq!(w.app_presses(), vec![INSERT]);
    assert_eq!(seen(&rx), vec!["key cancels=true"], "a key handed to the application silences speech like any other");

    // Afterwards everything is as before.
    std::thread::sleep(Duration::from_millis(450));
    w.tap('a' as u32);
    assert_eq!(w.app_presses(), vec!['a' as u32]);
    w.chord(INSERT, &['t' as u32]);
    assert_eq!(seen(&rx), vec!["key cancels=true", "command read.window-title x1"]);

    // Stopping gives the key back.
    backend.stop();
    w.app_presses();
    w.chord(INSERT, &['a' as u32]);
    assert_eq!(w.app_presses(), vec![INSERT, 'a' as u32]);
}

#[test]
fn emergency_chord_releases_every_key() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.chord(INSERT, &[' ' as u32]);
    assert_eq!(seen(&rx), vec!["command mode.toggle x1"]);
    w.app_presses();

    w.key(true, SHIFT_L);
    w.key(true, SHIFT_R);
    w.tap(ESCAPE);
    w.key(false, SHIFT_R);
    w.key(false, SHIFT_L);
    assert!(seen(&rx).contains(&"panic".to_string()));
    w.app_presses();

    // The Auri modifier is an ordinary key again.
    w.chord(INSERT, &['a' as u32]);
    assert_eq!(w.app_presses(), vec![INSERT, 'a' as u32]);
    assert!(!seen(&rx).iter().any(|e| e.starts_with("command")));
    backend.stop();
}

#[test]
fn emergency_chord_works_while_the_auri_key_is_held_down() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    // The Auri key is stuck down: every key goes to Auri.
    w.key(true, INSERT);
    w.tap(' ' as u32);
    assert_eq!(seen(&rx), vec!["command mode.toggle x1"]);
    w.key(true, SHIFT_L);
    w.key(true, SHIFT_R);
    w.tap(ESCAPE);
    w.key(false, SHIFT_R);
    w.key(false, SHIFT_L);
    assert!(seen(&rx).contains(&"panic".to_string()), "the chord must work during a hold");
    w.app_presses();
    // Still "held", but the keyboard belongs to the application again.
    w.tap('a' as u32);
    assert_eq!(w.app_presses(), vec!['a' as u32]);
    w.key(false, INSERT);
    backend.stop();
}

#[test]
fn a_shift_release_auri_did_not_see_does_not_arm_the_emergency_chord() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    // Shift goes down, then up while the Auri key is held.
    w.key(true, SHIFT_L);
    w.key(true, INSERT);
    w.key(false, SHIFT_L);
    w.key(false, INSERT);
    std::thread::sleep(Duration::from_millis(450));
    seen(&rx);
    // Right Shift + Escape alone is not the chord.
    w.key(true, SHIFT_R);
    w.tap(ESCAPE);
    w.key(false, SHIFT_R);
    assert!(!seen(&rx).contains(&"panic".to_string()));
    w.app_presses();
    w.chord(INSERT, &[' ' as u32]);
    assert_eq!(seen(&rx), vec!["command mode.toggle x1"], "Auri still has its key");
    backend.stop();
}

#[test]
fn a_changed_key_mapping_is_followed() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    // Give an unused keycode the letter q after the backend has started.
    let spare = w.min + w.syms.iter().rposition(|s| *s == 0).expect("an unused keycode") as u8;
    let per = w.app.get_keyboard_mapping(spare, 1).unwrap().reply().unwrap().keysyms_per_keycode;
    let mut row = vec![0u32; usize::from(per)];
    row[0] = 'q' as u32;
    w.app.change_keyboard_mapping(1, spare, per, &row).unwrap().check().unwrap();
    std::thread::sleep(Duration::from_millis(250));
    seen(&rx);
    w.key(true, INSERT);
    w.inj.xtest_fake_input(2, spare, 0, w.root, 0, 0, 0).unwrap();
    w.inj.xtest_fake_input(3, spare, 0, w.root, 0, 0, 0).unwrap();
    w.inj.flush().unwrap();
    std::thread::sleep(Duration::from_millis(40));
    w.key(false, INSERT);
    let got = seen(&rx);
    w.app.change_keyboard_mapping(1, spare, per, &vec![0u32; usize::from(per)]).unwrap().check().unwrap();
    backend.stop();
    assert_eq!(got, vec!["command auri.quit x1"]);
}

#[test]
fn a_key_held_by_another_program_is_refused_or_shared() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (other, _) = x11rb::connect(None).unwrap();
    let insert = w.code(INSERT);

    // Another program holds the key in every combination: Auri must say so, not pretend.
    other.grab_key(false, w.root, ModMask::ANY, insert, GrabMode::ASYNC, GrabMode::ASYNC).unwrap().check().unwrap();
    let (backend, _rx) = start(vec![AuriKey::Insert]);
    assert!(matches!(backend, Err(InputError::GrabRefused(_))), "expected a refusal");
    other.ungrab_key(insert, w.root, ModMask::ANY).unwrap().check().unwrap();

    // Another program holds only Super+Insert: Auri takes the rest and works.
    other.grab_key(false, w.root, ModMask::M4, insert, GrabMode::ASYNC, GrabMode::ASYNC).unwrap().check().unwrap();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts beside a partial grab");
    w.app_presses();
    w.chord(INSERT, &[' ' as u32]);
    assert_eq!(seen(&rx), vec!["command mode.toggle x1"]);
    assert_eq!(w.app_presses(), Vec::<u32>::new());
    w.num_lock(true);
    seen(&rx);
    std::thread::sleep(Duration::from_millis(450));
    w.chord(INSERT, &[' ' as u32]);
    assert_eq!(seen(&rx), vec!["command mode.toggle x1"], "lock-modifier combinations must be covered by the fallback");
    w.num_lock(false);
    backend.stop();
    other.ungrab_key(insert, w.root, ModMask::M4).unwrap().check().unwrap();
}

#[test]
fn caps_lock_as_the_auri_modifier_and_back() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let display = std::env::var("DISPLAY").unwrap();
    let state = capslock::state_path(&display).unwrap();
    let w = World::new();
    assert!(!w.lock_on(), "the test session starts with Caps Lock off");

    let (backend, rx) = start(vec![AuriKey::CapsLock]);
    let backend = backend.expect("backend starts");
    assert!(backend.warnings().is_empty(), "{:?}", backend.warnings());
    assert!(state.exists(), "the original keyboard description is saved before it is modified");
    // Another process may not undo it while this one runs.
    assert_eq!(capslock::restore(&display, Who::Owner(1)).unwrap(), Restored::InUse);

    // One press no longer locks; a chord is a command; the application sees nothing.
    w.tap(CAPS);
    assert!(!w.lock_on());
    std::thread::sleep(Duration::from_millis(450));
    w.app_presses();
    w.chord(CAPS, &[' ' as u32]);
    assert_eq!(seen(&rx), vec!["command mode.toggle x1"]);
    assert_eq!(w.app_presses(), Vec::<u32>::new());
    assert!(!w.lock_on());

    // Two quick presses switch the lock, and Auri is told so that it can say it.
    std::thread::sleep(Duration::from_millis(450));
    w.tap(CAPS);
    w.tap(CAPS);
    assert_eq!(seen(&rx), vec!["capslock on=true"]);
    assert!(w.lock_on());
    std::thread::sleep(Duration::from_millis(450));
    w.tap(CAPS);
    w.tap(CAPS);
    assert_eq!(seen(&rx), vec!["capslock on=false"]);
    assert!(!w.lock_on());

    // Stopping restores the original: the key locks by itself again.
    backend.stop();
    assert!(!state.exists(), "the saved original is removed once restored");
    std::thread::sleep(Duration::from_millis(200));
    w.tap(CAPS);
    std::thread::sleep(Duration::from_millis(60));
    assert!(w.lock_on(), "Caps Lock works natively after Auri stops");
    w.tap(CAPS);
    std::thread::sleep(Duration::from_millis(60));
    assert!(!w.lock_on());
}

#[test]
fn a_modified_keyboard_left_behind_is_restored_by_the_next_start() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let display = std::env::var("DISPLAY").unwrap();
    let w = World::new();
    // What a killed Auri leaves: modified keyboard, saved original.
    capslock::neutralize(&display).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    w.tap(CAPS);
    assert!(!w.lock_on(), "neutralized");
    // A running owner's change is not undone by someone else...
    assert_eq!(capslock::restore(&display, Who::Owner(1)).unwrap(), Restored::InUse);
    assert_eq!(capslock::restore(&display, Who::IfOwnerGone).unwrap(), Restored::Done, "...but its own process may");
    std::thread::sleep(Duration::from_millis(200));
    let t = Instant::now();
    w.tap(CAPS);
    std::thread::sleep(Duration::from_millis(60));
    assert!(w.lock_on(), "restored after {:?}", t.elapsed());
    w.tap(CAPS);
    assert_eq!(capslock::restore(&display, Who::IfOwnerGone).unwrap(), Restored::Nothing, "a second restore has nothing to do");
    // A file from another server (no owner recorded on this one) is stale: removed, not loaded.
    let state = capslock::state_path(&display).unwrap();
    std::fs::write(&state, "not a keyboard description").unwrap();
    assert_eq!(capslock::restore(&display, Who::IfOwnerGone).unwrap(), Restored::Nothing);
    assert!(!state.exists());
}

#[test]
fn a_key_typed_between_two_presses_of_the_auri_key_is_not_a_double_press() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.app_presses();
    seen(&rx);
    // Insert alone, a letter, and at once Insert held for a chord: all within
    // the time of a double press.
    w.tap(INSERT);
    w.tap('x' as u32);
    w.chord(INSERT, &[' ' as u32]);
    assert_eq!(seen(&rx), vec!["key cancels=true", "command mode.toggle x1"]);
    assert_eq!(w.app_presses(), vec!['x' as u32], "neither Insert nor the chord key reaches the application");
    // The same key with another modifier is another chord, not a repetition.
    std::thread::sleep(Duration::from_millis(450));
    w.key(true, INSERT);
    w.key(true, SHIFT_L);
    w.tap(TAB);
    w.key(false, SHIFT_L);
    w.tap(TAB);
    w.key(false, INSERT);
    let commands: Vec<String> = seen(&rx).into_iter().filter(|e| e.starts_with("command") || e == "unbound").collect();
    assert_eq!(commands.len(), 2, "{commands:?}");
    assert!(commands[1].ends_with(" x1"), "{commands:?}");
    backend.stop();
}

#[test]
fn caps_lock_that_cannot_be_the_auri_key_keeps_locking() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let display = std::env::var("DISPLAY").unwrap();
    let state = capslock::state_path(&display).unwrap();
    let w = World::new();
    assert!(!w.lock_on(), "the test session starts with Caps Lock off");
    let (other, _) = x11rb::connect(None).unwrap();
    let caps = w.code(CAPS);
    other.grab_key(false, w.root, ModMask::ANY, caps, GrabMode::ASYNC, GrabMode::ASYNC).unwrap().check().unwrap();

    let (backend, _rx) = start(vec![AuriKey::Insert, AuriKey::CapsLock]);
    let backend = backend.expect("backend starts with the key it could take");
    assert_eq!(backend.warnings().len(), 1, "{:?}", backend.warnings());
    assert!(!state.exists(), "the keyboard is left as it was");
    w.tap(CAPS);
    std::thread::sleep(Duration::from_millis(60));
    assert!(w.lock_on(), "Caps Lock still locks while Auri runs without it");
    w.tap(CAPS);
    std::thread::sleep(Duration::from_millis(60));
    assert!(!w.lock_on());
    backend.stop();
    other.ungrab_key(caps, w.root, ModMask::ANY).unwrap().check().unwrap();
}
