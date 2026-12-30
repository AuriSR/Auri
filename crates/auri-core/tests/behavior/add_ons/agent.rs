//! What Auri Agent asks of the state owner: what has the focus, typing
//! (into a password field only with the user's word), keys, and the text
//! of an object in parts; all of it only in the window that was looked at,
//! while it is in front. Against the in-memory provider.
use auri_ax::NodeId;
use auri_ax::{AxEvent, EventKind, Protection, Role, State};
use auri_core::{AgentAct, AgentApplication, AgentAsk, AgentFocus, AgentWindowId, Core, CoreConfig, EventQueue, HostNews, Typing};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider, APP};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

const WINDOW: u32 = 2;
const TITLE: u32 = 3;
const PASSWORD: u32 = 4;
const LONG: u32 = 5;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    news: mpsc::UnboundedSender<HostNews>,
    asks: mpsc::Sender<AgentAsk>,
    /// What was typed for the agent.
    typed: Arc<Mutex<Vec<Typing>>>,
    /// The keyboard types nothing (a character the layout has no key for).
    no_keys: Arc<AtomicBool>,
}

/// A window of another application, and one of Auri's own.
fn other(n: u32) -> NodeId {
    NodeId::new(":1.9", format!("/mock/{n}"), 0)
}
fn own(n: u32) -> NodeId {
    NodeId::new(":1.3", format!("/mock/{n}"), 0)
}

mod support {
    use auri_core::{Host, PowerStatus};
    use futures_util::future::BoxFuture;

    pub struct NoComputer;

    impl Host for NoComputer {
        fn power(&self) -> BoxFuture<'static, Option<PowerStatus>> {
            Box::pin(async { None })
        }
        fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
            Box::pin(async { Ok(None) })
        }
    }
}

fn start() -> Harness {
    let provider = MockProvider::new();
    let app = provider.add(node(1), None, Role::Application, "Editor", &[]);
    let window = provider.add(node(WINDOW), Some(&app), Role::Window, "Sign in - Editor", &[]);
    provider.set_active_window(Some(&window));
    let mail = provider.add(other(1), None, Role::Application, "Mail", &[]);
    provider.add(other(2), Some(&mail), Role::Window, "Send? - Mail", &[]);
    let auri = provider.add(own(1), None, Role::Application, "auri-ui", &[]);
    provider.add(own(2), Some(&auri), Role::Window, "Auri Agent", &[]);
    provider.add(node(TITLE), Some(&window), Role::Entry, "User name", &[State::Focusable, State::Editable]);
    provider.set_text(&node(TITLE), "ada", 3);
    provider.add(node(PASSWORD), Some(&window), Role::PasswordEntry, "Password", &[State::Focusable, State::Editable]);
    provider.update(&node(PASSWORD), |s| s.protection = Protection::Protected);
    provider.set_text(&node(PASSWORD), "hunter2", 0);
    provider.add(node(LONG), Some(&window), Role::Entry, "Notes", &[State::Focusable, State::Editable]);
    provider.set_text(&node(LONG), &format!("{}END", "x".repeat(12_000)), 0);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (news, told) = mpsc::unbounded_channel();
    let (asks, asked) = mpsc::channel(16);
    let (requests, _commands) = mpsc::unbounded_channel();
    let typed = Arc::new(Mutex::new(Vec::new()));
    let no_keys = Arc::new(AtomicBool::new(false));
    let (types, none) = (typed.clone(), no_keys.clone());
    let core = Core::new(Arc::new(provider.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_host(Arc::new(support::NoComputer), told)
        .with_typing(move |typing| {
            if none.load(Ordering::SeqCst) {
                return false;
            }
            types.lock().unwrap().push(typing);
            true
        })
        .with_agent(requests, asked);
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider, queue, news, asks, typed, no_keys }
}

impl Harness {
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }
    async fn ask<T>(&self, make: impl FnOnce(oneshot::Sender<T>) -> AgentAsk) -> T {
        let (reply, answer) = oneshot::channel();
        self.asks.send(make(reply)).await.unwrap();
        self.settle().await;
        answer.await.expect("answered")
    }
    /// A step in the window that was looked at.
    async fn act(&self, act: AgentAct) -> Result<(), String> {
        self.ask(|reply| AgentAsk::Act { act, window: Some(AgentWindowId::Accessible(node(WINDOW))), reply }).await
    }
    fn typed(&self) -> Vec<Typing> {
        std::mem::take(&mut *self.typed.lock().unwrap())
    }
}

fn key(keys: &str, secret: bool) -> AgentAct {
    AgentAct::Key { keys: keys.into(), times: 1, secret }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_typed_into_a_password_field_without_the_users_word() {
    let h = start();
    h.focus(TITLE).await;
    assert_eq!(h.ask(AgentAsk::Focused).await, Some(AgentFocus { name: "User name".into(), secret: false }));
    assert_eq!(h.act(AgentAct::Type { text: "ada".into(), secret: false }).await, Ok(()));
    assert_eq!(h.act(key("x", false)).await, Ok(()));
    assert_eq!(h.typed(), [Typing::Text("ada".into()), Typing::AgentKey { key: "x".into(), modifiers: vec![] }]);

    // The focus moves on: what is typed now would go into the password field.
    h.focus(PASSWORD).await;
    assert_eq!(h.ask(AgentAsk::Focused).await, Some(AgentFocus { name: "Password".into(), secret: true }));
    // A character, the space bar and what is pasted: all of it writes.
    let writes = ["h", "shift+H", "space", "Space Bar", "ctrl+v", "control+shift+V", "shift+Insert"].map(|keys| key(keys, false));
    for refused in [AgentAct::Type { text: "hunter2".into(), secret: false }].into_iter().chain(writes) {
        let why = h.act(refused.clone()).await.expect_err("not typed");
        assert!(why.contains("password field") && !why.contains("hunter2"), "{refused:?}: {why}");
    }
    assert_eq!(h.typed(), [], "nothing reached the keyboard");
    // A key that types nothing is pressed there as anywhere.
    assert_eq!(h.act(key("ctrl+a", false)).await, Ok(()));
    assert_eq!(h.act(key("Tab", false)).await, Ok(()));
    assert_eq!(h.typed().len(), 2);
    // With the user's word it is typed.
    assert_eq!(h.act(AgentAct::Type { text: "hunter2".into(), secret: true }).await, Ok(()));
    assert_eq!(h.act(key("h", true)).await, Ok(()));
    assert_eq!(h.typed(), [Typing::Text("hunter2".into()), Typing::AgentKey { key: "h".into(), modifiers: vec![] }]);
}

#[tokio::test(start_paused = true)]
async fn a_long_text_is_given_in_parts_and_a_password_never() {
    let h = start();
    h.focus(TITLE).await;
    let text = |n: u32, from: usize| h.ask(move |reply| AgentAsk::Text { node: node(n), from, reply });
    // As much as is given at once, and one character more: there is more to read.
    let first = text(LONG, 0).await.unwrap();
    assert_eq!((first.chars().count(), first.ends_with("xE")), (12_001, true));
    assert_eq!(text(LONG, 12_000).await.as_deref(), Ok("END"));
    assert_eq!(text(LONG, 20_000).await.as_deref(), Ok(""));
    assert_eq!(text(TITLE, 0).await.as_deref(), Ok("ada"));
    assert!(text(PASSWORD, 0).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn behind_a_lock_screen_nothing_is_told_and_nothing_is_typed() {
    let h = start();
    h.focus(TITLE).await;
    h.provider.set_withheld(APP, true);
    h.news.send(HostNews::Locked(true)).unwrap();
    h.settle().await;
    assert_eq!(h.ask(AgentAsk::Focused).await, None);
    assert!(h.act(AgentAct::Type { text: "ada".into(), secret: true }).await.is_err());
    assert!(h.act(key("enter", false)).await.is_err());
    assert_eq!(h.typed(), []);
}

#[tokio::test(start_paused = true)]
async fn a_step_is_done_only_in_the_window_that_was_looked_at_and_never_in_auris_own() {
    let h = start();
    h.focus(TITLE).await;
    let looked = h.ask(AgentAsk::Look).await.unwrap();
    assert_eq!((looked.window.clone(), looked.title.as_str()), (Some(AgentWindowId::Accessible(node(WINDOW))), "Sign in - Editor"));
    assert_eq!(h.act(key("tab", false)).await, Ok(()));

    // Another application's window came up over it: the Enter meant for the form does not go into it.
    h.provider.set_active_window(Some(&other(2)));
    // Nor a command of Auri's, which acts where Auri is: on what has the focus there.
    let command = AgentAct::Command("speech.stop".into());
    for step in
        [key("enter", false), AgentAct::Type { text: "x".into(), secret: false }, AgentAct::Activate(node(TITLE)), AgentAct::Pointer, command.clone()]
    {
        let why = h.act(step.clone()).await.expect_err("not done");
        assert!(why.contains("another window is in front"), "{step:?}: {why}");
    }
    // One of Auri's own (the chat, its menu): nothing is done in it, whatever was looked at.
    h.provider.set_active_window(Some(&own(2)));
    let in_own = h.ask(|reply| AgentAsk::Act { act: key("enter", false), window: Some(AgentWindowId::Accessible(own(2))), reply }).await;
    assert!(in_own.expect_err("not done").contains("Auri's own windows"));
    assert!(h.act(key("enter", false)).await.is_err());
    let in_own = h.ask(|reply| AgentAsk::Act { act: command.clone(), window: Some(AgentWindowId::Accessible(own(2))), reply }).await;
    assert!(in_own.expect_err("no command either").contains("Auri's own windows"));
    assert_eq!(h.typed().len(), 1, "only the first key was pressed");

    // The window is in front again: the work goes on.
    h.provider.set_active_window(Some(&node(WINDOW)));
    assert_eq!(h.act(key("enter", false)).await, Ok(()));
    assert_eq!(h.act(command).await, Ok(()));
}

#[tokio::test(start_paused = true)]
async fn a_window_that_tells_nothing_is_known_from_another_such_and_an_object_that_is_gone_has_no_place() {
    let h = start();
    h.focus(TITLE).await;
    // Where an object is now is told while it is there; one that is there no more has no place to click at.
    h.provider.set_rect(&node(TITLE), 10, 20, 100, 30);
    let place = h.ask(|reply| AgentAsk::Where { node: node(TITLE), reply }).await.expect("it is there");
    assert_eq!((place.x, place.y, place.width, place.height), (10, 20, 100, 30));
    assert_eq!(h.ask(|reply| AgentAsk::Where { node: node(99), reply }).await, None);
    assert_eq!(h.ask(|reply| AgentAsk::Where { node: node(PASSWORD), reply }).await, None, "it never said where it is");

    // A game is in front: it is the window system's window 7 to the agent.
    h.provider.set_active_window(None);
    let plain = |id: u32| HostNews::PlainWindow(Some(auri_core::PlainWindow { id, title: "Game".into(), pid: Some(id + 1000), wine: None, since: std::time::Instant::now() }));
    h.news.send(plain(7)).unwrap();
    h.settle().await;
    let looked = h.ask(AgentAsk::Look).await.unwrap();
    assert_eq!((looked.window.clone(), looked.plain), (Some(AgentWindowId::Plain(7)), true));
    let in_game = |act: AgentAct| h.ask(move |reply| AgentAsk::Act { act, window: Some(AgentWindowId::Plain(7)), reply });
    assert_eq!(in_game(key("space", false)).await, Ok(()));
    // Its launcher went and the game itself came: a point of the picture of the one is none of the other.
    h.news.send(plain(8)).unwrap();
    h.settle().await;
    assert!(in_game(key("space", false)).await.expect_err("not done").contains("another window is in front"));
    assert_eq!(h.typed().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_focus_is_known_to_be_in_an_object_and_text_without_a_key_takes_the_place_of_what_is_selected() {
    let h = start();
    h.focus(TITLE).await;
    assert!(h.ask(|reply| AgentAsk::FocusIn { node: node(TITLE), reply }).await);
    assert!(h.ask(|reply| AgentAsk::FocusIn { node: node(WINDOW), reply }).await, "an object inside it has the focus");
    assert!(!h.ask(|reply| AgentAsk::FocusIn { node: node(LONG), reply }).await);

    // All of the field is selected, and the layout has no key for what is written: the old text goes all the same.
    h.no_keys.store(true, Ordering::SeqCst);
    h.provider.set_selection(&node(TITLE), Some((0, 3)));
    assert_eq!(h.act(AgentAct::Type { text: "zoë".into(), secret: false }).await, Ok(()));
    assert_eq!(h.provider.text(&node(TITLE)).as_deref(), Some("zoë"));
    // Nothing selected: put in where the caret is.
    assert_eq!(h.act(AgentAct::Type { text: "!".into(), secret: false }).await, Ok(()));
    assert_eq!(h.provider.text(&node(TITLE)).as_deref(), Some("zoë!"));
}

/// The conversations with the agent are told apart by the application the user is in.
#[tokio::test(start_paused = true)]
async fn the_application_the_user_is_in_is_told_and_auris_own_windows_are_none() {
    let h = start();
    h.focus(TITLE).await;
    let named = |name: &str| Some(AgentApplication::Named(name.into()));
    assert_eq!(h.ask(AgentAsk::Application).await, named("Editor"));
    // The chat, or Auri's menu the chat is opened from, is in front: the user is still in the editor.
    h.provider.set_active_window(Some(&own(2)));
    assert_eq!(h.ask(AgentAsk::Application).await, named("Editor"));
    h.provider.set_active_window(Some(&other(2)));
    assert_eq!(h.ask(AgentAsk::Application).await, named("Mail"));
    h.provider.set_active_window(Some(&own(2)));
    assert_eq!(h.ask(AgentAsk::Application).await, named("Mail"));

    // A game tells no name: it is known by its process, and by its window where the window system does not say whose that is.
    h.provider.set_active_window(None);
    let plain = |id: u32, pid| HostNews::PlainWindow(Some(auri_core::PlainWindow { id, title: "Game".into(), pid, wine: None, since: std::time::Instant::now() }));
    h.news.send(plain(7, Some(4242))).unwrap();
    h.settle().await;
    assert_eq!(h.ask(AgentAsk::Application).await, Some(AgentApplication::Process(4242)));
    h.news.send(plain(8, None)).unwrap();
    h.settle().await;
    assert_eq!(h.ask(AgentAsk::Application).await, Some(AgentApplication::Window(8)));
    // Back in the editor, where the focus still is.
    h.provider.set_active_window(Some(&node(WINDOW)));
    h.focus(LONG).await;
    assert_eq!(h.ask(AgentAsk::Application).await, named("Editor"));
}
