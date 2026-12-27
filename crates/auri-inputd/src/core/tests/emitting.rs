//! The keys the client has typed for it.

use super::*;
use auri_inputd_proto::keys::{INSERT, LEFT_ALT, POWER, RIGHT_ALT, SLEEP, SUSPEND, SYSRQ, WAKEUP};
use auri_inputd_proto::{Emitted, EMIT_BURST, EMIT_PER_SECOND, VIRTUAL_SETTLE};

const A: u16 = 30;
const B: u16 = 48;

impl Rig {
    /// Asks for a key to be typed: the answer, and what was typed.
    fn emit(&mut self, code: u16, pressed: bool) -> (Emitted, Vec<(u16, bool)>) {
        let actions = self.say(ClientMessage::Emit { tag: 5, code, pressed });
        match said(&actions).as_slice() {
            [HelperMessage::Emitted { tag: 5, outcome }] => (*outcome, typed(&actions)),
            other => panic!("one answer, with the tag of the question: {other:?}"),
        }
    }
}

#[test]
fn a_key_is_typed_for_the_client_and_answered_with_its_tag() {
    let mut rig = Rig::capturing();
    assert_eq!(rig.emit(INSERT, true), (Emitted::Out, vec![(INSERT, true)]));
    assert_eq!(rig.emit(INSERT, false), (Emitted::Out, vec![(INSERT, false)]));
    let tagged = rig.say(ClientMessage::Emit { tag: 0xdead_beef, code: A, pressed: true });
    assert_eq!(said(&tagged), [HelperMessage::Emitted { tag: 0xdead_beef, outcome: Emitted::Out }]);
}

#[test]
fn nothing_is_typed_while_the_helper_does_not_capture_for_the_client() {
    // Before any start.
    let mut rig = Rig::served();
    assert_eq!(rig.emit(A, true), (Emitted::NotCapturing, vec![]));
    // While the desktop is given its time: it may not read the virtual keyboard yet.
    rig.say(ClientMessage::Start);
    assert_eq!(rig.emit(A, true), (Emitted::NotCapturing, vec![]));
    rig.pass(VIRTUAL_SETTLE);
    assert_eq!(rig.emit(A, true), (Emitted::Out, vec![(A, true)]));
    // After a stop, and while the session is not in front.
    rig.say(ClientMessage::Stop);
    assert_eq!(rig.emit(A, false), (Emitted::NotCapturing, vec![]));
    rig.say(ClientMessage::Start);
    rig.give(Input::Session { conn: CLIENT, front: false });
    assert_eq!(rig.emit(A, true), (Emitted::NotCapturing, vec![]));
}

#[test]
fn only_the_keys_of_a_keyboard_are_typed_and_never_the_machine_s_own() {
    let mut rig = Rig::capturing();
    for code in [0, SYSRQ, POWER, SLEEP, WAKEUP, SUSPEND, 249, 0x110, 0x2ff, u16::MAX] {
        assert_eq!(rig.emit(code, true), (Emitted::RefusedKey, vec![]), "{code}");
        assert_eq!(rig.emit(code, false), (Emitted::RefusedKey, vec![]), "{code}");
    }
}

#[test]
fn a_key_is_down_once_and_goes_up_only_when_it_is_down() {
    let mut rig = Rig::capturing();
    assert_eq!(rig.emit(A, false), (Emitted::RefusedKey, vec![]), "it is not down");
    assert_eq!(rig.emit(A, true).0, Emitted::Out);
    assert_eq!(rig.emit(A, true), (Emitted::RefusedKey, vec![]), "it is down already");
    assert_eq!(rig.emit(A, false).0, Emitted::Out);

    // Down because the user holds it, and the client passed it on.
    rig.press(B);
    rig.verdict(1, false);
    assert_eq!(rig.emit(B, true), (Emitted::RefusedKey, vec![]));
    // The client may let go of it for the user; the user's own release is
    // then nothing more.
    assert_eq!(rig.emit(B, false), (Emitted::Out, vec![(B, false)]));
    assert_eq!(typed(&rig.release(B)), []);

    // A key the client holds down goes up when the helper lets go.
    rig.emit(A, true);
    assert_eq!(typed(&rig.say(ClientMessage::Stop)), [(A, false)]);
}

#[test]
fn the_client_may_have_a_burst_typed_and_then_so_many_keys_a_second() {
    let mut rig = Rig::capturing();
    let mut typed_keys = 0;
    let mut press = true;
    // Far more than the burst, at one instant.
    for _ in 0..EMIT_BURST * 2 {
        match rig.emit(A, press).0 {
            Emitted::Out => {
                typed_keys += 1;
                press = !press;
            }
            Emitted::TooMany => {}
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(typed_keys, EMIT_BURST);
    assert_eq!(rig.emit(A, press), (Emitted::TooMany, vec![]));
    // A key that is refused for another reason costs nothing, and is not
    // let through either.
    assert_eq!(rig.emit(POWER, true).0, Emitted::RefusedKey);

    // Time gives keys back, at the rate of the protocol: a tenth of a
    // second is worth a tenth of the keys of a second.
    rig.pass(ms(100));
    let mut after = 0;
    while rig.emit(A, press).0 == Emitted::Out {
        after += 1;
        press = !press;
    }
    assert_eq!(after, EMIT_PER_SECOND / 10);
    // Parts of a key add up.
    rig.pass(ms(5));
    assert_eq!(rig.emit(A, press).0, Emitted::TooMany);
    rig.pass(ms(5));
    assert_eq!(rig.emit(A, press).0, Emitted::Out);
    press = !press;
    // And never more than the burst, however long the client was quiet.
    rig.pass_alive(ms(60_000));
    let mut after = 0;
    while rig.emit(A, press).0 == Emitted::Out {
        after += 1;
        press = !press;
    }
    assert_eq!(after, EMIT_BURST);
}

#[test]
fn no_key_is_typed_for_the_client_while_the_kernel_takes_keys_as_commands() {
    for alt in [LEFT_ALT, RIGHT_ALT] {
        let mut rig = Rig::capturing();
        // The user holds Alt and presses Print Screen, and the client passes
        // both on: from now on the kernel takes the next key as a command
        // for the machine, B for a restart among them.
        rig.press(alt);
        rig.verdict(1, false);
        assert_eq!(rig.emit(B, true).0, Emitted::Out, "Alt alone is nothing");
        rig.emit(B, false);
        rig.press(SYSRQ);
        rig.verdict(2, false);
        assert_eq!(rig.emit(B, true), (Emitted::RefusedKey, vec![]));
        // Print Screen going up does not end it: the Alt going up does.
        rig.release(SYSRQ);
        assert_eq!(rig.emit(B, true), (Emitted::RefusedKey, vec![]));
        // A release is always let through: it cannot be a command.
        rig.release(alt);
        assert_eq!(rig.emit(B, true), (Emitted::Out, vec![(B, true)]));
    }

    // Print Screen without an Alt down is a key like any other.
    let mut rig = Rig::capturing();
    rig.press(SYSRQ);
    rig.verdict(1, false);
    assert_eq!(rig.emit(B, true).0, Emitted::Out);

    // The Alt may be one the client typed itself.
    let mut rig = Rig::capturing();
    rig.emit(LEFT_ALT, true);
    rig.press(SYSRQ);
    rig.verdict(1, false);
    assert_eq!(rig.emit(B, true).0, Emitted::RefusedKey);
    assert_eq!(rig.emit(LEFT_ALT, false).0, Emitted::Out);
    assert_eq!(rig.emit(B, true).0, Emitted::Out);

    // With both Alts down, it ends when the last goes up.
    let mut rig = Rig::capturing();
    rig.press(LEFT_ALT);
    rig.press(RIGHT_ALT);
    rig.press(SYSRQ);
    for seq in 1..=3 {
        rig.verdict(seq, false);
    }
    rig.release(LEFT_ALT);
    assert_eq!(rig.emit(B, true).0, Emitted::RefusedKey);
    rig.release(RIGHT_ALT);
    assert_eq!(rig.emit(B, true).0, Emitted::Out);
}
