//! A lock screen, read as NVDA reads the one of Windows: while one is up,
//! what is below it says nothing and its events are dropped, only NVDA's
//! safe commands run, and the cursors start again from what draws it. Once
//! it is gone, where the focus is is looked at again. Against the in-memory
//! provider, with the lock told as the host would tell it.
use auri_ax::{AxEvent, EventKind, NodeId, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, Host, HostNews, PowerStatus, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider, APP};
use futures_util::future::BoxFuture;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const OK: u32 = 3;
const NOTES: u32 = 4;
/// The application that draws the lock screen.
const LOCKER: &str = ":1.30";

fn locker(n: u32) -> NodeId {
    NodeId::new(LOCKER, format!("/locker/{n}"), 0)
}

/// A computer that tells nothing by itself.
pub(super) struct NoComputer;

impl Host for NoComputer {
    fn power(&self) -> BoxFuture<'static, Option<PowerStatus>> {
        Box::pin(async { None })
    }
    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
        Box::pin(async { Ok(Some("a secret on the clipboard".into())) })
    }
}

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    news: mpsc::UnboundedSender<HostNews>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
}

fn start() -> Harness {
    let provider = MockProvider::new();
    let app = provider.add(node(1), None, Role::Application, "Editor", &[]);
    let window = provider.add(node(2), Some(&app), Role::Window, "Notes - Editor", &[]);
    provider.add(node(OK), Some(&window), Role::Button, "OK", &[State::Focusable]);
    provider.add(node(NOTES), Some(&window), Role::Button, "Secret notes", &[State::Focusable]);
    let app = provider.add(locker(1), None, Role::Application, "Screen saver", &[]);
    let window = provider.add(locker(2), Some(&app), Role::Window, "Unlock", &[]);
    provider.add(locker(3), Some(&window), Role::PasswordEntry, "Password", &[State::Focusable, State::Editable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let (news, told) = mpsc::unbounded_channel();
    let core = Core::new(Arc::new(provider.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(keys)
        .with_host(Arc::new(NoComputer), told);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider, queue, news, input, log }
}

impl Harness {
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    async fn focus(&self, n: &NodeId) {
        self.provider.set_focus(n);
        self.queue.push(AxEvent::now(EventKind::FocusGained(n.clone())));
        self.settle().await;
    }
    async fn tell(&self, news: HostNews) {
        self.news.send(news).unwrap();
        self.settle().await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        self.settle().await;
    }
    /// The lock screen comes up, or goes; the provider knows it first, as it does in Auri.
    async fn lock(&self, up: bool) {
        self.provider.set_withheld(APP, up);
        self.provider.set_active_window(Some(&if up { locker(2) } else { node(2) }));
        self.tell(HostNews::Locked(up)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn below_the_lock_screen_nothing_is_read_and_only_safe_commands_run() {
    let h = start();
    h.focus(&node(OK)).await;
    assert_eq!(h.last(), "Notes - Editor, window. OK, button");
    h.lock(true).await;
    // Its window is said, as NVDA says the window that comes to the foreground.
    assert_eq!(h.last(), "Unlock, window");
    // What is below says nothing.
    let before = h.said().len();
    h.focus(&node(NOTES)).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // What draws it is read.
    h.focus(&locker(3)).await;
    assert_eq!(h.last(), "Password, password edit");
    let before = h.said().len();
    for unsafe_one in ["read.clipboard", "speech.repeat-last", "menu.open", "read.foreground"] {
        h.command(unsafe_one).await;
    }
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    h.command("read.window-title").await;
    assert_eq!(h.last(), "Unlock");
    // The Auri Cursor starts from the lock screen's focus, and goes no further than what draws it.
    h.command("review.current-object").await;
    assert_eq!(h.last(), "Password, password edit");
    h.command("object.parent").await;
    assert_eq!(h.last(), "Unlock, window");
}

#[tokio::test(start_paused = true)]
async fn once_it_is_gone_the_focus_is_said_again_and_every_command_runs() {
    let h = start();
    h.focus(&node(OK)).await;
    h.lock(true).await;
    h.focus(&locker(3)).await;
    h.provider.set_focus(&node(OK));
    h.lock(false).await;
    assert_eq!(h.last(), "Notes - Editor, window. OK, button");
    h.command("read.clipboard").await;
    assert_eq!(h.last(), "a secret on the clipboard");
}

#[tokio::test(start_paused = true)]
async fn a_focus_the_lock_screen_took_before_word_of_it_came_stays() {
    let h = start();
    h.focus(&node(OK)).await;
    h.provider.set_withheld(APP, true);
    h.focus(&locker(3)).await;
    let before = h.said().len();
    h.tell(HostNews::Locked(true)).await;
    assert_eq!(h.said().len(), before, "said again: {:?}", h.said());
    h.command("read.focus").await;
    assert_eq!(h.last(), "Password, password edit");
}
