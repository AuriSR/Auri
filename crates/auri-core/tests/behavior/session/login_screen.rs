//! A login screen that no key reaches Auri in (GDM's, on Wayland): what is
//! typed is told by its count alone, a new focus cuts off what is being
//! said, and nothing is said while another session is in front. Against the
//! in-memory provider, with the session told as the host would tell it.
use auri_ax::{AxEvent, EventKind, NodeId, Protection, Role, State};
use auri_core::{Core, CoreConfig, EntryKind, EventQueue, Host, HostNews, PowerStatus, SharedLog};
use auri_speech::recording::RecordingBackend;
use auri_speech::Fate;
use auri_testkit::{node, MockProvider};
use futures_util::future::BoxFuture;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

const WINDOW: u32 = 2;
const PASSWORD: u32 = 3;
const OPTIONS: u32 = 4;

struct NoComputer;

impl Host for NoComputer {
    fn power(&self) -> BoxFuture<'static, Option<PowerStatus>> {
        Box::pin(async { None })
    }
    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
        Box::pin(async { Ok(None) })
    }
}

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    news: mpsc::UnboundedSender<HostNews>,
    log: SharedLog,
    stop: Option<oneshot::Sender<()>>,
    core: tokio::task::JoinHandle<auri_core::Stats>,
}

/// `speaks`: how long each utterance takes.
fn start(cfg: CoreConfig, speaks: Duration) -> Harness {
    let provider = MockProvider::new();
    let app = provider.add(node(1), None, Role::Application, "gnome-shell", &[]);
    let window = provider.add(node(WINDOW), Some(&app), Role::Window, "Login", &[]);
    provider.add(node(PASSWORD), Some(&window), Role::Entry, "Password", &[State::Focusable, State::Editable]);
    // A password that is shown looks like any other text; what the platform hides is marked.
    provider.update(&node(PASSWORD), |s| s.protection = Protection::Protected);
    provider.add(node(OPTIONS), Some(&window), Role::Button, "Login Options", &[State::Focusable]);
    provider.set_text(&node(PASSWORD), "", 0);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(speaks);
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (news, told) = mpsc::unbounded_channel();
    let core = Core::new(Arc::new(provider.clone()), queue.clone(), speech, rx, cfg).with_host(Arc::new(NoComputer), told);
    let log = core.log();
    let (stop, stopped) = oneshot::channel::<()>();
    let core = tokio::spawn(core.run(async move {
        let _ = stopped.await;
    }));
    Harness { provider, queue, news, log, stop: Some(stop), core }
}

fn keyless() -> CoreConfig {
    CoreConfig { announce_lifecycle: false, keyless: true, wayland: true, ..Default::default() }
}

impl Harness {
    fn transcript(&self) -> String {
        self.log.lock().unwrap().transcript()
    }
    fn said(&self) -> Vec<String> {
        self.transcript().lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    /// What became of the utterance that says `text`.
    fn fate(&self, text: &str) -> Option<Fate> {
        self.log.lock().unwrap().entries().filter(|e| e.kind == EntryKind::Say(text.into())).last()?.fate
    }
    /// How often something was left out for `reason`. The log is let go of
    /// here: an assertion that held it would wait for itself when it fails.
    fn skipped(&self, reason: &'static str) -> usize {
        self.log.lock().unwrap().entries().filter(|e| e.kind == EntryKind::Skip(reason)).count()
    }
    async fn wait(&self, ms: u64) {
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }
    async fn tell(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
        self.wait(100).await;
    }
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.tell(EventKind::FocusGained(node(n))).await;
    }
    async fn typed(&self, at: i32, text: &str) {
        self.provider.set_text(&node(PASSWORD), text, text.chars().count() as i32);
        let length = text.chars().count() as i32 - at;
        self.tell(EventKind::TextInserted { node: node(PASSWORD), start: at, length, inserted: None }).await;
    }
    async fn front(&self, front: bool) {
        self.news.send(HostNews::InFront(front)).unwrap();
        self.wait(1500).await;
    }
}

fn announcement(from: NodeId, text: &str) -> EventKind {
    EventKind::Announcement { node: from, text: text.into(), assertive: true, live: false }
}

#[tokio::test(start_paused = true)]
async fn each_character_typed_or_taken_out_is_said_as_hidden_though_no_key_explains_it() {
    let h = start(keyless(), Duration::from_millis(10));
    h.focus(PASSWORD).await;
    let before = h.said().len();
    h.typed(0, "s").await;
    h.typed(1, "se").await;
    h.provider.set_text(&node(PASSWORD), "s", 1);
    h.tell(EventKind::TextDeleted { node: node(PASSWORD), start: 1, length: 1, removed: None }).await;
    assert_eq!(h.said()[before..], ["star", "star", "star"]);
    // Several characters that came at once are one insertion.
    h.typed(1, "secret").await;
    assert_eq!(h.said().len(), before + 4);
    // The login screen empties the field itself when the password was wrong.
    h.provider.set_text(&node(PASSWORD), "", 0);
    h.tell(EventKind::TextDeleted { node: node(PASSWORD), start: 0, length: 6, removed: None }).await;
    assert_eq!(h.said().len(), before + 4, "{:?}", h.said());
    assert!(!h.transcript().contains("secret"), "{}", h.transcript());
}

#[tokio::test(start_paused = true)]
async fn where_keys_reach_auri_an_insertion_no_key_explains_says_nothing() {
    let h = start(CoreConfig { keyless: false, ..keyless() }, Duration::from_millis(10));
    h.focus(PASSWORD).await;
    let before = h.said().len();
    h.typed(0, "s").await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_new_focus_and_typing_cut_off_what_is_being_said() {
    let h = start(keyless(), Duration::from_secs(4));
    h.focus(OPTIONS).await;
    h.news.send(HostNews::Message("a long message".into())).unwrap();
    h.wait(4500).await;
    // The message is being said.
    h.focus(PASSWORD).await;
    assert_eq!(h.last(), "Password, edit");
    assert_eq!(h.fate("a long message"), Some(Fate::Cancelled));
    h.typed(0, "s").await;
    assert_eq!(h.fate("Password, edit"), Some(Fate::Cancelled));
}

#[tokio::test(start_paused = true)]
async fn that_the_password_was_wrong_is_heard_to_its_end_before_the_field_it_asks_for_again() {
    let h = start(keyless(), Duration::from_secs(3));
    h.focus(OPTIONS).await;
    h.wait(4000).await;
    h.tell(announcement(node(WINDOW), "Sorry, that did not work")).await;
    h.focus(PASSWORD).await;
    h.wait(4000).await;
    assert_eq!(h.last(), "Password, edit");
    assert_eq!(h.fate("Sorry, that did not work"), Some(Fate::Spoken));
}

#[tokio::test(start_paused = true)]
async fn behind_another_session_nothing_is_said_and_the_focus_is_said_again_when_it_is_back() {
    let h = start(keyless(), Duration::from_secs(3));
    h.provider.set_active_window(Some(&node(WINDOW)));
    h.focus(PASSWORD).await;
    h.front(false).await;
    assert_eq!(h.fate(&h.last()), Some(Fate::Cancelled), "stopped at once");
    let before = h.said().len();
    h.focus(OPTIONS).await;
    h.tell(announcement(node(WINDOW), "Sorry, that did not work")).await;
    h.news.send(HostNews::Message("a message".into())).unwrap();
    h.wait(3000).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // Nor was the screen read for them.
    assert_eq!(h.skipped("an event while another session is in front"), 2, "{}", h.transcript());
    h.front(true).await;
    assert_eq!(h.last(), "Login, window. Login Options, button");
}

#[tokio::test(start_paused = true)]
async fn started_behind_another_session_auri_says_nothing_not_even_that_it_is_ready() {
    let h =
        start(CoreConfig { announce_lifecycle: true, away: true, must_hear_notices: vec!["heard".into()], ..keyless() }, Duration::from_millis(10));
    h.provider.set_active_window(Some(&node(WINDOW)));
    h.focus(PASSWORD).await;
    h.wait(2000).await;
    assert_eq!(h.said(), Vec::<String>::new());
    h.front(true).await;
    assert_eq!(h.last(), "Login, window. Password, edit");
}

#[tokio::test(start_paused = true)]
async fn a_login_screen_without_keys_goes_without_a_word() {
    let mut h = start(CoreConfig { announce_lifecycle: true, ..keyless() }, Duration::from_millis(10));
    h.focus(PASSWORD).await;
    h.stop.take().unwrap().send(()).unwrap();
    (&mut h.core).await.unwrap();
    assert_eq!(h.last(), "Login, window. Password, edit");
}
