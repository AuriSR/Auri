//! Letting go: the emergency chord, and what happens to the keys that are
//! down, or still wait, whenever the keyboards are given back.

use super::*;
use auri_inputd_proto::keys::{EMERGENCY, ESC, LEFT_CTRL, LEFT_SHIFT, RIGHT_SHIFT};
use auri_inputd_proto::{DeviceState, Released};

const A: u16 = 30;
const S: u16 = 31;
const C: u16 = 46;

#[test]
fn the_emergency_chord_gives_the_keyboards_back_whatever_the_client_does() {
    // The three keys in every order, and the client answering nothing.
    for last in 0..3 {
        let mut rig = Rig::capturing();
        let mut order = EMERGENCY.to_vec();
        order.rotate_left(last);
        let mut told = 0;
        for code in &order[..2] {
            told += said(&rig.press(*code)).len();
        }
        assert_eq!(told, 2, "two keys of the chord are keys like any other");
        let chord = rig.press(order[2]);
        assert_eq!(
            chord,
            [
                Action::Ungrab { device: KEYBOARD },
                Action::Send { conn: CLIENT, message: HelperMessage::Device { id: KEYBOARD, state: DeviceState::Gone, name: "keyboard".into() } },
                Action::Send { conn: CLIENT, message: HelperMessage::Released { reason: Released::Emergency } },
                Action::Unwatch,
            ],
            "the key that completes the chord is told to nobody and typed nowhere, and what waited is dropped"
        );
        assert!(!rig.core.holds_keyboards());
        // The helper does not start again by itself: not when the keys go
        // up, not with time.
        assert_eq!(rig.pass_alive(ms(3000)), []);
        // It does when it is asked to.
        assert_eq!(rig.say(ClientMessage::Start), [Action::Watch]);
    }
}

#[test]
fn the_chord_releases_what_is_down_and_drops_what_waits() {
    let mut rig = Rig::capturing();
    rig.press(LEFT_SHIFT);
    rig.verdict(1, false);
    rig.press(A);
    rig.verdict(2, false);
    rig.press(S);
    rig.press(RIGHT_SHIFT);
    let chord = rig.press(ESC);
    assert_eq!(typed(&chord), [(A, false), (LEFT_SHIFT, false)], "S and the right Shift waited: they are not typed");
    assert_eq!(said(&chord).last(), Some(&HelperMessage::Released { reason: Released::Emergency }));
    // The keys go up on a keyboard that is the desktop's again: nothing of theirs is the helper's.
    assert_eq!(rig.release(ESC), []);
}

#[test]
fn the_chord_counts_keys_across_the_keyboards_that_are_held_and_only_those() {
    let mut rig = Rig::capturing();
    rig.give(Input::Appeared { device: 2, name: "second".into(), kind: Kind::Keyboard });
    rig.press(LEFT_SHIFT);
    rig.give(Input::Key { device: 2, code: RIGHT_SHIFT, value: KeyValue::Press });
    let chord = rig.give(Input::Key { device: 2, code: ESC, value: KeyValue::Press });
    assert_eq!(done(&chord), [Action::Ungrab { device: KEYBOARD }, Action::Ungrab { device: 2 }, Action::Unwatch]);

    // A key that went up again is not part of it.
    let mut rig = Rig::capturing();
    rig.press(LEFT_SHIFT);
    rig.press(RIGHT_SHIFT);
    rig.release(LEFT_SHIFT);
    assert_eq!(said(&rig.press(ESC)), [key_message(4, ESC, KeyValue::Press)]);
    assert!(rig.core.holds_keyboards());

    // Nor is a key of a keyboard that is not held.
    let mut rig = Rig::capturing();
    rig.grabs.insert(2, GrabOutcome::Busy);
    rig.give(Input::Appeared { device: 2, name: "second".into(), kind: Kind::Keyboard });
    rig.press(LEFT_SHIFT);
    rig.press(RIGHT_SHIFT);
    assert_eq!(rig.give(Input::Key { device: 2, code: ESC, value: KeyValue::Press }), []);
    assert!(rig.core.holds_keyboards());
}

#[test]
fn the_chord_is_looked_for_before_anything_else_is_done_with_a_key() {
    // A full queue, a client that answers nothing, a press that is told
    // twice: the chord still gets through.
    let mut rig = Rig::capturing();
    for code in 2..2 + 3 * crate::core::MAX_QUEUE as u16 {
        if !EMERGENCY.contains(&code) {
            rig.press(code);
        }
    }
    rig.press(LEFT_SHIFT);
    rig.press(RIGHT_SHIFT);
    rig.press(RIGHT_SHIFT);
    let chord = rig.press(ESC);
    assert_eq!(said(&chord).last(), Some(&HelperMessage::Released { reason: Released::Emergency }));
    assert!(!rig.core.holds_keyboards());
}

#[test]
fn whenever_the_helper_lets_go_what_waits_is_typed_first_and_then_what_is_down_goes_up() {
    // Whatever makes the helper let go of the keyboards while the client
    // stays: (what happens, the reason the client is given).
    let cases = [
        (Input::Message { conn: CLIENT, message: ClientMessage::Stop }, Released::Stopped),
        (Input::Session { conn: CLIENT, front: false }, Released::Background),
        (Input::Sleep { coming: true }, Released::Sleep),
    ];
    for (input, reason) in cases {
        let mut rig = Rig::capturing();
        rig.press(LEFT_CTRL);
        rig.verdict(1, false);
        rig.press(A);
        rig.verdict(2, false);
        // S is kept, D waits, F waits and is already let go of, G was
        // decided and waits behind D.
        rig.press(S);
        rig.verdict(3, true);
        rig.press(32);
        rig.press(33);
        rig.release(33);
        rig.press(34);
        rig.verdict(7, false);
        let actions = rig.give(input.clone());
        assert_eq!(
            done(&actions),
            [
                // What waited is typed, press and release, in the order
                // typed, while Control is still down.
                Action::Write { code: 32, pressed: true },
                Action::Write { code: 32, pressed: false },
                Action::Write { code: 33, pressed: true },
                Action::Write { code: 33, pressed: false },
                Action::Write { code: 34, pressed: true },
                Action::Write { code: 34, pressed: false },
                // Then what is down goes up, the modifier last.
                Action::Write { code: A, pressed: false },
                Action::Write { code: LEFT_CTRL, pressed: false },
                // And only then the keyboard is given back.
                Action::Ungrab { device: KEYBOARD },
                Action::Unwatch,
            ],
            "{input:?}"
        );
        assert_eq!(said(&actions).last(), Some(&HelperMessage::Released { reason }));
        // Every key is up for the helper as well: nothing is left over for
        // the next capture.
        assert!(!rig.core.capture.is_out(A) && !rig.core.capture.is_out(LEFT_CTRL));
        assert!(rig.core.deadline().is_none_or(|d| d > rig.now + ms(1000)), "no press waits any more");
    }
}

#[test]
fn what_waits_is_typed_with_the_modifiers_it_was_typed_with() {
    // Whatever makes the helper let go, the emergency chord apart.
    let reasons = [
        Input::Message { conn: CLIENT, message: ClientMessage::Stop },
        Input::Session { conn: CLIENT, front: false },
        Input::Sleep { coming: true },
        Input::Disconnected { conn: CLIENT },
        Input::Malformed { conn: CLIENT },
        Input::Shutdown,
    ];
    for input in reasons {
        // Control is held and was passed on, C still waits: the application
        // gets Control+C, and not a C.
        let mut rig = Rig::capturing();
        rig.press(LEFT_CTRL);
        rig.verdict(1, false);
        rig.press(C);
        assert_eq!(typed(&rig.give(input.clone())), [(C, true), (C, false), (LEFT_CTRL, false)], "{input:?}");

        // Control waits as well: it goes down first, stays down for the C,
        // and goes up last.
        let mut rig = Rig::capturing();
        rig.press(LEFT_CTRL);
        rig.press(C);
        assert_eq!(typed(&rig.give(input.clone())), [(LEFT_CTRL, true), (C, true), (C, false), (LEFT_CTRL, false)], "{input:?}");

        // A modifier that was let go of between two keys that wait goes up
        // between them: Shift, A, Shift up, S is "As" for the application.
        let mut rig = Rig::capturing();
        rig.press(LEFT_SHIFT);
        rig.verdict(1, false);
        rig.press(A);
        rig.release(LEFT_SHIFT);
        rig.press(S);
        assert_eq!(typed(&rig.give(input.clone())), [(A, true), (A, false), (LEFT_SHIFT, false), (S, true), (S, false)], "{input:?}");

        // What the client has decided to keep is not typed, wherever it waits.
        let mut rig = Rig::capturing();
        rig.press(A);
        rig.press(S);
        rig.verdict(2, true);
        assert_eq!(typed(&rig.give(input.clone())), [(A, true), (A, false)], "{input:?}");

        // A key that is down already, on a second keyboard, is not pressed
        // a second time, and goes up once.
        let mut rig = Rig::capturing();
        rig.give(Input::Appeared { device: 2, name: "second".into(), kind: Kind::Keyboard });
        rig.press(A);
        rig.verdict(1, false);
        rig.give(Input::Key { device: 2, code: A, value: KeyValue::Press });
        assert_eq!(typed(&rig.give(input.clone())), [(A, false)], "{input:?}");
    }
    // After the emergency chord nothing that waited is typed: the C is dropped.
    let mut rig = Rig::capturing();
    rig.press(LEFT_CTRL);
    rig.verdict(1, false);
    rig.press(C);
    rig.press(LEFT_SHIFT);
    rig.press(RIGHT_SHIFT);
    assert_eq!(typed(&rig.press(ESC)), [(LEFT_CTRL, false)]);
}

#[test]
fn a_client_that_ends_is_let_go_of_the_same_way() {
    // (what ends it, whether it is told anything)
    let cases = [
        (Input::Disconnected { conn: CLIENT }, false),
        (Input::Malformed { conn: CLIENT }, true),
        (Input::Shutdown, true),
        (Input::Message { conn: CLIENT, message: ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE } }, true),
    ];
    for (input, told) in cases {
        let mut rig = Rig::capturing();
        rig.press(LEFT_SHIFT);
        rig.verdict(1, false);
        rig.press(A);
        let actions = rig.give(input.clone());
        assert_eq!(
            done(&actions),
            [
                Action::Write { code: A, pressed: true },
                Action::Write { code: A, pressed: false },
                Action::Write { code: LEFT_SHIFT, pressed: false },
                Action::Ungrab { device: KEYBOARD },
                Action::Unwatch,
                Action::DropVirtual,
                Action::Close { conn: CLIENT },
            ],
            "{input:?}"
        );
        assert_eq!(!said(&actions).is_empty(), told, "{input:?}");
        assert!(!rig.core.holds_keyboards() && !rig.core.has_connections());
    }
}
