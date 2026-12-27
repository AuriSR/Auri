//! A running core over the in-memory provider with a form of text fields, for the tests of text behavior.
#![allow(dead_code)]
pub use auri_ax::{AxEvent, EventKind, Protection, Role, State, Value};
pub use auri_core::{Core, CoreConfig, EventQueue, KeyCause, MoveUnit, SharedLog, UserInput};
pub use auri_speech::recording::RecordingBackend;
pub use auri_testkit::{node, MockProvider};
pub use std::sync::Arc;
pub use std::time::{Duration, Instant};
pub use tokio::sync::mpsc;

pub const NAME: u32 = 10;
pub const PASSWORD: u32 = 11;
pub const NOTES: u32 = 12;
/// Shows only mask characters but is not marked as a password field.
pub const UNMARKED: u32 = 13;
/// Marked as a password field, and the application exposes the real text anyway.
pub const LEAKY: u32 = 14;
pub const BUTTON: u32 = 15;
pub const COPIES: u32 = 16;
pub const SECRET: &str = "hunter2";
pub const NOTES_TEXT: &str = "First line.\nSecond line here.\n\nLast one.";

pub struct Harness {
    pub provider: MockProvider,
    pub queue: Arc<EventQueue>,
    pub input: mpsc::UnboundedSender<UserInput>,
    pub log: SharedLog,
    pub speech: auri_speech::SpeechHandle,
    pub recording: auri_speech::recording::Recording,
}

pub fn start(cfg: CoreConfig) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Form", &[]);
    let edit = [State::Focusable, State::Editable];
    p.add(node(NAME), Some(&w), Role::Entry, "Name", &edit);
    p.update(&node(NAME), |s| s.protection = Protection::Possible);
    p.set_text(&node(NAME), "Ada Lovelace", 12);
    p.add(node(PASSWORD), Some(&w), Role::PasswordEntry, "Password", &edit);
    p.update(&node(PASSWORD), |s| s.protection = Protection::Protected);
    p.set_text(&node(PASSWORD), "●●●●●●●", 7);
    p.add(node(NOTES), Some(&w), Role::Entry, "Notes", &[State::Focusable, State::Editable, State::MultiLine]);
    p.update(&node(NOTES), |s| s.protection = Protection::Possible);
    p.set_text(&node(NOTES), NOTES_TEXT, 0);
    p.add(node(UNMARKED), Some(&w), Role::Entry, "PIN", &edit);
    p.update(&node(UNMARKED), |s| s.protection = Protection::Possible);
    p.set_text(&node(UNMARKED), "●●●●", 4);
    p.add(node(LEAKY), Some(&w), Role::PasswordEntry, "Token", &edit);
    p.update(&node(LEAKY), |s| s.protection = Protection::Protected);
    p.set_text(&node(LEAKY), SECRET, 7);
    p.add(node(BUTTON), Some(&w), Role::Button, "Save", &[State::Focusable]);
    p.add(node(COPIES), Some(&w), Role::SpinButton, "Copies", &edit);
    p.update(&node(COPIES), |s| {
        s.protection = Protection::Possible;
        s.value = Some(Value { current: 2.0, minimum: 1.0, maximum: 10.0, text: None });
    });
    p.set_text(&node(COPIES), "2", 1);
    let queue = Arc::new(EventQueue::new(256));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let handle = speech.clone();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..cfg }).with_input(input_rx);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, speech: handle, recording }
}

pub fn default() -> Harness {
    start(CoreConfig::default())
}

impl Harness {
    pub async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    pub async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }
    /// The user presses and releases a key of this kind.
    pub fn key(&self, cause: KeyCause) {
        self.input.send(UserInput::Key { cause, at: Instant::now() }).unwrap();
        self.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
    }
    pub async fn event(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
        self.settle().await;
    }
    /// A caret key was pressed and the application moved the caret.
    pub async fn arrow(&self, n: u32, unit: MoveUnit, to: i32) {
        self.key(KeyCause::Move { unit, select: false });
        let text = self.text(n);
        self.provider.set_text(&node(n), &text, to);
        self.event(EventKind::CaretMoved { node: node(n), offset: to }).await;
    }
    /// A typing key was pressed and the application inserted `c` at `at`.
    pub async fn type_char(&self, n: u32, at: usize, c: char) {
        self.key(KeyCause::Typing);
        let mut chars: Vec<char> = self.text(n).chars().collect();
        chars.insert(at, c);
        self.provider.set_text(&node(n), &chars.iter().collect::<String>(), at as i32 + 1);
        self.queue.push(AxEvent::now(EventKind::TextInserted { node: node(n), start: at as i32, length: 1, inserted: None }));
        self.event(EventKind::CaretMoved { node: node(n), offset: at as i32 + 1 }).await;
    }
    pub async fn remove(&self, n: u32, cause: KeyCause, at: usize, len: usize, caret: i32) {
        self.key(cause);
        let mut chars: Vec<char> = self.text(n).chars().collect();
        chars.drain(at..at + len);
        self.provider.set_text(&node(n), &chars.iter().collect::<String>(), caret);
        self.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(n), start: at as i32, length: len as i32, removed: None }));
        self.event(EventKind::CaretMoved { node: node(n), offset: caret }).await;
    }
    pub async fn select(&self, n: u32, cause: KeyCause, selection: Option<(i32, i32)>) {
        self.key(cause);
        self.provider.set_selection(&node(n), selection);
        self.event(EventKind::SelectionChanged(node(n))).await;
    }
    pub async fn command(&self, id: &str, repeat: u8) {
        self.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
        self.settle().await;
    }
    pub fn text(&self, n: u32) -> String {
        self.provider.text(&node(n)).unwrap_or_default()
    }
    pub fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    /// The one thing said since `before` entries; panics if it is not exactly one.
    pub fn one_new(&self, before: usize) -> String {
        let said = self.said();
        assert_eq!(said.len(), before + 1, "exactly one new announcement expected, got {:?}", &said[before.min(said.len())..]);
        said[before].clone()
    }
    pub fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    pub fn everything(&self) -> String {
        let log = self.log.lock().unwrap();
        format!("{}\n{:?}", log.transcript(), log.entries().collect::<Vec<_>>())
    }
}

pub const CHAR: MoveUnit = MoveUnit::Character;
