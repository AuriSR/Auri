//! Who is served: the greeting, the admission, the one client, its silence.

use super::*;
use crate::core::{MAX_EARLY, MAX_WAITING, MAX_WAITING_PER_USER};
use auri_inputd_proto::{Goodbye, Released, HEARTBEAT_INTERVAL, HEARTBEAT_TIMEOUT, HELLO_TIMEOUT, VERDICT_TIMEOUT};

/// The one message of a goodbye, and that the connection is closed after it.
fn goodbye(actions: &[Action], conn: ConnId) -> Goodbye {
    assert_eq!(actions.last(), Some(&Action::Close { conn }), "the connection is closed after the goodbye");
    match said_to(actions, conn).last() {
        Some(HelperMessage::Goodbye { reason, .. }) => *reason,
        other => panic!("no goodbye: {other:?}"),
    }
}

#[test]
fn a_client_that_says_hello_is_asked_about_and_then_welcomed_with_the_times_of_the_protocol() {
    let mut rig = Rig::new();
    assert_eq!(rig.give(Input::Connected { conn: 7, uid: 1000, front: false }), []);
    let hello = rig.give(Input::Message { conn: 7, message: ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE } });
    assert_eq!(hello, [Action::Admit { conn: 7 }], "nothing is said before the admission has answered");
    let admitted = rig.give(Input::Admission { conn: 7, answer: Answer::Admitted { front: true } });
    let millis = |d: Duration| u16::try_from(d.as_millis()).unwrap();
    let welcome = HelperMessage::Welcome {
        features: Features::NONE,
        version: PROTOCOL_VERSION,
        verdict_ms: millis(VERDICT_TIMEOUT),
        heartbeat_ms: millis(HEARTBEAT_INTERVAL),
        silence_ms: millis(HEARTBEAT_TIMEOUT),
    };
    assert_eq!(admitted, [Action::Send { conn: 7, message: welcome }]);
}

#[test]
fn a_connection_that_does_not_say_hello_in_time_is_dropped() {
    let mut rig = Rig::new();
    rig.give(Input::Connected { conn: 7, uid: 1000, front: false });
    assert_eq!(rig.pass(HELLO_TIMEOUT - ms(1)), []);
    assert_eq!(goodbye(&rig.pass(ms(1)), 7), Goodbye::Silent);
    assert!(!rig.core.has_connections());
    assert_eq!(rig.core.deadline(), None, "nothing is left to wait for");
}

#[test]
fn what_is_not_the_greeting_ends_the_connection() {
    // (what is said first, the goodbye it earns)
    let cases = [
        (ClientMessage::Hello { version: PROTOCOL_VERSION + 1, features: Features::NONE }, Goodbye::Version),
        (ClientMessage::Hello { version: 0, features: Features::NONE }, Goodbye::Version),
        (ClientMessage::Start, Goodbye::Malformed),
        (ClientMessage::Heartbeat { count: 1 }, Goodbye::Malformed),
        (ClientMessage::Emit { tag: 1, code: 30, pressed: true }, Goodbye::Malformed),
    ];
    for (first, reason) in cases {
        let mut rig = Rig::new();
        rig.give(Input::Connected { conn: 7, uid: 1000, front: false });
        assert_eq!(goodbye(&rig.give(Input::Message { conn: 7, message: first.clone() }), 7), reason, "{first:?}");
        assert!(!rig.core.has_connections());
    }
    // A frame that is no message, before the greeting and after it.
    let mut rig = Rig::new();
    rig.give(Input::Connected { conn: 7, uid: 1000, front: false });
    assert_eq!(goodbye(&rig.give(Input::Malformed { conn: 7 }), 7), Goodbye::Malformed);
    let mut rig = Rig::served();
    assert_eq!(goodbye(&rig.give(Input::Malformed { conn: CLIENT }), CLIENT), Goodbye::Malformed);
    // Hello is said once.
    let mut rig = Rig::served();
    assert_eq!(goodbye(&rig.say(ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE }), CLIENT), Goodbye::Malformed);
}

#[test]
fn the_admission_s_no_and_its_failure_are_passed_on() {
    for (answer, reason) in
        [(Answer::Refused("the session is not in front".into()), Goodbye::Refused), (Answer::Failed("no login manager".into()), Goodbye::Failed)]
    {
        let mut rig = Rig::new();
        rig.give(Input::Connected { conn: 7, uid: 1000, front: false });
        rig.give(Input::Message { conn: 7, message: ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE } });
        assert_eq!(goodbye(&rig.give(Input::Admission { conn: 7, answer }), 7), reason);
    }
    // An admission that never answers does not keep the connection for ever.
    let mut rig = Rig::new();
    rig.give(Input::Connected { conn: 7, uid: 1000, front: false });
    rig.give(Input::Message { conn: 7, message: ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE } });
    assert_eq!(rig.pass(HELLO_TIMEOUT), [], "the time to say Hello is over with the Hello");
    assert_eq!(goodbye(&rig.pass(Timing::default().admission), 7), Goodbye::Failed);
    // An answer about a connection that has not said Hello is nobody's.
    let mut rig = Rig::new();
    rig.give(Input::Connected { conn: 7, uid: 1000, front: false });
    assert_eq!(rig.give(Input::Admission { conn: 7, answer: Answer::Admitted { front: true } }), []);
}

#[test]
fn what_a_client_says_before_it_is_welcome_is_answered_after_the_welcome() {
    let mut rig = Rig::new();
    rig.give(Input::Connected { conn: CLIENT, uid: 1000, front: false });
    rig.say(ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE });
    assert_eq!(rig.say(ClientMessage::Heartbeat { count: 5 }), []);
    assert_eq!(rig.say(ClientMessage::Start), []);
    let admitted = rig.give(Input::Admission { conn: CLIENT, answer: Answer::Admitted { front: true } });
    let messages = said(&admitted);
    assert!(matches!(messages[0], HelperMessage::Welcome { .. }));
    assert_eq!(messages[1], HelperMessage::Heartbeat { count: 5 });
    assert_eq!(done(&admitted), [Action::Watch, Action::MakeVirtual], "the Start is honoured");

    // Not more than a few messages are kept for it.
    let mut rig = Rig::new();
    rig.give(Input::Connected { conn: CLIENT, uid: 1000, front: false });
    rig.say(ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE });
    for count in 0..MAX_EARLY {
        assert_eq!(rig.say(ClientMessage::Heartbeat { count: u32::try_from(count).unwrap() }), []);
    }
    assert_eq!(goodbye(&rig.say(ClientMessage::Heartbeat { count: 99 }), CLIENT), Goodbye::Malformed);
}

#[test]
fn only_so_many_connections_wait_and_only_so_many_of_one_user() {
    let mut rig = Rig::new();
    for conn in 0..MAX_WAITING_PER_USER as ConnId {
        assert_eq!(rig.give(Input::Connected { conn, uid: 1000, front: false }), []);
    }
    assert_eq!(goodbye(&rig.give(Input::Connected { conn: 100, uid: 1000, front: false }), 100), Goodbye::Busy);
    // Another user is not kept out by them.
    assert_eq!(rig.give(Input::Connected { conn: 101, uid: 1001, front: false }), []);
    // Nor for ever: all in all the helper keeps account of a fixed number.
    let mut rig = Rig::new();
    for conn in 0..MAX_WAITING as ConnId {
        assert_eq!(rig.give(Input::Connected { conn, uid: u32::try_from(conn).unwrap(), front: false }), []);
    }
    assert_eq!(goodbye(&rig.give(Input::Connected { conn: 100, uid: 5000, front: false }), 100), Goodbye::Busy);
    // A connection that ended has made room.
    assert_eq!(rig.give(Input::Disconnected { conn: 0 }), [Action::Close { conn: 0 }]);
    assert_eq!(rig.give(Input::Connected { conn: 102, uid: 5000, front: false }), []);
}

#[test]
fn users_not_in_front_cannot_fill_the_room_of_the_user_in_front() {
    let mut rig = Rig::new();
    // Four users that keep as many connections waiting as each may.
    for conn in 0..MAX_WAITING as ConnId {
        let uid = 2000 + u32::try_from(conn).unwrap() / u32::try_from(MAX_WAITING_PER_USER).unwrap();
        assert_eq!(rig.give(Input::Connected { conn, uid, front: false }), []);
    }
    assert_eq!(goodbye(&rig.give(Input::Connected { conn: 100, uid: 3000, front: false }), 100), Goodbye::Busy);
    // The screen reader of the user in front still says hello and is served.
    assert_eq!(rig.give(Input::Connected { conn: 101, uid: 1000, front: true }), []);
    rig.give(Input::Message { conn: 101, message: ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE } });
    let welcomed = rig.give(Input::Admission { conn: 101, answer: Answer::Admitted { front: true } });
    assert!(said_to(&welcomed, 101).iter().any(|m| matches!(m, HelperMessage::Welcome { .. })), "{welcomed:?}");
    // Within their own limit.
    for conn in 102..102 + MAX_WAITING_PER_USER as ConnId {
        rig.give(Input::Connected { conn, uid: 1000, front: true });
    }
    assert_eq!(goodbye(&rig.give(Input::Connected { conn: 200, uid: 1000, front: true }), 200), Goodbye::Busy);
}

#[test]
fn a_second_client_is_told_that_another_is_served() {
    let mut rig = Rig::served();
    assert_eq!(goodbye(&rig.welcome(2, 1000, true), 2), Goodbye::Busy);
    assert_eq!(
        rig.say(ClientMessage::Heartbeat { count: 3 }),
        [Action::Send { conn: CLIENT, message: HelperMessage::Heartbeat { count: 3 } }],
        "the first is still served"
    );
}

#[test]
fn a_client_of_the_session_in_front_replaces_one_whose_session_is_not() {
    // (the old client's session is in front, the newcomer's is, the newcomer takes over)
    for (old_front, new_front, replaced) in [(true, true, false), (true, false, false), (false, false, false), (false, true, true)] {
        let mut rig = Rig::capturing();
        rig.give(Input::Session { conn: CLIENT, front: old_front });
        let actions = rig.welcome(2, 1001, new_front);
        if replaced {
            let to_old = said_to(&actions, CLIENT);
            assert!(matches!(to_old.last(), Some(HelperMessage::Goodbye { reason: Goodbye::Replaced, .. })), "{to_old:?}");
            assert!(actions.contains(&Action::Close { conn: CLIENT }));
            assert!(matches!(said_to(&actions, 2).last(), Some(HelperMessage::Welcome { .. })));
            assert!(actions.contains(&Action::DropVirtual), "nothing of the old client's is kept");
            // The newcomer is the client now.
            let beat = rig.give(Input::Message { conn: 2, message: ClientMessage::Heartbeat { count: 9 } });
            assert_eq!(said_to(&beat, 2), [HelperMessage::Heartbeat { count: 9 }]);
        } else {
            assert_eq!(goodbye(&actions, 2), Goodbye::Busy, "old in front {old_front}, new in front {new_front}");
        }
    }
}

#[test]
fn a_heartbeat_is_answered_with_its_count_and_anything_said_counts_as_alive() {
    let mut rig = Rig::served();
    assert_eq!(said(&rig.say(ClientMessage::Heartbeat { count: 41 })), [HelperMessage::Heartbeat { count: 41 }]);
    assert_eq!(said(&rig.say(ClientMessage::Heartbeat { count: u32::MAX })), [HelperMessage::Heartbeat { count: u32::MAX }]);
    // A verdict for nothing is as good as a heartbeat.
    rig.pass(HEARTBEAT_TIMEOUT - ms(1));
    assert_eq!(rig.verdict(77, true), []);
    assert_eq!(rig.pass(HEARTBEAT_TIMEOUT - ms(1)), []);
    assert_eq!(goodbye(&rig.pass(ms(1)), CLIENT), Goodbye::Silent);
}

#[test]
fn a_silent_client_is_let_go_of_and_everything_with_it() {
    let mut rig = Rig::capturing();
    rig.say(ClientMessage::Heartbeat { count: 0 });
    rig.press(30);
    rig.verdict(1, false);
    let actions = rig.pass(HEARTBEAT_TIMEOUT);
    assert_eq!(goodbye(&actions, CLIENT), Goodbye::Silent);
    assert_eq!(
        done(&actions),
        [
            Action::Write { code: 30, pressed: false },
            Action::Ungrab { device: KEYBOARD },
            Action::Unwatch,
            Action::DropVirtual,
            Action::Close { conn: CLIENT }
        ]
    );
    assert!(!rig.core.holds_keyboards());
    assert!(!said(&actions).iter().any(|m| matches!(m, HelperMessage::Released { .. })), "the goodbye says it all");
}

#[test]
fn a_client_that_is_gone_is_let_go_of_without_a_word() {
    let mut rig = Rig::capturing();
    rig.press(42);
    rig.verdict(1, false);
    let actions = rig.give(Input::Disconnected { conn: CLIENT });
    assert_eq!(said(&actions), []);
    assert_eq!(
        actions,
        [
            Action::Write { code: 42, pressed: false },
            Action::Ungrab { device: KEYBOARD },
            Action::Unwatch,
            Action::DropVirtual,
            Action::Close { conn: CLIENT }
        ]
    );
    assert!(!rig.core.has_connections());
    // The next client starts from nothing.
    rig.welcome(2, 1000, true);
    assert_eq!(done(&rig.give(Input::Message { conn: 2, message: ClientMessage::Start })), [Action::Watch, Action::MakeVirtual]);
}

#[test]
fn stopping_says_goodbye_to_everyone_and_serves_nobody_new() {
    let mut rig = Rig::capturing();
    rig.give(Input::Connected { conn: 2, uid: 1000, front: false });
    let actions = rig.give(Input::Shutdown);
    assert!(matches!(said_to(&actions, CLIENT).last(), Some(HelperMessage::Goodbye { reason: Goodbye::Shutdown, .. })));
    assert!(matches!(said_to(&actions, 2).last(), Some(HelperMessage::Goodbye { reason: Goodbye::Shutdown, .. })));
    assert!(actions.contains(&Action::Ungrab { device: KEYBOARD }) && actions.contains(&Action::DropVirtual));
    assert!(!rig.core.has_connections() && !rig.core.holds_keyboards());
    assert_eq!(goodbye(&rig.give(Input::Connected { conn: 3, uid: 1000, front: false }), 3), Goodbye::Shutdown);
}

#[test]
fn the_silence_of_a_machine_that_sleeps_is_not_the_client_s() {
    let mut rig = Rig::capturing();
    let asleep = rig.give(Input::Sleep { coming: true });
    assert!(said(&asleep).contains(&HelperMessage::Released { reason: Released::Sleep }));
    assert_eq!(rig.pass(HEARTBEAT_TIMEOUT * 3), [], "nobody is dropped while the machine sleeps");
    rig.give(Input::Sleep { coming: false });
    assert_eq!(said(&rig.pass(HEARTBEAT_TIMEOUT - ms(1))), [], "the client has the whole time again after the wake");
    assert_eq!(goodbye(&rig.pass(ms(1)), CLIENT), Goodbye::Silent);
}

#[test]
fn what_is_said_on_a_connection_nobody_knows_is_nothing() {
    let mut rig = Rig::served();
    for input in [
        Input::Message { conn: 9, message: ClientMessage::Start },
        Input::Malformed { conn: 9 },
        Input::Disconnected { conn: 9 },
        Input::Session { conn: 9, front: false },
        Input::Admission { conn: 9, answer: Answer::Admitted { front: true } },
    ] {
        assert_eq!(rig.give(input.clone()), [], "{input:?}");
    }
}
