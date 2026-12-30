//! The Resource Monitor: its keys, its reports, copying them, and what is
//! told of the wireless network by itself. Against a stand-in for the
//! computer, with paused time.
use auri_control::{ResourceSettings, WifiNotices};
use auri_core::{layers, Core, CoreConfig, EventQueue, Host, HostNews, KeyCause, PowerStatus, ResourceAsk, SharedLog, UserInput, WifiNews};
use auri_i18n::{ResourceReport, Usage};
use auri_speech::recording::RecordingBackend;
use auri_testkit::MockProvider;
use futures_util::future::BoxFuture;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const GIB: u64 = 1 << 30;

/// The computer: it answers with its uptime, its memory and its storage.
struct Computer {
    asked: Arc<Mutex<Vec<ResourceAsk>>>,
    /// How long it takes to answer.
    takes: Duration,
    /// How often it answers; it knows nothing after that.
    answers: usize,
}

impl Host for Computer {
    fn power(&self) -> BoxFuture<'static, Option<PowerStatus>> {
        Box::pin(async { None })
    }
    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
        Box::pin(async { Ok(None) })
    }
    fn resources(&self, ask: ResourceAsk) -> BoxFuture<'static, Option<ResourceReport>> {
        let mut asked = self.asked.lock().unwrap();
        asked.push(ask);
        if asked.len() > self.answers {
            return Box::pin(async { None });
        }
        let takes = self.takes;
        Box::pin(async move {
            tokio::time::sleep(takes).await;
            match ask {
                ResourceAsk::Uptime => Some(ResourceReport::Uptime(3600)),
                ResourceAsk::Memory => Some(ResourceReport::Memory { memory: Usage { used: 4 * GIB, total: 16 * GIB, percent: 25.0 }, swap: None }),
                ResourceAsk::Storage => Some(ResourceReport::Storage(Vec::new())),
                _ => None,
            }
        })
    }
}

struct Harness {
    input: mpsc::UnboundedSender<UserInput>,
    news: mpsc::UnboundedSender<HostNews>,
    log: SharedLog,
    asked: Arc<Mutex<Vec<ResourceAsk>>>,
    layer: Arc<Mutex<u32>>,
    clipboard: Arc<Mutex<Option<String>>>,
}

struct Setup {
    resources: ResourceSettings,
    takes: Duration,
    answers: usize,
    /// Whether sounds can be heard.
    audible: bool,
    secure: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Setup { resources: ResourceSettings::default(), takes: Duration::from_millis(20), answers: usize::MAX, audible: true, secure: false }
    }
}

fn start(setup: Setup) -> Harness {
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let (news, told) = mpsc::unbounded_channel();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let computer = Computer { asked: asked.clone(), takes: setup.takes, answers: setup.answers };
    let (layer, clipboard) = (Arc::new(Mutex::new(0)), Arc::new(Mutex::new(None)));
    let (switched, copied) = (layer.clone(), clipboard.clone());
    let cfg = CoreConfig { announce_lifecycle: false, resources: setup.resources, ..Default::default() };
    let mut core = Core::new(Arc::new(MockProvider::new()), queue, speech, rx, cfg)
        .with_input(keys)
        .with_host(Arc::new(computer), told)
        .with_layers(move |mask| *switched.lock().unwrap() = mask)
        .with_sounds(move |_| setup.audible)
        .with_clipboard(move |text| {
            *copied.lock().unwrap() = Some(text.to_string());
            true
        });
    if setup.secure {
        core = core.with_secure_mode();
    }
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { input, news, log, asked, layer, clipboard }
}

impl Harness {
    async fn after(&self, milliseconds: u64) {
        tokio::time::sleep(Duration::from_millis(milliseconds)).await;
    }
    fn send(&self, id: &str, repeat: u8) {
        self.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
    }
    async fn command(&self, id: &str, repeat: u8) {
        self.send(id, repeat);
        self.after(100).await;
    }
    async fn key(&self) {
        self.input.send(UserInput::Key { cause: KeyCause::Other, at: Instant::now() }).unwrap();
        self.after(100).await;
    }
    async fn tell(&self, news: WifiNews) {
        self.news.send(HostNews::Wifi(news)).unwrap();
        self.after(100).await;
    }
    /// What was said and played since the last time, a sound by its name in angle brackets.
    fn heard(&self, before: &mut usize) -> Vec<String> {
        let transcript = self.log.lock().unwrap().transcript();
        let all: Vec<String> = transcript
            .lines()
            .filter_map(|line| match line.strip_prefix("say  ") {
                Some(said) => Some(said.trim_matches('"').to_string()),
                None => line.strip_prefix("cue  ").map(|cue| format!("<{}>", cue.trim())),
            })
            .collect();
        let new = all[*before..].to_vec();
        *before = all.len();
        new
    }
    fn on(&self) -> bool {
        *self.layer.lock().unwrap() & layers::RESOURCES != 0
    }
    fn copied(&self) -> Option<String> {
        self.clipboard.lock().unwrap().take()
    }
}

const MEMORY: &str = "RAM: 4.00 GB of 16.00 GB used (25%). Swap: not configured.";

#[tokio::test(start_paused = true)]
async fn its_keys_stay_on_from_report_to_report_until_escape() {
    let (h, mut n) = (start(Setup::default()), 0);
    assert!(!h.on());
    h.command("resources.layer", 1).await;
    assert!(h.on());
    assert_eq!(h.heard(&mut n), ["<beep 200.00Hz 10ms>"]);
    h.command("resources.uptime", 1).await;
    h.command("resources.memory", 1).await;
    assert_eq!(h.heard(&mut n), ["1 hour", MEMORY]);
    h.after(5000).await;
    assert!(h.on(), "nothing but a key ends them");
    h.command("resources.exit", 1).await;
    assert!(!h.on());
    assert_eq!(h.heard(&mut n), ["<beep 120.00Hz 100ms>"]);
}

#[tokio::test(start_paused = true)]
async fn any_other_key_or_command_ends_them_without_a_word() {
    let (h, mut n) = (start(Setup::default()), 0);
    let at = Instant::now();
    // The last two: the keyboard was given back, or went away. With it Auri would take their keys again.
    for other in [
        UserInput::Key { cause: KeyCause::Other, at },
        UserInput::Unbound,
        UserInput::Typed { character: 'q', at },
        UserInput::KeyboardReleased,
        UserInput::KeyboardLost,
    ] {
        h.command("resources.layer", 1).await;
        assert!(h.on());
        h.input.send(other.clone()).unwrap();
        h.after(100).await;
        assert!(!h.on(), "{other:?}");
    }
    h.command("resources.layer", 1).await;
    h.heard(&mut n);
    h.command("read.battery", 1).await;
    assert!(!h.on());
    assert_eq!(h.heard(&mut n), ["Unknown power status"], "the command runs as ever");
    // The Auri key by itself is part of a command to come, and the braille display is scrolled through a report.
    h.command("resources.layer", 1).await;
    h.input.send(UserInput::AuriModifier { held: true, at: Instant::now() }).unwrap();
    h.command("braille.scroll-forward", 1).await;
    assert!(h.on());
}

#[tokio::test(start_paused = true)]
async fn locked_by_a_second_press_only_one_press_gives_one_report() {
    let resources = ResourceSettings { lock_at_once: false, ..Default::default() };
    let (h, mut n) = (start(Setup { resources, ..Default::default() }), 0);
    h.command("resources.layer", 1).await;
    assert_eq!(h.heard(&mut n), ["<beep 100.00Hz 10ms>"]);
    h.after(5000).await;
    assert!(h.on(), "they wait for the key of a report");
    h.command("resources.uptime", 1).await;
    assert!(h.on(), "a second press may come, which copies");
    h.after(500).await;
    assert!(!h.on());
    assert_eq!(h.heard(&mut n), ["1 hour"]);
    // Copied, they go off at once.
    h.command("resources.layer", 1).await;
    h.command("resources.uptime", 1).await;
    h.command("resources.uptime", 2).await;
    assert!(!h.on());
    assert_eq!(h.copied().as_deref(), Some("1 hour"));
    assert_eq!(h.heard(&mut n), ["<beep 100.00Hz 10ms>", "1 hour", "Copied to clipboard"]);
    // Pressed twice, they are locked.
    h.command("resources.layer", 1).await;
    h.command("resources.layer", 2).await;
    assert_eq!(h.heard(&mut n), ["<beep 100.00Hz 10ms>", "<beep 200.00Hz 10ms>"]);
    h.command("resources.uptime", 1).await;
    h.after(2000).await;
    assert!(h.on());
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_comes_after_the_keys_went_off_by_themselves_is_said() {
    let resources = ResourceSettings { lock_at_once: false, ..Default::default() };
    let (h, mut n) = (start(Setup { resources, takes: Duration::from_secs(3), ..Default::default() }), 0);
    h.command("resources.layer", 1).await;
    h.command("resources.uptime", 1).await;
    h.after(1000).await;
    assert!(!h.on());
    h.after(3000).await;
    assert_eq!(h.heard(&mut n), ["<beep 100.00Hz 10ms>", "1 hour"]);
}

#[tokio::test(start_paused = true)]
async fn a_report_pressed_twice_is_copied_also_when_the_computer_has_not_answered_yet() {
    let (h, mut n) = (start(Setup { takes: Duration::from_secs(1), ..Default::default() }), 0);
    h.command("resources.layer", 1).await;
    h.command("resources.memory", 1).await;
    h.command("resources.memory", 2).await;
    h.after(2000).await;
    assert_eq!(h.copied().as_deref(), Some(MEMORY));
    assert_eq!(h.heard(&mut n), ["<beep 200.00Hz 10ms>", "Copied to clipboard"]);
    assert_eq!(*h.asked.lock().unwrap(), [ResourceAsk::Memory], "asked once");
    // It copies the report of its own key, not the one said last.
    h.command("resources.uptime", 2).await;
    h.after(2000).await;
    assert_eq!(h.copied().as_deref(), Some("1 hour"));
}

#[tokio::test(start_paused = true)]
async fn a_second_press_copies_no_older_report_where_the_new_one_cannot_be_known() {
    let (h, mut n) = (start(Setup { answers: 1, ..Default::default() }), 0);
    h.command("resources.memory", 1).await;
    assert_eq!(h.heard(&mut n), [MEMORY]);
    h.command("resources.memory", 1).await;
    h.command("resources.memory", 2).await;
    assert_eq!((h.heard(&mut n), h.copied()), (Vec::new(), None));
}

#[tokio::test(start_paused = true)]
async fn an_answer_no_longer_wanted_is_dropped_and_a_key_held_down_asks_once() {
    let (h, mut n) = (start(Setup { takes: Duration::from_secs(1), ..Default::default() }), 0);
    h.command("resources.layer", 1).await;
    for _ in 0..5 {
        h.command("resources.memory", 1).await;
    }
    assert_eq!(h.asked.lock().unwrap().len(), 1);
    // Another report takes its place.
    h.command("resources.uptime", 1).await;
    h.after(2000).await;
    assert_eq!(h.heard(&mut n), ["<beep 200.00Hz 10ms>", "1 hour"]);
    // Another key silences it.
    h.command("resources.memory", 1).await;
    h.key().await;
    h.after(2000).await;
    assert_eq!(h.heard(&mut n), Vec::<String>::new());
    // So does Control, which leaves the keys on.
    h.command("resources.layer", 1).await;
    h.command("resources.memory", 1).await;
    h.input.send(UserInput::Silenced).unwrap();
    h.after(2000).await;
    assert_eq!((h.heard(&mut n), h.on()), (vec!["<beep 200.00Hz 10ms>".to_string()], true));
}

#[tokio::test(start_paused = true)]
async fn what_cannot_be_known_is_not_said_and_neither_is_what_takes_too_long() {
    let (h, mut n) = (start(Setup::default()), 0);
    h.command("resources.gpu", 1).await;
    assert_eq!((h.heard(&mut n), h.on()), (Vec::new(), false), "a report can have a key of its own, which switches nothing on");
    h.command("resources.uptime", 1).await;
    assert_eq!(h.heard(&mut n), ["1 hour"]);
    let slow = start(Setup { takes: Duration::from_secs(60), ..Default::default() });
    slow.command("resources.uptime", 1).await;
    slow.after(10_000).await;
    // The key asks again after that.
    slow.command("resources.uptime", 1).await;
    assert_eq!(slow.asked.lock().unwrap().len(), 2);
    slow.after(100_000).await;
    assert_eq!(slow.heard(&mut 0), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn where_no_beep_can_be_heard_the_words_are_said() {
    let (h, mut n) = (start(Setup { audible: false, ..Default::default() }), 0);
    h.command("resources.layer", 1).await;
    h.command("resources.exit", 1).await;
    assert_eq!(h.heard(&mut n), ["Resource Monitor", "Resource Monitor closed"]);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_copied_in_secure_mode() {
    let (h, mut n) = (start(Setup { secure: true, ..Default::default() }), 0);
    h.command("resources.uptime", 1).await;
    h.command("resources.uptime", 2).await;
    assert_eq!(h.heard(&mut n), ["1 hour", "Action unavailable in secure context"]);
    assert_eq!(h.copied(), None);
}

#[tokio::test(start_paused = true)]
async fn a_lock_screen_ends_them() {
    let h = start(Setup::default());
    h.command("resources.layer", 1).await;
    h.news.send(HostNews::Locked(true)).unwrap();
    h.after(100).await;
    assert!(!h.on());
    h.command("resources.layer", 1).await;
    assert!(!h.on(), "it is no command of a lock screen");
}

#[tokio::test(start_paused = true)]
async fn the_wireless_network_is_told_as_the_user_chose() {
    let of =
        |wifi_notices, audible| start(Setup { resources: ResourceSettings { wifi_notices, ..Default::default() }, audible, ..Default::default() });
    let home = || WifiNews::Connected(Some("Home".into()));
    let (h, mut n) = (of(WifiNotices::Both, true), 0);
    h.tell(home()).await;
    h.tell(WifiNews::Disconnected(Some("Home".into()))).await;
    h.tell(WifiNews::Device { enabled: false }).await;
    h.tell(WifiNews::Connected(None)).await;
    assert_eq!(
        h.heard(&mut n),
        [
            "<remote-connected>",
            "Connected to Home",
            "<remote-disconnected>",
            "Disconnected from Home",
            "<remote-disconnected>",
            "A wireless device has been disabled",
            "<remote-connected>",
            "Connected to a wireless network",
        ]
    );
    for (notices, audible, heard) in [
        (WifiNotices::Off, true, vec![]),
        (WifiNotices::Message, true, vec!["Connected to Home"]),
        (WifiNotices::Sound, true, vec!["<remote-connected>"]),
        (WifiNotices::Sound, false, vec!["Connected to Home"]),
        (WifiNotices::Both, false, vec!["Connected to Home"]),
    ] {
        let h = of(notices, audible);
        h.tell(home()).await;
        assert_eq!(h.heard(&mut 0), heard, "{notices:?}, audible: {audible}");
    }
}
