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
#[path = "helper/pointing.rs"]
mod pointing;
#[path = "helper/support.rs"]
mod support;

use auri_input::helper::{HelperBackend, Layer, NotServed, Passer, Pointer, Releaser};
use auri_input::InputError;
use auri_inputd_proto::{ClientMessage, Features, Goodbye, HelperMessage, PROTOCOL_VERSION};
use std::os::unix::net::UnixListener;
use std::time::{Duration, Instant};
use support::*;

/// Why the backend did not start, and the sentence about it for the log.
fn refusal(result: Result<HelperBackend, InputError>) -> (NotServed, String) {
    match result {
        Err(e @ InputError::Helper(why, _)) => (why, e.to_string()),
        Err(other) => panic!("another kind of error: {other}"),
        Ok(_) => panic!("the backend started"),
    }
}

#[test]
fn a_helper_that_is_not_there_is_said_in_words_the_user_can_act_on() {
    // No socket: the helper is not installed, or not running.
    let place = Place::new();
    let (absent, why) = refusal(HelperBackend::start(config(place.socket.clone(), "us"), |_| {}));
    assert_eq!(absent, NotServed::Absent);
    assert!(why.starts_with("the key helper: it is not installed or not running"), "{why}");
    assert!(why.contains(place.socket.to_str().unwrap()), "{why}");
    // A socket nobody listens on: it was running, and is not.
    drop(UnixListener::bind(&place.socket).unwrap());
    let (absent, why) = refusal(HelperBackend::start(config(place.socket.clone(), "us"), |_| {}));
    assert_eq!(absent, NotServed::Absent);
    assert!(why.starts_with("the key helper: it is not running (nothing listens at"), "{why}");
}

#[test]
fn a_helper_that_does_not_serve_auri_says_why() {
    for (reason, text, kind, said) in [
        (Goodbye::Refused, "the session is not in front", NotServed::Refused, "it does not serve this session"),
        (Goodbye::Busy, "", NotServed::Busy, "it is serving another program"),
        (Goodbye::Version, "", NotServed::Version, "another version of its protocol"),
        (Goodbye::Failed, "no keyboard could be opened", NotServed::Failed, "something failed in it"),
        (Goodbye::Shutdown, "", NotServed::Absent, "it is stopping"),
    ] {
        let fake = Fake::new();
        let (backend, _, rx) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
            assert_eq!(helper.hear(), hello());
            helper.say(HelperMessage::Goodbye { reason, text: text.into() });
        });
        let (not_served, why) = refusal(backend);
        assert_eq!(not_served, kind);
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
    assert!(refusal(backend).1.contains("closed the connection without a word"));
    // It welcomes Auri in a version Auri does not speak.
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.hear();
        let features = Features::ALL;
        helper.say(HelperMessage::Welcome { version: PROTOCOL_VERSION + 1, verdict_ms: 100, heartbeat_ms: 500, silence_ms: 2000, features });
    });
    let (version, why) = refusal(backend);
    assert!(version == NotServed::Version && why.contains("update both together"), "{why}");
    // What answers is no helper: a message that is no welcome, and bytes that are no message.
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.hear();
        helper.say(HelperMessage::Heartbeat { count: 1 });
    });
    assert!(refusal(backend).1.contains("something else"));
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.hear();
        helper.say_raw(&[2, 0x7f, 0]);
    });
    assert!(refusal(backend).1.contains("something else"));
}

#[test]
fn a_helper_that_does_not_answer_is_waited_for_a_few_seconds_at_most() {
    let fake = Fake::new();
    let before = Instant::now();
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.hear();
    });
    assert!(refusal(backend).1.contains("it did not answer within 3 seconds"));
    assert!(before.elapsed() < PATIENCE);
}

#[test]
fn the_client_greets_is_admitted_and_asks_for_the_keys() {
    let fake = Fake::new();
    // `admit` hears the greeting first, and the request for the keys only after the welcome.
    let (backend, mut helper, rx) = started(&fake);
    assert_eq!(backend.troubles(), []);
    // Keys are answered from then on.
    assert!(!helper.tap(A));
    assert_eq!(told(&rx, 2), ["key Typing cancels=true", "released"]);
    // What came with the welcome in one piece is read as well.
    backend.stop();
    let (backend, mut helper, rx) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        assert_eq!(helper.hear(), hello());
        let features = Features::ALL;
        let mut at_once = HelperMessage::Welcome { version: PROTOCOL_VERSION, verdict_ms: 100, heartbeat_ms: 500, silence_ms: 2000, features }.encode();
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
fn a_helper_older_than_auri_is_greeted_as_it_knows_it_and_gives_the_keys() {
    let fake = Fake::new();
    let (tx, rx) = std::sync::mpsc::channel();
    let cfg = config(fake.place.socket.clone(), "us");
    let starting = std::thread::spawn(move || HelperBackend::start(cfg, move |e| drop(tx.send(e))));
    // It takes a greeting that asks for more than it knows for no message at all.
    let mut first = fake.accept();
    assert_eq!(first.hear(), hello());
    first.say(HelperMessage::Goodbye { reason: Goodbye::Malformed, text: "that was no message of the protocol".into() });
    first.hang_up();
    // The greeting it knows, on a new connection, and its old welcome.
    let mut helper = fake.accept();
    let old = ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE };
    assert_eq!(helper.hear(), old);
    assert_eq!(old.encode().len(), 4, "to the byte what Auri said before there were features");
    helper.say(HelperMessage::Welcome { version: PROTOCOL_VERSION, verdict_ms: 100, heartbeat_ms: 500, silence_ms: 2000, features: Features::NONE });
    assert_eq!(helper.hear(), ClientMessage::Start);
    let backend = starting.join().unwrap().expect("the backend starts");
    assert!(!helper.tap(A));
    assert_eq!(told(&rx, 2), ["key Typing cancels=true", "released"]);
    assert!(backend.pointer().is_none(), "it has no pointer to give");
    // One that understands neither is no helper of Auri's.
    let cfg = config(fake.place.socket.clone(), "us");
    let starting = std::thread::spawn(move || HelperBackend::start(cfg, |_| {}));
    for _ in 0..2 {
        let mut helper = fake.accept();
        helper.hear();
        helper.say(HelperMessage::Goodbye { reason: Goodbye::Malformed, text: String::new() });
    }
    let (failed, why) = refusal(starting.join().unwrap());
    assert!(failed == NotServed::Failed && why.contains("did not understand"), "{why}");
}

#[test]
fn the_handles_go_to_whatever_thread_needs_them() {
    // The guardian, the state owner and the commands each hold one, on threads of their own.
    fn shared<T: Send + Sync + 'static>() {}
    shared::<HelperBackend>();
    shared::<Layer>();
    shared::<Passer>();
    shared::<Releaser>();
    shared::<Pointer>();
    fn sent<T: Send + 'static>() {}
    sent::<auri_input::helper::Capture>();
}
