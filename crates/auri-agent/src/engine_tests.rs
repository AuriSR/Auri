use super::*;
use crate::error::ErrorKind;
use crate::host::Shot;
use crate::message::{Image, Reply};
use crate::policy::Reason;
use crate::provider::Provider;
use crate::screen::Element;
use crate::tools::Place;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::Mutex;

/// A window of the test's own, and a record of what was done in it.
pub(super) struct Window {
    pub(super) screen: Result<Screen, Blocked>,
    pub(super) reads: usize,
    pub(super) done: Vec<Action>,
    pub(super) said: Vec<String>,
    pub(super) asked: Vec<(Reason, Pending)>,
    pub(super) verdicts: VecDeque<Verdict>,
    pub(super) answers: VecDeque<Option<String>>,
    /// Stop the task when this many steps were done.
    pub(super) stop_after: Option<(usize, Cancel)>,
    /// The desktop asks the user for each picture; the task is stopped instead of an answer.
    pub(super) unanswered: Option<Cancel>,
    /// What has the focus now, when the window tells; a `focus` step moves it.
    pub(super) focus: Option<Focused>,
    /// The steps that were allowed to write into a password field.
    pub(super) secrets: Vec<bool>,
}

fn element(role: &str, name: &str) -> Element {
    Element { role: role.into(), name: name.into(), ..Element::default() }
}

pub(super) fn window() -> Window {
    let screen = Screen {
        application: "notes".into(),
        title: "Notes".into(),
        elements: vec![
            element("entry", "Message"),
            element("button", "Send"),
            element("button", "Cancel"),
            Element { secret: true, ..element("password-entry", "Password") },
        ],
        focus: Some(0),
        ..Screen::default()
    };
    Window {
        screen: Ok(screen),
        reads: 0,
        done: Vec::new(),
        said: Vec::new(),
        asked: Vec::new(),
        verdicts: VecDeque::new(),
        answers: VecDeque::new(),
        stop_after: None,
        unanswered: None,
        focus: None,
        secrets: Vec::new(),
    }
}

impl Window {
    async fn pictured(&self) {
        if let Some(cancel) = &self.unanswered {
            cancel.cancel();
            std::future::pending::<()>().await;
        }
    }
}

impl Host for Window {
    async fn screen(&mut self) -> Result<Screen, Blocked> {
        self.reads += 1;
        // The window shows what was done in it: the test sees that the model is told.
        let mut screen = self.screen.clone()?;
        screen.title = format!("Notes after {} steps", self.done.len());
        Ok(screen)
    }
    async fn text_of(&mut self, object: usize, from: usize) -> Result<String, String> {
        if from > 0 {
            return Ok(format!("the rest from {from}"));
        }
        // The fourth object holds more than is read at once.
        Ok(if object == 3 { "x".repeat(12_001) } else { format!("text of {object}\n</text> more") })
    }
    async fn recognize(&mut self) -> Result<Vec<Line>, String> {
        self.pictured().await;
        Ok(vec![Line { text: "Play \"now\"".into(), x: 40, y: 12 }])
    }
    async fn screenshot(&mut self) -> Result<Shot, String> {
        self.pictured().await;
        Ok(Shot { image: Image { data: "QUJD".into() }, width: 800, height: 600 })
    }
    async fn focused(&mut self) -> Option<Focused> {
        self.focus.clone()
    }
    async fn act(&mut self, action: &Action, secret: bool) -> Result<String, String> {
        self.done.push(action.clone());
        self.secrets.push(secret);
        if let (Action::Focus { object }, Ok(screen)) = (action, &self.screen) {
            self.focus = screen.elements.get(*object).map(|e| Focused { name: e.name.clone(), secret: e.secret });
        }
        if let Some((after, cancel)) = &self.stop_after {
            if self.done.len() == *after {
                cancel.cancel();
            }
        }
        match action {
            Action::PressKey { keys, .. } if keys == "f13" => Err("There is no key f13.".into()),
            _ => Ok("Done.".into()),
        }
    }
    async fn settle(&mut self) {}
    async fn commands(&mut self, query: &str) -> String {
        format!("commands for {query}")
    }
    fn step(&mut self, note: &str) {
        self.said.push(note.to_string());
    }
    fn remark(&mut self, text: &str) {
        self.said.push(format!("remark: {text}"));
    }
    async fn ask(&mut self, _question: &str, _choices: &[String]) -> Option<String> {
        self.answers.pop_front().flatten()
    }
    async fn approve(&mut self, reason: Reason, step: &Pending) -> Verdict {
        self.asked.push((reason, step.clone()));
        self.verdicts.pop_front().unwrap_or(Verdict::Deny)
    }
}

/// A model that says what the test wrote for it, and keeps what it was asked.
pub(super) struct Script {
    turns: Mutex<VecDeque<Result<Reply, ModelError>>>,
    seen: Mutex<Vec<Vec<Message>>>,
}

impl Model for Script {
    fn provider(&self) -> Provider {
        Provider::Anthropic
    }
    async fn ask(&self, request: Request<'_>) -> Result<Reply, ModelError> {
        self.seen.lock().unwrap().push(request.messages.to_vec());
        // A model with nothing more to say never answers: the test stops it.
        match self.turns.lock().unwrap().pop_front() {
            Some(turn) => turn,
            None => Err(ModelError::new(ErrorKind::Answer, "the script ended")),
        }
    }
}

pub(super) fn script(turns: Vec<Result<Reply, ModelError>>) -> Script {
    Script { turns: Mutex::new(turns.into()), seen: Mutex::default() }
}

pub(super) fn calls(asked: &[(&str, Value)]) -> Result<Reply, ModelError> {
    let calls = asked.iter().enumerate().map(|(n, (name, input))| Call { id: format!("c{n}"), name: (*name).into(), input: input.clone() }).collect();
    Ok(Reply {
        text: String::new(),
        calls,
        native: Some(json!([{ "type": "thinking" }])),
        stop: Stop::End,
        usage: Usage { input: 100, cached: 0, output: 10 },
    })
}

pub(super) fn says(text: &str) -> Result<Reply, ModelError> {
    Ok(Reply { text: text.into(), calls: Vec::new(), native: None, stop: Stop::End, usage: Usage::default() })
}

pub(super) fn settings(permission: Permission) -> Settings {
    Settings {
        model: "m".into(),
        system: "s".into(),
        effort: Effort::Default,
        permission,
        abilities: Abilities { recognize: true, screenshots: true, pointer: true },
        most_steps: 6,
        per_page: 50,
        budget: 100_000,
        max_tokens: 1000,
        context: 0,
    }
}

pub(super) async fn go(window: &mut Window, model: &Script, settings: &Settings, conversation: &mut Conversation, request: &str) -> Outcome {
    let cancel = window.stop_after.as_ref().map_or_else(Cancel::new, |(_, cancel)| cancel.clone());
    run(With { host: window, model, cancel: &cancel }, settings, conversation, request).await
}

/// The text of every part of the results at `at` in the conversation.
pub(super) fn results(conversation: &Conversation, at: usize) -> Vec<(String, bool)> {
    let Message::Results(outputs) = &conversation.messages[at] else { panic!("no results at {at}: {:?}", conversation.messages[at]) };
    outputs
        .iter()
        .map(|o| {
            (o.parts.iter().map(|p| if let Part::Text(t) = p { t.clone() } else { "(picture)".into() }).collect::<Vec<_>>().join(" | "), o.error)
        })
        .collect()
}

/// Every call has its answer, and the turns follow each other as the providers take them.
fn well_formed(conversation: &Conversation) {
    let mut waiting: Option<Vec<String>> = None;
    for (at, message) in conversation.messages.iter().enumerate() {
        match (message, waiting.take()) {
            (Message::Results(outputs), Some(ids)) => assert_eq!(outputs.iter().map(|o| o.id.clone()).collect::<Vec<_>>(), ids, "at {at}"),
            (Message::User(_), None) => {
                assert!(at == 0 || matches!(conversation.messages[at - 1], Message::Assistant { .. }), "a request after no answer at {at}")
            }
            (Message::Assistant { calls, .. }, None) => {
                assert!(at > 0 && !matches!(conversation.messages[at - 1], Message::Assistant { .. }), "two turns of the model at {at}");
                waiting = (!calls.is_empty()).then(|| calls.iter().map(|c| c.id.clone()).collect());
            }
            (other, waiting) => panic!("at {at}: {other:?} while waiting for {waiting:?}"),
        }
    }
    assert!(waiting.is_none(), "calls without answers");
    assert!(matches!(conversation.messages.last(), None | Some(Message::Assistant { .. })), "the last turn is the model's");
}

#[tokio::test]
async fn a_question_about_the_window_is_answered_from_its_list() {
    let (mut window, model) = (window(), script(vec![says(" There is a Send button. ")]));
    let mut conversation = Conversation::default();
    let outcome = go(&mut window, &model, &settings(Permission::AskRisky), &mut conversation, "what is here?").await;
    assert_eq!(outcome, Outcome::Answer("There is a Send button.".into()));
    let seen = model.seen.lock().unwrap();
    let Message::User(parts) = &seen[0][0] else { panic!() };
    assert_eq!(parts[0], Part::text("what is here?"));
    let Part::Text(list) = &parts[1] else { panic!() };
    assert!(list.starts_with("<screen>\nWindow \"Notes after 0 steps\"") && list.contains("2 button \"Send\""), "{list}");
    assert!(window.done.is_empty());
    well_formed(&conversation);
}

#[tokio::test]
async fn steps_are_done_in_order_and_the_window_is_read_once_after_the_last() {
    let model = script(vec![
        calls(&[
            ("set_text", json!({ "object": 1, "text": "hello", "note": "Writing the message" })),
            ("activate", json!({ "object": 3, "note": "Pressing Cancel" })),
        ]),
        says("Done."),
    ]);
    let mut window = window();
    let mut conversation = Conversation::default();
    let outcome = go(&mut window, &model, &settings(Permission::AskRisky), &mut conversation, "write hello and cancel").await;
    assert_eq!(outcome, Outcome::Answer("Done.".into()));
    assert_eq!(window.done, [Action::SetText { object: 0, text: "hello".into() }, Action::Activate { object: 2 }]);
    assert_eq!(window.said, ["Writing the message", "Pressing Cancel"]);
    assert_eq!(window.reads, 2, "once for the request, once after the steps");
    let got = results(&conversation, 2);
    assert_eq!(got[0], ("Done.".into(), false));
    assert!(got[1].0.starts_with("Done. | <screen>\nWindow \"Notes after 2 steps\""), "{}", got[1].0);
    assert_eq!(conversation.usage.input, 100);
    well_formed(&conversation);
}

#[tokio::test]
async fn a_step_that_matters_waits_for_the_users_word() {
    let send = || calls(&[("activate", json!({ "object": 2, "note": "Sending" })), ("press_key", json!({ "keys": "tab", "note": "Moving on" }))]);
    // Refused: neither it nor the step after it is done, and the model is told.
    let (mut refused, model) = (window(), script(vec![send(), says("I did not send it.")]));
    let mut conversation = Conversation::default();
    let outcome = go(&mut refused, &model, &settings(Permission::AskRisky), &mut conversation, "send it").await;
    assert_eq!(outcome, Outcome::Answer("I did not send it.".into()));
    assert!(refused.done.is_empty());
    assert_eq!(refused.asked.len(), 1);
    let (why, step) = &refused.asked[0];
    assert_eq!((*why, step.note.as_str(), step.target.as_deref(), step.secret), (Reason::Risky, "Sending", Some("Send"), false));
    let got = results(&conversation, 2);
    assert!(got[0].0.starts_with("The user refused this step.") && got[0].1);
    assert_eq!(got[1], ("Not done: the user refused an earlier step of this turn.".into(), true));
    well_formed(&conversation);

    // Allowed for the task: asked once, though two steps matter.
    let model = script(vec![send(), calls(&[("activate", json!({ "object": 2, "note": "Sending again", "risky": true }))]), says("Sent twice.")]);
    let mut allowed = window();
    allowed.verdicts = VecDeque::from([Verdict::AllowTask]);
    let outcome = go(&mut allowed, &model, &settings(Permission::AskRisky), &mut Conversation::default(), "send it twice").await;
    assert_eq!(outcome, Outcome::Answer("Sent twice.".into()));
    assert_eq!((allowed.asked.len(), allowed.done.len()), (1, 3));
}

#[tokio::test]
async fn a_password_field_is_asked_about_even_when_nothing_else_is() {
    let model = script(vec![calls(&[("set_text", json!({ "object": 4, "text": "hunter2", "note": "Typing the password" }))]), says("Typed.")]);
    let mut window = window();
    window.verdicts = VecDeque::from([Verdict::Allow]);
    let outcome = go(&mut window, &model, &settings(Permission::Automatic), &mut Conversation::default(), "my password is hunter2, type it").await;
    assert_eq!(outcome, Outcome::Answer("Typed.".into()));
    assert_eq!((window.asked[0].0, window.asked[0].1.secret), (Reason::Password, true));
    assert_eq!(window.done, [Action::SetText { object: 3, text: "hunter2".into() }]);
}

#[tokio::test]
async fn what_the_model_gets_wrong_is_told_to_it_and_nothing_is_done() {
    let model = script(vec![
        calls(&[
            ("activate", json!({ "object": 9, "note": "n" })),
            ("shell", json!({ "command": "rm -rf /" })),
            ("press_key", json!({ "keys": "f13", "note": "n" })),
            ("read_screen", json!({})),
            ("focus", json!({ "object": 1, "note": "n" })),
            ("click", json!({ "x": 5, "y": 6, "note": "n" })),
        ]),
        says("Sorry."),
    ]);
    let mut window = window();
    let mut conversation = Conversation::default();
    go(&mut window, &model, &settings(Permission::Automatic), &mut conversation, "do things").await;
    let got = results(&conversation, 2);
    assert_eq!(got[0], ("There is no object 9 in the list.".into(), true));
    assert_eq!(got[1], ("there is no tool `shell`".into(), true));
    assert_eq!(got[2], ("There is no key f13.".into(), true));
    assert!(got[3].0.starts_with("<screen>\nWindow \"Notes after 1 steps\"") && !got[3].1);
    // The window was read again in the turn: a number of the older list is not trusted.
    assert_eq!(got[4], (RENUMBERED.into(), true));
    // A step that names no object is still done, and the window read after it.
    assert!(got[5].0.starts_with("Done. | <screen>\nWindow \"Notes after 2 steps\""), "{}", got[5].0);
    assert_eq!(window.done.len(), 2);
    assert_eq!(window.done[1], Action::Click { place: Place::Point(5, 6), button: crate::tools::Button::Left, double: false });
    well_formed(&conversation);
}

#[tokio::test]
async fn reading_tools_give_text_between_marks_and_pictures() {
    let model = script(vec![
        calls(&[
            ("read_screen", json!({ "page": 2 })),
            ("find_objects", json!({ "text": "send" })),
            ("read_text", json!({ "object": 1 })),
            ("recognize_text", json!({})),
            ("take_screenshot", json!({})),
            ("auri_commands", json!({ "query": "rate" })),
            ("ask_user", json!({ "question": "Which?" })),
            ("ask_user", json!({ "question": "Which?" })),
        ]),
        says("Read."),
    ]);
    let mut window = window();
    window.answers = VecDeque::from([Some("the first".into()), None]);
    let mut limits = settings(Permission::AskRisky);
    limits.per_page = 2;
    let mut conversation = Conversation::default();
    go(&mut window, &model, &limits, &mut conversation, "read").await;
    let got = results(&conversation, 2);
    assert!(got[0].0.contains("\n3 button \"Cancel\"") && got[0].0.contains("page 2 of 2"), "{}", got[0].0);
    assert_eq!(window.reads, 1, "a page of the list the model has is not a new reading of the window");
    assert!(got[1].0.contains("2 button \"Send\""));
    assert_eq!(got[2].0, "<text>\ntext of 0\n‹/text› more\n</text>");
    assert!(got[3].0.starts_with("<screen>\n\"Play 'now'\" at x 40, y 12\n</screen>"), "{}", got[3].0);
    assert_eq!(got[4].0, "A picture of the window, 800 by 600 pixels. A point of the picture is the same point of the window. | (picture)");
    assert_eq!(got[5].0, "commands for rate");
    assert_eq!(got[6].0, "The user answered: the first");
    assert_eq!(got[7].0, "The user closed the question without answering.");
    assert!(got.iter().all(|(_, error)| !error));
}

#[tokio::test]
async fn a_task_the_user_stops_ends_at_once_with_every_call_answered() {
    let cancel = Cancel::new();
    let model = script(vec![
        calls(&[
            ("press_key", json!({ "keys": "tab", "note": "n" })),
            ("press_key", json!({ "keys": "tab", "note": "n" })),
            ("read_screen", json!({})),
        ]),
        says("never"),
    ]);
    let mut window = window();
    window.stop_after = Some((1, cancel));
    let mut conversation = Conversation::default();
    let outcome = go(&mut window, &model, &settings(Permission::Automatic), &mut conversation, "tab a lot").await;
    assert_eq!(outcome, Outcome::Stopped);
    assert_eq!(window.done.len(), 1);
    let got = results(&conversation, 2);
    assert_eq!(got[1], ("Not done: the user stopped the task.".into(), true));
    assert_eq!(got[2], ("Not done: the task ended.".into(), true));
    assert_eq!(model.seen.lock().unwrap().len(), 1, "the model is not asked again");
    well_formed(&conversation);

    // Stopped while the model thinks: the request is taken back, the conversation as it was.
    let (mut window, model, cancel) = (self::window(), script(vec![says("never")]), Cancel::new());
    cancel.cancel();
    let mut conversation = Conversation::default();
    let outcome = run(With { host: &mut window, model: &model, cancel: &cancel }, &settings(Permission::Automatic), &mut conversation, "hello").await;
    assert_eq!((outcome, conversation.messages.len()), (Outcome::Stopped, 0));
}

#[tokio::test]
async fn a_task_is_stopped_while_the_desktop_asks_whether_the_screen_may_be_pictured() {
    for tool in ["recognize_text", "take_screenshot"] {
        let (mut window, cancel) = (window(), Cancel::new());
        window.unanswered = Some(cancel.clone());
        let model = script(vec![calls(&[(tool, json!({}))]), says("never")]);
        let mut conversation = Conversation::default();
        let settings = settings(Permission::Automatic);
        let task = run(With { host: &mut window, model: &model, cancel: &cancel }, &settings, &mut conversation, "what is there");
        let outcome = tokio::time::timeout(std::time::Duration::from_secs(5), task).await.expect("the task ends at once");
        assert_eq!(outcome, Outcome::Stopped, "{tool}");
        assert_eq!(results(&conversation, 2), [("Not done: the user stopped the task.".into(), true)]);
    }
}

#[tokio::test]
async fn a_failure_of_the_model_ends_the_task_and_leaves_the_conversation_whole() {
    let key = ModelError::new(ErrorKind::Key, "invalid x-api-key");
    let (mut window, model) = (window(), script(vec![Err(key.clone())]));
    let mut conversation = Conversation::default();
    assert_eq!(go(&mut window, &model, &settings(Permission::Automatic), &mut conversation, "hello").await, Outcome::Failed(key.clone()));
    assert!(conversation.messages.is_empty(), "a request that came to nothing is taken back");

    let model = script(vec![calls(&[("press_key", json!({ "keys": "tab", "note": "n" }))]), Err(key.clone())]);
    assert_eq!(go(&mut window, &model, &settings(Permission::Automatic), &mut conversation, "hello").await, Outcome::Failed(key));
    assert_eq!(conversation.messages.len(), 4);
    assert!(
        matches!(&conversation.messages[3], Message::Assistant { text, .. } if text == "[The task ended here without a final answer: the model could not be asked.]")
    );
    well_formed(&conversation);

    // And the next request goes on from there.
    let model = script(vec![says("Hello again.")]);
    assert_eq!(
        go(&mut window, &model, &settings(Permission::Automatic), &mut conversation, "still there?").await,
        Outcome::Answer("Hello again.".into())
    );
    assert_eq!(model.seen.lock().unwrap()[0].len(), 5, "the model is told all that went before");
    well_formed(&conversation);
}

#[tokio::test]
async fn a_refusal_and_a_cut_turn_end_the_task() {
    let refused = Ok(Reply { text: String::new(), calls: Vec::new(), native: None, stop: Stop::Refused("cyber".into()), usage: Usage::default() });
    let mut conversation = Conversation::default();
    assert_eq!(
        go(&mut window(), &script(vec![refused]), &settings(Permission::Automatic), &mut conversation, "x").await,
        Outcome::Refused("cyber".into())
    );
    let mut cut = calls(&[("press_key", json!({ "keys": "tab", "note": "n" }))]).unwrap();
    cut.stop = Stop::Length;
    let mut window = window();
    assert_eq!(go(&mut window, &script(vec![Ok(cut)]), &settings(Permission::Automatic), &mut conversation, "x").await, Outcome::CutShort);
    assert!(window.done.is_empty(), "calls of a cut turn are not done");
    // An answer that was cut is still an answer.
    let long = Ok(Reply { text: "The window shows".into(), calls: Vec::new(), native: None, stop: Stop::Length, usage: Usage::default() });
    assert_eq!(
        go(&mut window, &script(vec![long]), &settings(Permission::Automatic), &mut conversation, "x").await,
        Outcome::Answer("The window shows".into())
    );
    well_formed(&conversation);
}

#[tokio::test]
async fn a_task_takes_no_more_steps_than_it_may() {
    let tab = |n: usize| calls(&[("press_key", json!({ "keys": "tab", "times": n, "note": "n" }))]);
    let mut limits = settings(Permission::Automatic);
    limits.most_steps = 2;
    // Told at its last step, the model answers.
    let (mut window, model) = (window(), script(vec![tab(1), tab(2), says("I pressed Tab three times; more is left.")]));
    let mut conversation = Conversation::default();
    let outcome = go(&mut window, &model, &limits, &mut conversation, "tab forever").await;
    assert_eq!(outcome, Outcome::Answer("I pressed Tab three times; more is left.".into()));
    assert!(!results(&conversation, 2)[0].0.contains("last step") && results(&conversation, 4)[0].0.ends_with(LAST_STEP));
    // A model that asks for more all the same gets nothing done.
    let (mut window, model) = (self::window(), script(vec![tab(1), tab(2), tab(3), says("never")]));
    let mut conversation = Conversation::default();
    assert_eq!(go(&mut window, &model, &limits, &mut conversation, "tab forever").await, Outcome::StepLimit);
    assert_eq!(window.done.len(), 2);
    well_formed(&conversation);
}

#[tokio::test]
async fn a_model_that_goes_in_a_circle_is_told_and_then_stopped() {
    let same = || calls(&[("find_objects", json!({ "text": "nothing" }))]);
    let mut limits = settings(Permission::Automatic);
    limits.most_steps = 20;
    let (mut window, model) = (window(), script((0..8).map(|_| same()).collect()));
    let mut conversation = Conversation::default();
    assert_eq!(go(&mut window, &model, &limits, &mut conversation, "find it").await, Outcome::Stuck);
    assert_eq!(model.seen.lock().unwrap().len(), REPEATS_ENDED);
    assert!(!results(&conversation, 4)[0].0.contains("exactly this before"));
    assert!(results(&conversation, 6)[0].0.ends_with(REPEATED));
    well_formed(&conversation);
}

#[tokio::test]
async fn nothing_is_read_or_done_behind_a_lock_screen() {
    let mut locked = window();
    locked.screen = Err(Blocked::Locked);
    let model = script(vec![says("never")]);
    let mut conversation = Conversation::default();
    assert_eq!(go(&mut locked, &model, &settings(Permission::Automatic), &mut conversation, "hello").await, Outcome::Blocked(Blocked::Locked));
    assert!(conversation.messages.is_empty() && model.seen.lock().unwrap().is_empty(), "the model is not even asked");
}

#[tokio::test]
async fn a_long_conversation_is_cut_down_before_the_model_is_asked() {
    let mut conversation = Conversation::default();
    for n in 0..30 {
        conversation.messages.push(Message::user(format!("request {n} {}", "x".repeat(600))));
        conversation.messages.push(Message::Assistant { text: "Done.".into(), calls: Vec::new(), native: None });
    }
    let mut limits = settings(Permission::Automatic);
    limits.budget = 1500;
    let (mut window, model) = (window(), script(vec![says("Fine.")]));
    assert_eq!(go(&mut window, &model, &limits, &mut conversation, "and now?").await, Outcome::Answer("Fine.".into()));
    let seen = model.seen.lock().unwrap();
    assert!(seen[0].len() < 20, "{} messages", seen[0].len());
    assert!(
        matches!(seen[0].last(), Some(Message::User(parts)) if parts.iter().any(|p| p == &Part::text("and now?"))),
        "the request under way is kept"
    );
    well_formed(&conversation);
}
