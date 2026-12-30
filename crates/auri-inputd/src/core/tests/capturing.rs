//! The keyboards: when they are taken, and when they are given back.

use super::*;
use crate::core::MAX_DEVICES;
use auri_inputd_proto::{DeviceState, Released, VIRTUAL_SETTLE};

fn keyboard(device: DeviceId) -> Input {
    Input::Appeared { device, name: format!("keyboard {device}"), kind: Kind::Keyboard }
}

fn device(id: DeviceId, state: DeviceState) -> HelperMessage {
    HelperMessage::Device { id, state, name: format!("keyboard {id}") }
}

#[test]
fn start_makes_the_virtual_keyboard_and_gives_the_desktop_its_time_before_any_keyboard_is_taken() {
    let mut rig = Rig::served();
    assert_eq!(rig.say(ClientMessage::Start), [Action::Watch, Action::MakeVirtual]);
    assert_eq!(rig.give(keyboard(1)), [], "found, and not taken yet");
    assert_eq!(rig.pass(VIRTUAL_SETTLE - ms(1)), []);
    let taken = rig.pass(ms(1));
    assert_eq!(taken, [Action::Grab { device: 1 }, Action::Send { conn: CLIENT, message: device(1, DeviceState::Held) }]);
    // A keyboard that is plugged in later is taken as it comes.
    assert_eq!(done(&rig.give(keyboard(2))), [Action::Grab { device: 2 }]);
    // A second Start changes nothing.
    assert_eq!(rig.say(ClientMessage::Start), []);
}

#[test]
fn a_keyboard_is_taken_only_when_none_of_its_keys_is_down() {
    let mut rig = Rig::served();
    rig.say(ClientMessage::Start);
    rig.give(keyboard(1));
    // The user holds two keys of it while the desktop is given its time.
    assert_eq!(rig.press(42), [], "a key of a keyboard that is not held is the desktop's");
    rig.press(30);
    assert_eq!(rig.pass_alive(VIRTUAL_SETTLE), [], "not taken: two keys are down");
    assert_eq!(rig.release(30), [], "one is still down");
    let taken = rig.release(42);
    assert_eq!(done(&taken), [Action::Grab { device: 1 }], "taken the moment the last key goes up");
    assert_eq!(said(&taken), [device(1, DeviceState::Held)]);
}

#[test]
fn a_keyboard_with_a_key_down_that_nobody_read_going_down_is_tried_again() {
    let mut rig = Rig::served();
    rig.say(ClientMessage::Start);
    rig.give(keyboard(1));
    // The device layer looks at the keyboard itself, and says no.
    rig.grabs.insert(1, GrabOutcome::KeysDown);
    assert_eq!(rig.pass(VIRTUAL_SETTLE), [Action::Grab { device: 1 }]);
    assert!(!rig.core.holds_keyboards());
    // The key goes up: tried at once.
    rig.grabs.clear();
    assert_eq!(done(&rig.release(30)), [Action::Grab { device: 1 }]);
    assert!(rig.core.holds_keyboards());

    // And without anything read from it, after a while.
    let mut rig = Rig::served();
    rig.say(ClientMessage::Start);
    rig.give(keyboard(1));
    rig.grabs.insert(1, GrabOutcome::KeysDown);
    rig.pass(VIRTUAL_SETTLE);
    rig.say(ClientMessage::Heartbeat { count: 0 });
    rig.grabs.clear();
    let retry = Timing::default().grab_retry;
    assert_eq!(rig.pass(retry - ms(1)), []);
    assert_eq!(done(&rig.pass(ms(1))), [Action::Grab { device: 1 }]);
}

#[test]
fn the_client_is_told_what_becomes_of_every_keyboard() {
    let mut rig = Rig::served();
    rig.say(ClientMessage::Start);
    // One that is left alone is told of at once.
    let ignored = rig.give(Input::Appeared { device: 5, name: "keyboard 5".into(), kind: Kind::Ignored });
    assert_eq!(ignored, [Action::Send { conn: CLIENT, message: device(5, DeviceState::Ignored) }]);
    rig.give(keyboard(1));
    rig.give(keyboard(2));
    rig.grabs.insert(2, GrabOutcome::Busy);
    let settled = rig.pass(VIRTUAL_SETTLE);
    assert_eq!(said(&settled), [device(1, DeviceState::Held), device(2, DeviceState::Busy)]);
    assert!(!settled.contains(&Action::Grab { device: 5 }), "what is left alone is never taken");

    // One that another program holds is tried again, and told of once.
    let retry = Timing::default().busy_retry;
    assert_eq!(rig.pass_alive(retry), [Action::Grab { device: 2 }]);
    rig.grabs.clear();
    assert_eq!(said(&rig.pass_alive(retry)), [device(2, DeviceState::Held)]);

    // One that goes is told of, whatever it was.
    for id in [1, 2, 5] {
        assert_eq!(said(&rig.give(Input::Vanished { device: id })), [device(id, DeviceState::Gone)]);
    }
    assert!(!rig.core.holds_keyboards());
    // One that was found and never told of goes without a word.
    rig.grabs.insert(3, GrabOutcome::KeysDown);
    rig.give(keyboard(3));
    assert_eq!(rig.give(Input::Vanished { device: 3 }), []);
    // One that is gone when it is to be taken.
    rig.grabs.insert(4, GrabOutcome::Gone);
    assert_eq!(rig.give(keyboard(4)), [Action::Grab { device: 4 }]);
    assert_eq!(rig.give(Input::Vanished { device: 4 }), [], "it was forgotten with the answer");
}

#[test]
fn the_helper_keeps_account_of_a_fixed_number_of_devices() {
    let mut rig = Rig::capturing();
    let mut taken = 0;
    for id in 100..100 + 2 * MAX_DEVICES as DeviceId {
        taken += done(&rig.give(keyboard(id))).len();
    }
    assert_eq!(taken, MAX_DEVICES - 1, "the bench keyboard is one of them");
}

#[test]
fn the_lock_lights_are_told_once_capture_is_wanted_and_whenever_they_change() {
    let mut rig = Rig::served();
    assert_eq!(rig.give(Input::Lights { num: true, caps: false, scroll: false }), [], "nobody asked yet");
    rig.say(ClientMessage::Start);
    let lights = |num, caps, scroll| HelperMessage::Locks { num, caps, scroll };
    assert_eq!(said(&rig.give(Input::Lights { num: true, caps: false, scroll: false })), [lights(true, false, false)]);
    assert_eq!(rig.give(Input::Lights { num: true, caps: false, scroll: false }), [], "the same again is not news");
    assert_eq!(said(&rig.give(Input::Lights { num: true, caps: true, scroll: false })), [lights(true, true, false)]);
    // After a new start they are told again, changed or not.
    rig.say(ClientMessage::Stop);
    rig.say(ClientMessage::Start);
    assert_eq!(said(&rig.give(Input::Lights { num: true, caps: true, scroll: false })), [lights(true, true, false)]);
}

#[test]
fn stop_gives_everything_back_and_is_confirmed_even_when_nothing_was_held() {
    let mut rig = Rig::capturing();
    rig.give(Input::Appeared { device: 5, name: "keyboard 5".into(), kind: Kind::Ignored });
    let stopped = rig.say(ClientMessage::Stop);
    assert_eq!(done(&stopped), [Action::Ungrab { device: KEYBOARD }, Action::Unwatch], "the virtual keyboard stays for the next start");
    let gone = |id: DeviceId, name: &str| HelperMessage::Device { id, state: DeviceState::Gone, name: name.into() };
    assert_eq!(said(&stopped), [gone(KEYBOARD, "keyboard"), gone(5, "keyboard 5"), HelperMessage::Released { reason: Released::Stopped }]);
    assert!(!rig.core.holds_keyboards());
    assert_eq!(rig.say(ClientMessage::Stop), [Action::Send { conn: CLIENT, message: HelperMessage::Released { reason: Released::Stopped } }]);
    // A key read late from a keyboard that was given back is nobody's.
    assert_eq!(rig.press(30), []);

    // The next start has the virtual keyboard already, and the desktop has
    // had it for long: nothing to wait for.
    assert_eq!(rig.say(ClientMessage::Start), [Action::Watch]);
    assert_eq!(done(&rig.give(keyboard(8))), [Action::Grab { device: 8 }]);
}

#[test]
fn capture_leaves_with_the_session_and_comes_back_with_it() {
    let mut rig = Rig::capturing();
    rig.press(30);
    rig.verdict(1, false);
    let left = rig.give(Input::Session { conn: CLIENT, front: false });
    assert_eq!(done(&left), [Action::Write { code: 30, pressed: false }, Action::Ungrab { device: KEYBOARD }, Action::Unwatch]);
    assert_eq!(said(&left).last(), Some(&HelperMessage::Released { reason: Released::Background }));
    assert_eq!(rig.give(Input::Session { conn: CLIENT, front: false }), [], "said twice, done once");
    rig.pass_alive(ms(5000));

    // Back in front: the desktop gets its time again, having only now got
    // its input devices back.
    assert_eq!(rig.give(Input::Session { conn: CLIENT, front: true }), [Action::Watch]);
    rig.give(keyboard(2));
    assert_eq!(rig.pass(VIRTUAL_SETTLE - ms(1)), []);
    assert_eq!(done(&rig.pass(ms(1))), [Action::Grab { device: 2 }]);
}

#[test]
fn a_start_while_the_session_is_not_in_front_waits_for_it() {
    let mut rig = Rig::served();
    rig.give(Input::Session { conn: CLIENT, front: false });
    assert_eq!(said(&rig.say(ClientMessage::Start)), [HelperMessage::Released { reason: Released::Background }]);
    assert_eq!(rig.give(Input::Session { conn: CLIENT, front: true }), [Action::Watch, Action::MakeVirtual]);

    // A stop meanwhile is a stop: nothing comes back by itself after it.
    let mut rig = Rig::served();
    rig.give(Input::Session { conn: CLIENT, front: false });
    rig.say(ClientMessage::Start);
    assert_eq!(said(&rig.say(ClientMessage::Stop)), [HelperMessage::Released { reason: Released::Stopped }]);
    assert_eq!(rig.give(Input::Session { conn: CLIENT, front: true }), []);
}

#[test]
fn capture_is_let_go_of_before_the_machine_sleeps_and_comes_back_after_it() {
    let mut rig = Rig::capturing();
    let asleep = rig.give(Input::Sleep { coming: true });
    assert_eq!(done(&asleep), [Action::Ungrab { device: KEYBOARD }, Action::Unwatch]);
    assert_eq!(said(&asleep).last(), Some(&HelperMessage::Released { reason: Released::Sleep }));
    assert_eq!(rig.give(Input::Sleep { coming: true }), []);
    // A start while it sleeps is told to wait.
    rig.say(ClientMessage::Stop);
    assert_eq!(said(&rig.say(ClientMessage::Start)), [HelperMessage::Released { reason: Released::Sleep }]);
    assert_eq!(rig.give(Input::Sleep { coming: false }), [Action::Watch]);
    rig.give(keyboard(2));
    assert_eq!(rig.pass(VIRTUAL_SETTLE - ms(1)), [], "the keyboards may be new after a sleep: the desktop gets its time");
    assert_eq!(done(&rig.pass(ms(1))), [Action::Grab { device: 2 }]);

    // Asleep and not in front: both have to be over.
    let mut rig = Rig::capturing();
    rig.give(Input::Sleep { coming: true });
    rig.give(Input::Session { conn: CLIENT, front: false });
    assert_eq!(rig.give(Input::Sleep { coming: false }), []);
    assert_eq!(rig.give(Input::Session { conn: CLIENT, front: true }), [Action::Watch]);
    let mut rig = Rig::capturing();
    rig.give(Input::Session { conn: CLIENT, front: false });
    rig.give(Input::Sleep { coming: true });
    assert_eq!(rig.give(Input::Session { conn: CLIENT, front: true }), []);
    assert_eq!(rig.give(Input::Sleep { coming: false }), [Action::Watch]);
}

#[test]
fn a_virtual_keyboard_that_cannot_be_made_ends_capture() {
    let mut rig = Rig::served();
    rig.virtual_works = false;
    let failed = rig.say(ClientMessage::Start);
    assert_eq!(done(&failed), [Action::Watch, Action::MakeVirtual, Action::Unwatch]);
    assert_eq!(said(&failed), [HelperMessage::Released { reason: Released::VirtualKeyboard }]);
    // Only a new start tries again.
    rig.virtual_works = true;
    assert_eq!(rig.pass_alive(ms(3000)), []);
    assert_eq!(rig.say(ClientMessage::Start), [Action::Watch, Action::MakeVirtual]);
}

#[test]
fn a_virtual_keyboard_that_breaks_ends_capture_without_another_write() {
    let mut rig = Rig::capturing();
    rig.press(30);
    rig.verdict(1, false);
    rig.press(31);
    let broken = rig.give(Input::Virtual { ready: false });
    assert_eq!(done(&broken), [Action::Ungrab { device: KEYBOARD }, Action::Unwatch, Action::DropVirtual], "nothing is written to what is broken");
    assert_eq!(said(&broken).last(), Some(&HelperMessage::Released { reason: Released::VirtualKeyboard }));
    assert_eq!(rig.say(ClientMessage::Start), [Action::Watch, Action::MakeVirtual], "a new one is made for the next start");
}

#[test]
fn a_keyboard_that_vanishes_has_its_keys_released() {
    let mut rig = Rig::capturing();
    rig.give(keyboard(2));
    rig.press(42);
    rig.press(30);
    rig.give(Input::Key { device: 2, code: 31, value: KeyValue::Press });
    for seq in 1..=3 {
        rig.verdict(seq, false);
    }
    let gone = rig.give(Input::Vanished { device: KEYBOARD });
    assert_eq!(typed(&gone), [(30, false), (42, false)], "its keys go up, the other keyboard's stay");
    assert_eq!(said(&gone), [HelperMessage::Device { id: KEYBOARD, state: DeviceState::Gone, name: "keyboard".into() }]);
    assert!(rig.core.capture.is_out(31) && !rig.core.capture.is_out(30));

    // A press of it that still waits is typed whole when it is passed on.
    let mut rig = Rig::capturing();
    rig.press(30);
    assert_eq!(typed(&rig.give(Input::Vanished { device: KEYBOARD })), []);
    assert_eq!(typed(&rig.verdict(1, false)), [(30, true), (30, false)]);
}

#[test]
fn an_answer_that_comes_after_capture_ended_gives_the_keyboard_back() {
    let mut rig = Rig::served();
    assert_eq!(rig.give(Input::Grab { device: 3, outcome: GrabOutcome::Grabbed }), [Action::Ungrab { device: 3 }]);
    assert_eq!(rig.give(Input::Grab { device: 3, outcome: GrabOutcome::Busy }), []);
    let mut rig = Rig::new();
    assert_eq!(rig.give(Input::Grab { device: 3, outcome: GrabOutcome::Grabbed }), [Action::Ungrab { device: 3 }]);
    assert_eq!(rig.give(Input::Virtual { ready: true }), [Action::DropVirtual], "made for a client that has left");
}

#[test]
fn a_keyboard_a_program_made_is_told_apart_only_to_a_client_that_asked() {
    for (features, state) in [(Features::NONE, DeviceState::Ignored), (Features::POINTER, DeviceState::Ignored), (Features::PROGRAMS, DeviceState::Program)] {
        let mut rig = Rig::capturing_with(features);
        let told = rig.give(Input::Appeared { device: 9, name: "keyboard 9".into(), kind: Kind::Program });
        assert_eq!(told, [Action::Send { conn: CLIENT, message: device(9, state) }], "{features:?}");
        // It is never taken, and what is left alone for another reason is told of as before.
        let told = rig.give(Input::Appeared { device: 8, name: "keyboard 8".into(), kind: Kind::Ignored });
        assert_eq!(told, [Action::Send { conn: CLIENT, message: device(8, DeviceState::Ignored) }]);
    }
}
