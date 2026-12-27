//! The keys that go on to the application after all, and the shortcut that
//! is asked for: the two times the usual rules do not hold.

use super::*;
use crate::x11::Captured;
use std::sync::mpsc::TryRecvError;

fn gesture(text: &str) -> Captured {
    Captured::Gesture(Gesture::parse(text).unwrap())
}

#[test]
fn the_next_key_goes_to_the_application_whatever_auri_would_do_with_it() {
    let mut k = Keys::us();
    k.mask(MOVING);
    // A key of a group that is on: the application's, once.
    k.machine.pass_next();
    assert_eq!(k.press(c::H), "passed: key Typing cancels=true");
    assert_eq!(k.release(c::H), "released");
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x1");
    // A chord: every key pressed until all of them are up.
    k.machine.pass_next();
    assert_eq!(k.press(c::LEFT_SHIFT), "passed: key Modifier cancels=false");
    assert_eq!(k.tap(c::H), "passed: key Typing cancels=true");
    assert_eq!(k.tap(c::DOWN), "passed: key Move { unit: Line, select: true } cancels=true", "Shift is still down: the next key is not over");
    k.release(c::LEFT_SHIFT);
    assert_eq!(k.tap(c::DOWN), "kept: command browse.next x1");
    // The Auri key itself, and a key pressed with it: it holds nothing.
    k.machine.pass_next();
    assert_eq!(k.press(c::INSERT), "passed: modifier held=false, key Other cancels=true");
    assert_eq!(k.tap(c::T), "passed: key Typing cancels=true");
    assert_eq!(k.release(c::INSERT), "");
    // Afterwards everything is Auri's again.
    assert_eq!(k.press(c::INSERT), "kept: modifier held=true");
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1");
    assert_eq!(k.release(c::INSERT), "modifier held=false");
    // Caps Lock as the Auri key locks when it is the next key, and Auri is told.
    let mut k = Keys::new("us", "", "", &[AuriKey::CapsLock]);
    k.machine.pass_next();
    assert_eq!(k.tap(c::CAPS_LOCK), "passed: capslock on=true");
    assert_eq!(k.tap(c::CAPS_LOCK), "kept: modifier held=true");
}

#[test]
fn the_next_key_is_the_application_s_also_while_the_auri_key_is_held() {
    let mut k = Keys::us();
    // Auri+F2, as Auri answers it, and F2 held until the keyboard repeats it.
    k.press(c::INSERT);
    assert_eq!(k.press(c::F2), "kept: command input.pass-next-key x1");
    k.machine.pass_next();
    assert_eq!(k.repeat(c::F2), "");
    assert_eq!(k.release(c::F2), "", "the key that asked for it is no part of it");
    // The next key the user presses is the application's, and that one only.
    assert_eq!(k.press(c::T), "passed: key Typing cancels=true");
    assert_eq!(k.release(c::T), "released");
    // The Auri key is still held: T with it is a chord again.
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1");
    // Let go of, it holds the keyboard no longer.
    assert_eq!(k.release(c::INSERT), "modifier held=false");
    assert_eq!(k.tap(c::T), "passed: key Typing cancels=true");
}

#[test]
fn a_key_kept_for_a_command_goes_on_to_the_application_once() {
    let mut k = Keys::us();
    k.mask(MOVING);
    // H runs its command; while it is still held, the command finds that it is the application's.
    assert_eq!(k.press(c::H), "kept: command nav.heading.next x1");
    let at = k.now;
    assert_eq!(k.machine.pass_taken(at, k.now), Some(vec![(c::H, true), (c::H, false)]), "typed at once: it is not down for the application");
    // Held on, it runs nothing more, and asking again passes nothing more.
    assert!(k.hold(1000).is_empty());
    assert_eq!(k.machine.pass_taken(at, k.now), None);
    assert_eq!(k.release(c::H), "");
    assert_eq!(k.machine.pass_taken(at, k.now), None);
    // And H is Auri's again.
    k.wait(DOUBLE + 100);
    assert_eq!(k.press(c::H), "kept: command nav.heading.next x1");
    // A time at which no key ran a command passes nothing.
    assert_eq!(k.machine.pass_taken(k.now + Duration::from_millis(3), k.now), None);
    k.release(c::H);
    // Let go of before its command asks: it goes on all the same, once.
    let at = k.now - Duration::from_millis(10);
    assert_eq!(k.machine.pass_taken(at, k.now), Some(vec![(c::H, true), (c::H, false)]));
    assert_eq!(k.machine.pass_taken(at, k.now), None);
    // The command a repetition of the key ran passes the key as well.
    k.press(c::DOWN);
    assert_eq!(k.hold(500), ["command browse.next x1"]);
    assert_eq!(k.machine.pass_taken(k.now, k.now), Some(vec![(c::DOWN, true), (c::DOWN, false)]));
    assert!(k.hold(1000).is_empty());
    // A chord with the Auri key was never the application's.
    k.release(c::DOWN);
    k.press(c::INSERT);
    k.press(c::T);
    assert_eq!(k.machine.pass_taken(k.now, k.now), None);
}

#[test]
fn a_key_passed_on_comes_with_the_modifiers_it_was_pressed_with() {
    let mut k = Keys::us();
    k.mask(MOVING);
    // Shift+H, both let go of before the command asks: Shift is pressed for it, and let go of after it.
    k.press(c::LEFT_SHIFT);
    assert_eq!(k.press(c::H), "kept: command nav.heading.previous x1");
    let at = k.now;
    k.release(c::H);
    k.release(c::LEFT_SHIFT);
    assert_eq!(k.machine.pass_taken(at, k.now), Some(vec![(c::LEFT_SHIFT, true), (c::H, true), (c::H, false), (c::LEFT_SHIFT, false)]));
    // Shift still held: the key alone, with it.
    k.wait(DOUBLE + 100);
    k.press(c::RIGHT_SHIFT);
    k.press(c::H);
    assert_eq!(k.machine.pass_taken(k.now, k.now), Some(vec![(c::H, true), (c::H, false)]));
}

#[test]
fn a_key_the_helper_passed_on_before_auri_answered_is_not_typed_again() {
    let mut k = Keys::us();
    k.mask(MOVING);
    assert_eq!(k.press(c::H), "kept: command nav.heading.next x1");
    // The answer came too late for the helper: the application has the key.
    k.machine.expired(k.seq);
    assert_eq!(k.machine.pass_taken(k.now, k.now), None);
    assert!(k.hold(1000).is_empty(), "and it does not repeat for Auri: the desktop repeats it for the application");
    // One that was answered in time is not touched by it.
    k.release(c::H);
    k.wait(DOUBLE + 100);
    k.press(c::H);
    k.machine.expired(k.seq - 2);
    assert!(k.machine.pass_taken(k.now, k.now).is_some());
}

#[test]
fn the_next_shortcut_is_captured_runs_nothing_and_reaches_no_application() {
    let mut k = Keys::us();
    k.mask(MOVING);
    let (_, shortcut) = k.machine.start_capture().expect("none is asked for yet");
    assert!(k.machine.start_capture().is_none(), "one at a time");
    // A chord with the Auri key that is bound to a command: captured, not run.
    assert_eq!(k.press(c::INSERT), "kept");
    assert_eq!(shortcut.try_recv(), Err(TryRecvError::Empty), "Auri's own key is waited through");
    assert_eq!(k.press(c::T), "kept");
    assert_eq!(shortcut.try_recv(), Ok(gesture("auri+t")));
    assert_eq!(k.release(c::T), "");
    assert_eq!(k.release(c::INSERT), "", "it was never held as the modifier");
    // Keys that only modify are waited through; the key with them is the
    // shortcut, a key of a group that is on like any other.
    let (_, shortcut) = k.machine.start_capture().unwrap();
    assert_eq!(k.press(c::LEFT_CTRL), "kept");
    assert_eq!(k.press(c::LEFT_SHIFT), "kept");
    assert_eq!(shortcut.try_recv(), Err(TryRecvError::Empty));
    assert_eq!(k.press(c::H), "kept");
    assert_eq!(shortcut.try_recv(), Ok(gesture("control+shift+h")));
    // The modifiers Auri kept are let go of for no one: no key followed them.
    for code in [c::H, c::LEFT_SHIFT, c::LEFT_CTRL] {
        assert_eq!(k.key(code, KeyValue::Release), Decision::default(), "{code}");
    }
    // Escape alone gives up; with a modifier it is a shortcut like any other.
    let (_, shortcut) = k.machine.start_capture().unwrap();
    assert_eq!(k.tap(c::ESC), "kept");
    assert_eq!(shortcut.try_recv(), Ok(Captured::Cancelled));
    let (_, shortcut) = k.machine.start_capture().unwrap();
    k.press(c::LEFT_ALT);
    k.tap(c::ESC);
    k.release(c::LEFT_ALT);
    assert_eq!(shortcut.try_recv(), Ok(gesture("alt+escape")));
    // Afterwards everything is as before: keys reach the application, the keys of the groups run commands.
    assert_eq!(k.tap(c::A), "passed: key Typing cancels=true");
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x1");
}

#[test]
fn an_auri_key_pressed_as_one_asking_ends_counts_in_the_next() {
    // Input help asks for one key after another, each for a while: the
    // Auri key goes down in one asking, the key with it in the next.
    let mut k = Keys::us();
    let (asking, _) = k.machine.start_capture().unwrap();
    assert_eq!(k.press(c::INSERT), "kept");
    k.machine.give_up_capture(asking);
    let (_, shortcut) = k.machine.start_capture().unwrap();
    assert_eq!(k.press(c::N1), "kept");
    assert_eq!(shortcut.try_recv(), Ok(gesture("auri+1")));
    k.release(c::N1);
    k.release(c::INSERT);
    // Let go of meanwhile, it counts no more.
    let (_, shortcut) = k.machine.start_capture().unwrap();
    k.tap(c::T);
    assert_eq!(shortcut.try_recv(), Ok(gesture("t")));
}

#[test]
fn an_auri_key_that_was_down_before_the_shortcut_was_asked_for_is_no_part_of_it() {
    let mut k = Keys::us();
    // The chord that asks for it, its Auri key still held.
    k.press(c::INSERT);
    k.press(c::F2);
    let (_, shortcut) = k.machine.start_capture().unwrap();
    k.release(c::F2);
    assert_eq!(k.press(c::H), "kept");
    assert_eq!(shortcut.try_recv(), Ok(gesture("h")));
    assert_eq!(k.release(c::INSERT), "modifier held=false");
    k.release(c::H);
    // Pressed and let go of while it is asked for, it is none either: only held with the key.
    let (_, shortcut) = k.machine.start_capture().unwrap();
    k.tap(c::INSERT);
    k.tap(c::T);
    assert_eq!(shortcut.try_recv(), Ok(gesture("t")));
}

#[test]
fn a_shortcut_that_is_given_up_or_never_comes_leaves_the_keys_as_they_were() {
    let mut k = Keys::us();
    let (first, shortcut) = k.machine.start_capture().unwrap();
    k.machine.give_up_capture(first);
    assert_eq!(shortcut.try_recv(), Err(TryRecvError::Disconnected), "whoever waits finds that nothing comes");
    assert_eq!(k.tap(c::A), "passed: key Typing cancels=true");
    // One given up late leaves the one asked for after it alone.
    let (second, shortcut) = k.machine.start_capture().unwrap();
    k.machine.give_up_capture(first);
    assert_ne!(first, second);
    assert_eq!(k.tap(c::A), "kept");
    assert_eq!(shortcut.try_recv(), Ok(gesture("a")));
    // The helper lets go of the keyboards while one is asked for: none comes.
    let (_, shortcut) = k.machine.start_capture().unwrap();
    k.machine.all_up(k.now);
    assert_eq!(shortcut.try_recv(), Err(TryRecvError::Disconnected));
    assert!(k.machine.start_capture().is_some(), "and another can be asked for");
}
