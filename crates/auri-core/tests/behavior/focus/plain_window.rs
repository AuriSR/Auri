//! A window that offers nothing through the accessibility bus (mpv, a game)
//! has the focus itself when the window system says it is active: its
//! title is said, and is what NVDA+T and NVDA+Tab say; a new title is said
//! too. An application that reports its own window or focus is where the
//! user is. Against the in-memory provider, with what the window system
//! tells sent as the host would send it.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, Host, HostNews, PlainWindow, PowerStatus, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use futures_util::future::BoxFuture;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const OK: u32 = 3;
const MPV: u32 = 0x0120_0003;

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
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
}

fn start() -> Harness {
    let provider = MockProvider::new();
    let app = provider.add(node(1), None, Role::Application, "Editor", &[]);
    let window = provider.add(node(2), Some(&app), Role::Window, "Notes - Editor", &[]);
    provider.add(node(OK), Some(&window), Role::Button, "OK", &[State::Focusable]);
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
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }
    async fn tell(&self, news: HostNews) {
        self.news.send(news).unwrap();
        self.settle().await;
    }
    async fn command(&self, id: &str, repeat: u8) -> String {
        self.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
        self.settle().await;
        self.last()
    }
}

fn mpv(title: &str) -> HostNews {
    HostNews::PlainWindow(Some(PlainWindow { id: MPV, title: title.into(), pid: None, wine: None, since: Instant::now() }))
}

#[tokio::test(start_paused = true)]
async fn the_title_is_said_and_is_what_the_window_title_and_focus_commands_say() {
    let h = start();
    h.focus(OK).await;
    assert_eq!(h.last(), "Notes - Editor, window. OK, button");
    h.tell(mpv("video.mkv - mpv")).await;
    assert_eq!(h.last(), "video.mkv - mpv");
    assert_eq!(h.command("read.window-title", 1).await, "video.mkv - mpv");
    assert_eq!(h.command("read.focus", 1).await, "video.mkv - mpv");
    // The same window told again (its title read anew) is not news.
    let before = h.said().len();
    h.tell(mpv("video.mkv - mpv")).await;
    assert_eq!(h.said().len(), before);
    // A new title is said, once.
    h.tell(HostNews::PlainWindowTitle { id: MPV, title: "next.mkv - mpv".into() }).await;
    assert_eq!(h.last(), "next.mkv - mpv");
    h.tell(HostNews::PlainWindowTitle { id: MPV, title: "next.mkv - mpv".into() }).await;
    h.tell(HostNews::PlainWindowTitle { id: MPV + 1, title: "another window".into() }).await;
    assert_eq!(h.said().len(), before + 1, "{:?}", h.said());
    assert_eq!(h.command("read.window-title", 1).await, "next.mkv - mpv");
}

#[tokio::test(start_paused = true)]
async fn a_window_of_wine_s_own_is_said_with_what_it_shows() {
    let h = start();
    let wine = Some(auri_i18n::WineWindow::Mono);
    h.tell(HostNews::PlainWindow(Some(PlainWindow { id: MPV + 1, title: "Wine Mono Installer".into(), pid: None, wine, since: Instant::now() }))).await;
    let said = "Wine Mono Installer. Wine can download and install Mono, which .NET applications need. Enter: install, Escape: cancel";
    assert_eq!(h.last(), said);
    assert_eq!(h.command("read.focus", 1).await, said);
    assert_eq!(h.command("read.window-title", 1).await, "Wine Mono Installer");
    h.tell(mpv("video.mkv - mpv")).await;
    assert_eq!(h.last(), "video.mkv - mpv");
}

#[tokio::test(start_paused = true)]
async fn an_application_in_sleep_mode_left_for_a_plain_window_keeps_no_command_asleep() {
    let h = start();
    h.focus(OK).await;
    h.command("app.sleep", 1).await;
    h.tell(mpv("video.mkv - mpv")).await;
    assert_eq!(h.command("read.window-title", 1).await, "video.mkv - mpv");
}

#[tokio::test(start_paused = true)]
async fn an_application_s_own_focus_is_where_the_user_is_again() {
    let h = start();
    h.tell(mpv("Game")).await;
    assert_eq!(h.last(), "Game");
    // Back in the application's window, it is said as a window entered.
    h.focus(OK).await;
    assert_eq!(h.last(), "Notes - Editor, window. OK, button");
    assert_eq!(h.command("read.window-title", 1).await, "Notes - Editor");
    // A title of the window that no longer has the focus is not said.
    let before = h.said().len();
    h.tell(HostNews::PlainWindowTitle { id: MPV, title: "Game - level 2".into() }).await;
    assert_eq!(h.said().len(), before);
    // Another window active that is not a plain one: nothing to say until its application reports it.
    h.tell(mpv("Game")).await;
    let before = h.said().len();
    h.tell(HostNews::PlainWindow(None)).await;
    assert_eq!(h.said().len(), before);
    assert_eq!(h.command("read.window-title", 1).await, "No title");
}

#[tokio::test(start_paused = true)]
async fn a_window_an_application_reported_after_it_became_active_is_not_taken_for_a_plain_one() {
    let h = start();
    let since = Instant::now();
    h.focus(OK).await;
    let before = h.said().len();
    h.tell(HostNews::PlainWindow(Some(PlainWindow { id: MPV, title: "Late".into(), pid: None, wine: None, since }))).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    assert_eq!(h.command("read.focus", 1).await, "OK, button");
}

#[tokio::test(start_paused = true)]
async fn a_window_an_application_says_is_active_is_not_taken_for_a_plain_one() {
    // As Auri starts, before any report: an application in a sandbox, whose process the window system and the bus do not agree on.
    let h = start();
    h.provider.set_active_window(Some(&node(2)));
    h.settle().await;
    let before = h.said().len();
    h.tell(mpv("Notes - Editor")).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    h.provider.set_active_window(None);
    h.tell(mpv("Game")).await;
    assert_eq!(h.last(), "Game");
}

#[tokio::test(start_paused = true)]
async fn a_window_without_a_title_says_nothing_and_has_no_title() {
    let h = start();
    h.focus(OK).await;
    let before = h.said().len();
    h.tell(mpv("  ")).await;
    assert_eq!(h.said().len(), before);
    assert_eq!(h.command("read.window-title", 1).await, "No title");
}
