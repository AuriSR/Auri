//! What add-ons ask beyond the focus: the objects around one they know,
//! their text, acting on them, the keyboard, windows, and other ways to say
//! things; and what else they are told of. Against the in-memory provider,
//! with a keeper that writes down what it is told in place of the programs.
use auri_ax::{AxEvent, EventKind, Protection, Role, State};
use auri_control::addon_wire::{Action, Bounds, Event, Object, SayPriority, SpeechRule, Status, TextAnswer, TextGet, TextPart, Which};
use auri_control::{AddonAsk, AddonRun, Addons};
use auri_core::{Core, CoreConfig, EventQueue, HostNews, KeyCause, SharedLog, Typing, UserInput};
use auri_pronounce::Pronouncer;
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider, APP};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const WINDOW: u32 = 2;
const OK: u32 = 3;
const NOTES: u32 = 4;
const TITLE: u32 = 5;
const PASSWORD: u32 = 6;

/// Who runs the add-ons, in the tests: it writes down what it is told,
/// and has "OK" said as "Fine" and what holds "hush" not said at all.
#[derive(Default)]
struct Keeper {
    told: Mutex<Vec<String>>,
    filters: AtomicBool,
}

impl Addons for Keeper {
    fn running(&self) -> bool {
        true
    }
    fn generation(&self) -> u64 {
        0
    }
    fn command(&self, _id: &str, _repeat: u8, _application: &str) -> AddonRun {
        AddonRun::NotRunning
    }
    fn describe(&self, _id: &str) -> Option<(String, String)> {
        None
    }
    fn listens(&self, _kind: &str) -> bool {
        true
    }
    fn event(&self, event: Event, _application: &str) {
        let what = match event {
            Event::Changed { object, what } => format!("changed {} {}", object.name, what.join(",")),
            Event::Caret { offset } => format!("caret {offset}"),
            Event::Selection { start, end } => format!("selection {start}-{end}"),
            Event::Typed { text } => format!("typed {text}"),
            Event::Announcement { text, source } => format!("{source} {text}"),
            Event::Mode { browse } => format!("mode browse={browse}"),
            Event::Locked { locked } => format!("locked {locked}"),
            Event::Configured => "configured".to_string(),
            // The focus, the window, the application and what is said are tried elsewhere.
            _ => return,
        };
        self.told.lock().unwrap().push(what);
    }
    fn key(&self, addon: &str, gesture: &str) -> bool {
        self.told.lock().unwrap().push(format!("key {addon} {gesture}"));
        addon != "gone"
    }
    fn filters(&self) -> bool {
        self.filters.load(Ordering::Relaxed)
    }
    fn filter(&self, text: &str) -> Option<String> {
        if text.contains("hush") {
            return Some(String::new());
        }
        text.contains("OK").then(|| text.replace("OK", "Fine"))
    }
}

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    news: mpsc::UnboundedSender<HostNews>,
    input: mpsc::UnboundedSender<UserInput>,
    asks: mpsc::Sender<AddonAsk>,
    keeper: Arc<Keeper>,
    /// The keys typed for add-ons.
    typed: Arc<Mutex<Vec<Typing>>>,
    /// Each time the keys were asked to come to the state owner, or not any more.
    held: Arc<Mutex<Vec<bool>>>,
    /// The windows of the interface that were asked for.
    opened: Arc<Mutex<Vec<String>>>,
    pronouncer: Arc<RwLock<Pronouncer>>,
    log: SharedLog,
    _control: mpsc::Sender<auri_control::CoreRequest>,
}

fn start() -> Harness {
    let provider = MockProvider::new();
    let app = provider.add(node(1), None, Role::Application, "Editor", &[]);
    let window = provider.add(node(WINDOW), Some(&app), Role::Window, "Notes - Editor", &[]);
    provider.add(node(OK), Some(&window), Role::Button, "OK", &[State::Focusable]);
    provider.add(node(NOTES), Some(&window), Role::Button, "Secret notes", &[State::Focusable]);
    provider.add(node(TITLE), Some(&window), Role::Entry, "Title", &[State::Focusable, State::Editable]);
    provider.set_text(&node(TITLE), "hello world", 6);
    provider.add(node(PASSWORD), Some(&window), Role::PasswordEntry, "Password", &[State::Focusable, State::Editable]);
    provider.update(&node(PASSWORD), |s| s.protection = Protection::Protected);
    provider.set_text(&node(PASSWORD), "hunter2", 0);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let pronouncer = Arc::new(RwLock::new(Pronouncer::default()));
    let speech = auri_speech::spawn(backend, tx).with_pronouncer(pronouncer.clone());
    let (input, keys) = mpsc::unbounded_channel();
    let (news, told) = mpsc::unbounded_channel();
    let (asks, asked) = mpsc::channel(16);
    let (control, requests) = mpsc::channel(8);
    let keeper = Arc::new(Keeper::default());
    let (typed, held, opened) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (types, holds, opens) = (typed.clone(), held.clone(), opened.clone());
    let core = Core::new(Arc::new(provider.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(keys)
        .with_control(requests)
        .with_host(Arc::new(support::NoComputer), told)
        .with_interface(move |what| {
            opens.lock().unwrap().push(what.to_string());
            true
        })
        .with_typing(move |typing| {
            types.lock().unwrap().push(typing);
            true
        })
        .with_input_help(move |on| {
            holds.lock().unwrap().push(on);
            true
        })
        .with_addons(keeper.clone(), asked);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider, queue, news, input, asks, keeper, typed, held, opened, pronouncer, log, _control: control }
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

impl Harness {
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn told(&self) -> Vec<String> {
        std::mem::take(&mut *self.keeper.told.lock().unwrap())
    }
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }
    async fn event(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
        self.settle().await;
    }
    async fn lock(&self, up: bool) {
        self.provider.set_withheld(APP, up);
        self.news.send(HostNews::Locked(up)).unwrap();
        self.settle().await;
    }
    /// Ask what `make` makes with the way to answer it, and wait for the answer.
    async fn ask<T>(&self, make: impl FnOnce(oneshot::Sender<T>) -> AddonAsk) -> T {
        let (reply, answer) = oneshot::channel();
        self.asks.send(make(reply)).await.unwrap();
        self.settle().await;
        answer.await.expect("answered")
    }
    async fn object(&self, which: Which, of: u64) -> Option<Object> {
        self.ask(|reply| AddonAsk::Object { which, of, reply }).await
    }
    async fn text(&self, of: u64, part: TextPart, at: Option<i32>, end: Option<i32>) -> Option<TextAnswer> {
        self.ask(|reply| AddonAsk::Text { ask: TextGet { of, part, at, end }, reply }).await
    }
    async fn act(&self, of: u64, action: Action) -> bool {
        self.ask(|reply| AddonAsk::Act { of, action, reply }).await
    }
    async fn key(&self, gesture: &str) {
        self.input.send(UserInput::Help { gesture: gesture.into(), command: None, at: Instant::now() }).unwrap();
        self.settle().await;
    }
}

fn name(object: &Option<Object>) -> &str {
    object.as_ref().map_or("", |o| o.name.as_str())
}

#[tokio::test(start_paused = true)]
async fn one_object_asked_for_is_told_with_where_it_is_and_those_a_window_holds_without() {
    let h = start();
    h.provider.set_rect(&node(OK), 10, 20, 80, 30);
    h.provider.set_rect(&node(NOTES), 10, 60, 80, 30);
    h.provider.set_screen_offset(100, 200);
    h.focus(OK).await;
    let ok = Some(Bounds { x: 110, y: 220, width: 80, height: 30 });
    // The navigator object is where an add-on that looks at what the user is on starts: it has its place, as the focus has.
    assert_eq!(h.object(Which::Navigator, 0).await.and_then(|o| o.bounds), ok);
    assert_eq!(h.object(Which::Focus, 0).await.and_then(|o| o.bounds), ok);
    let notes = h.object(Which::Next, h.object(Which::Focus, 0).await.expect("the focus").handle).await.expect("the next");
    assert_eq!(notes.bounds, Some(Bounds { x: 110, y: 260, width: 80, height: 30 }));
    // What tells no place has none.
    let window = h.object(Which::Window, 0).await.expect("the window");
    assert_eq!(window.bounds, None);
    // The objects of a list are told without: a place asked of each would make a long list slow.
    let (children, _): (Vec<Object>, bool) = h.ask(|reply| AddonAsk::Children { of: window.handle, from: 0, reply }).await;
    assert!(!children.is_empty() && children.iter().all(|o| o.bounds.is_none()), "{children:?}");
}

#[tokio::test(start_paused = true)]
async fn an_add_on_goes_from_an_object_to_those_around_it_and_acts_on_them() {
    let h = start();
    h.focus(OK).await;
    let window = h.object(Which::Window, 0).await.expect("the window");
    assert_eq!((window.name.as_str(), window.role.as_str()), ("Notes - Editor", "window"));
    assert_ne!(window.handle, 0);
    let (children, more): (Vec<Object>, bool) = h.ask(|reply| AddonAsk::Children { of: window.handle, from: 0, reply }).await;
    let names: Vec<&str> = children.iter().map(|o| o.name.as_str()).collect();
    assert_eq!((names.as_slice(), more), (["OK", "Secret notes", "Title", "Password"].as_slice(), false));
    let (rest, _): (Vec<Object>, bool) = h.ask(|reply| AddonAsk::Children { of: window.handle, from: 3, reply }).await;
    assert_eq!(rest.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["Password"]);
    let ok = children[0].clone();
    // The same object is named by the same number, however it was reached.
    assert_eq!(h.object(Which::Focus, 0).await.map(|o| o.handle), Some(ok.handle));
    assert_eq!(h.object(Which::Navigator, 0).await.map(|o| o.handle), Some(ok.handle));
    assert_eq!(h.object(Which::Parent, ok.handle).await.map(|o| o.handle), Some(window.handle));
    assert_eq!(name(&h.object(Which::Next, ok.handle).await), "Secret notes");
    assert_eq!(h.object(Which::Previous, ok.handle).await, None);
    assert_eq!(name(&h.object(Which::FirstChild, window.handle).await), "OK");
    assert_eq!(name(&h.object(Which::LastChild, window.handle).await), "Password");
    assert_eq!(h.object(Which::FirstChild, ok.handle).await, None);
    // A number that names nothing, and none at all where one is needed.
    assert_eq!(h.object(Which::Parent, 9999).await, None);
    assert_eq!(h.object(Which::Parent, 0).await.map(|o| o.handle), Some(window.handle));

    let notes = children[1].handle;
    assert!(h.act(notes, Action::Activate).await);
    assert_eq!(h.provider.activated(), [node(NOTES)]);
    assert!(h.act(notes, Action::Focus).await);
    assert_eq!(h.provider.focus_grabs(), [node(NOTES)]);
    assert!(h.act(notes, Action::Scroll).await);
    assert_eq!(h.provider.scrolled(), [node(NOTES)]);
    // What is acted on is named: no number, nothing done.
    assert!(!h.act(0, Action::Activate).await && !h.act(9999, Action::Activate).await);
    assert_eq!(h.provider.activated().len(), 1);

    // Behind a lock screen nothing is told, and nothing done.
    h.lock(true).await;
    assert_eq!(h.object(Which::Window, 0).await, None);
    assert_eq!(h.object(Which::Parent, ok.handle).await, None);
    assert!(!h.act(notes, Action::Activate).await);
    assert_eq!(h.provider.activated().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_add_on_reads_text_and_writes_into_it_but_never_reads_a_password() {
    let h = start();
    h.focus(TITLE).await;
    let state = h.text(0, TextPart::State, None, None).await.expect("a text");
    assert_eq!((state.text.as_str(), state.caret, state.length, state.selection), ("", 6, 11, None));
    let line = h.text(0, TextPart::Line, None, None).await.expect("the line");
    assert_eq!((line.text.trim_end(), line.start), ("hello world", 0));
    let word = h.text(0, TextPart::Word, None, None).await.expect("the word");
    assert_eq!((word.text.trim_end(), word.start), ("world", 6));
    let first = h.text(0, TextPart::Word, Some(1), None).await.expect("the first word");
    assert_eq!((first.text.trim_end(), first.start), ("hello", 0));
    let character = h.text(0, TextPart::Character, None, None).await.expect("the character");
    assert_eq!((character.text.as_str(), character.start, character.end), ("w", 6, 7));
    let range = h.text(0, TextPart::Range, Some(0), Some(5)).await.expect("a range");
    assert_eq!((range.text.as_str(), range.start, range.end), ("hello", 0, 5));
    assert_eq!(h.text(0, TextPart::All, None, None).await.map(|t| t.text), Some("hello world".to_string()));
    // Nothing selected: an empty text at the caret.
    assert_eq!(h.text(0, TextPart::Selection, None, None).await.map(|t| (t.text, t.start)), Some((String::new(), 6)));
    h.provider.set_selection(&node(TITLE), Some((0, 5)));
    let selected = h.text(0, TextPart::Selection, None, None).await.expect("the selection");
    assert_eq!((selected.text.as_str(), selected.selection), ("hello", Some((0, 5))));

    // The same by the object's number, from anywhere.
    let title = h.object(Which::Focus, 0).await.expect("the field").handle;
    h.focus(OK).await;
    assert_eq!(h.text(title, TextPart::All, None, None).await.map(|t| t.text), Some("hello world".to_string()));
    // A button has no text; a field for a password tells none of its own.
    assert_eq!(h.text(0, TextPart::All, None, None).await, None);
    let window = h.object(Which::Window, 0).await.expect("the window").handle;
    let password = h.object(Which::LastChild, window).await.expect("the password field");
    assert_eq!((password.name.as_str(), password.value.as_deref()), ("Password", None));
    for part in [TextPart::State, TextPart::All, TextPart::Line, TextPart::Character] {
        assert_eq!(h.text(password.handle, part, None, None).await, None, "{part:?}");
    }

    assert!(h.ask(|reply| AddonAsk::SetCaret { of: title, offset: 5, reply }).await);
    assert_eq!(h.provider.caret(&node(TITLE)), Some(5));
    assert!(h.ask(|reply| AddonAsk::Insert { of: title, text: ",".into(), at: None, reply }).await);
    assert_eq!(h.provider.text(&node(TITLE)).as_deref(), Some("hello, world"));
    assert!(h.ask(|reply| AddonAsk::Insert { of: title, text: "Oh ".into(), at: Some(0), reply }).await);
    assert_eq!(h.provider.text(&node(TITLE)).as_deref(), Some("Oh hello, world"));
    assert!(!h.ask(|reply| AddonAsk::SetCaret { of: 9999, offset: 0, reply }).await);
}

#[tokio::test(start_paused = true)]
async fn an_add_on_presses_keys_for_the_user_and_holds_the_keyboard_until_escape() {
    let h = start();
    h.focus(OK).await;
    assert!(h.ask(|reply| AddonAsk::SendKey { keys: "Control+Shift+T".into(), reply }).await);
    assert!(h.ask(|reply| AddonAsk::Type { text: "abc".into(), reply }).await);
    // The Auri key is no key for an add-on: Auri's commands are asked for by their names.
    assert!(!h.ask(|reply| AddonAsk::SendKey { keys: "auri+q".into(), reply }).await);
    assert!(!h.ask(|reply| AddonAsk::Type { text: String::new(), reply }).await);
    assert_eq!(*h.typed.lock().unwrap(), [Typing::Key { key: "t".into(), modifiers: vec!["control", "shift"] }, Typing::Text("abc".into())]);

    // Held: every key comes to the add-on, and nothing else is done with it.
    assert!(h.ask(|reply| AddonAsk::HoldKeys { addon: "layers".into(), on: true, reply: Some(reply) }).await);
    assert!(h.ask(|reply| AddonAsk::HoldKeys { addon: "layers".into(), on: true, reply: Some(reply) }).await);
    assert!(!h.ask(|reply| AddonAsk::HoldKeys { addon: "other".into(), on: true, reply: Some(reply) }).await);
    assert_eq!(*h.held.lock().unwrap(), [true]);
    let before = h.said().len();
    h.key("k").await;
    h.key("auri+shift+k").await;
    assert_eq!(h.told(), ["key layers k", "key layers auri+shift+k"]);
    assert_eq!(h.said().len(), before, "a key held by an add-on is not described");
    // Escape gives the keyboard back, and the add-on is told of it.
    h.key("escape").await;
    assert_eq!(h.told(), ["key layers escape"]);
    assert_eq!(*h.held.lock().unwrap(), [true, false]);
    h.key("k").await;
    assert_eq!(h.told(), Vec::<String>::new());

    // Given back by the add-on itself, by one that is gone, and by a lock screen.
    assert!(h.ask(|reply| AddonAsk::HoldKeys { addon: "layers".into(), on: true, reply: Some(reply) }).await);
    assert!(!h.ask(|reply| AddonAsk::HoldKeys { addon: "other".into(), on: false, reply: Some(reply) }).await);
    assert!(h.ask(|reply| AddonAsk::HoldKeys { addon: "layers".into(), on: false, reply: Some(reply) }).await);
    assert!(h.ask(|reply| AddonAsk::HoldKeys { addon: "gone".into(), on: true, reply: Some(reply) }).await);
    h.key("k").await;
    assert!(h.ask(|reply| AddonAsk::HoldKeys { addon: "layers".into(), on: true, reply: Some(reply) }).await);
    h.lock(true).await;
    assert_eq!(*h.held.lock().unwrap(), [true, false, true, false, true, false, true, false]);
    // Behind the lock screen no add-on types, and none holds the keys.
    assert!(!h.ask(|reply| AddonAsk::HoldKeys { addon: "layers".into(), on: true, reply: Some(reply) }).await);
    assert!(!h.ask(|reply| AddonAsk::SendKey { keys: "enter".into(), reply }).await);
    assert!(!h.ask(|reply| AddonAsk::Type { text: "abc".into(), reply }).await);
    assert_eq!(h.typed.lock().unwrap().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn add_ons_are_told_of_changes_the_caret_typing_what_comes_up_and_the_lock() {
    let h = start();
    h.focus(OK).await;
    h.told();
    h.provider.update(&node(OK), |s| s.name = "Okay".into());
    h.event(EventKind::Changed(node(OK))).await;
    assert_eq!(h.told(), ["changed Okay name"]);
    // The same again changes nothing: nothing is told.
    h.event(EventKind::Changed(node(OK))).await;
    assert_eq!(h.told(), Vec::<String>::new());
    h.event(EventKind::Announcement { node: node(OK), text: "Saved".into(), assertive: false, live: true }).await;
    assert_eq!(h.told(), ["live Saved"]);

    h.focus(TITLE).await;
    h.told();
    h.input.send(UserInput::Key { cause: KeyCause::Typing, at: Instant::now() }).unwrap();
    h.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
    h.provider.set_text(&node(TITLE), "hello Xworld", 7);
    h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(TITLE), start: 6, length: 1, inserted: None }));
    h.event(EventKind::CaretMoved { node: node(TITLE), offset: 7 }).await;
    assert_eq!(h.told(), ["typed X", "caret 7"]);
    h.provider.set_selection(&node(TITLE), Some((0, 5)));
    h.event(EventKind::SelectionChanged(node(TITLE))).await;
    assert_eq!(h.told(), ["selection 0-5"]);

    // What is typed into a field for a password is told to nobody.
    h.focus(PASSWORD).await;
    h.told();
    h.input.send(UserInput::Key { cause: KeyCause::Typing, at: Instant::now() }).unwrap();
    h.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
    h.provider.set_text(&node(PASSWORD), "hunter2x", 8);
    h.event(EventKind::TextInserted { node: node(PASSWORD), start: 7, length: 1, inserted: None }).await;
    assert!(!h.told().iter().any(|t| t.starts_with("typed")));

    // The lock screen is the last add-ons hear of, until it goes.
    h.lock(true).await;
    assert_eq!(h.told(), ["locked true"]);
    h.event(EventKind::Announcement { node: node(OK), text: "Behind the lock".into(), assertive: false, live: true }).await;
    assert_eq!(h.told(), Vec::<String>::new());
    h.lock(false).await;
    assert_eq!(h.told(), ["locked false"]);
}

#[tokio::test(start_paused = true)]
async fn an_add_on_has_things_said_otherwise_by_rules_and_by_being_asked() {
    let h = start();
    let rule = |pattern: &str, replacement: &str, kind: &str| SpeechRule { pattern: pattern.into(), replacement: replacement.into(), case_sensitive: false, kind: kind.into() };
    let rules = vec![rule("Editor", "Writer", "word"), rule(r"(\d+) kg", r"\1 kilograms", "regex")];
    assert!(h.ask(|reply| AddonAsk::SpeechRules { addon: "words".into(), rules, reply: Some(reply) }).await);
    let spoken = |text: &str| h.pronouncer.read().unwrap().process(text, None);
    assert_eq!(spoken("Notes - Editor, 5 kg"), spoken("Notes - Writer, 5 kilograms"));
    assert_ne!(spoken("Editors"), spoken("Writers"));
    // One that is no pattern refuses them all, and those in force stay.
    let broken = vec![rule("Notes", "Pages", "anywhere"), rule("(", "x", "regex")];
    assert!(!h.ask(|reply| AddonAsk::SpeechRules { addon: "words".into(), rules: broken, reply: Some(reply) }).await);
    assert_eq!(spoken("Notes - Editor"), spoken("Notes - Writer"));
    // None: as when the add-on ended.
    h.asks.send(AddonAsk::SpeechRules { addon: "words".into(), rules: Vec::new(), reply: None }).await.unwrap();
    h.settle().await;
    assert_ne!(spoken("Editor"), spoken("Writer"));

    // Asked before something is said: said otherwise, or not at all.
    h.focus(OK).await;
    assert!(h.said().last().is_some_and(|said| said.contains("OK")));
    h.keeper.filters.store(true, Ordering::Relaxed);
    h.focus(NOTES).await;
    h.focus(OK).await;
    let last = h.said().last().cloned().unwrap_or_default();
    assert!(last.contains("Fine") && !last.contains("OK"), "{last}");
    let before = h.said().len();
    h.news.send(HostNews::Message("hush now".into())).unwrap();
    h.settle().await;
    assert_eq!(h.said().len(), before);
    // What an add-on has said itself is not asked about.
    h.asks.send(AddonAsk::Say { text: "OK then, hush".into(), priority: SayPriority::Queued }).await.unwrap();
    h.settle().await;
    assert_eq!(h.said().last().map(String::as_str), Some("OK then, hush"));

    let status: Status = h.ask(AddonAsk::Status).await;
    assert_eq!((status.speech_mode.as_str(), status.language.as_str(), status.browse_mode, status.braille_cells), ("talk", "en", None, 0));
    assert!(h.ask(|reply| AddonAsk::Open { what: "addon-dialog", reply }).await);
    assert_eq!(*h.opened.lock().unwrap(), ["addon-dialog"]);
    h.lock(true).await;
    assert!(!h.ask(|reply| AddonAsk::Open { what: "addon-dialog", reply }).await);
    assert_eq!(h.opened.lock().unwrap().len(), 1);
}
