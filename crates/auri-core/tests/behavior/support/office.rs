//! A spreadsheet and a text document of LibreOffice in the in-memory
//! provider, and a running core to say them: shared by the office tests.
#![allow(dead_code)]
#[allow(unused_imports)]
pub use auri_ax::{AxEvent, EventKind, NodeId, OfficeKind, Role, SheetSelection, State, TextFormat};
pub use auri_core::{Core, CoreConfig, EventQueue, KeyCause, MoveUnit, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
pub use auri_testkit::{node, MockProvider};
use std::sync::Arc;
pub use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub const SHEET_DOCUMENT: u32 = 10;
pub const SHEET: u32 = 11;
pub const TEXT_DOCUMENT: u32 = 20;
pub const HEADING: u32 = 21;
pub const PARAGRAPH: u32 = 22;
pub const LIST_ITEM: u32 = 23;

pub struct Harness {
    pub provider: MockProvider,
    pub queue: Arc<EventQueue>,
    pub input: mpsc::UnboundedSender<UserInput>,
    pub log: SharedLog,
}

pub fn cell(row: i32, column: i32) -> NodeId {
    node(100 + (row * 10 + column) as u32)
}

/// A spreadsheet of LibreOffice:
///   Item   Price  Count
///   Pens   2      10
///   Paper  5 (a comment)  4
///   Total  7 (=SUM(B2:B3))
/// and a text document: a heading, a paragraph, a list item.
pub fn start(cfg: CoreConfig) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "soffice", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "calc.ods — LibreOffice Calc", &[]);
    let doc = p.add(node(SHEET_DOCUMENT), Some(&w), Role::Document, "calc.ods - LibreOffice Spreadsheets", &[]);
    let sheet = p.add(node(SHEET), Some(&doc), Role::Table, "Sheet Sales", &[State::Focusable, State::ManagesDescendants]);
    let rows: [[&str; 3]; 4] = [["Item", "Price", "Count"], ["Pens", "2", "10"], ["Paper", "5", "4"], ["Total", "7", ""]];
    for (r, row) in rows.iter().enumerate() {
        for (c, text) in row.iter().enumerate() {
            let address = format!("{}{}", ["A", "B", "C"][c], r + 1);
            let id = p.add(cell(r as i32, c as i32), Some(&sheet), Role::Cell, &address, &[State::Focusable, State::Editable]);
            p.set_text(&id, text, 0);
            p.set_cell(&id, &sheet, r as i32, c as i32, 1, 1, &[], &[]);
            p.update(&id, |s| {
                s.libreoffice = true;
                s.coordinates = Some(address.clone());
            });
        }
    }
    p.update(&cell(2, 1), |s| s.note = Some("Bought twice".into()));
    p.update(&cell(3, 1), |s| s.formula = Some("SUM(B2".into()));
    let w2 = p.add(node(3), Some(&app), Role::Window, "writer.odt — LibreOffice Writer", &[]);
    let text = p.add(node(TEXT_DOCUMENT), Some(&w2), Role::Document, "writer - LibreOffice Document", &[]);
    let heading = p.add(node(HEADING), Some(&text), Role::Heading, "", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_text(&heading, "Project notes", 0);
    p.update(&heading, |s| s.level = Some(1));
    let paragraph = p.add(node(PARAGRAPH), Some(&text), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_text(&paragraph, "Bold words here.", 0);
    let item = p.add(node(LIST_ITEM), Some(&text), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_text(&item, "• Apples", 2);
    for n in [1, 2, 3, SHEET_DOCUMENT, SHEET, TEXT_DOCUMENT, HEADING, PARAGRAPH, LIST_ITEM] {
        p.update(&node(n), |s| s.libreoffice = true);
    }
    p.update(&doc, |s| {
        s.office_kind = Some(OfficeKind::Spreadsheet);
        s.office_document = true;
    });
    p.update(&text, |s| {
        s.office_kind = Some(OfficeKind::Text);
        s.office_document = true;
    });
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..cfg }).with_input(input_rx);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log }
}

impl Harness {
    pub async fn event(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    pub async fn focus(&self, n: NodeId) {
        self.provider.set_focus(&n);
        self.event(EventKind::FocusGained(n)).await;
    }
    /// The sheet has the focus, and names `to` as its current cell.
    pub async fn cell(&self, to: NodeId) {
        self.event(EventKind::ActiveDescendantChanged { node: node(SHEET), child: to }).await;
    }
    pub fn key(&self, cause: KeyCause) {
        self.input.send(UserInput::Key { cause, at: Instant::now() }).unwrap();
    }
    pub async fn command(&self, id: &str, repeat: u8) {
        self.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    pub fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    pub fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
}
