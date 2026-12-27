//! What add-ons ask beyond speech, the focus and the clipboard, with the
//! add-on Auri's tests run as a real program, and this file standing in
//! for the state owner and for Auri's settings.

use crate::bundle::tests::Scratch;
use crate::host_tests::{host_with, lay_out, next, run, said, test_program};
use crate::{Host, Store, MANIFEST_FILE};
use crate::AuriSettings;
use auri_addon::proto::{Action, Object, Status, Which};
use auri_control::{AddonAsk, AddonRun, Addons};
use auri_protocol::{AddonDialogAnswer, AddonDialogKind};
use serde_json::{json, Value};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

/// Auri's settings, in the tests: one rate, and what was asked to be changed.
#[derive(Default)]
struct Settings(Mutex<Vec<(String, Value)>>);

impl AuriSettings for Settings {
    fn get(&self, key: &str) -> Option<Value> {
        // One that must never be told is there, to see that it is not.
        matches!(key, "speech.rate" | "remote.key").then(|| json!(40))
    }
    fn set(&self, key: String, value: Value) -> Pin<Box<dyn Future<Output = bool> + Send>> {
        self.0.lock().unwrap().push((key, value));
        Box::pin(async { true })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_add_on_is_refused_what_its_manifest_does_not_ask_for_of_the_rest() {
    let scratch = Scratch::new("reach-denied");
    let (host, mut asked) = host_with(&scratch, &[]).await;
    let settings = Arc::new(Settings::default());
    host.with_settings(settings.clone());
    let refused = [
        ("around", vec!["around refused", "screen"]),
        ("press", vec!["pressed refused", "control", "key refused", "keys"]),
        ("hold", vec!["hold refused", "keys"]),
        ("rate", vec!["rate refused", "set refused", "closed refused", "shut refused", "settings"]),
    ];
    for (command, expected) in refused {
        assert_eq!(run(&host, command), AddonRun::Sent);
        let heard = said(&mut asked).await;
        assert!(expected.iter().all(|part| heard.contains(part)), "{command}: {heard}");
    }
    assert!(settings.0.lock().unwrap().is_empty());
    // Its ways to say things are refused; how Auri is, is told to any add-on.
    assert_eq!(run(&host, "rules"), AddonRun::Sent);
    match next(&mut asked).await {
        AddonAsk::Status(reply) => reply.send(Status { speech_mode: "talk".into(), ..Status::default() }).expect("waited for"),
        other => panic!("expected the status to be asked for, got {other:?}"),
    }
    let heard = said(&mut asked).await;
    assert!(heard.starts_with("rules refused") && heard.ends_with("speech talk"), "{heard}");
    // It is asked about nothing that is said, and no key reaches it.
    assert!(!host.filters() && host.filter("a cat").is_none());
    assert!(!host.key("tester", "k"));
    // It wakes itself without asking anybody.
    assert_eq!(run(&host, "later"), AddonRun::Sent);
    assert_eq!(said(&mut asked).await, "woke tick");
    host.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_add_on_walks_the_window_acts_types_and_changes_settings_when_allowed() {
    let scratch = Scratch::new("reach-allowed");
    let (host, mut asked) = host_with(&scratch, &["screen", "control", "keys", "settings", "speech"]).await;
    let settings = Arc::new(Settings::default());
    host.with_settings(settings.clone());
    let object = |name: &str, handle: u64| Object { name: name.into(), handle, ..Object::default() };

    assert_eq!(run(&host, "around"), AddonRun::Sent);
    match next(&mut asked).await {
        AddonAsk::Object { which: Which::Window, of: 0, reply } => reply.send(Some(object("Notes", 2))).expect("waited for"),
        other => panic!("expected the window to be asked for, got {other:?}"),
    }
    // What is in it comes in parts: the add-on asks until there is no more.
    match next(&mut asked).await {
        AddonAsk::Children { of: 2, from: 0, reply } => reply.send((vec![object("OK", 3), object("Cancel", 4)], true)).expect("waited for"),
        other => panic!("expected the children to be asked for, got {other:?}"),
    }
    match next(&mut asked).await {
        AddonAsk::Children { of: 2, from: 2, reply } => reply.send((vec![object("Help", 5)], false)).expect("waited for"),
        other => panic!("expected the rest of the children to be asked for, got {other:?}"),
    }
    assert_eq!(said(&mut asked).await, "Notes: OK, Cancel, Help");

    assert_eq!(run(&host, "press"), AddonRun::Sent);
    match next(&mut asked).await {
        AddonAsk::Act { of: 7, action: Action::Activate, reply } => reply.send(true).expect("waited for"),
        other => panic!("expected an object to be pressed, got {other:?}"),
    }
    match next(&mut asked).await {
        AddonAsk::SendKey { keys, reply } => {
            assert_eq!(keys, "control+t");
            reply.send(false).expect("waited for");
        }
        other => panic!("expected a key to be sent, got {other:?}"),
    }
    assert_eq!(said(&mut asked).await, "pressed true; key false");

    assert_eq!(run(&host, "rate"), AddonRun::Sent);
    assert_eq!(said(&mut asked).await, "rate Some(Number(40)); set true; closed None; shut refused: Auri refused: no add-on changes this setting (denied)");
    assert_eq!(*settings.0.lock().unwrap(), [("speech.rate".to_string(), json!(60))]);

    assert_eq!(run(&host, "rules"), AddonRun::Sent);
    match next(&mut asked).await {
        AddonAsk::SpeechRules { addon, rules, reply } => {
            assert_eq!((addon.as_str(), rules.len(), rules[0].pattern.as_str(), rules[0].kind.as_str()), ("tester", 1, "Auri", "word"));
            reply.expect("an answer is waited for").send(true).expect("waited for");
        }
        other => panic!("expected ways to say things, got {other:?}"),
    }
    match next(&mut asked).await {
        AddonAsk::Status(reply) => reply.send(Status::default()).expect("waited for"),
        other => panic!("expected the status to be asked for, got {other:?}"),
    }
    assert_eq!(said(&mut asked).await, "rules true; speech ");

    // The keyboard is held: its keys reach the add-on.
    assert_eq!(run(&host, "hold"), AddonRun::Sent);
    match next(&mut asked).await {
        AddonAsk::HoldKeys { addon, on: true, reply } => {
            assert_eq!(addon, "tester");
            reply.expect("an answer is waited for").send(true).expect("waited for");
        }
        other => panic!("expected the keyboard to be held, got {other:?}"),
    }
    assert_eq!(said(&mut asked).await, "held true");
    assert!(host.key("tester", "shift+k") && !host.key("other", "k"));
    assert_eq!(said(&mut asked).await, "key shift+k");

    // Asked before something is said: otherwise, not at all, or as it was.
    assert!(host.filters());
    assert_eq!(host.filter("a cat sat").as_deref(), Some("a dog sat"));
    assert_eq!(host.filter("the secret word").as_deref(), Some(""));
    assert_eq!(host.filter("nothing to change"), None);

    // When it ends, what it held and had said otherwise is given back.
    host.stop().await;
    let mut undone = Vec::new();
    while let Ok(ask) = asked.try_recv() {
        match ask {
            AddonAsk::HoldKeys { addon, on: false, reply: None } => undone.push(format!("keys {addon}")),
            AddonAsk::SpeechRules { addon, rules, reply: None } if rules.is_empty() => undone.push(format!("rules {addon}")),
            _ => {}
        }
    }
    assert_eq!(undone, ["keys tester", "rules tester"]);
    assert!(!host.filters());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_an_add_on_asks_the_user_waits_for_its_window_and_the_answer_goes_back() {
    let scratch = Scratch::new("reach-dialogs");
    let (host, mut asked) = host_with(&scratch, &[]).await;
    assert!(host.dialog().is_none());
    assert_eq!(run(&host, "ask"), AddonRun::Sent);
    for _ in 0..2 {
        match next(&mut asked).await {
            AddonAsk::Open { what: "addon-dialog", reply } => reply.send(true).expect("waited for"),
            other => panic!("expected a window to be asked for, got {other:?}"),
        }
    }
    assert_eq!(said(&mut asked).await, "asked true true");
    // Each window fetches the question that has waited longest.
    let first = host.dialog().expect("a question");
    assert_eq!((first.addon.as_str(), first.title.as_str(), first.text.as_str(), first.kind), ("Tester", "Sure?", "Really do it?", AddonDialogKind::Question));
    assert_eq!(first.buttons, ["Yes", "No"]);
    let second = host.dialog().expect("another question");
    assert_eq!((second.title.as_str(), second.kind, second.value.as_str(), second.secret), ("Name", AddonDialogKind::Prompt, "Untitled", false));
    assert!(host.dialog().is_none());
    // Only what was asked for is an answer; each is given once.
    assert!(host.dialog_answered(AddonDialogAnswer { id: second.id, button: Some(1), text: Some("Draft".into()), item: Some(3) }));
    assert_eq!(said(&mut asked).await, "answer name None Some(\"Draft\") None");
    assert!(!host.dialog_answered(AddonDialogAnswer { id: second.id, text: Some("Again".into()), ..AddonDialogAnswer::default() }));
    // A button there is none of, and a window that was closed: nothing was chosen.
    assert!(host.dialog_answered(AddonDialogAnswer { id: first.id, button: Some(9), ..AddonDialogAnswer::default() }));
    assert_eq!(said(&mut asked).await, "answer sure None None None");
    assert!(!host.dialog_answered(AddonDialogAnswer { id: 99, ..AddonDialogAnswer::default() }));

    // A window Auri does not show (a lock screen is up): the question is not kept.
    assert_eq!(run(&host, "ask"), AddonRun::Sent);
    for _ in 0..2 {
        match next(&mut asked).await {
            AddonAsk::Open { reply, .. } => reply.send(false).expect("waited for"),
            other => panic!("expected a window to be asked for, got {other:?}"),
        }
    }
    assert_eq!(said(&mut asked).await, "asked false false");
    assert!(host.dialog().is_none());
    host.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_add_on_that_asks_for_it_is_run_once_when_installed_and_once_before_it_is_removed() {
    let scratch = Scratch::new("reach-tasks");
    let (host, mut asked) = Host::new(Store::new(scratch.0.join("config")), "0.1.0", "en", false);
    let data = host.store().data_dir("tester");
    // One that does not ask for it is not run for it.
    host.install(&lay_out(&scratch.0, &[], &test_program())).await.expect("installed");
    assert_eq!(said(&mut asked).await, "started in en");
    assert!(!data.join("installed").exists());
    let source = lay_out(&scratch.0, &[], &test_program());
    std::fs::write(source.join(MANIFEST_FILE), "id = \"tester\"\nname = \"Tester\"\nversion = \"1.1\"\ninstall_tasks = true\n").expect("manifest");
    host.install(&source).await.expect("installed anew");
    assert_eq!(said(&mut asked).await, "started in en");
    // It ran where it is installed, with its own folder, before it was started.
    assert_eq!(std::fs::read_to_string(data.join("installed")).expect("the task ran"), "true");
    assert!(!data.with_extension("gone").exists());
    host.remove("tester").await.expect("removed");
    assert_eq!(std::fs::read_to_string(data.with_extension("gone")).expect("the task ran"), "removed");
    // Its own folder went with it.
    assert!(!data.exists());
    host.stop().await;
}
