//! Leaving Auri and starting it again: NVDA's window that asks which, and
//! when Auri ends without it. The way out never depends on a window. And the
//! windows of the system tray, which the same Auri of a test can show.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::{CoreLink, CoreRequest, RunOutcome};
use auri_core::{Core, CoreConfig, EntryKind, EventQueue, Host, HostNews, PowerStatus, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider, APP};
use futures_util::future::BoxFuture;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const PLAY: u32 = 3;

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
    link: CoreLink,
    log: SharedLog,
    /// The windows the interface was asked for.
    opened: Arc<Mutex<Vec<String>>>,
    /// How many times Auri was to be started again.
    restarts: Arc<AtomicU32>,
    task: tokio::task::JoinHandle<auri_core::Stats>,
}

/// What the Auri of a test has: whether its interface opens a window, whether the windows can reach it, and
/// whether it is in secure mode.
struct Has {
    interface: bool,
    socket: bool,
    secure: bool,
}

const ALL: Has = Has { interface: true, socket: true, secure: false };

fn start(has: Has, cfg: CoreConfig) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let window = p.add(node(2), Some(&app), Role::Window, "Settings", &[]);
    p.add(node(PLAY), Some(&window), Role::Button, "Play", &[State::Focusable]);
    let queue = Arc::new(EventQueue::new(8));
    let (news, told) = mpsc::unbounded_channel();
    let (backend, _) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let (input, input_rx) = mpsc::unbounded_channel();
    let (link, requests) = auri_control::link(8);
    let (opened, restarts) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicU32::new(0)));
    let (seen, counted) = (opened.clone(), restarts.clone());
    let core = Core::new(Arc::new(p.clone()), queue.clone(), auri_speech::spawn(backend, tx), rx, cfg)
        .with_input(input_rx)
        .with_host(Arc::new(NoComputer), told)
        .with_interface(move |what| {
            seen.lock().unwrap().push(what.to_string());
            has.interface
        })
        // Debug mode counts for a hundred.
        .with_restart(move |debug| {
            counted.fetch_add(if debug { 100 } else { 1 }, Ordering::Relaxed);
        });
    let core = if has.socket { core.with_control(requests) } else { core.with_requests(requests) };
    let core = if has.secure { core.with_secure_mode() } else { core };
    let log = core.log();
    let task = tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, news, input, link, log, opened, restarts, task }
}

fn quiet() -> CoreConfig {
    CoreConfig { announce_lifecycle: false, ..Default::default() }
}

impl Harness {
    async fn press(&self, id: &str) {
        self.press_again(id, 1).await;
    }
    /// The press of a key that comes as the `repeat`th of several.
    async fn press_again(&self, id: &str, repeat: u8) {
        self.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    async fn ask(&self, id: &str) -> RunOutcome {
        let (reply, answer) = oneshot::channel();
        assert!(self.link.try_send(CoreRequest::Run { id: id.into(), repeat: 1, reply }));
        let answer = answer.await.expect("the state owner answers");
        tokio::time::sleep(Duration::from_secs(1)).await;
        answer
    }
    fn opened(&self) -> Vec<String> {
        self.opened.lock().unwrap().clone()
    }
    fn last(&self) -> Option<String> {
        self.log.lock().unwrap().entries().filter_map(|e| if let EntryKind::Say(t) = &e.kind { Some(t.clone()) } else { None }).last()
    }
}

#[tokio::test(start_paused = true)]
async fn the_key_that_quits_auri_asks_what_is_to_be_done() {
    let h = start(ALL, quiet());
    h.press("auri.quit").await;
    assert_eq!(h.opened(), ["exit"]);
    assert!(!h.task.is_finished(), "the window asks, and Auri reads it");
    assert!(h.link.try_send(CoreRequest::ExitShown));
    // Pressed again, however much later, the window comes to the front.
    tokio::time::sleep(Duration::from_secs(60)).await;
    h.press("auri.quit").await;
    assert_eq!(h.opened(), ["exit", "exit"]);
    assert!(!h.task.is_finished());
}

#[tokio::test(start_paused = true)]
async fn when_the_window_that_asks_does_not_come_the_key_pressed_again_quits_auri() {
    let h = start(ALL, quiet());
    h.press("auri.quit").await;
    // It may still come.
    h.press("auri.quit").await;
    assert_eq!(h.opened(), ["exit", "exit"]);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(!h.task.is_finished(), "nothing ends by itself");
    h.press("auri.quit").await;
    assert!(h.task.is_finished());
    // A question of Auri's that waits for an answer keeps it from coming, and is said: the user can answer it.
    let h = start(ALL, quiet());
    h.press("auri.quit").await;
    assert!(h.link.try_send(CoreRequest::DialogPending));
    tokio::time::sleep(Duration::from_secs(60)).await;
    h.press("auri.quit").await;
    assert!(!h.task.is_finished());
}

#[tokio::test(start_paused = true)]
async fn with_the_exit_options_off_the_key_quits_auri_at_once() {
    let h = start(ALL, CoreConfig { exit_options: false, ..quiet() });
    h.press("auri.quit").await;
    assert!(h.task.is_finished() && h.opened().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_key_quits_auri_at_once_where_no_window_can_ask() {
    for (why, has) in [
        ("no window can be shown", Has { interface: false, ..ALL }),
        ("a window could not reach Auri", Has { socket: false, ..ALL }),
        ("on the login screen", Has { secure: true, ..ALL }),
    ] {
        let h = start(has, quiet());
        h.press("auri.quit").await;
        assert!(h.task.is_finished(), "{why}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_program_that_quits_auri_is_not_asked() {
    let h = start(ALL, quiet());
    assert_eq!(h.ask("auri.quit").await, RunOutcome::Done(None));
    assert!(h.task.is_finished() && h.opened().is_empty());
}

#[tokio::test(start_paused = true)]
async fn auri_is_started_again_by_its_command_and_goes_on_until_the_new_one_is_there() {
    let h = start(ALL, quiet());
    h.press("auri.restart").await;
    assert_eq!(h.ask("auri.restart").await, RunOutcome::Done(None));
    assert_eq!(h.restarts.load(Ordering::Relaxed), 2);
    h.press("auri.restart-debug").await;
    assert_eq!(h.ask("auri.restart-debug").await, RunOutcome::Done(None));
    assert_eq!(h.restarts.load(Ordering::Relaxed), 202);
    assert!(!h.task.is_finished() && h.opened().is_empty(), "the new Auri ends this one");
    // It did not come.
    assert!(h.link.try_send(CoreRequest::NotRestarted));
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.last().as_deref(), Some("Auri could not be restarted"));
}

#[tokio::test(start_paused = true)]
async fn on_the_login_screen_auri_is_not_restarted() {
    let h = start(Has { secure: true, ..ALL }, quiet());
    h.press("auri.restart").await;
    assert_eq!(h.last().as_deref(), Some("Action unavailable in secure context"));
    assert_eq!(h.ask("auri.restart").await, RunOutcome::Unavailable, "who asked in a terminal is told");
    h.press("auri.restart-debug").await;
    assert_eq!(h.ask("auri.restart-debug").await, RunOutcome::Unavailable);
    assert_eq!(h.restarts.load(Ordering::Relaxed), 0);
    assert_eq!(h.last().as_deref(), Some("Action unavailable in secure context"));
}

#[tokio::test(start_paused = true)]
async fn a_program_quits_and_restarts_auri_whatever_has_the_focus() {
    for locked in [false, true] {
        let h = start(ALL, quiet());
        h.provider.set_focus(&node(PLAY));
        h.queue.push(AxEvent::now(EventKind::FocusGained(node(PLAY))));
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(h.last().as_deref(), Some("Settings, window. Play, button"));
        if locked {
            h.provider.set_withheld(APP, true);
            h.news.send(HostNews::Locked(true)).unwrap();
            tokio::time::sleep(Duration::from_secs(1)).await;
        } else {
            h.press("app.sleep").await;
        }
        h.press("auri.quit").await;
        h.press("auri.restart").await;
        assert!(h.opened().is_empty() && h.restarts.load(Ordering::Relaxed) == 0, "the keys do nothing, locked: {locked}");
        h.ask("auri.restart").await;
        assert_eq!(h.restarts.load(Ordering::Relaxed), 1, "locked: {locked}");
        h.ask("auri.quit").await;
        assert!(h.task.is_finished(), "locked: {locked}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_key_of_the_system_tray_shows_its_icons_and_pressed_twice_the_open_windows() {
    let h = start(ALL, quiet());
    h.press("tray.open").await;
    h.press_again("tray.open", 2).await;
    assert_eq!(h.opened(), ["tray", "windows"]);
    assert_eq!(h.last(), None, "the window says itself what it is");
    for (has, said) in [
        (Has { interface: false, ..ALL }, "The Auri menu could not be opened"),
        (Has { socket: false, ..ALL }, "The Auri menu could not be opened"),
        (Has { secure: true, ..ALL }, "Action unavailable in secure context"),
    ] {
        let shows = has.secure || !has.socket;
        let h = start(has, quiet());
        h.press("tray.open").await;
        assert_eq!(h.last().as_deref(), Some(said));
        assert!(!shows || h.opened().is_empty());
    }
}
