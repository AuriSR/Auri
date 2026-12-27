//! The keys of a held keyboard: what the client is told, and the order in
//! which what it passes on is typed.

use super::*;
use crate::core::MAX_QUEUE;
use auri_inputd_proto::keys::{LEFT_CTRL, LEFT_SHIFT};
use auri_inputd_proto::{Goodbye, VERDICT_TIMEOUT};

const A: u16 = 30;
const S: u16 = 31;
const D: u16 = 32;

#[test]
fn every_key_is_told_in_the_order_read_and_counted_from_one() {
    let mut rig = Rig::capturing();
    let mut told = Vec::new();
    told.extend(said(&rig.press(A)));
    told.extend(said(&rig.key(A, KeyValue::Repeat)));
    told.extend(said(&rig.press(LEFT_SHIFT)));
    told.extend(said(&rig.release(A)));
    told.extend(said(&rig.release(LEFT_SHIFT)));
    assert_eq!(
        told,
        [
            key_message(1, A, KeyValue::Press),
            key_message(2, A, KeyValue::Repeat),
            key_message(3, LEFT_SHIFT, KeyValue::Press),
            key_message(4, A, KeyValue::Release),
            key_message(5, LEFT_SHIFT, KeyValue::Release),
        ],
        "only a press asks"
    );
    // The count is the client's: the next client starts at one again.
    rig.give(Input::Disconnected { conn: CLIENT });
    rig.welcome(CLIENT, 1000, true);
    rig.say(ClientMessage::Start);
    rig.give(Input::Appeared { device: 7, name: "keyboard".into(), kind: Kind::Keyboard });
    rig.pass(Timing::default().settle);
    let first = rig.give(Input::Key { device: 7, code: A, value: KeyValue::Press });
    assert_eq!(said(&first), [HelperMessage::Key { seq: 1, device: 7, code: A, value: KeyValue::Press, asks: true }]);
}

#[test]
fn a_kept_key_is_never_typed_and_a_passed_one_is() {
    let mut rig = Rig::capturing();
    rig.press(A);
    assert_eq!(rig.verdict(1, true), []);
    assert_eq!(typed(&rig.key(A, KeyValue::Repeat)), []);
    assert_eq!(typed(&rig.release(A)), [], "the release of a kept key is kept");
    rig.press(S);
    assert_eq!(typed(&rig.verdict(4, false)), [(S, true)]);
    assert_eq!(typed(&rig.key(S, KeyValue::Repeat)), [], "the desktop repeats a key that is down by itself");
    assert_eq!(typed(&rig.release(S)), [(S, false)]);
}

#[test]
fn a_press_goes_out_only_when_every_press_before_it_is_decided() {
    // Three presses, answered in every order: what is typed is always in
    // the order typed.
    for order in [[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]] {
        let mut rig = Rig::capturing();
        rig.press(A);
        rig.press(S);
        rig.press(D);
        let mut out = Vec::new();
        for (answered, seq) in order.into_iter().enumerate() {
            out.extend(typed(&rig.verdict(seq, false)));
            let decided = &order[..=answered];
            let ready = (1..=3).take_while(|seq| decided.contains(seq)).count();
            assert_eq!(out.len(), ready, "after {decided:?} of {order:?}");
        }
        assert_eq!(out, [(A, true), (S, true), (D, true)], "{order:?}");
    }
    // A kept press in front holds the others back as well, until it is decided.
    let mut rig = Rig::capturing();
    rig.press(A);
    rig.press(S);
    assert_eq!(rig.verdict(2, false), []);
    assert_eq!(typed(&rig.verdict(1, true)), [(S, true)]);
    // A verdict said twice, or for a release, or for nothing, changes nothing.
    assert_eq!(rig.verdict(2, true), []);
    assert_eq!(rig.verdict(1, false), []);
    rig.release(S);
    assert_eq!(rig.verdict(3, true), []);
    assert_eq!(rig.verdict(0, false), []);
    assert_eq!(rig.verdict(999, false), []);
}

#[test]
fn the_release_of_a_key_goes_out_as_soon_as_its_own_press_has() {
    // The press is out: the release overtakes a press that still waits.
    let mut rig = Rig::capturing();
    rig.press(A);
    rig.verdict(1, false);
    rig.press(S);
    assert_eq!(typed(&rig.release(A)), [(A, false)], "A is not held down for the desktop to repeat while S waits");
    assert_eq!(typed(&rig.verdict(2, false)), [(S, true)]);

    // The press still waits: the release goes out right behind it.
    let mut rig = Rig::capturing();
    rig.press(A);
    rig.press(S);
    assert_eq!(typed(&rig.release(S)), []);
    assert_eq!(typed(&rig.verdict(2, false)), [], "S waits for A");
    assert_eq!(typed(&rig.verdict(1, false)), [(A, true), (S, true), (S, false)]);
    assert_eq!(typed(&rig.release(A)), [(A, false)]);

    // The press is kept in the end: neither goes out.
    let mut rig = Rig::capturing();
    rig.press(A);
    rig.release(A);
    assert_eq!(rig.verdict(1, true), []);
    // And the key can be pressed again at once.
    rig.press(A);
    assert_eq!(typed(&rig.verdict(3, false)), [(A, true)]);
}

#[test]
fn the_release_of_a_modifier_keeps_its_place() {
    // Shift is let go of before the letter typed with it is decided: the
    // application must still get the capital.
    let mut rig = Rig::capturing();
    rig.press(LEFT_SHIFT);
    rig.verdict(1, false);
    rig.press(A);
    assert_eq!(typed(&rig.release(LEFT_SHIFT)), [], "it waits for the letter");
    rig.press(S);
    assert_eq!(typed(&rig.verdict(2, false)), [(A, true), (LEFT_SHIFT, false)], "then goes, before the letter typed after it");
    assert_eq!(typed(&rig.verdict(4, false)), [(S, true)]);

    // With nothing in front of it, it goes at once.
    let mut rig = Rig::capturing();
    rig.press(LEFT_SHIFT);
    rig.verdict(1, false);
    assert_eq!(typed(&rig.release(LEFT_SHIFT)), [(LEFT_SHIFT, false)]);

    // Its own press still waits, behind another: press and release keep
    // their places among the rest.
    let mut rig = Rig::capturing();
    rig.press(A);
    rig.press(LEFT_CTRL);
    rig.press(S);
    rig.release(LEFT_CTRL);
    rig.press(D);
    for seq in [5, 3, 2] {
        assert_eq!(typed(&rig.verdict(seq, false)), []);
    }
    assert_eq!(typed(&rig.verdict(1, false)), [(A, true), (LEFT_CTRL, true), (S, true), (LEFT_CTRL, false), (D, true)]);

    // A kept modifier's release is kept, in its place or not.
    let mut rig = Rig::capturing();
    rig.press(LEFT_SHIFT);
    rig.verdict(1, true);
    rig.press(A);
    rig.release(LEFT_SHIFT);
    assert_eq!(typed(&rig.verdict(2, false)), [(A, true)]);

    // Pressed again while its release waits: the second press is a press.
    let mut rig = Rig::capturing();
    rig.press(LEFT_SHIFT);
    rig.verdict(1, false);
    rig.press(A);
    rig.release(LEFT_SHIFT);
    assert_eq!(said(&rig.press(LEFT_SHIFT)), [key_message(4, LEFT_SHIFT, KeyValue::Press)]);
    rig.verdict(4, false);
    assert_eq!(typed(&rig.verdict(2, false)), [(A, true), (LEFT_SHIFT, false), (LEFT_SHIFT, true)]);
}

#[test]
fn a_press_that_is_not_answered_in_time_is_passed_on_and_the_client_is_told() {
    let mut rig = Rig::capturing();
    rig.say(ClientMessage::Heartbeat { count: 0 });
    rig.press(A);
    assert_eq!(rig.pass(VERDICT_TIMEOUT - ms(1)), []);
    let expired = rig.pass(ms(1));
    assert_eq!(expired, [Action::Send { conn: CLIENT, message: HelperMessage::Expired { seq: 1 } }, Action::Write { code: A, pressed: true }]);
    assert_eq!(rig.verdict(1, true), [], "a verdict that comes too late changes nothing");
    assert_eq!(typed(&rig.release(A)), [(A, false)]);

    // Each press has its own time, and an expired one frees those behind it
    // that are decided.
    let mut rig = Rig::capturing();
    rig.say(ClientMessage::Heartbeat { count: 0 });
    rig.press(A);
    rig.pass(ms(40));
    rig.press(S);
    rig.verdict(2, false);
    rig.press(D);
    assert_eq!(typed(&rig.pass(ms(60))), [(A, true), (S, true)]);
    assert_eq!(typed(&rig.pass(ms(39))), []);
    assert_eq!(typed(&rig.pass(ms(1))), [(D, true)]);
}

#[test]
fn a_client_that_leaves_presses_unanswered_for_too_long_is_dropped() {
    let mut rig = Rig::capturing();
    // A press every 200 ms, none of them answered, the client alive otherwise.
    let mut actions = Vec::new();
    let mut presses = 0;
    while !actions.iter().any(|a| matches!(a, Action::Close { .. })) {
        assert!(presses < 20, "the client is dropped in the end");
        rig.say(ClientMessage::Heartbeat { count: 0 });
        actions = rig.press(A);
        actions.extend(rig.pass(ms(100)));
        actions.extend(rig.release(A));
        actions.extend(rig.pass(ms(100)));
        presses += 1;
    }
    assert_eq!(presses, 6, "the sixth press is passed on a second after the first was");
    assert!(matches!(said(&actions).last(), Some(HelperMessage::Goodbye { reason: Goodbye::Unanswered, .. })), "{actions:?}");
    assert!(actions.contains(&Action::Ungrab { device: KEYBOARD }));
    assert!(!rig.core.has_connections());
}

#[test]
fn a_press_answered_in_time_starts_the_count_of_unanswered_ones_again() {
    let mut rig = Rig::capturing();
    for round in 0..20 {
        rig.say(ClientMessage::Heartbeat { count: 0 });
        let seq = match said(&rig.press(A)).first() {
            Some(HelperMessage::Key { seq, .. }) => *seq,
            other => panic!("{other:?}"),
        };
        // Every fourth press is answered: never a whole second without one.
        if round % 4 == 3 {
            rig.verdict(seq, false);
        }
        rig.pass(ms(100));
        rig.release(A);
        rig.pass(ms(100));
        assert!(rig.core.has_connections(), "round {round}");
    }
}

#[test]
fn the_queue_of_presses_is_bounded() {
    let mut rig = Rig::capturing();
    // More keys than fit, pressed at one instant and never answered: the
    // oldest are passed on as if their time were up.
    let codes: Vec<u16> = (2..2 + MAX_QUEUE as u16 + 10).collect();
    let mut actions = Vec::new();
    for code in &codes {
        actions.extend(rig.press(*code));
    }
    let expired: Vec<u32> = said(&actions)
        .iter()
        .filter_map(|m| match m {
            HelperMessage::Expired { seq } => Some(*seq),
            _ => None,
        })
        .collect();
    assert_eq!(expired, (1..=10).collect::<Vec<u32>>());
    assert_eq!(typed(&actions), codes[..10].iter().map(|code| (*code, true)).collect::<Vec<_>>(), "in the order typed");
}

#[test]
fn a_key_that_is_down_on_two_keyboards_goes_up_with_the_last() {
    let mut rig = Rig::capturing();
    rig.give(Input::Appeared { device: 2, name: "second".into(), kind: Kind::Keyboard });
    rig.press(A);
    rig.give(Input::Key { device: 2, code: A, value: KeyValue::Press });
    assert_eq!(typed(&rig.verdict(1, false)), [(A, true)]);
    assert_eq!(typed(&rig.verdict(2, false)), [], "it is down already");
    assert_eq!(typed(&rig.release(A)), [], "still down on the other keyboard");
    assert_eq!(typed(&rig.give(Input::Key { device: 2, code: A, value: KeyValue::Release })), [(A, false)]);
}

#[test]
fn what_the_keyboard_cannot_have_meant_is_not_passed_on() {
    let mut rig = Rig::capturing();
    // A release and a repeat of a key that was never read going down.
    assert_eq!(rig.release(A), []);
    assert_eq!(rig.key(A, KeyValue::Repeat), []);
    // A second press of a key that is down.
    rig.press(A);
    assert_eq!(rig.press(A), []);
    // A code that is no key of the virtual keyboard: a button, nothing, too high.
    for code in [0, 0x110, 0x300, u16::MAX] {
        assert_eq!(rig.press(code), [], "{code}");
        assert_eq!(rig.release(code), [], "{code}");
    }
    // A key of a keyboard nobody knows.
    assert_eq!(rig.give(Input::Key { device: 99, code: A, value: KeyValue::Press }), []);
}
