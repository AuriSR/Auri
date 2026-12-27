//! Remote Access in a Wayland session: the keys sent to another computer,
//! and those another computer sends.

use super::*;

/// With the commands Remote Access keeps local, and one that is not.
fn remote() -> Keys {
    let mut keys = Keys::us();
    keys.machine.set_keymap(keymap(&[("auri+alt+tab", "remote.switch-control"), ("auri+t", "read.window-title")]));
    keys
}

#[test]
fn every_key_goes_to_the_other_computer_but_the_one_that_brings_them_back() {
    let mut k = remote();
    assert_eq!(k.press(c::INSERT), "kept: modifier held=true");
    assert_eq!(k.press(c::LEFT_ALT), "kept");
    assert_eq!(k.press(c::TAB), "kept: command remote.switch-control x1");
    assert!(k.machine.send_keys(true));
    // The chord that switched is let go of here: none of it went there.
    assert_eq!((k.release(c::TAB), k.release(c::LEFT_ALT), k.release(c::INSERT)), (String::new(), String::new(), "modifier held=false".into()));
    // A key goes there, its repeats and its release too; an Auri chord that is not kept local as well.
    assert_eq!(k.press(c::A), "kept: remote key 30 pressed=true");
    assert_eq!(k.repeat(c::A), "remote key 30 pressed=true");
    assert_eq!(k.release(c::A), "remote key 30 pressed=false");
    assert_eq!(k.press(c::INSERT), "kept: remote key 110 pressed=true");
    assert_eq!(k.press(c::T), "kept: remote key 20 pressed=true");
    assert_eq!(k.release(c::T), "remote key 20 pressed=false");
    // The switch, with the Auri key held: run here, and its release stays here.
    assert_eq!(k.press(c::LEFT_ALT), "kept: remote key 56 pressed=true");
    assert_eq!(k.press(c::TAB), "kept: command remote.switch-control x1");
    assert!(k.machine.send_keys(false));
    assert_eq!((k.release(c::TAB), k.release(c::LEFT_ALT), k.release(c::INSERT)), (String::new(), String::new(), String::new()));
    // The keys are this computer's again.
    assert!(k.press(c::A).starts_with("passed"), "{}", k.release(c::A));
}

#[test]
fn a_key_another_computer_sends_is_typed_or_runs_auri_s_command() {
    let mut k = remote();
    let now = k.now;
    let typed = k.machine.remote_typed(c::A, true, now);
    assert_eq!((typed.keep, typed.emit), (false, vec![(c::A, true)]));
    // Pressed again, it is held down: the desktop repeats it.
    assert_eq!(k.machine.remote_typed(c::A, true, now).emit, vec![]);
    assert_eq!(k.machine.remote_typed(c::A, false, now).emit, vec![(c::A, false)]);
    // Auri's own chord runs here, and nothing is typed of it.
    let insert = k.machine.remote_typed(c::INSERT, true, now);
    assert_eq!((insert.keep, told(insert.events)), (true, vec!["modifier held=true".to_string()]));
    let t = k.machine.remote_typed(c::T, true, now);
    assert_eq!((t.emit, told(t.events)), (vec![], vec!["command read.window-title x1".to_string()]));
    assert_eq!(k.machine.remote_typed(c::T, false, now).emit, vec![]);
    assert_eq!(told(k.machine.remote_typed(c::INSERT, false, now).events), vec!["modifier held=false".to_string()]);
    // A release of what was never pressed does nothing.
    assert_eq!(k.machine.remote_typed(c::S, false, now), Decision::default());
}

#[test]
fn the_letters_a_key_from_the_other_computer_is_found_by_are_those_of_the_layout() {
    // Where an American keyboard has Q, a French one has A.
    assert_eq!(Keys::us().machine.letters().get(&c::Q), Some(&'q'));
    assert_eq!(Keys::new("fr", "", "", &[AuriKey::Insert]).machine.letters().get(&c::Q), Some(&'a'));
}
