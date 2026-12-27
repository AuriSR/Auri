//! Alt, while a group in force binds a key with it: held back from the
//! application until what follows says whose it is.

use super::*;

const ALT: u16 = c::LEFT_ALT;

/// A press: the verdict, the keys typed for the application before it, and what is reported.
fn pressed(k: &mut Keys, code: u16) -> (bool, Vec<(u16, bool)>, Vec<String>) {
    let decision = k.key(code, KeyValue::Press);
    (decision.keep, decision.emit, told(decision.events))
}

/// A release: the keys typed for the application with it.
fn let_go(k: &mut Keys, code: u16) -> Vec<(u16, bool)> {
    k.key(code, KeyValue::Release).emit
}

fn kept(events: &[&str]) -> (bool, Vec<(u16, bool)>, Vec<String>) {
    (true, Vec::new(), events.iter().map(|e| e.to_string()).collect())
}

/// Passed on, after these keys were typed for the application.
fn passed_after(typed: &[(u16, bool)], events: &[&str]) -> (bool, Vec<(u16, bool)>, Vec<String>) {
    (false, typed.to_vec(), events.iter().map(|e| e.to_string()).collect())
}

#[test]
fn alt_is_passed_on_at_once_while_no_group_in_force_binds_a_key_with_it() {
    let mut k = Keys::us();
    // No group on, and groups that bind nothing with Alt.
    for mask in [0, MOVING | TYPING, REVIEW] {
        k.mask(mask);
        assert_eq!(k.press(ALT), "passed: key Modifier cancels=false", "{mask}");
        assert_eq!(let_go(&mut k, ALT), [], "{mask}");
    }
    // The group that does is asked for with a prompt, which silences it.
    k.mask(OPEN | PROMPT);
    assert_eq!(k.tap(ALT), "passed: key Modifier cancels=false");
    // Shift and Control do nothing when they are tapped: passed on at once whatever is bound.
    k.mask(OPEN);
    assert_eq!(k.tap(c::LEFT_SHIFT), "passed: key Modifier cancels=false");
    assert_eq!(k.tap(c::LEFT_CTRL), "passed: key Modifier cancels=true");
    // While the next key is the application's, Alt is too.
    k.machine.pass_next();
    assert_eq!(k.tap(ALT), "passed: key Modifier cancels=false");
    assert_eq!(pressed(&mut k, ALT), kept(&[]), "and afterwards it is held back again");
    k.release(ALT);
    // Where the right Alt is the level-3 modifier it is no Alt, and what it types with a key is typed.
    let mut k = Keys::new("tr", "", "", &[AuriKey::Insert]);
    k.mask(OPEN);
    assert_eq!(k.press(c::RIGHT_ALT), "passed: key Modifier cancels=false");
    assert_eq!(let_go(&mut k, c::RIGHT_ALT), []);
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
}

#[test]
fn an_alt_held_back_never_reaches_the_application_when_the_key_with_it_is_auri_s() {
    let mut k = Keys::us();
    k.mask(OPEN);
    // Alt+Down is a command of the group: neither key is the application's.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    assert_eq!(pressed(&mut k, c::DOWN), kept(&["command focus.open-or-close x1"]));
    assert_eq!(let_go(&mut k, c::DOWN), []);
    assert_eq!(let_go(&mut k, ALT), [], "no key of the application was pressed with it, and it was no tap either");
    // On the American layout the right Alt is an Alt as the left one is.
    assert_eq!(pressed(&mut k, c::RIGHT_ALT), kept(&[]));
    assert_eq!(pressed(&mut k, c::UP), kept(&["command focus.open-or-close x1"]));
    assert_eq!(let_go(&mut k, c::RIGHT_ALT), [], "whichever is let go of first");
    assert_eq!(let_go(&mut k, c::UP), []);
    // The Auri key pressed after it: the Alt is part of the chord, and still nobody else's.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    assert_eq!(pressed(&mut k, c::INSERT), kept(&["modifier held=true"]));
    assert_eq!(pressed(&mut k, c::LEFT_CTRL), passed_after(&[], &[]), "Control is passed on under the Auri key, and takes no Alt with it");
    assert_eq!(pressed(&mut k, c::LEFT), kept(&["command table.read-row x1"]));
    for code in [c::LEFT, c::LEFT_CTRL, c::INSERT, ALT] {
        assert_eq!(let_go(&mut k, code), [], "{code}");
    }
    // While a shortcut is asked for it is kept like every key, and is no tap of its own.
    let (_, shortcut) = k.machine.start_capture().unwrap();
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    assert_eq!(let_go(&mut k, ALT), []);
    drop(shortcut);
}

#[test]
fn an_alt_held_back_goes_down_for_the_application_before_a_key_that_is_passed_on() {
    let mut k = Keys::us();
    k.mask(OPEN | MOVING);
    // Alt+Tab is the desktop's: Alt is typed for it before Tab is passed on.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    assert_eq!(pressed(&mut k, c::TAB), passed_after(&[(ALT, true)], &["key Shortcut cancels=true"]));
    assert_eq!(let_go(&mut k, c::TAB), []);
    // Once: Tab again, with the Alt that is down for the application now.
    assert_eq!(pressed(&mut k, c::TAB), passed_after(&[], &["key Shortcut cancels=true"]));
    assert_eq!(let_go(&mut k, c::TAB), []);
    // A key of the group pressed after it is Auri's all the same.
    assert_eq!(pressed(&mut k, c::DOWN), kept(&["command focus.open-or-close x1"]));
    assert_eq!(let_go(&mut k, c::DOWN), []);
    // The Alt is let go of for the application when the user lets go of it.
    assert_eq!(let_go(&mut k, ALT), [(ALT, false)]);
    // A key of the group first, then one that is passed on: Alt goes down then.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    assert_eq!(pressed(&mut k, c::UP), kept(&["command focus.open-or-close x1"]));
    assert_eq!(let_go(&mut k, c::UP), []);
    assert_eq!(pressed(&mut k, c::F2), passed_after(&[(ALT, true)], &["key Shortcut cancels=true"]));
    assert_eq!(let_go(&mut k, ALT), [(ALT, false)], "let go of before the key: the same");
    assert_eq!(let_go(&mut k, c::F2), []);
    // A modifier that is passed on takes it along too: Alt+Shift is a chord of its own on many desktops.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    assert_eq!(pressed(&mut k, c::LEFT_SHIFT), passed_after(&[(ALT, true)], &["key Modifier cancels=false"]));
    assert_eq!(let_go(&mut k, c::LEFT_SHIFT), []);
    assert_eq!(let_go(&mut k, ALT), [(ALT, false)]);
    // The group is switched off while it is held: the key after it is the application's, with it.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    k.mask(0);
    assert_eq!(pressed(&mut k, c::DOWN), passed_after(&[(ALT, true)], &["key Other cancels=true"]));
    assert_eq!(let_go(&mut k, ALT), [(ALT, false)]);
}

#[test]
fn an_alt_held_back_and_let_go_of_alone_was_a_tap_of_its_own() {
    let mut k = Keys::us();
    k.mask(OPEN);
    // Nothing was pressed with it: the user wants what Alt does by itself, the menu bar.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    assert_eq!(k.repeat(ALT), "", "held a while: the kernel repeating it is no key");
    assert_eq!(let_go(&mut k, ALT), [(ALT, true), (ALT, false)]);
    // Each tap is typed once, the right Alt's as the left one's.
    assert_eq!(pressed(&mut k, c::RIGHT_ALT), kept(&[]));
    assert_eq!(let_go(&mut k, c::RIGHT_ALT), [(c::RIGHT_ALT, true), (c::RIGHT_ALT, false)]);
    assert_eq!(let_go(&mut k, c::RIGHT_ALT), []);
    // It does not arm a double press of the Auri key, and is no part of a row of quick presses.
    k.tap(c::INSERT);
    k.tap(ALT);
    assert_eq!(k.tap(c::INSERT), "kept: modifier held=true");
    // The helper lets go of everything while it is held: nothing is typed afterwards.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    k.machine.all_up(k.now);
    assert_eq!(let_go(&mut k, ALT), []);
    // The helper passed its press on by itself (the answer came too late): the application has it, and gets no second one.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    k.machine.expired(k.seq);
    assert_eq!(let_go(&mut k, ALT), []);
}

#[test]
fn a_key_that_goes_on_after_all_takes_the_alt_that_was_held_back_with_it() {
    let mut k = Keys::us();
    k.mask(OPEN);
    // The combo box takes Alt+Down itself, its command finds: the key goes
    // on while both are still held. Alt goes down for the application and
    // stays down for it as long as the user holds it.
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    assert_eq!(pressed(&mut k, c::DOWN), kept(&["command focus.open-or-close x1"]));
    assert_eq!(k.machine.pass_taken(k.now, k.now), Some(vec![(ALT, true), (c::DOWN, true), (c::DOWN, false)]));
    assert_eq!(let_go(&mut k, c::DOWN), []);
    // The same key again with the Alt that is down now: the key alone.
    k.wait(DOUBLE + 100);
    assert_eq!(pressed(&mut k, c::DOWN), kept(&["command focus.open-or-close x1"]));
    assert_eq!(k.machine.pass_taken(k.now, k.now), Some(vec![(c::DOWN, true), (c::DOWN, false)]));
    assert_eq!(let_go(&mut k, c::DOWN), []);
    assert_eq!(let_go(&mut k, ALT), [(ALT, false)]);
    // Both let go of before the command asks: Alt is pressed for the key and let go of after it.
    k.wait(DOUBLE + 100);
    assert_eq!(pressed(&mut k, ALT), kept(&[]));
    assert_eq!(pressed(&mut k, c::DOWN), kept(&["command focus.open-or-close x1"]));
    let at = k.now;
    assert_eq!(let_go(&mut k, c::DOWN), []);
    assert_eq!(let_go(&mut k, ALT), []);
    assert_eq!(k.machine.pass_taken(at, k.now), Some(vec![(ALT, true), (c::DOWN, true), (c::DOWN, false), (ALT, false)]));
}
