//! The tiers of the control server: what each method needs, what
//! automation allows, and the `configure` tier that only Auri's own
//! interface is granted.
use auri_protocol::{method, Tier, METHODS};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::support::*;

/// Parameters with which each method succeeds for a session that may call it.
fn good_params(name: &str) -> Value {
    match name {
        method::COMMAND_DESCRIBE => json!({"id": "read.line"}),
        method::COMMAND_RUN => json!({"id": "read.line", "repeat": 2}),
        method::SESSION_ELEVATE => json!({"want": []}),
        method::ELEMENTS_ACT => json!({"listing": 1, "item": 0}),
        method::FIND_RUN => json!({"text": "typing"}),
        method::MESSAGE_COPY => json!({"text": "https://example.org/"}),
        method::SPEECH_VIEWER_SET => json!({"shown": false}),
        _ => Value::Null,
    }
}

#[tokio::test]
async fn every_method_is_refused_below_its_tier_and_answered_at_it() {
    for automation in [Tier::Basic, Tier::Observe, Tier::Control] {
        let f = fixture(automation, Core::Answers);
        // The client asks for everything; it gets what the user allowed.
        let mut c = Raw::session(f.server.socket(), &["observe", "control", "configure"]).await;
        let granted = c.call("session.info", Value::Null).await["result"]["granted"].as_array().unwrap().len();
        assert_eq!(granted, automation as usize + 1, "tiers up to the one automation allows");
        for (name, needed) in METHODS.iter().filter(|(m, _)| *m != method::HELLO && *m != method::SESSION_CLOSE) {
            let answer = c.call(name, good_params(name)).await;
            // Running a command needs what the command needs.
            let needed = if *name == method::COMMAND_RUN { Tier::Control } else { *needed };
            if needed > automation {
                assert_eq!((kind(&answer), &answer["error"]["data"]["tier"]), ("denied", &json!(needed)), "{name} with automation {automation:?}");
                let what_to_do = if needed == Tier::Configure { "opened from Auri" } else { "--automation" };
                assert!(answer["error"]["message"].as_str().unwrap().contains(what_to_do), "the refusal of {name} says what to do");
            } else if matches!(*name, method::AUTOMATION_ENABLE | method::AUTOMATION_DISABLE) {
                assert_eq!(kind(&answer), "unavailable", "{name}");
            } else {
                assert!(answer.get("result").is_some(), "{name} with automation {automation:?}: {answer}");
            }
        }
        // Stopping Auri is open to every session of the user; nothing else is without control.
        assert!(c.call("command.run", json!({"id": "auri.quit"})).await.get("result").is_some());
        let ran = f.ran.lock().unwrap().clone();
        let expected: &[&str] = if automation == Tier::Control { &["read.line x2", "auri.quit x1"] } else { &["auri.quit x1"] };
        assert_eq!(ran, expected, "what reached the screen reader with automation {automation:?}");
        // A tier automation does not allow cannot be had by asking again.
        let more = c.call("session.elevate", json!({"want": ["configure"]})).await;
        assert_eq!((kind(&more), &more["error"]["data"]["tier"]), ("denied", &json!("configure")));
    }
}

#[tokio::test]
async fn only_the_interface_auri_started_may_configure_whatever_automation_allows() {
    let configuring: Vec<&str> = METHODS.iter().filter(|(_, t)| *t == Tier::Configure).map(|(m, _)| *m).collect();
    assert!(configuring.len() >= 9 && configuring.contains(&"config.set") && configuring.contains(&"keymap.capture"));
    assert!(configuring.contains(&"profiles.describe") && configuring.contains(&"profiles.create"), "the profiles are configuration");
    for automation in [Tier::Basic, Tier::Observe, Tier::Control] {
        // A program that is not the interface: every one of these methods is refused, at every level.
        let f = fixture_with(automation, Core::Answers, auri_control::Interface::new(|pid| pid == 1));
        let mut c = Raw::session(f.server.socket(), &["observe", "control", "configure"]).await;
        for name in &configuring {
            let answer = c.call(name, json!({})).await;
            assert_eq!((kind(&answer), &answer["error"]["data"]["tier"]), ("denied", &json!("configure")), "{name} with automation {automation:?}");
        }
        // The interface Auri started (here: this very process) is granted the tier and reaches the configurator.
        let me = std::process::id();
        let f = fixture_with(automation, Core::Answers, auri_control::Interface::new(move |pid| pid == me));
        let mut c = Raw::session(f.server.socket(), &["configure"]).await;
        let granted = c.call("session.info", Value::Null).await["result"]["granted"].clone();
        assert_eq!(granted, json!(["basic", "observe", "control", "configure"]), "with automation {automation:?}");
        for name in &configuring {
            let answer = c.call(name, good_params(name)).await;
            if auri_protocol::is_browse_window_method(name) || name.starts_with("speech-viewer.") {
                // The windows of browse mode are answered by the state owner, which holds the page;
                // the speech viewer by the server, from the output log.
                assert!(answer.get("result").is_some(), "{name}: {answer}");
            } else {
                assert_eq!(answer["result"]["asked"], json!(name), "{name}");
            }
        }
        // Auri's own interface is not counted among the programs connected.
        assert_eq!(f.server.sessions(), 0);
        assert_eq!(c.call("automation.status", Value::Null).await["result"]["sessions"], json!(0));
        // An interface that asks for less gets less.
        let mut modest = Raw::session(f.server.socket(), &[]).await;
        assert_eq!(kind(&modest.call("config.describe", Value::Null).await), "denied");
        assert!(modest.call("session.elevate", json!({"want": ["configure"]})).await.get("result").is_some());
        assert!(modest.call("config.describe", Value::Null).await.get("result").is_some());
    }
}

#[tokio::test]
async fn a_session_that_asked_for_little_can_ask_for_more_within_what_is_allowed() {
    let f = fixture(Tier::Control, Core::Answers);
    let mut c = Raw::session(f.server.socket(), &[]).await;
    assert_eq!(kind(&c.call("output.get", Value::Null).await), "denied");
    let more = c.call("session.elevate", json!({"want": ["control"]})).await;
    assert_eq!(more["result"]["granted"], json!(["basic", "observe", "control"]));
    assert!(c.call("output.get", Value::Null).await.get("result").is_some());
    // Asking for less afterwards takes nothing away.
    assert_eq!(c.call("session.elevate", json!({"want": []})).await["result"]["granted"], json!(["basic", "observe", "control"]));
}

#[tokio::test]
async fn a_connection_that_was_not_the_interface_when_accepted_never_becomes_it() {
    let configuring: Vec<&str> = METHODS.iter().filter(|(_, t)| *t == Tier::Configure).map(|(m, _)| *m).collect();
    let me = std::process::id();
    for automation in [Tier::Basic, Tier::Observe, Tier::Control] {
        // The process Auri knows as its interface; at first there is none.
        let interface_pid = Arc::new(AtomicU32::new(0));
        let asked = Arc::new(AtomicU32::new(0));
        let (pid, count) = (interface_pid.clone(), asked.clone());
        let interface = auri_control::Interface::new(move |peer| {
            count.fetch_add(1, Ordering::SeqCst);
            peer == pid.load(Ordering::SeqCst)
        });
        let f = fixture_with(automation, Core::Answers, interface);
        // One connection that has not said hello yet (its first answer shows it was accepted), one that has.
        let mut silent = Raw::connect(f.server.socket()).await;
        assert_eq!(kind(&silent.call("status.get", Value::Null).await), "no-session");
        let mut session = Raw::session(f.server.socket(), &["configure"]).await;
        let limit = json!(["basic", "observe", "control"].into_iter().take(automation as usize + 1).collect::<Vec<_>>());
        assert_eq!(session.call("session.info", Value::Null).await["result"]["granted"], limit);
        // Now a process Auri started is given the number of the process at the other end.
        interface_pid.store(me, Ordering::SeqCst);
        // Saying hello now does not make the first one the interface …
        let hello = silent.call("hello", json!({"protocol": "1", "client": {"name": "late"}, "want": ["configure"]})).await;
        assert_eq!(hello["result"]["granted"], limit, "with automation {automation:?}");
        // … and asking again and again does not make the second one it.
        for connection in [&mut silent, &mut session] {
            for _ in 0..3 {
                let more = connection.call("session.elevate", json!({"want": ["configure"]})).await;
                assert_eq!((kind(&more), &more["error"]["data"]["tier"]), ("denied", &json!("configure")), "with automation {automation:?}");
            }
            for name in &configuring {
                assert_eq!(kind(&connection.call(name, json!({})).await), "denied", "{name} with automation {automation:?}");
            }
        }
        // A connection made from now on is the interface's.
        let mut fresh = Raw::session(f.server.socket(), &["configure"]).await;
        assert_eq!(fresh.call("config.describe", Value::Null).await["result"]["asked"], "config.describe");
        // Each connection was asked about once, when it was accepted, and never again.
        assert_eq!(asked.load(Ordering::SeqCst), 3, "with automation {automation:?}");
    }
}

#[tokio::test]
async fn the_windows_of_browse_mode_reach_the_state_owner_bounded_and_only_from_the_interface() {
    let me = std::process::id();
    let f = fixture_with(Tier::Basic, Core::Answers, auri_control::Interface::new(move |pid| pid == me));
    let mut c = Raw::session(f.server.socket(), &["configure"]).await;
    let listed = c.call("elements.list", json!({"kind": "heading"})).await;
    assert_eq!((listed["result"]["kind"].as_str(), listed["result"]["selected"].as_u64()), (Some("heading"), Some(0)), "{listed}");
    assert!(c.call("elements.list", Value::Null).await.get("result").is_some(), "without a kind: the one acted on last");
    // An answer longer than a line of the protocol is refused, and the connection stays.
    assert_eq!(kind(&c.call("elements.list", json!({"kind": "landmark"})).await), "too-large");
    // A kind there is no such thing as is refused here; nothing reaches the state owner for it.
    assert_eq!(kind(&c.call("elements.list", json!({"kind": "paragraph"})).await), "invalid-params");
    assert_eq!(kind(&c.call("elements.act", json!({"listing": 1})).await), "invalid-params");
    assert!(c.call("elements.act", json!({"listing": 1, "item": 0, "activate": true})).await.get("result").is_some());
    assert_eq!(c.call("find.describe", Value::Null).await["result"]["text"], "last");
    assert!(c.call("find.run", json!({"text": "Typing", "case_sensitive": true})).await.get("result").is_some());
    assert_eq!(kind(&c.call("find.run", json!({"text": "x".repeat(5000)})).await), "too-large");
    // The window of a message: what it shows, and its text copied.
    assert_eq!(c.call("message.describe", Value::Null).await["result"]["title"], "Destination of: Docs");
    assert!(c.call("message.copy", serde_json::json!({ "text": "https://example.org/a" })).await.get("result").is_some());
    let long = "x".repeat(auri_protocol::MAX_MESSAGE + 1);
    assert!(c.call("message.copy", serde_json::json!({ "text": long })).await.get("error").is_some(), "longer than a window shows");
    let ran = f.ran.lock().unwrap().clone();
    assert_eq!(
        ran,
        [
            "elements heading",
            "elements as last",
            "elements landmark",
            "act 1 0 true",
            "find \"Typing\" true",
            "message copied \"https://example.org/a\""
        ]
    );
    // Another program, with every tier automation allows, reaches none of it.
    let f = fixture_with(Tier::Control, Core::Answers, auri_control::Interface::new(|pid| pid == 1));
    let mut other = Raw::session(f.server.socket(), &["control", "configure"]).await;
    for name in ["elements.list", "elements.act", "find.describe", "find.run", "message.describe", "message.copy"] {
        assert_eq!(kind(&other.call(name, good_params(name)).await), "denied", "{name}");
    }
    assert!(f.ran.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_speech_viewer_waits_for_what_is_said_and_for_being_turned_off() {
    let me = std::process::id();
    let f = fixture_with(Tier::Basic, Core::Answers, auri_control::Interface::new(move |pid| pid == me));
    let mut c = Raw::session(f.server.socket(), &["configure"]).await;
    f.log.say("before");
    // Turned on from the menu: it shows what is said from then on.
    assert!(c.call("speech-viewer.set", json!({"shown": true})).await.get("result").is_some());
    assert_eq!(f.viewer.state().from, 1);
    // The window's first question is answered at once, with the time the viewer was turned on.
    let first = c.call("speech-viewer.get", json!({"wait_ms": 5000})).await["result"].clone();
    assert_eq!(first, json!({"shown": true, "locked": false, "generation": 1, "said": [], "last": 1}));
    let later = |log: std::sync::Arc<FakeLog>, text: &'static str| {
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            log.say(text);
        })
    };
    // Waiting, it answers as soon as something is said.
    later(f.log.clone(), "Firefox");
    let said = c.call("speech-viewer.get", json!({"since": 1, "generation": 1, "wait_ms": 5000})).await["result"].clone();
    assert_eq!((said["said"].clone(), said["last"].clone()), (json!(["Firefox"]), json!(2)));
    // A lock screen comes while something said is not shown yet: it is never shown.
    f.log.say("my secret");
    f.viewer.set_locked(true, 3);
    later(f.log.clone(), "Password");
    let locked = c.call("speech-viewer.get", json!({"since": 2, "generation": 1, "wait_ms": 5000})).await["result"].clone();
    assert_eq!((locked["locked"].clone(), locked["said"].clone(), locked["last"].clone()), (json!(true), json!([]), json!(3)));
    let at_lock = c.call("speech-viewer.get", json!({"since": 2, "locked": true, "generation": 1, "wait_ms": 5000})).await["result"].clone();
    assert_eq!(at_lock["said"], json!(["Password"]), "{at_lock}");
    // Turned off by its command: the window waiting is told, and closes.
    let viewer = f.viewer.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        viewer.hide();
    });
    let off = c.call("speech-viewer.get", json!({"since": 4, "locked": true, "generation": 1, "wait_ms": 5000})).await["result"].clone();
    assert_eq!(off["shown"], json!(false));
    // Turned on again before a window of the first time saw it off: that window is told at once,
    // and starts again from then.
    f.log.say("while off");
    f.viewer.set_locked(false, 5);
    f.viewer.show(5);
    let again = c.call("speech-viewer.get", json!({"since": 4, "generation": 1, "wait_ms": 5000})).await["result"].clone();
    assert_eq!((again["generation"].clone(), again["said"].clone(), again["last"].clone()), (json!(2), json!([]), json!(5)));
    // Closing the window turns it off.
    assert!(c.call("speech-viewer.set", json!({"shown": false})).await.get("result").is_some());
    assert!(!f.viewer.state().shown);
    assert_eq!(kind(&c.call("speech-viewer.set", Value::Null).await), "invalid-params");
}
