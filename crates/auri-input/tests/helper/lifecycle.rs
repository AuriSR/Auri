//! The life of the connection: the heartbeat, the ways the helper lets go
//! of the keyboards, and the ways the connection ends.

use crate::support::*;
use auri_input::helper::Trouble;
use auri_inputd_proto::{ClientMessage, DeviceState, Goodbye, HelperMessage, Released};
use std::time::{Duration, Instant};

/// A way the helper ends the connection, and what is reported of it.
type Ending<'a> = (&'a dyn Fn(&mut Served), &'a str);

#[test]
fn the_client_says_that_it_is_alive_as_often_as_the_helper_asks() {
    let fake = Fake::new();
    let (backend, mut helper, _rx) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.admit_with(100, 2000);
        assert_eq!(helper.hear(), ClientMessage::Start);
    });
    let _backend = backend.expect("the backend starts");
    // Nothing else is said while no key is pressed: heartbeats only, at
    // least one in every interval the helper asked for.
    let before = Instant::now();
    helper.idle(Duration::from_millis(600));
    let intervals = (before.elapsed().as_millis() / 100) as usize;
    assert!(helper.heartbeats.len() >= intervals.min(6), "{} heartbeats in {intervals} intervals", helper.heartbeats.len());
    // Each has a count of its own, from one on.
    let counts: Vec<u32> = (1..=helper.heartbeats.len() as u32).collect();
    assert_eq!(helper.heartbeats, counts);
}

#[test]
fn a_helper_that_stops_answering_is_reported_lost() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.admit_with(50, 100);
        assert_eq!(helper.hear(), ClientMessage::Start);
    });
    let backend = backend.expect("the backend starts");
    // While it answers, nothing is wrong, however long no key is pressed.
    helper.idle(Duration::from_millis(1500));
    assert_eq!(told_meanwhile(&rx), Vec::<String>::new());
    // It hears, and says nothing any more: after its own bound and some
    // patience the client ends the connection and says so.
    helper.answers_heartbeats = false;
    helper.until_gone();
    assert_eq!(told(&rx, 1), ["lost: the key helper stopped answering"]);
    assert!(backend.capture().is_err(), "no key comes any more");
    backend.stop();
}

#[test]
fn the_emergency_chord_gives_the_keyboards_back_until_the_user_asks_for_them() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    assert!(helper.press(INSERT));
    assert_eq!(told(&rx, 1), ["modifier held=true"]);
    // The helper read the chord itself and let go of everything.
    helper.say(HelperMessage::Released { reason: Released::Emergency });
    assert_eq!(told(&rx, 2), ["modifier held=false", "panic"]);
    // The client does not ask for the keys again by itself.
    helper.idle(Duration::from_millis(700));
    assert!(backend.capture().is_err(), "no shortcut can be asked for while no key comes");
    // Only when the user asks for it, and then once.
    backend.resume();
    assert_eq!(helper.hear(), ClientMessage::Start);
    backend.resume();
    helper.idle(Duration::from_millis(100));
    // Everything was let go of: the Auri key is a first press again.
    assert!(helper.tap(INSERT));
    assert_eq!(told(&rx, 2), ["modifier held=true", "modifier held=false"]);
    assert!(backend.capture().is_ok());
    backend.stop();
}

#[test]
fn the_helper_takes_the_keys_again_by_itself_after_the_session_was_away() {
    for reason in [Released::Background, Released::Sleep] {
        let fake = Fake::new();
        let (backend, mut helper, rx) = started(&fake);
        assert!(!helper.press(LEFT_SHIFT));
        assert!(!helper.press(A));
        assert_eq!(told(&rx, 2), ["key Modifier cancels=false", "key Typing cancels=true"]);
        // Every key is up: the key reported last is let go of, and nothing more is said.
        helper.say(HelperMessage::Released { reason });
        assert_eq!(told(&rx, 1), ["released"]);
        helper.idle(Duration::from_millis(300));
        assert_eq!(told_meanwhile(&rx), Vec::<String>::new(), "no emergency, and nothing lost");
        // The helper captures again without being asked: Shift is no longer held.
        assert!(!helper.tap(LEFT));
        assert_eq!(told(&rx, 2), ["key Move { unit: Character, select: false } cancels=true", "released"]);
        // An Auri key that was held is let go of with the rest.
        assert!(helper.press(INSERT));
        helper.say(HelperMessage::Released { reason });
        assert_eq!(told(&rx, 2), ["modifier held=true", "modifier held=false"]);
        assert!(!helper.tap(T), "with nothing held, the letter is no chord");
        assert!(backend.capture().is_ok(), "the keys still come");
        backend.stop();
    }
}

#[test]
fn the_guardian_lets_go_of_the_keyboards_from_another_thread() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    assert!(helper.press(INSERT));
    let releaser = backend.releaser();
    std::thread::spawn(move || releaser.release()).join().unwrap();
    assert_eq!(helper.hear(), ClientMessage::Stop);
    helper.say(HelperMessage::Released { reason: Released::Stopped });
    assert_eq!(told(&rx, 2), ["modifier held=true", "modifier held=false"]);
    // Asked again, it does the same; the keys come back only when asked for.
    backend.releaser().release();
    assert_eq!(helper.hear(), ClientMessage::Stop);
    helper.idle(Duration::from_millis(100));
    backend.resume();
    assert_eq!(helper.hear(), ClientMessage::Start);
    assert_eq!(told_meanwhile(&rx), Vec::<String>::new(), "nothing was lost, and no emergency");
    backend.stop();
}

#[test]
fn a_connection_that_ends_is_reported_and_the_backend_is_over() {
    // The helper is gone without a word, while the Auri key is held.
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    assert!(helper.press(INSERT));
    helper.hang_up();
    assert_eq!(told(&rx, 3), ["modifier held=true", "modifier held=false", "lost: the connection to the key helper ended"]);
    assert!(backend.capture().is_err());
    assert!(!backend.passer().pass_taken(Instant::now()));
    backend.resume();
    backend.releaser().release();
    backend.stop();
    assert_eq!(told_meanwhile(&rx), Vec::<String>::new(), "said once");

    // It says goodbye, and why; it lets go because something failed; it says what is no message.
    let endings: [Ending; 5] = [
        (
            &|helper| helper.say(HelperMessage::Goodbye { reason: Goodbye::Shutdown, text: "the service is stopped".into() }),
            "lost: the key helper ended the connection: it is stopping (the service is stopped)",
        ),
        (
            &|helper| helper.say(HelperMessage::Goodbye { reason: Goodbye::Replaced, text: String::new() }),
            "lost: the key helper ended the connection: another program of this session took Auri's place",
        ),
        (
            &|helper| helper.say(HelperMessage::Released { reason: Released::Failed }),
            "lost: the key helper let go of the keyboards: something failed in it",
        ),
        (
            &|helper| helper.say(HelperMessage::Released { reason: Released::VirtualKeyboard }),
            "lost: the key helper let go of the keyboards: its virtual keyboard failed",
        ),
        (&|helper| helper.say_raw(&[3, 0x84, 1, 2]), "lost: the key helper sent what is no message of its protocol"),
    ];
    for (ending, said) in endings {
        let (backend, mut helper, rx) = started(&fake);
        ending(&mut helper);
        assert_eq!(told(&rx, 1), [said]);
        // The client ends the connection for its part.
        helper.until_gone();
        drop(backend);
        assert_eq!(told_meanwhile(&rx), Vec::<String>::new());
    }
}

#[test]
fn stopping_asks_the_helper_to_let_go_and_ends_the_connection() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    assert!(helper.press(INSERT));
    backend.stop();
    assert_eq!(helper.hear(), ClientMessage::Stop);
    helper.until_gone();
    // Dropping it does the same.
    let (backend, mut dropped, _) = started(&fake);
    drop(backend);
    assert_eq!(dropped.hear(), ClientMessage::Stop);
    dropped.until_gone();
    // An end that was asked for is no loss.
    assert_eq!(told_meanwhile(&rx), ["modifier held=true"]);
}

/// The key thread may look at its clock at the very moment of the end: it leaves the last word to whoever stops it.
#[test]
fn the_helper_is_asked_to_let_go_however_busy_auri_is_when_it_stops() {
    for _ in 0..300 {
        let fake = Fake::new();
        let (backend, mut helper, _rx) = started(&fake);
        helper.say(HelperMessage::Heartbeat { count: 0 });
        backend.stop();
        assert_eq!(helper.hear(), ClientMessage::Stop);
    }
}

#[test]
fn keyboards_whose_keys_do_not_come_to_auri_are_told_of() {
    let fake = Fake::new();
    let (backend, mut helper, _rx) = started(&fake);
    let told = |helper: &mut Served, id: u32, state: DeviceState, name: &str| {
        helper.say(HelperMessage::Device { id, state, name: name.into() });
        // A key answered after it: it was read.
        assert!(!helper.tap(A));
    };
    told(&mut helper, 2, DeviceState::Ignored, "Macro pad");
    told(&mut helper, 3, DeviceState::Busy, "Second keyboard");
    // That of another program, beside a real one, is nobody's trouble.
    told(&mut helper, 4, DeviceState::Program, "Remote desktop");
    assert_eq!(backend.troubles(), [Trouble::LeftAlone("Macro pad".into()), Trouble::Busy("Second keyboard".into())]);
    assert!(backend.holds_a_keyboard());
    // One is unplugged, the other becomes free: nothing is left to tell.
    told(&mut helper, 2, DeviceState::Gone, "");
    told(&mut helper, 3, DeviceState::Held, "Second keyboard");
    assert_eq!(backend.troubles(), []);
    // A program holds the real ones and makes one of its own in their place: the real ones are told of.
    told(&mut helper, 1, DeviceState::Busy, "");
    told(&mut helper, 3, DeviceState::Gone, "");
    assert_eq!(backend.troubles(), [Trouble::Busy("A keyboard".into())]);
    assert!(!backend.holds_a_keyboard());
    // Where there is no other at all, it is the one that is told of.
    told(&mut helper, 1, DeviceState::Gone, "");
    assert_eq!(backend.troubles(), [Trouble::Made("Remote desktop".into())]);
    backend.stop();
}
