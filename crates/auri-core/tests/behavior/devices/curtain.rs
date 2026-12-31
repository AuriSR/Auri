//! NVDA's Screen Curtain, as the state owner works it: Auri+Control+Escape
//! once, twice and three times, the warning first unless the user said
//! not to, the setting, the start and the end, and a curtain lost.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::{CoreLink, CoreRequest, CoreSettings, ScreenCurtainSettings, SettingValue};
use auri_core::{Core, CoreConfig, Curtain, EventQueue, HostNews, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use futures_util::future::BoxFuture;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const PLAY: u32 = 12;

/// A screen that is black or not; one that cannot be made black when `refuses`.
#[derive(Default)]
struct Screen {
    black: AtomicBool,
    refuses: AtomicBool,
}

struct Shown(Arc<Screen>);

impl Curtain for Shown {
    fn raise(&self) -> BoxFuture<'static, bool> {
        let screen = self.0.clone();
        Box::pin(async move {
            let raised = !screen.refuses.load(Ordering::SeqCst);
            screen.black.fetch_or(raised, Ordering::SeqCst);
            raised
        })
    }
    fn lower(&self) -> BoxFuture<'static, ()> {
        let screen = self.0.clone();
        Box::pin(async move { screen.black.store(false, Ordering::SeqCst) })
    }
}

struct Harness {
    screen: Arc<Screen>,
    queue: Arc<EventQueue>,
    provider: MockProvider,
    input: mpsc::UnboundedSender<UserInput>,
    link: CoreLink,
    log: SharedLog,
    news: mpsc::UnboundedSender<HostNews>,
    /// The windows the interface was asked for, and the settings kept.
    opened: Arc<Mutex<Vec<String>>>,
    /// The interface puts up no window (it is gone).
    gone: Arc<std::sync::atomic::AtomicBool>,
    kept: Arc<Mutex<Vec<(&'static str, SettingValue)>>>,
    stop: Option<oneshot::Sender<()>>,
    ran: tokio::task::JoinHandle<auri_core::Stats>,
    /// The number of the last thing heard looked at.
    heard: Mutex<u64>,
}

/// `curtain`: whether the screen can be made black here; `settings` as Auri starts.
fn start(curtain: bool, settings: ScreenCurtainSettings) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Options", &[]);
    p.add(node(PLAY), Some(&w), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (link, requests) = auri_control::link(8);
    let (news, news_rx) = mpsc::unbounded_channel();
    let (opened, kept) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let screen = Arc::new(Screen::default());
    let cfg = CoreConfig { announce_lifecycle: false, screen_curtain: settings, ..Default::default() };
    let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (seen, keep, refused) = (opened.clone(), kept.clone(), gone.clone());
    let mut core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg)
        .with_input(input_rx)
        .with_control(requests)
        .with_sounds(|_| true)
        .with_interface(move |what| {
            seen.lock().unwrap().push(what.to_string());
            !refused.load(std::sync::atomic::Ordering::SeqCst)
        })
        .with_saving(move |key, value| keep.lock().unwrap().push((key, value)))
        .with_host(Arc::new(NoHost), news_rx);
    if curtain {
        core = core.with_curtain(Arc::new(Shown(screen.clone())));
    }
    let log = core.log();
    let (stop, stopped) = oneshot::channel::<()>();
    let ran = tokio::spawn(core.run(async move {
        let _ = stopped.await;
    }));
    Harness { screen, queue, provider: p, input, link, log, news, opened, gone, kept, stop: Some(stop), ran, heard: Mutex::new(0) }
}

struct NoHost;

impl auri_core::Host for NoHost {
    fn power(&self) -> BoxFuture<'static, Option<auri_core::PowerStatus>> {
        Box::pin(async { None })
    }
    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
        Box::pin(async { Ok(None) })
    }
}

const QUIET: ScreenCurtainSettings = ScreenCurtainSettings { enabled: false, warn_on_load: false, play_toggle_sounds: true };

impl Harness {
    async fn focus(&self) {
        self.provider.set_focus(&node(PLAY));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(PLAY))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    /// Auri+Control+Escape, pressed `times` in a row.
    async fn toggle(&self, times: u8) {
        for repeat in 1..=times {
            self.input.send(UserInput::Command { id: "screen-curtain.toggle".into(), repeat, at: Instant::now() }).unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    async fn request(&self, request: CoreRequest) {
        assert!(self.link.try_send(request));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    fn black(&self) -> bool {
        self.screen.black.load(Ordering::SeqCst)
    }
    /// What was said and played since the last look.
    fn heard(&self) -> Vec<String> {
        let log = self.log.lock().unwrap();
        let mut seen = self.heard.lock().unwrap();
        let lines: Vec<String> = log
            .entries()
            .filter(|e| e.seq > *seen)
            .filter_map(|e| match &e.kind {
                auri_core::EntryKind::Say(t) => Some(t.clone()),
                auri_core::EntryKind::Cue(c) => Some(format!("[{c}]")),
                _ => None,
            })
            .collect();
        *seen = log.last_seq();
        lines
    }
    fn kept(&self) -> Vec<(&'static str, SettingValue)> {
        std::mem::take(&mut *self.kept.lock().unwrap())
    }
    fn settings(&self, screen_curtain: ScreenCurtainSettings) -> CoreSettings {
        CoreSettings {
            language: "en".into(),
            announce_lifecycle: false,
            exit_options: true,
            keep_display_on: true,
            progress_bars: auri_control::ProgressOutput::Speak,
            dynamic_content: true,
            terminal_programs: true,
            speak_command_keys: false,
            first_letter: true,
            misspelt_sound: true,
            multiple_press_timeout: 500,
            read_on_load: true,
            context: true,
            position: true,
            description: true,
            shortcut: true,
            echo_characters: true,
            echo_words: false,
        spelling: auri_control::Spelling::default(),
        said: Default::default(),
            review_follow_focus: true,
            review_follow_caret: true,
            review_follow_mouse: false,
            review_simple: true,
            browse: Default::default(),
            braille: Default::default(),
            mouse: Default::default(),
            screen_curtain,
            visual_highlight: Default::default(),
            ocr: Default::default(),
            math: Default::default(),
            controller: Default::default(),
            resources: Default::default(),
            formatting: Default::default(),
            speech: Default::default(),
            audio_ducking: Default::default(),
            keyboard: None,
            announce_reset: false,
        }
    }
}

#[tokio::test(start_paused = true)]
async fn pressed_once_black_until_auri_ends_twice_until_turned_off_and_again_said_again() {
    let h = start(true, QUIET);
    h.focus().await;
    h.heard();
    h.toggle(1).await;
    assert!(h.black());
    assert_eq!(h.heard(), ["[screen-curtain-on]", "Temporary Screen curtain, enabled until next restart"]);
    assert!(h.kept().is_empty(), "nothing kept for a curtain until Auri ends");
    h.toggle(1).await;
    assert!(!h.black());
    assert_eq!(h.heard(), ["[screen-curtain-off]", "Screen curtain disabled"]);
    assert_eq!(h.kept(), [("screen_curtain.enabled", SettingValue::Bool(false))]);
    // Twice: black at the first press, and kept at the second; a third says that again.
    h.toggle(3).await;
    assert!(h.black());
    let said = h.heard();
    assert_eq!(
        said,
        ["[screen-curtain-on]", "Temporary Screen curtain, enabled until next restart", "Screen curtain enabled", "Screen curtain enabled"]
    );
    assert_eq!(h.kept(), [("screen_curtain.enabled", SettingValue::Bool(true))]);
    h.request(CoreRequest::Run { id: "screen-curtain.report".into(), repeat: 1, reply: oneshot::channel().0 }).await;
    assert_eq!(h.heard(), ["Screen curtain enabled"]);
}

#[tokio::test(start_paused = true)]
async fn the_warning_asks_first_and_no_leaves_the_screen_as_it_is() {
    let h = start(true, ScreenCurtainSettings { warn_on_load: true, ..QUIET });
    h.focus().await;
    h.heard();
    h.toggle(1).await;
    assert!(!h.black());
    assert_eq!(*h.opened.lock().unwrap(), ["curtain-warning"]);
    // Asked again while it asks: it is put up again, and nothing else.
    h.toggle(1).await;
    assert_eq!(h.opened.lock().unwrap().len(), 2);
    h.request(CoreRequest::CurtainAnswer(false)).await;
    assert!(!h.black());
    assert!(h.heard().is_empty(), "{:?}", h.heard());
    // Pressed twice, then yes: black, and kept.
    h.toggle(2).await;
    h.request(CoreRequest::CurtainAnswer(true)).await;
    assert!(h.black());
    assert_eq!(h.heard(), ["[screen-curtain-on]", "Screen curtain enabled"]);
    assert_eq!(h.kept(), [("screen_curtain.enabled", SettingValue::Bool(true))]);
    // An answer nobody asked for does nothing.
    h.toggle(1).await;
    h.request(CoreRequest::CurtainAnswer(true)).await;
    assert!(!h.black());
    // Asked, and the interface is gone with its answer: the key does its work all the same.
    h.toggle(1).await;
    h.gone.store(true, std::sync::atomic::Ordering::SeqCst);
    h.heard();
    h.toggle(1).await;
    assert!(h.black(), "not stuck asking");
}

#[tokio::test(start_paused = true)]
async fn the_setting_makes_the_screen_black_at_start_and_as_it_changes() {
    let h = start(true, ScreenCurtainSettings { enabled: true, ..QUIET });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(h.black(), "black from the start");
    h.heard();
    assert!(h.link.configure(h.settings(QUIET), Duration::from_secs(5)).await);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!h.black());
    // Turned on in the settings, with the warning: asked; no turns the setting off again.
    let warned = ScreenCurtainSettings { enabled: true, warn_on_load: true, ..QUIET };
    assert!(h.link.configure(h.settings(warned), Duration::from_secs(5)).await);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!h.black());
    assert_eq!(*h.opened.lock().unwrap(), ["curtain-warning"]);
    // The key, while the settings' warning asks: put up again, and still the settings' question.
    h.toggle(1).await;
    assert_eq!(h.opened.lock().unwrap().len(), 2);
    h.request(CoreRequest::CurtainAnswer(false)).await;
    assert_eq!(h.kept(), [("screen_curtain.enabled", SettingValue::Bool(false))]);
    // Without it: black at once, said with the sound only.
    assert!(h.link.configure(h.settings(QUIET), Duration::from_secs(5)).await);
    assert!(h.link.configure(h.settings(ScreenCurtainSettings { enabled: true, ..QUIET }), Duration::from_secs(5)).await);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(h.black());
    assert_eq!(h.heard(), ["[screen-curtain-off]", "[screen-curtain-on]"]);
}

#[tokio::test(start_paused = true)]
async fn lost_it_is_said_and_as_auri_ends_the_screen_shows() {
    let mut h = start(true, QUIET);
    h.toggle(1).await;
    h.heard();
    h.screen.black.store(false, Ordering::SeqCst);
    h.news.send(HostNews::CurtainLost).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.heard(), ["Screen curtain disabled"]);
    h.toggle(1).await;
    assert!(h.black());
    let _ = h.stop.take().unwrap().send(());
    let _ = (&mut h.ran).await;
    assert!(!h.black(), "the screen shows once Auri ended");
}

#[tokio::test(start_paused = true)]
async fn where_it_cannot_be_the_user_hears_so() {
    let h = start(false, QUIET);
    h.toggle(1).await;
    assert_eq!(h.heard(), ["Screen curtain not available"]);
    // Set to be black from the start, and it cannot be (it refuses, or there is none): the
    // screen can be seen.
    let h = start(true, ScreenCurtainSettings { enabled: true, ..QUIET });
    h.screen.refuses.store(true, Ordering::SeqCst);
    let none = start(false, ScreenCurtainSettings { enabled: true, ..QUIET });
    tokio::time::sleep(Duration::from_millis(100)).await;
    for heard in [h.heard(), none.heard()] {
        assert!(heard.iter().any(|s| s.starts_with("There was a problem enabling Screen Curtain.")), "{heard:?}");
    }
    // Refused when asked for: could not.
    assert!(h.link.configure(h.settings(QUIET), Duration::from_secs(5)).await);
    h.heard();
    h.toggle(1).await;
    assert_eq!(h.heard(), ["Could not enable screen curtain"]);
}
