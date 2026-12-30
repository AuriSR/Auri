//! A running core over the in-memory provider, driven by the commands of the Auri Cursor.
#![allow(dead_code)]
use auri_ax::{AxEvent, EventKind};
use auri_core::{Core, CoreConfig, EventQueue, Host, HostNews, KeyCause, PowerStatus, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use futures_util::future::BoxFuture;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub struct Harness {
    pub provider: MockProvider,
    pub queue: Arc<EventQueue>,
    pub input: mpsc::UnboundedSender<UserInput>,
    pub log: SharedLog,
    pub clipboard: Arc<Mutex<Vec<String>>>,
    /// The clipboard cannot be read, only written.
    pub unreadable: Arc<AtomicBool>,
    /// Where the pointer is on the screen, as the session tells it.
    pub pointer: Arc<Mutex<Option<(i32, i32)>>>,
    /// What the computer would tell by itself: kept, for the core to go on listening.
    news: mpsc::UnboundedSender<HostNews>,
}

/// The computer: its clipboard holds what was put there last, by Auri or by the test.
struct Computer(Arc<Mutex<Vec<String>>>, Arc<AtomicBool>);

impl Host for Computer {
    fn power(&self) -> BoxFuture<'static, Option<PowerStatus>> {
        Box::pin(async { None })
    }
    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
        let text = self.0.lock().unwrap().last().cloned();
        let readable = !self.1.load(Ordering::SeqCst);
        Box::pin(async move { readable.then_some(text).ok_or(auri_core::ClipboardUnread) })
    }
}

/// Start a core on what `build` puts into the provider, with focus on object `focus`.
pub async fn start_with(build: impl FnOnce(&MockProvider), focus: u32, cfg: CoreConfig) -> Harness {
    let p = MockProvider::new();
    build(&p);
    // A Wayland desktop has no window system that tells its size.
    let size = (!cfg.wayland).then_some((1000, 500));
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let unreadable = Arc::<AtomicBool>::default();
    let clipboard = Arc::new(Mutex::new(Vec::new()));
    let copies = clipboard.clone();
    let (news, told) = mpsc::unbounded_channel();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..cfg })
        .with_input(keys)
        .with_host(Arc::new(Computer(clipboard.clone(), unreadable.clone())), told)
        .with_clipboard(move |text| {
            copies.lock().unwrap().push(text.to_string());
            true
        });
    let pointer = Arc::new(Mutex::new(None));
    let asked = pointer.clone();
    let core = core.with_pointer_position(move || *asked.lock().unwrap()).with_screen_size(move || size);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    let h = Harness { provider: p, queue, input, log, clipboard, unreadable, pointer, news };
    h.focus(focus).await;
    h
}

impl Harness {
    pub async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    /// Run a review command as its key does, and return what it made Auri say.
    pub async fn press(&self, id: &str, repeat: u8) -> String {
        let before = self.said().len();
        self.input.send(UserInput::Command { id: format!("review.{id}"), repeat, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.said()[before..].join(" | ")
    }
    pub async fn run(&self, id: &str) -> String {
        self.press(id, 1).await
    }
    /// Run a command (`review.find`, `modal.accept`) as a key of the keypad
    /// or of a prompt does: the keyboard reports the key itself as well, at
    /// the same moment and first. Returns what it made Auri say.
    pub async fn keyed(&self, cause: KeyCause, id: &str, repeat: u8, at: Instant) -> String {
        let before = self.said().len();
        self.input.send(UserInput::Key { cause, at }).unwrap();
        self.input.send(UserInput::Command { id: id.into(), repeat, at }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.said()[before..].join(" | ")
    }
    /// Type into an open prompt of Auri: each character is reported as a key that types as well.
    pub async fn type_keys(&self, text: &str, at: Instant) {
        for character in text.chars() {
            self.input.send(UserInput::Key { cause: KeyCause::Typing, at }).unwrap();
            self.input.send(UserInput::Typed { character, at }).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    /// Look for `text` with the find prompt of review; returns what was said when it was looked for.
    pub async fn find(&self, text: &str) -> String {
        self.run("find").await;
        for character in text.chars() {
            self.input.send(UserInput::Typed { character, at: Instant::now() }).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        let before = self.said().len();
        self.input.send(UserInput::Command { id: "modal.accept".into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.said()[before..].join(" | ")
    }
    /// A key that goes to the application, pressed a moment ago.
    pub async fn key(&self, cause: KeyCause) {
        self.input.send(UserInput::Key { cause, at: Instant::now() - Duration::from_secs(1) }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    pub fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    /// Every line of what the Auri Cursor reviews from the top, as it reads them.
    pub async fn lines(&self) -> Vec<String> {
        let mut lines = vec![self.run("home").await];
        for _ in 0..1000 {
            let line = self.run("next-line").await;
            // NVDA's edge, in either language, and the last line said again.
            let last = lines.last().cloned().unwrap_or_default();
            if line == format!("Bottom. {last}") || line == format!("Alt. {last}") {
                break;
            }
            lines.push(line);
        }
        lines
    }
}
