//! The keypad of flat review against the isolated X server: Auri's while
//! Num Lock is off, the application's digits while it is on.

use crate::support::*;
use auri_input::AuriKey;
use std::time::Duration;

const KP_HOME: u32 = 0xff95;
const KP_BEGIN: u32 = 0xff9d;
const KP_DOWN: u32 = 0xff99;
const KP_SUBTRACT: u32 = 0xffad;
const KP_ENTER: u32 = 0xff8d;

#[test]
fn the_keypad_reviews_only_while_num_lock_is_off() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    w.num_lock(false);
    assert!(layer.set_mask(REVIEW));
    w.app_presses();
    told(&rx);
    // Num Lock off: the keys of the group are commands, and do not reach the application.
    w.tap(KP_HOME);
    w.tap(KP_SUBTRACT);
    // A key of the keypad the group does not bind is the application's.
    w.tap(KP_DOWN);
    let off = (ours(&rx), w.app_presses());
    // With Caps Lock on they are the same keys.
    w.caps_lock(true);
    w.app_presses();
    w.tap(KP_HOME);
    w.caps_lock(false);
    let capitals = (ours(&rx), w.app_presses());
    // Num Lock on: every one of them is the application's, as if Auri were not there.
    w.num_lock(true);
    w.app_presses();
    told(&rx);
    w.tap(KP_HOME);
    w.tap(KP_SUBTRACT);
    w.tap(KP_BEGIN);
    let on = (ours(&rx), w.app_presses());
    w.num_lock(false);
    // Beside the keys of browse mode that type: with Num Lock on a digit of
    // the keypad is typed to Auri like any other, and runs no review command.
    assert!(layer.set_mask(REVIEW | TYPING));
    w.app_presses();
    told(&rx);
    w.tap(KP_HOME);
    let mut typing = ours(&rx);
    w.num_lock(true);
    told(&rx);
    w.tap(KP_HOME);
    typing.extend(ours(&rx));
    w.num_lock(false);
    // A prompt stands alone: there the keypad is the prompt's.
    assert!(layer.set_mask(REVIEW | PROMPT));
    w.app_presses();
    told(&rx);
    w.tap(KP_DOWN);
    w.tap(KP_ENTER);
    w.tap(KP_HOME);
    let prompt = (ours(&rx), w.app_presses());
    assert!(layer.set_mask(0));
    w.tap(KP_HOME);
    let none_on = w.app_presses();
    backend.stop();
    let none = Vec::<u32>::new();
    assert_eq!(off, (vec!["command review.previous-line x1".to_string(), "command review.toggle x1".into()], vec![KP_DOWN]));
    assert_eq!(capitals, (vec!["command review.previous-line x1".to_string()], vec![CAPS]));
    assert_eq!(on, (vec![], vec![KP_HOME, KP_SUBTRACT, KP_BEGIN]), "the digits were typed into the application");
    assert_eq!(typing, ["command review.previous-line x1", "typed 7"]);
    assert_eq!(prompt, (vec!["command modal.next x1".to_string(), "command modal.accept x1".into()], none));
    assert_eq!(none_on, vec![KP_HOME]);
}

#[test]
fn quick_presses_of_a_review_key_are_counted_and_a_held_key_is_one_press() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.num_lock(false);
    assert!(backend.layer().set_mask(REVIEW));
    told(&rx);
    w.tap(KP_BEGIN);
    w.tap(KP_BEGIN);
    w.tap(KP_BEGIN);
    let thrice = ours(&rx);
    // Another key in between starts the count again; so does waiting.
    w.tap(KP_HOME);
    w.tap(KP_BEGIN);
    std::thread::sleep(std::time::Duration::from_millis(600));
    w.tap(KP_BEGIN);
    let again = ours(&rx);
    backend.stop();
    assert_eq!(thrice, ["command review.current-word x1", "command review.current-word x2", "command review.current-word x3"]);
    assert_eq!(again, ["command review.previous-line x1", "command review.current-word x1", "command review.current-word x1"]);
}

#[test]
fn a_changed_multiple_press_timeout_counts_for_the_review_keys_at_once() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts with a timeout of 400 ms");
    w.num_lock(false);
    assert!(backend.layer().set_mask(REVIEW));
    told(&rx);
    // Longer: presses further apart are counted.
    backend.set_double_press(Duration::from_millis(1500));
    w.tap(KP_BEGIN);
    std::thread::sleep(Duration::from_millis(700));
    w.tap(KP_BEGIN);
    let longer = ours(&rx);
    // Shorter: presses that were near enough before are not.
    backend.set_double_press(Duration::from_millis(150));
    std::thread::sleep(Duration::from_millis(300));
    w.tap(KP_BEGIN);
    std::thread::sleep(Duration::from_millis(300));
    w.tap(KP_BEGIN);
    let shorter = ours(&rx);
    backend.stop();
    assert_eq!(longer, ["command review.current-word x1", "command review.current-word x2"]);
    assert_eq!(shorter, ["command review.current-word x1", "command review.current-word x1"]);
}

#[test]
fn the_auri_key_or_a_chord_between_two_presses_of_a_review_key_starts_the_count_again() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.num_lock(false);
    assert!(backend.layer().set_mask(REVIEW));
    told(&rx);
    let words = || -> Vec<String> { ours(&rx).into_iter().filter(|e| e.contains("current-word")).collect() };
    // A chord with the Auri key in between, all within the time of a double press.
    w.tap(KP_BEGIN);
    w.chord(INSERT, &[KP_HOME]);
    w.tap(KP_BEGIN);
    let chord = words();
    // The Auri key alone in between.
    std::thread::sleep(Duration::from_millis(600));
    w.tap(KP_BEGIN);
    w.tap(INSERT);
    w.tap(KP_BEGIN);
    let alone = words();
    backend.stop();
    assert_eq!(chord, ["command review.current-word x1", "command review.current-word x1"]);
    assert_eq!(alone, ["command review.current-word x1", "command review.current-word x1"]);
}
