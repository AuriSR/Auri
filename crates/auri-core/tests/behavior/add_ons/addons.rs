//! Add-ons, as the state owner deals with them: what it tells them, what it
//! does for them, and what it keeps from them. Against the in-memory
//! provider, with a keeper that writes down what it is told in place of
//! the programs.
use auri_ax::{AxEvent, EventKind, NodeId, Rect, Role, State};
use auri_control::addon_wire::{Bounds, Event, SayPriority};
use auri_control::{AddonAsk, AddonRun, Addons};
use auri_core::{Core, CoreConfig, EventQueue, Host, HostNews, PowerStatus, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider, APP};
use futures_util::future::BoxFuture;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const OK: u32 = 3;
const NOTES: u32 = 4;
const LOCKER: &str = ":1.30";

fn locker(n: u32) -> NodeId {
    NodeId::new(LOCKER, format!("/locker/{n}"), 0)
}

struct NoComputer;

impl Host for NoComputer {
    fn power(&self) -> BoxFuture<'static, Option<PowerStatus>> {
        Box::pin(async { None })
    }
    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
        Box::pin(async { Ok(Some("a secret on the clipboard".into())) })
    }
    fn active_window_area(&self) -> BoxFuture<'static, Option<Rect>> {
        Box::pin(async { Some(Rect::new(300, 400, 640, 480)) })
    }
}

/// Who runs the add-ons, in the tests: it writes down what it is told.
#[derive(Default)]
struct Keeper {
    told: Mutex<Vec<String>>,
    generation: AtomicU64,
}

impl Addons for Keeper {
    fn running(&self) -> bool {
        true
    }
    fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }
    fn command(&self, id: &str, _repeat: u8, application: &str) -> AddonRun {
        match id {
            "addon:clock:say" => AddonRun::Sent,
            "addon:clock:elsewhere" if application != "Other" => AddonRun::Elsewhere,
            _ => AddonRun::NotRunning,
        }
    }
    fn describe(&self, _id: &str) -> Option<(String, String)> {
        None
    }
    fn listens(&self, _kind: &str) -> bool {
        true
    }
    fn event(&self, event: Event, application: &str) {
        let what = match event {
            Event::Focus { object } => format!("focus {} {} in {application}", object.name, object.role),
            Event::Window { title, .. } => format!("window {title}"),
            Event::Application { name } => format!("application {name}"),
            Event::Spoken { text } => format!("spoken {text}"),
            Event::Changed { object, what } => format!("changed {} {:?} {}", object.name, object.value, what.join(",")),
            Event::Caret { offset } => format!("caret {offset}"),
            Event::Selection { start, end } => format!("selection {start}-{end}"),
            Event::Typed { text } => format!("typed {text}"),
            Event::Announcement { text, source } => format!("{source} {text}"),
            Event::Mode { browse } => format!("mode browse={browse}"),
            Event::Locked { locked } => format!("locked {locked}"),
            Event::Configured => "configured".to_string(),
            Event::Key { gesture } => format!("key {gesture}"),
        };
        self.told.lock().unwrap().push(what);
    }
}

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    news: mpsc::UnboundedSender<HostNews>,
    input: mpsc::UnboundedSender<UserInput>,
    asks: mpsc::Sender<AddonAsk>,
    keeper: Arc<Keeper>,
    /// Whether Auri's interface shows the windows it is asked for.
    windows: Arc<AtomicBool>,
    copied: Arc<Mutex<Vec<String>>>,
    log: SharedLog,
    /// The tones Auri played.
    cues: Arc<Mutex<Vec<auri_rules::Cue>>>,
    /// The control server Auri's windows talk to: there is one for as long as this is held.
    _control: mpsc::Sender<auri_control::CoreRequest>,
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
    let (asks, asked) = mpsc::channel(16);
    let (control, requests) = mpsc::channel(8);
    let keeper = Arc::new(Keeper::default());
    let (windows, copied) = (Arc::new(AtomicBool::new(true)), Arc::new(Mutex::new(Vec::new())));
    let (shows, copies) = (windows.clone(), copied.clone());
    let cues = Arc::new(Mutex::new(Vec::new()));
    let heard = cues.clone();
    let core = Core::new(Arc::new(provider.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(keys)
        .with_control(requests)
        .with_host(Arc::new(NoComputer), told)
        .with_interface(move |_| shows.load(Ordering::Relaxed))
        .with_clipboard(move |text| {
            copies.lock().unwrap().push(text.to_string());
            true
        })
        .with_sounds(move |cue| {
            heard.lock().unwrap().push(cue);
            true
        })
        .with_addons(keeper.clone(), asked);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider, queue, news, input, asks, keeper, windows, copied, log, cues, _control: control }
}

impl Harness {
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    fn told(&self) -> Vec<String> {
        self.keeper.told.lock().unwrap().clone()
    }
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    async fn focus(&self, n: &NodeId) {
        self.provider.set_focus(n);
        self.queue.push(AxEvent::now(EventKind::FocusGained(n.clone())));
        self.settle().await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        self.settle().await;
    }
    async fn lock(&self, up: bool) {
        self.provider.set_withheld(APP, up);
        self.provider.set_active_window(Some(&if up { locker(2) } else { node(2) }));
        self.news.send(HostNews::Locked(up)).unwrap();
        self.settle().await;
    }
    async fn ask(&self, ask: AddonAsk) {
        self.asks.send(ask).await.unwrap();
        self.settle().await;
    }
    async fn say(&self, text: &str) {
        self.ask(AddonAsk::Say { text: text.into(), priority: SayPriority::Queued }).await;
    }
    /// An add-on asks Auri to run the command `id`: whether Auri did.
    async fn run(&self, id: &str) -> bool {
        let (reply, answer) = oneshot::channel();
        self.ask(AddonAsk::Run { id: id.into(), repeat: 1, reply }).await;
        answer.await.unwrap()
    }
    /// What an add-on is answered about the focus (its name), the clipboard, setting it, and a message window.
    async fn asked(&self) -> (Option<String>, Option<String>, bool, bool) {
        let (reply, focus) = oneshot::channel();
        self.ask(AddonAsk::Focus(reply)).await;
        let (reply, clipboard) = oneshot::channel();
        self.ask(AddonAsk::ClipboardGet(reply)).await;
        let (reply, set) = oneshot::channel();
        self.ask(AddonAsk::ClipboardSet { text: "from the add-on".into(), reply }).await;
        let (reply, shown) = oneshot::channel();
        self.ask(AddonAsk::Message { title: "Clock".into(), text: "A text to read at leisure".into(), reply }).await;
        (focus.await.unwrap().map(|o| o.name), clipboard.await.unwrap(), set.await.unwrap(), shown.await.unwrap())
    }
}

#[tokio::test(start_paused = true)]
async fn add_ons_are_told_what_happens_and_not_what_they_say_themselves() {
    let h = start();
    h.focus(&node(OK)).await;
    let told = h.told();
    for expected in ["application Editor", "window Notes - Editor", "focus OK button in Editor", "spoken Notes - Editor, window. OK, button"] {
        assert!(told.iter().any(|t| t == expected), "{expected}: {told:?}");
    }
    // What an add-on says is said, and no add-on is told of it: one that answered speech with speech would never end.
    h.say("Hello from the clock").await;
    assert_eq!(h.last(), "Hello from the clock");
    assert!(!h.told().iter().any(|t| t.contains("Hello from the clock")), "{:?}", h.told());
    // Nothing new, nothing told.
    let before = h.told().len();
    h.ask(AddonAsk::StopSpeech).await;
    assert_eq!(h.told().len(), before);
    // An add-on that started since is told where the user is: the others hear it once more.
    h.keeper.generation.store(7, Ordering::Relaxed);
    h.ask(AddonAsk::StopSpeech).await;
    let told = h.told();
    assert_eq!(told.iter().filter(|t| *t == "focus OK button in Editor").count(), 2, "{told:?}");
    assert_eq!(told.iter().filter(|t| *t == "application Editor").count(), 2, "{told:?}");
    // What it asks is answered.
    assert_eq!(h.asked().await, (Some("OK".into()), Some("a secret on the clipboard".into()), true, true));
    assert_eq!(*h.copied.lock().unwrap(), ["from the add-on"]);
}

#[tokio::test(start_paused = true)]
async fn an_add_on_runs_auri_s_commands_but_not_those_that_decide_what_it_may_see() {
    let h = start();
    h.focus(&node(OK)).await;
    for refused in ["auri.quit", "auri.restart", "auri.restart-debug", "app.sleep", "screen-curtain.toggle", "addon:clock:say", "profile:Work", "no.such.command"] {
        let before = h.said().len();
        assert!(!h.run(refused).await, "{refused}");
        assert_eq!(h.said().len(), before, "{refused}: {:?}", h.said());
    }
    // One it may run is run as its key would; what it says is not told back to the add-ons.
    assert!(h.run("read.window-title").await);
    assert_eq!(h.last(), "Notes - Editor");
    assert!(!h.told().iter().any(|t| t == "spoken Notes - Editor"), "{:?}", h.told());
    // What the user's own key says is told as ever.
    h.command("read.window-title").await;
    assert!(h.told().iter().any(|t| t == "spoken Notes - Editor"), "{:?}", h.told());
    // A text for a window is shown, or not at all: it is not read out instead, to be told back.
    h.windows.store(false, Ordering::Relaxed);
    let before = h.said().len();
    let (reply, shown) = oneshot::channel();
    h.ask(AddonAsk::Message { title: "Clock".into(), text: "A text to read at leisure".into(), reply }).await;
    assert!(!shown.await.unwrap());
    assert_eq!(h.said().len(), before, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn while_a_lock_screen_is_up_add_ons_are_told_and_given_nothing() {
    let h = start();
    h.focus(&node(OK)).await;
    h.lock(true).await;
    let before = h.told().len();
    h.focus(&locker(3)).await;
    assert_eq!(h.last(), "Password, password edit");
    h.command("read.window-title").await;
    assert_eq!(h.told().len(), before, "{:?}", &h.told()[before..]);
    assert_eq!(h.asked().await, (None, None, false, false));
    assert!(h.copied.lock().unwrap().is_empty());
    assert!(!h.run("read.window-title").await && !h.run("read.focus").await);
    // An add-on can still speak: a timer that rings says so.
    h.say("Time is up").await;
    assert_eq!(h.last(), "Time is up");
    // Once it is gone, they are told where the user is again.
    h.provider.set_focus(&node(NOTES));
    h.lock(false).await;
    h.focus(&node(NOTES)).await;
    assert!(h.told().len() > before && h.told().iter().any(|t| t == "focus Secret notes button in Editor"), "{:?}", h.told());
}

#[tokio::test(start_paused = true)]
async fn in_an_application_in_sleep_mode_add_ons_are_told_nothing_and_cannot_wake_it() {
    let h = start();
    h.focus(&node(OK)).await;
    h.command("app.sleep").await;
    let (told, said) = (h.told().len(), h.said().len());
    h.focus(&node(NOTES)).await;
    assert_eq!(h.told().len(), told, "{:?}", &h.told()[told..]);
    assert_eq!(h.asked().await.0, None);
    // Neither by the command that ends sleep mode, nor by any other.
    assert!(!h.run("app.sleep").await && !h.run("read.focus").await);
    // Its own command is no command there, as none of Auri's is.
    h.command("addon:clock:say").await;
    assert_eq!(h.said().len(), said, "{:?}", h.said());
    assert_eq!(h.told().len(), told);
}

#[tokio::test(start_paused = true)]
async fn an_add_on_s_command_is_handed_on_and_its_answer_is_spoken_on_demand() {
    let h = start();
    h.focus(&node(OK)).await;
    // One that is of another application than this one, and one whose add-on does not run.
    let before = h.said().len();
    h.command("addon:clock:elsewhere").await;
    assert_eq!(h.said().len(), before, "a command that is none here says nothing");
    h.command("addon:gone:say").await;
    assert_eq!(h.last(), "The add-on of this command is not running");
    // In the speech mode "on-demand" only the answer to a key is spoken.
    for _ in 0..4 {
        if h.last().to_lowercase().contains("demand") {
            break;
        }
        h.command("speech.mode").await;
    }
    assert!(h.last().to_lowercase().contains("demand"), "{:?}", h.said());
    let before = h.said().len();
    h.say("Said by itself").await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    h.command("addon:clock:say").await;
    h.say("Ten past four").await;
    assert_eq!(h.last(), "Ten past four");
    // The answer was given: what it says after that is by itself again.
    let before = h.said().len();
    h.say("And another thing").await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn an_add_on_is_told_where_the_focus_is_on_the_screen_and_plays_tones_as_loud_as_it_asks() {
    let h = start();
    h.provider.set_rect(&node(OK), 10, 20, 80, 30);
    h.provider.set_screen_offset(100, 200);
    h.focus(&node(OK)).await;
    let (reply, focus) = oneshot::channel();
    h.ask(AddonAsk::Focus(reply)).await;
    let object = focus.await.unwrap().expect("the focus");
    assert_eq!(object.bounds, Some(Bounds { x: 110, y: 220, width: 80, height: 30 }));
    // What tells no place has none; the rest of it is told all the same.
    h.focus(&node(NOTES)).await;
    let (reply, focus) = oneshot::channel();
    h.ask(AddonAsk::Focus(reply)).await;
    let object = focus.await.unwrap().expect("the focus");
    assert_eq!((object.name.as_str(), object.bounds), ("Secret notes", None));
    // A tone as loud as Auri's own is written as those are; another says how loud.
    h.ask(AddonAsk::Beep { hz: 880.0, ms: 100, volume: 50 }).await;
    h.ask(AddonAsk::Beep { hz: 880.0, ms: 100, volume: 25 }).await;
    let cues: Vec<String> = h.cues.lock().unwrap().iter().map(|cue| cue.logged()).collect();
    assert_eq!(cues, ["beep 880.00Hz 100ms", "beep 880.00Hz 100ms 25%"]);
}

#[tokio::test(start_paused = true)]
async fn an_add_on_is_told_where_the_focus_is_on_the_screen_when_its_toolkit_tells_places_in_the_window_only() {
    let h = start();
    // GTK 4 tells no places on the screen: the place in its window is moved by where the active window is.
    h.provider.set_rect(&node(OK), 10, 20, 80, 30);
    h.focus(&node(OK)).await;
    let (reply, focus) = oneshot::channel();
    h.ask(AddonAsk::Focus(reply)).await;
    let object = focus.await.unwrap().expect("the focus");
    assert_eq!(object.bounds, Some(Bounds { x: 310, y: 420, width: 80, height: 30 }));
}
