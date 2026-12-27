//! The key helper backend against a helper that is none.
//!
//! The real helper holds the keyboards of the seat, which no test may do.
//! Here the test itself is the helper: it listens on a socket in a
//! directory of its own and speaks the frames of `auri-inputd-proto`, so
//! these tests run anywhere, beside each other, and touch no keyboard.
//!
//! How the client is admitted, and what it says of a helper that is not
//! there, is tested here; the keys in `helper/keys.rs`; the heartbeat, the
//! ways the helper lets go, and the end of the connection in
//! `helper/lifecycle.rs`. What a key means is tested without a socket, key
//! by key, beside the code that decides it (`src/helper/*_tests.rs`).

#[path = "helper/keys.rs"]
mod keys;
#[path = "helper/lifecycle.rs"]
mod lifecycle;
#[path = "helper/support.rs"]
mod support;

use auri_input::helper::{HelperBackend, Layer, Passer, Releaser};
use auri_input::InputError;
use auri_inputd_proto::{ClientMessage, Goodbye, HelperMessage, PROTOCOL_VERSION};
use std::os::unix::net::UnixListener;
use std::time::{Duration, Instant};
use support::*;

/// Why the backend did not start, as the user is told.
fn refusal(result: Result<HelperBackend, InputError>) -> String {
    match result {
        Err(e @ InputError::Helper(_)) => e.to_string(),
        Err(other) => panic!("another kind of error: {other}"),
        Ok(_) => panic!("the backend started"),
    }
}

#[test]
fn a_helper_that_is_not_there_is_said_in_words_the_user_can_act_on() {
    // No socket: the helper is not installed, or not running.
    let place = Place::new();
    let why = refusal(HelperBackend::start(config(place.socket.clone(), "us"), |_| {}));
    assert!(why.starts_with("the key helper: it is not installed or not running"), "{why}");
    assert!(why.contains(place.socket.to_str().unwrap()), "{why}");
    // A socket nobody listens on: it was running, and is not.
    drop(UnixListener::bind(&place.socket).unwrap());
    let why = refusal(HelperBackend::start(config(place.socket.clone(), "us"), |_| {}));
    assert!(why.starts_with("the key helper: it is not running (nothing listens at"), "{why}");
}

#[test]
fn a_helper_that_does_not_serve_auri_says_why() {
    for (reason, text, said) in [
        (Goodbye::Refused, "the session is not in front", "it does not serve this session"),
        (Goodbye::Busy, "", "it is serving another program"),
        (Goodbye::Version, "", "another version of its protocol"),
        (Goodbye::Failed, "no keyboard could be opened", "something failed in it"),
    ] {
        let fake = Fake::new();
        let (backend, _, rx) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
            assert_eq!(helper.hear(), ClientMessage::Hello { version: PROTOCOL_VERSION });
            helper.say(HelperMessage::Goodbye { reason, text: text.into() });
        });
        let why = refusal(backend);
        assert!(why.contains(said), "{why}");
        assert!(why.contains(text), "what the helper adds is said too: {why}");
        assert_eq!(told_meanwhile(&rx), Vec::<String>::new(), "a backend that never started reports nothing");
    }
}

#[test]
fn a_helper_that_answers_wrongly_is_not_taken_for_one() {
    // It ends the connection without a word.
    let fake = Fake::new();
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.hear();
        helper.hang_up();
    });
    assert!(refusal(backend).contains("closed the connection without a word"));
    // It welcomes Auri in a version Auri does not speak.
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.hear();
        helper.say(HelperMessage::Welcome { version: PROTOCOL_VERSION + 1, verdict_ms: 100, heartbeat_ms: 500, silence_ms: 2000 });
    });
    assert!(refusal(backend).contains("update both together"));
    // What answers is no helper: a message that is no welcome, and bytes that are no message.
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.hear();
        helper.say(HelperMessage::Heartbeat { count: 1 });
    });
    assert!(refusal(backend).contains("something else"));
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.hear();
        helper.say_raw(&[2, 0x7f, 0]);
    });
    assert!(refusal(backend).contains("something else"));
}

#[test]
fn a_helper_that_does_not_answer_is_waited_for_a_few_seconds_at_most() {
    let fake = Fake::new();
    let before = Instant::now();
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.hear();
    });
    assert!(refusal(backend).contains("it did not answer within 3 seconds"));
    assert!(before.elapsed() < PATIENCE);
}

#[test]
fn the_client_greets_is_admitted_and_asks_for_the_keys() {
    let fake = Fake::new();
    // `admit` hears the greeting first, and the request for the keys only after the welcome.
    let (backend, mut helper, rx) = started(&fake);
    assert_eq!(backend.warnings(), Vec::<String>::new());
    // Keys are answered from then on.
    assert!(!helper.tap(A));
    assert_eq!(told(&rx, 2), ["key Typing cancels=true", "released"]);
    // What came with the welcome in one piece is read as well.
    backend.stop();
    let (backend, mut helper, rx) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        assert_eq!(helper.hear(), ClientMessage::Hello { version: PROTOCOL_VERSION });
        let mut at_once = HelperMessage::Welcome { version: PROTOCOL_VERSION, verdict_ms: 100, heartbeat_ms: 500, silence_ms: 2000 }.encode();
        at_once.extend(HelperMessage::Locks { num: true, caps: false, scroll: false }.encode());
        helper.say_raw(&at_once);
        assert_eq!(helper.hear(), ClientMessage::Start);
    });
    let backend = backend.expect("the backend starts");
    // Num Lock was on in what came with the welcome: the keypad's Insert types a digit.
    assert!(!helper.tap(KP_0));
    assert_eq!(told(&rx, 2), ["key Typing cancels=true", "released"]);
    helper.idle(Duration::from_millis(50));
    drop(backend);
}

#[test]
fn the_handles_go_to_whatever_thread_needs_them() {
    // The guardian, the state owner and the commands each hold one, on threads of their own.
    fn shared<T: Send + Sync + 'static>() {}
    shared::<HelperBackend>();
    shared::<Layer>();
    shared::<Passer>();
    shared::<Releaser>();
    fn sent<T: Send + 'static>() {}
    sent::<auri_input::helper::Capture>();
}
