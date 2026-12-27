//! NVDA's line indentation reporting beyond a text field: the paragraphs
//! of a LibreOffice text document (one document, one indentation said
//! last; a cell edited and a paragraph of a presentation have their own),
//! a terminal's lines, and the Auri Cursor (with the caret in the text
//! that has focus, its own elsewhere). Against the in-memory provider,
//! with paused time.
use auri_ax::{AxEvent, EventKind, NodeId, OfficeKind, Role, State, TextFormat};
use auri_control::{FormattingSettings, LineIndentation};
use auri_core::{Core, CoreConfig, EventQueue, KeyCause, MoveUnit, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

use crate::support::review;

const DOCUMENT: u32 = 20;
const ONE: u32 = 21;
const TWO: u32 = 22;
const THREE: u32 = 23;
const LINES: u32 = 24;
const BOLD: u32 = 31;
const TERMINAL: u32 = 40;
const TEXT: u32 = 50;
const TABLE: u32 = 60;
const PEARS: u32 = 63;
const APPLES: u32 = 64;
const SHEET: u32 = 70;
const EDIT: u32 = 72;
const FIRST: u32 = 81;
const SECOND: u32 = 82;
/// The text of NVDA's own test of line indentation.
const NVDA_TEXT: &str = "\ndef foo\n\thello\n\n\tworld\n\ndef bar\n";

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
}

fn speech() -> FormattingSettings {
    FormattingSettings { line_indentation: LineIndentation::Speech, ..Default::default() }
}

fn start(build: impl FnOnce(&MockProvider), formatting: FormattingSettings) -> Harness {
    let p = MockProvider::new();
    build(&p);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let cfg = CoreConfig { announce_lifecycle: false, formatting, ..Default::default() };
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg).with_input(input_rx).with_sounds(|_| true);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log }
}

impl Harness {
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    async fn focus(&self, n: u32) -> String {
        let before = self.said().len();
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
        self.said()[before..].join(" | ")
    }
    fn key(&self, unit: MoveUnit) {
        self.input.send(UserInput::Key { cause: KeyCause::Move { unit, select: false }, at: Instant::now() }).unwrap();
        self.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
    }
    /// A key of `unit` moved the caret of `n` to `to`, its text being `text`; what was said.
    async fn caret(&self, n: u32, unit: MoveUnit, text: &str, to: i32) -> String {
        self.key(unit);
        self.provider.set_text(&node(n), text, to);
        let before = self.said().len();
        self.queue.push(AxEvent::now(EventKind::TextInserted { node: node(n), start: 0, length: 1, inserted: None }));
        self.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(n), offset: to }));
        self.settle().await;
        self.said()[before..].join(" | ")
    }
    async fn command(&self, id: &str) -> String {
        let before = self.said().len();
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        self.settle().await;
        self.said()[before..].join(" | ")
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
}

/// A text document of LibreOffice: paragraphs "\tOne", "\tTwo", "Three",
/// one of two lines, and a tool bar button outside the document.
fn writer(p: &MockProvider) {
    let app = p.add(node(1), None, Role::Application, "soffice", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "writer.odt — LibreOffice Writer", &[]);
    let doc = p.add(node(DOCUMENT), Some(&w), Role::Document, "writer - LibreOffice Document", &[]);
    let mut all: Vec<NodeId> = vec![app, w.clone(), doc.clone()];
    for (n, text) in [(ONE, "\tOne"), (TWO, "\tTwo"), (THREE, "Three"), (LINES, "first\n    second")] {
        let paragraph = p.add(node(n), Some(&doc), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
        p.set_text(&paragraph, text, 0);
        all.push(paragraph);
    }
    let bar = p.add(node(30), Some(&w), Role::ToolBar, "Formatting", &[]);
    all.extend([bar.clone(), p.add(node(BOLD), Some(&bar), Role::Button, "Bold", &[State::Focusable])]);
    for n in &all {
        p.update(n, |s| s.libreoffice = true);
    }
    p.update(&doc, |s| {
        s.office_kind = Some(OfficeKind::Text);
        s.office_document = true;
    });
}

/// A text document of LibreOffice with a table of one row between "\tOne"
/// and "Three": its cells hold "\tPears" and "Apples".
fn writer_table(p: &MockProvider) {
    let app = p.add(node(1), None, Role::Application, "soffice", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "writer.odt — LibreOffice Writer", &[]);
    let doc = p.add(node(DOCUMENT), Some(&w), Role::Document, "writer - LibreOffice Document", &[]);
    let table = p.add(node(TABLE), Some(&doc), Role::Table, "Table1", &[]);
    let mut all: Vec<NodeId> = vec![app, w, doc.clone(), table.clone()];
    let paragraph = |n: u32, parent: &NodeId, text: &str| {
        let id = p.add(node(n), Some(parent), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
        p.set_text(&id, text, 0);
        id
    };
    all.push(paragraph(ONE, &doc, "\tOne"));
    for (column, (cell, n, text)) in [(61, PEARS, "\tPears"), (62, APPLES, "Apples")].into_iter().enumerate() {
        let cell = p.add(node(cell), Some(&table), Role::Cell, "", &[]);
        p.set_cell(&cell, &table, 0, column as i32, 1, 1, &[], &[]);
        all.extend([paragraph(n, &cell, text), cell]);
    }
    all.push(paragraph(THREE, &doc, "Three"));
    for n in &all {
        p.update(n, |s| s.libreoffice = true);
    }
    p.update(&doc, |s| {
        s.office_kind = Some(OfficeKind::Text);
        s.office_document = true;
    });
}

/// A spreadsheet of LibreOffice with the line a cell is edited in (one
/// object for every cell, as LibreOffice may give), and a presentation
/// with a shape of two paragraphs.
fn calc_and_impress(p: &MockProvider) {
    let app = p.add(node(1), None, Role::Application, "soffice", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "calc.ods — LibreOffice Calc", &[]);
    let calc = p.add(node(DOCUMENT), Some(&w), Role::Document, "calc.ods - LibreOffice Spreadsheets", &[]);
    let sheet = p.add(node(SHEET), Some(&calc), Role::Table, "Sheet1", &[State::Focusable, State::ManagesDescendants]);
    let panel = p.add(node(71), Some(&calc), Role::Panel, "Cell A1", &[State::Focusable]);
    let edit = p.add(node(EDIT), Some(&panel), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
    let w2 = p.add(node(3), Some(&app), Role::Window, "slides.odp — LibreOffice Impress", &[]);
    let impress = p.add(node(TABLE), Some(&w2), Role::Document, "slides - LibreOffice Document", &[]);
    let shape = p.add(node(80), Some(&impress), Role::Panel, "Title 1", &[State::Focusable]);
    let mut all = vec![app, w, calc.clone(), sheet, panel, edit, w2, impress.clone(), shape.clone()];
    for (n, text) in [(FIRST, "\tA"), (SECOND, "B")] {
        let paragraph = p.add(node(n), Some(&shape), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
        p.set_text(&paragraph, text, 0);
        all.push(paragraph);
    }
    for n in &all {
        p.update(n, |s| s.libreoffice = true);
    }
    for (document, kind) in [(calc, OfficeKind::Spreadsheet), (impress, OfficeKind::Presentation)] {
        p.update(&document, |s| {
            s.office_kind = Some(kind);
            s.office_document = true;
        });
    }
}

/// Down (or another key) into the paragraph `n`: LibreOffice moves the focus there.
async fn hop(h: &Harness, unit: MoveUnit, n: u32) -> String {
    h.key(unit);
    h.focus(n).await
}

#[tokio::test(start_paused = true)]
async fn the_paragraphs_of_a_document_keep_one_indentation_said_last() {
    let h = start(writer, speech());
    assert!(h.focus(ONE).await.ends_with("tab  One"), "{:?}", h.said());
    assert_eq!(hop(&h, MoveUnit::Line, TWO).await, "Two", "the same indentation, in another paragraph of the document");
    assert_eq!(hop(&h, MoveUnit::Line, THREE).await, "no indent  Three");
    assert_eq!(hop(&h, MoveUnit::Line, TWO).await, "tab  Two");
    // Out of the document and back: it is still the document's.
    h.focus(BOLD).await;
    let back = h.focus(TWO).await;
    assert!(back.ends_with("Two") && !back.contains("tab"), "{back}");
    // By character into another paragraph: its character, nothing of its line.
    assert_eq!(hop(&h, MoveUnit::Character, THREE).await, "T");
    assert_eq!(hop(&h, MoveUnit::Line, LINES).await, "no indent  first");
    // Down inside a paragraph of two lines.
    assert_eq!(h.caret(LINES, MoveUnit::Line, "first\n    second", 6).await, "4 space  second");
    assert_eq!(h.command("read.line").await, "second");
    // Auri+F: the indentation first, a pause, then the formatting.
    h.provider.set_text_format(&node(LINES), 0, 20, TextFormat { font: Some("Liberation Serif".into()), ..Default::default() });
    assert_eq!(h.command("read.formatting").await, "4 space  Liberation Serif");
}

#[tokio::test(start_paused = true)]
async fn a_cell_come_to_by_the_table_keys_is_not_read_as_a_line() {
    let h = start(writer_table, speech());
    assert!(h.focus(ONE).await.ends_with("tab  One"), "{:?}", h.said());
    let pears = hop(&h, MoveUnit::Line, PEARS).await;
    assert!(pears.ends_with("Pears") && !pears.contains("tab  ") && !pears.contains("indent"), "{pears}");
    // Control+Alt+Right: Auri puts the caret in the next cell, and
    // LibreOffice moves the focus to it. NVDA says the cell's text with no
    // indentation, and keeps what the line keys said.
    h.provider.set_text(&node(APPLES), "Apples", 2);
    assert_eq!(h.command("table.next-column").await, "");
    assert_eq!(h.provider.caret(&node(APPLES)), Some(0));
    let apples = h.focus(APPLES).await;
    assert!(apples.ends_with("Apples") && !apples.contains("indent"), "{apples}");
    let three = hop(&h, MoveUnit::Line, THREE).await;
    assert!(three.ends_with("no indent  Three"), "{three}");
}

#[tokio::test(start_paused = true)]
async fn a_cell_edited_and_a_paragraph_of_a_presentation_are_texts_of_their_own() {
    let h = start(calc_and_impress, speech());
    h.focus(SHEET).await;
    // F2 on A1: the line it is edited in has focus.
    h.provider.set_text(&node(EDIT), "  x", 3);
    assert!(h.focus(EDIT).await.ends_with("2 space  x"), "{:?}", h.said());
    // Back on the sheet, then F2 on B1: a new edit, from none.
    h.focus(SHEET).await;
    h.provider.set_text(&node(EDIT), "y\n  z", 0);
    let b1 = h.focus(EDIT).await;
    assert!(b1.ends_with('y') && !b1.contains("indent"), "{b1}");
    assert_eq!(h.caret(EDIT, MoveUnit::Line, "y\n  z", 2).await, "2 space  z");
    assert_eq!(h.caret(EDIT, MoveUnit::Line, "y\n  z", 0).await, "no indent  y");
    // A paragraph of a shape is an object of its own, new at each focus.
    assert!(h.focus(FIRST).await.ends_with("tab  A"), "{:?}", h.said());
    let second = hop(&h, MoveUnit::Line, SECOND).await;
    assert!(second.ends_with('B') && !second.contains("indent"), "{second}");
    assert!(hop(&h, MoveUnit::Line, FIRST).await.ends_with("tab  A"));
}

#[tokio::test(start_paused = true)]
async fn read_with_the_formatting_after_the_cursor_the_indentation_comes_before_the_text() {
    let h = start(writer, FormattingSettings { after_cursor: true, ..speech() });
    h.focus(LINES).await;
    assert_eq!(h.caret(LINES, MoveUnit::Line, "first\n    second", 6).await, "4 space  second");
    assert_eq!(h.caret(LINES, MoveUnit::Line, "first\n    second", 0).await, "no indent  first");
}

fn terminal(p: &MockProvider) {
    let app = p.add(node(1), None, Role::Application, "Terminal", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Terminal", &[]);
    p.add(node(TERMINAL), Some(&w), Role::Terminal, "Terminal", &[State::Focusable, State::MultiLine]);
    p.set_text(&node(TERMINAL), TERMINAL_TEXT, 20);
}

const TERMINAL_TEXT: &str = "    four\n\ttab\nend\n$ ";

#[tokio::test(start_paused = true)]
async fn a_terminals_lines_say_their_indentation_where_it_changes() {
    let h = start(terminal, speech());
    assert!(h.focus(TERMINAL).await.ends_with("$"), "{:?}", h.said());
    let up = |to: i32| h.caret(TERMINAL, MoveUnit::Line, TERMINAL_TEXT, to);
    assert_eq!(up(14).await, "end");
    assert_eq!(up(9).await, "tab  tab");
    assert_eq!(up(0).await, "4 space  four");
    assert_eq!(up(9).await, "tab  tab");
    assert_eq!(h.command("read.line").await, "tab", "the line read again: not said again");
}

/// A window with a text that has focus, its lines laid out: NVDA's text.
fn editor(p: &MockProvider) {
    let app = p.add(node(1), None, Role::Application, "Editor", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Editor", &[]);
    p.set_rect(&w, 0, 0, 400, 300);
    let text = p.add(node(TEXT), Some(&w), Role::Text, "", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_rect(&text, 10, 10, 300, 200);
    p.set_text(&text, NVDA_TEXT, 0);
    p.lay_out_text(&text, 20, 8);
}

#[tokio::test(start_paused = true)]
async fn nvdas_own_test_by_the_auri_cursor_in_the_text_with_focus() {
    let h = review::start_with(editor, TEXT, CoreConfig { formatting: speech(), ..Default::default() }).await;
    let mut lines = Vec::new();
    for _ in 0..6 {
        lines.push(h.run("next-line").await);
    }
    assert_eq!(lines, ["def foo", "tab  hello", "no indent  blank", "tab  world", "no indent  blank", "def bar"]);
    assert_eq!(h.run("current-line").await, "def bar");
}

#[tokio::test(start_paused = true)]
async fn the_auri_cursor_shares_what_the_caret_said_in_its_text_and_has_its_own_elsewhere() {
    let h = review::start_with(editor, TEXT, CoreConfig { formatting: speech(), ..Default::default() }).await;
    h.input.send(UserInput::Key { cause: KeyCause::Move { unit: MoveUnit::Line, select: false }, at: Instant::now() }).unwrap();
    h.provider.set_text(&node(TEXT), NVDA_TEXT, 9);
    h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(TEXT), offset: 9 }));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("tab  hello"));
    // The Auri Cursor follows the caret, in the same text: said already.
    assert_eq!(h.run("current-line").await, "hello");
    assert_eq!(h.run("next-line").await, "no indent  blank");
    // Screen review reads the window: its own, from none. The switch says
    // its line with no indentation (NVDA reads it by no unit).
    let switched = h.run("next-mode").await;
    assert!(switched.starts_with("Screen review") && !switched.contains("tab,") && !switched.contains("indent"), "{switched}");
    let lines = h.lines().await;
    assert!(lines.iter().any(|l| l == "tab  hello") && lines.iter().any(|l| l == "no indent  blank"), "{lines:?}");
    // The caret's is as the Auri Cursor in its text left it.
    h.input.send(UserInput::Command { id: "read.line".into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("tab  hello"));
}
