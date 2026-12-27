//! Tests of the task loop: what has the focus when a step is judged, long
//! texts, searching after a step, and waiting.

use super::tests::*;
use super::*;
use serde_json::json;
use std::collections::VecDeque;

#[tokio::test]
async fn typing_is_judged_by_what_has_the_focus_now_not_by_the_list() {
    // The list says the message field has the focus; a step of the same turn moves it to the password field.
    for permission in [Permission::Automatic, Permission::AskRisky] {
        let model = script(vec![
            calls(&[("focus", json!({ "object": 4, "note": "To the password" })), ("type_text", json!({ "text": "hunter2", "note": "Typing it" }))]),
            says("Typed."),
        ]);
        let mut window = window();
        window.verdicts = VecDeque::from([Verdict::Allow]);
        let outcome = go(&mut window, &model, &settings(permission), &mut Conversation::default(), "sign in").await;
        assert_eq!(outcome, Outcome::Answer("Typed.".into()));
        assert_eq!(window.asked.len(), 1, "{permission:?}");
        let (why, pending) = &window.asked[0];
        assert_eq!((*why, pending.secret, pending.target.as_deref()), (Reason::Password, true, Some("Password")));
        assert_eq!(window.secrets, [false, true], "only the step the user allowed may write into the password field");
    }
}

#[tokio::test]
async fn allowing_all_steps_of_a_task_does_not_cover_a_password_typed_later() {
    let model = script(vec![
        calls(&[("activate", json!({ "object": 2, "note": "Sending" }))]),
        calls(&[("focus", json!({ "object": 4, "note": "To the password" })), ("press_key", json!({ "keys": "x", "note": "A character" }))]),
        says("Done."),
    ]);
    let mut window = window();
    window.verdicts = VecDeque::from([Verdict::AllowTask, Verdict::Deny]);
    let outcome = go(&mut window, &model, &settings(Permission::AskRisky), &mut Conversation::default(), "send, then sign in").await;
    assert_eq!(outcome, Outcome::Answer("Done.".into()));
    assert_eq!(window.asked.iter().map(|(why, _)| *why).collect::<Vec<_>>(), [Reason::Risky, Reason::Password]);
    assert_eq!(window.done.len(), 2, "the character was not pressed: the user refused");
}

#[tokio::test]
async fn enter_is_judged_by_what_has_the_focus_now() {
    // Focus goes to Send, then Enter: asked about, though the list had the focus on the message field.
    let model = script(vec![
        calls(&[("focus", json!({ "object": 2, "note": "To Send" })), ("press_key", json!({ "keys": "Return", "note": "Pressing it" }))]),
        says("Stopped."),
    ]);
    let mut window = window();
    let outcome = go(&mut window, &model, &settings(Permission::AskRisky), &mut Conversation::default(), "send it").await;
    assert_eq!(outcome, Outcome::Answer("Stopped.".into()));
    assert_eq!(window.asked.iter().map(|(why, pending)| (*why, pending.target.clone())).collect::<Vec<_>>(), [(Reason::Risky, Some("Send".into()))]);
    assert_eq!(window.done.len(), 1, "Enter was refused");
}

#[tokio::test]
async fn a_long_text_is_read_in_parts() {
    let model =
        script(vec![calls(&[("read_text", json!({ "object": 4 }))]), calls(&[("read_text", json!({ "object": 4, "from": 12000 }))]), says("Read.")]);
    let mut conversation = Conversation::default();
    go(&mut window(), &model, &settings(Permission::Automatic), &mut conversation, "read it").await;
    let first = &results(&conversation, 2)[0].0;
    assert!(first.contains("… [cut]") && first.ends_with("read_text with `from` 12000 reads what follows."), "{}", &first[first.len() - 120..]);
    assert_eq!(results(&conversation, 4)[0].0, "<text>\nthe rest from 12000\n</text>");
}

#[tokio::test]
async fn searching_after_a_step_reads_the_window_first() {
    let model = script(vec![
        calls(&[("activate", json!({ "object": 3, "note": "Cancelling" })), ("find_objects", json!({ "text": "send" }))]),
        says("Found."),
    ]);
    let mut window = window();
    let mut conversation = Conversation::default();
    go(&mut window, &model, &settings(Permission::Automatic), &mut conversation, "cancel and look").await;
    let found = &results(&conversation, 2)[1].0;
    assert!(found.contains("Notes after 1 steps") && found.contains("2 button \"Send\""), "the new list, and what was found in it: {found}");
    assert_eq!(window.reads, 2, "read once for the task and once before the search, not again after the turn");
}

#[tokio::test]
async fn waiting_again_and_again_is_not_going_in_a_circle() {
    let wait = || calls(&[("wait", json!({ "seconds": 0.1 }))]);
    let model = script(vec![wait(), wait(), wait(), wait(), wait(), wait(), says("It came.")]);
    let mut settings = settings(Permission::Automatic);
    settings.most_steps = 10;
    let mut conversation = Conversation::default();
    let outcome = go(&mut window(), &model, &settings, &mut conversation, "wait for it").await;
    assert_eq!(outcome, Outcome::Answer("It came.".into()));
}
