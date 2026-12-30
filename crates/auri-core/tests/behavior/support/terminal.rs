//! A terminal in focus as a real one is seen: its text and caret through the
//! platform, the colours of its cells and the program in front through the
//! host; with paused time.
#![allow(dead_code)]
#![allow(unused_imports)]
pub use auri_ax::{AxEvent, EventKind, Rect, Role, State};
pub use auri_control::ProgressOutput;
pub use auri_core::{
    Cells, CellsAsk, Core, CoreConfig, EventQueue, Host, KeyCause, MoveUnit, PowerStatus, ScreenArea, SharedLog, TerminalAsk, TerminalFront,
    UserInput,
};
pub use auri_speech::recording::RecordingBackend;
pub use auri_terminal::{Color, Emulator, Frame, Front, Ground, Style};
pub use auri_testkit::{node, MockProvider};
pub use futures_util::future::BoxFuture;
pub use std::sync::{Arc, Mutex};
pub use std::time::{Duration, Instant};
pub use tokio::sync::mpsc;

pub const TERMINAL: u32 = 10;
/// The size of a cell of the terminal on the screen.
pub const CELL: (i32, i32) = (10, 20);

/// What the system knows of the terminal.
#[derive(Default)]
pub struct Shown {
    pub front: TerminalFront,
    pub cells: Cells,
    pub asked: Vec<CellsAsk>,
}

pub struct Computer(pub Arc<Mutex<Shown>>);

impl Host for Computer {
    fn power(&self) -> BoxFuture<'static, Option<PowerStatus>> {
        Box::pin(async { None })
    }
    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
        Box::pin(async { Ok(None) })
    }
    fn terminal_front(&self, _: TerminalAsk) -> BoxFuture<'static, Option<TerminalFront>> {
        let front = self.0.lock().unwrap().front.clone();
        Box::pin(async { Some(front) })
    }
    fn terminal_cells(&self, ask: CellsAsk) -> BoxFuture<'static, Option<Cells>> {
        let mut shown = self.0.lock().unwrap();
        shown.asked.push(ask);
        let cells = shown.cells.clone();
        Box::pin(async { Some(cells) })
    }
}

pub struct Harness {
    pub provider: MockProvider,
    pub queue: Arc<EventQueue>,
    pub shown: Arc<Mutex<Shown>>,
    pub emulator: Emulator,
    pub input: mpsc::UnboundedSender<UserInput>,
    pub log: SharedLog,
}

pub fn shell() -> Front {
    Front { name: "bash".into(), shell: true, raw: true, echo: false }
}

/// A program that takes single keys.
pub fn program(name: &str) -> Front {
    Front { name: name.into(), shell: false, raw: true, echo: false }
}

/// The colour a cell of this style stands on.
pub fn ground(style: Style) -> [u8; 3] {
    match style.ground() {
        Ground::Exchanged => [229, 229, 229],
        Ground::Of(Color::Default) => [0, 0, 0],
        Ground::Of(Color::Rgb(r, g, b)) => [r, g, b],
        Ground::Of(Color::Indexed(n)) => [n, 100, 200],
    }
}

/// A terminal in focus, `columns` by `rows`, whose shell is at its prompt.
pub async fn start(columns: usize, rows: usize) -> Harness {
    start_with(columns, rows, CoreConfig { announce_lifecycle: false, ..Default::default() }).await
}

pub async fn start_with(columns: usize, rows: usize, cfg: CoreConfig) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Terminal", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Terminal", &[]);
    p.add(node(TERMINAL), Some(&w), Role::Terminal, "Terminal", &[State::Focusable, State::MultiLine]);
    p.add(node(20), Some(&w), Role::Button, "Other", &[State::Focusable]);
    p.set_rect(&node(TERMINAL), 0, 0, CELL.0 * columns as i32, CELL.1 * rows as i32);
    p.lay_out_text(&node(TERMINAL), CELL.1, CELL.0);
    p.set_screen_offset(100, 50);
    p.set_text(&node(TERMINAL), "$ ", 2);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let (_news, told) = mpsc::unbounded_channel();
    let shown = Arc::new(Mutex::new(Shown::default()));
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg)
        .with_input(keys)
        .with_sounds(|_| true)
        .with_host(Arc::new(Computer(shown.clone())), told);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    let mut h = Harness { provider: p, queue, shown, emulator: Emulator::new(columns, rows), input, log };
    h.draws(b"files\r\n$ ", shell()).await;
    h.focus(TERMINAL).await;
    h
}

impl Harness {
    pub async fn focus(&self, on: u32) {
        self.provider.set_focus(&node(on));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(on))));
        tokio::time::sleep(Duration::from_millis(600)).await;
    }

    /// The program in front writes `bytes`, and the terminal shows and reports it.
    pub async fn draws(&mut self, bytes: &[u8], front: Front) {
        self.shown.lock().unwrap().front.front = front;
        self.shows_now(bytes);
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    /// The same, of the program that is in front already, and nothing is waited for.
    pub fn shows_now(&mut self, bytes: &[u8]) {
        self.emulator.write(bytes);
        let frame = Frame::of(self.emulator.screen());
        let columns = usize::from(frame.columns);
        {
            let mut shown = self.shown.lock().unwrap();
            (shown.front.columns, shown.front.rows) = (frame.columns, frame.lines.len() as u16);
            shown.cells.grounds = frame.lines.iter().flat_map(|line| (0..columns).map(|c| ground(line.style(c)))).collect();
            shown.cells.cursor = frame.cursor_visible.then_some(frame.cursor.1);
        }
        self.provider.set_text(&node(TERMINAL), &frame.text(), frame.caret() as i32);
        self.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(TERMINAL), offset: frame.caret() as i32 }));
    }

    pub fn key(&self, cause: KeyCause) {
        self.input.send(UserInput::Key { cause, at: Instant::now() }).unwrap();
    }

    /// Runs a command, pressed `times` in a row by now; what was said of it.
    pub async fn command(&self, id: &str, times: u8) -> String {
        let before = self.said().len();
        self.input.send(UserInput::Command { id: id.into(), repeat: times, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(400)).await;
        self.said()[before..].join(" | ")
    }

    /// What is said, and a tone as "beep".
    pub fn heard(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        let one = |l: &str| Some(if l.starts_with("cue  ") { "beep".to_string() } else { l.strip_prefix("say  ")?.trim_matches('"').to_string() });
        t.lines().filter_map(one).collect()
    }

    pub fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
}
