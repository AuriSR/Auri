//! A browser with pages in it and a running Auri, for the tests of what
//! browse mode knows of a page.
#![allow(dead_code, unused_imports)]
pub use auri_ax::{AxEvent, EventKind, NodeId, Role, State};
pub use auri_core::{layers, Core, CoreConfig, EventQueue, PointerNews, SharedLog, UserInput};
pub use auri_speech::recording::RecordingBackend;
pub use auri_testkit::{node, MockProvider};
pub use std::sync::{Arc, Mutex};
pub use std::time::{Duration, Instant};
pub use tokio::sync::mpsc;

pub const ADDRESS: &str = "https://example.com/guide";
/// The browser's find bar.
pub const BAR: u32 = 3;
/// The pieces of a page, counted from its document.
pub const WELCOME: u32 = 1;
pub const FIRST: u32 = 2;
pub const SECOND: u32 = 3;
pub const JUMP: u32 = 4;
pub const LATER_LINK: u32 = 5;
pub const ELSEWHERE: u32 = 6;
pub const LATER: u32 = 7;
pub const SEARCH: u32 = 8;
pub const END: u32 = 9;

pub struct Harness {
    pub provider: MockProvider,
    pub queue: Arc<EventQueue>,
    pub input: mpsc::UnboundedSender<UserInput>,
    pub log: SharedLog,
    pub layer: Arc<Mutex<Vec<u32>>>,
    pub pointer: mpsc::UnboundedSender<PointerNews>,
}

pub fn start(cfg: CoreConfig) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Browser", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Guide - Browser", &[]);
    p.add(node(BAR), Some(&w), Role::Entry, "Find", &[State::Focusable, State::Editable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let layer = Arc::new(Mutex::new(Vec::new()));
    let switches = layer.clone();
    let (pointer, moves) = mpsc::unbounded_channel();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..cfg })
        .with_input(input_rx)
        .with_layers(move |on| switches.lock().unwrap().push(on))
        .with_pointer(moves);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, layer, pointer }
}

pub fn quiet() -> CoreConfig {
    CoreConfig { read_on_load: false, ..Default::default() }
}

/// A page whose document is `doc`, at `address`, with its `content`.
pub fn page(p: &MockProvider, doc: u32, address: &str) {
    document(p, doc, address);
    content(p, doc, address);
}

/// The document `doc` of a page at `address`, with nothing in it yet.
pub fn document(p: &MockProvider, doc: u32, address: &str) {
    let d = p.add(node(doc), Some(&node(2)), Role::Document, "Guide", &[State::Focusable]);
    p.set_address(&d, address);
}

/// What is in the page `doc` at `address`: a heading, two paragraphs, a
/// paragraph with a link to a place further down the page, a link to
/// another site, a heading, a field and a last paragraph.
pub fn content(p: &MockProvider, doc: u32, address: &str) {
    let d = node(doc);
    p.add(node(doc + WELCOME), Some(&d), Role::Heading, "Welcome", &[]);
    p.update(&node(doc + WELCOME), |s| s.level = Some(1));
    p.add(node(doc + FIRST), Some(&d), Role::Paragraph, "The first paragraph.", &[]);
    p.add(node(doc + SECOND), Some(&d), Role::Paragraph, "The second paragraph.", &[]);
    let jump = p.add(node(doc + JUMP), Some(&d), Role::Paragraph, "", &[]);
    p.set_content(&jump, "Go to the later part now.");
    let link = p.add(node(doc + LATER_LINK), Some(&jump), Role::Link, "later part", &[State::Focusable]);
    p.set_inline(&jump, 10, 20, &link);
    p.set_address(&link, &format!("{address}#later"));
    let elsewhere = p.add(node(doc + ELSEWHERE), Some(&d), Role::Link, "Elsewhere", &[State::Focusable]);
    p.set_address(&elsewhere, "https://example.org/");
    p.add(node(doc + LATER), Some(&d), Role::Heading, "Later part", &[]);
    p.update(&node(doc + LATER), |s| s.level = Some(2));
    p.add(node(doc + SEARCH), Some(&d), Role::Entry, "Search", &[State::Focusable, State::Editable]);
    p.add(node(doc + END), Some(&d), Role::Paragraph, "The end.", &[]);
}

impl Harness {
    pub async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.push(EventKind::FocusGained(node(n))).await;
    }
    pub async fn push(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    pub async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    pub async fn commands(&self, id: &str, times: usize) {
        for _ in 0..times {
            self.command(id).await;
        }
    }
    pub fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    pub fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    /// What was said after the first `n` things.
    pub fn said_since(&self, n: usize) -> Vec<String> {
        self.said().split_off(n)
    }
    pub fn layers(&self) -> u32 {
        self.layer.lock().unwrap().last().copied().unwrap_or(0) & !(layers::REVIEW | layers::SAID)
    }
    /// The page `doc` loads and focus arrives in it.
    /// The pointer goes to `x`, `y` of the browser's window, which the window system calls `window`.
    pub async fn point(&self, window: u32, x: i32, y: i32) {
        let area = auri_ax::Rect::new(0, 0, 1000, 800);
        let window = auri_ax::ScreenWindow { id: window, pid: None, title: "Guide - Browser".into(), area, of: None };
        self.pointer.send(PointerNews::Moved { x, y, window: Some(window), injected: false, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    pub async fn loads(&self, doc: u32) {
        self.push(EventKind::DocumentLoaded(node(doc))).await;
        self.focus(doc).await;
    }
}

pub fn caret(n: u32) -> EventKind {
    EventKind::PageCaretMoved { node: node(n), offset: 0 }
}
