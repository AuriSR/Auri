//! Moving through tables in a document, cell by cell, with what changed
//! said first. Against the in-memory provider.
use auri_ax::{AxEvent, EventKind, NodeId, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const DOCUMENT: u32 = 20;
const LINK: u32 = 21;
const TABLE: u32 = 30;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
}

fn cell(row: i32, column: i32) -> NodeId {
    node(100 + (row * 10 + column) as u32)
}

/// Prices by city:
///   City    Rent  Food
///   Ankara  900   300
///   Izmir   1100  350
///   Both    2650 (covers Rent and Food)
fn start() -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Browser", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Prices - Browser", &[]);
    let doc = p.add(node(DOCUMENT), Some(&w), Role::Document, "Prices", &[State::Focusable]);
    p.add(node(LINK), Some(&doc), Role::Link, "Top", &[State::Focusable]);
    let table = p.add(node(TABLE), Some(&doc), Role::Table, "Prices by city", &[]);
    let rows = [["City", "Rent", "Food"], ["Ankara", "900", "300"], ["Izmir", "1100", "350"]];
    for (r, row) in rows.iter().enumerate() {
        for (c, text) in row.iter().enumerate() {
            let role = if r == 0 {
                Role::ColumnHeader
            } else if c == 0 {
                Role::RowHeader
            } else {
                Role::Cell
            };
            let id = p.add(cell(r as i32, c as i32), Some(&table), role, text, &[]);
            let row_headers: Vec<&str> = if c > 0 && r > 0 { vec![row[0]] } else { vec![] };
            let column_headers: Vec<&str> = if r > 0 { vec![rows[0][c]] } else { vec![] };
            p.set_cell(&id, &table, r as i32, c as i32, 1, 1, &row_headers, &column_headers);
        }
    }
    let both = p.add(cell(3, 0), Some(&table), Role::RowHeader, "Both", &[]);
    p.set_cell(&both, &table, 3, 0, 1, 1, &[], &["City"]);
    let total = p.add(cell(3, 1), Some(&table), Role::Cell, "2650", &[]);
    p.set_cell(&total, &table, 3, 1, 1, 2, &["Both"], &["Rent"]);
    p.add(node(40), Some(&doc), Role::Paragraph, "After the table.", &[]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(input_rx);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log }
}

impl Harness {
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    /// What the last `count` announcements were.
    fn last_n(&self, count: usize) -> Vec<String> {
        let said = self.said();
        said[said.len().saturating_sub(count)..].to_vec()
    }
}

#[tokio::test(start_paused = true)]
async fn a_long_cell_is_said_whole_and_one_too_long_is_told_so() {
    let h = start();
    let long = "Rent of the flat. ".repeat(200).trim().to_string();
    h.provider.set_content(&cell(1, 1), &long);
    h.provider.set_content(&cell(1, 2), &"word ".repeat(3000));
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    h.command("table.next-column").await;
    assert!(h.last().ends_with(&long), "{} characters", h.last().chars().count());
    h.command("table.next-column").await;
    assert!(h.last().ends_with("word, the rest of this text is too long to be read here"));
}

#[tokio::test(start_paused = true)]
async fn a_table_is_announced_with_its_size() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    // With its first line, as NVDA reads it (readUnit of a line): the reading is in its first cell.
    assert_eq!(h.last(), "Prices by city, table with 4 rows and 3 columns, row 1, column 1, City");
}

#[tokio::test(start_paused = true)]
async fn outside_a_table_the_table_keys_say_so() {
    let h = start();
    h.focus(LINK).await;
    h.command("table.next-row").await;
    assert_eq!(h.last(), "Not in a table cell");
}

#[tokio::test(start_paused = true)]
async fn moving_by_cell_says_what_changed_and_then_the_cell() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    // The table says its first line: the reading is in its first cell.
    assert_eq!(h.last(), "Prices by city, table with 4 rows and 3 columns, row 1, column 1, City");
    h.command("table.next-row").await;
    assert_eq!(h.last(), "row 2, Ankara");
    // Across a row: the column's header and number, not the row again.
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Rent, column 2, 900");
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Food, column 3, 300");
    // Down a column: the row's header and number.
    h.command("table.next-row").await;
    assert_eq!(h.last(), "Izmir, row 3, 350");
    h.command("table.previous-column").await;
    assert_eq!(h.last(), "Rent, column 2, 1100");
    h.command("table.previous-row").await;
    assert_eq!(h.last(), "Ankara, row 2, 900");
}

#[tokio::test(start_paused = true)]
async fn the_edge_of_the_table_is_said_and_the_cell_read_again() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("table.previous-column").await;
    assert_eq!(h.last_n(2), ["Edge of table", "City"]);
    h.command("table.previous-row").await;
    assert_eq!(h.last_n(2), ["Edge of table", "City"]);
    h.command("table.last-column").await;
    assert_eq!(h.last(), "column 3, Food");
    h.command("table.next-column").await;
    assert_eq!(h.last_n(2), ["Edge of table", "Food"]);
    h.command("table.last-row").await;
    assert_eq!(h.last(), "Both, row 4, Rent, column 2, through 3, 2650");
    h.command("table.first-column").await;
    assert_eq!(h.last(), "City, column 1, Both");
    h.command("table.first-row").await;
    assert_eq!(h.last(), "row 1, City");
}

#[tokio::test(start_paused = true)]
async fn a_cell_that_covers_several_columns_keeps_the_column_the_user_was_in() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("table.last-column").await;
    h.command("table.next-row").await;
    h.command("table.next-row").await;
    assert_eq!(h.last(), "Izmir, row 3, 350");
    // Down into the cell that covers Rent and Food …
    h.command("table.next-row").await;
    assert_eq!(h.last(), "Both, row 4, Rent, column 2, through 3, 2650");
    // … and back up: to Food, where the user came from, not to Rent where the wide cell starts.
    h.command("table.previous-row").await;
    assert_eq!(h.last(), "Izmir, row 3, Food, column 3, 350");
}

#[tokio::test(start_paused = true)]
async fn a_whole_row_and_a_whole_column_are_read_without_moving() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Rent, column 2, 900");
    h.command("table.read-row").await;
    assert_eq!(h.last(), "Ankara, 900, 300");
    h.command("table.read-column").await;
    assert_eq!(h.last(), "Rent, 900, 1100, 2650");
    // Still on the same cell.
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Food, column 3, 300");
}

#[tokio::test(start_paused = true)]
async fn a_row_and_a_column_are_read_from_here_on_moving_along_as_in_nvda() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Rent, column 2, 900");
    // The cell the reading is in by its content, each one after it with what changed.
    h.command("table.read-row-from-here").await;
    assert_eq!(h.last_n(2), ["900", "Food, column 3, 300"]);
    // The reading went along: it is on the last cell of the row.
    h.command("table.next-row").await;
    assert_eq!(h.last(), "Izmir, row 3, 350");
    h.command("table.previous-column").await;
    h.command("table.read-column-from-here").await;
    assert_eq!(h.last_n(2), ["1100", "Both, row 4, Rent, column 2, through 3, 2650"]);
    h.command("table.previous-row").await;
    assert_eq!(h.last(), "Izmir, row 3, Rent, column 2, 1100");
    // At the end of a row there is only the cell itself.
    h.command("table.last-column").await;
    h.command("table.read-row-from-here").await;
    assert_eq!(h.last_n(2), ["Food, column 3, 350", "350"]);
}

#[tokio::test(start_paused = true)]
async fn stopping_a_reading_of_a_row_leaves_the_reading_on_the_cell_being_read() {
    let h = start();
    add_wide_table(&h, 60, &[]);
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("nav.table.next").await;
    assert_eq!(h.last(), "Wide, table with 1 row and 60 columns, row 1, column 1, c0");
    h.input.send(UserInput::Command { id: "table.read-row-from-here".into(), repeat: 1, at: Instant::now() }).unwrap();
    // Each cell takes ten milliseconds to say: a few of them are said.
    tokio::time::sleep(Duration::from_millis(45)).await;
    h.command("speech.stop").await;
    // Cells are handed to speech a few ahead of the one being spoken.
    let said = h.said();
    let queued = said.iter().rev().find(|s| s.starts_with("column ")).cloned().unwrap_or_default();
    let queued: i32 = queued.rsplit_once(", c").and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
    assert!((1..10).contains(&queued), "queued up to c{queued}: {said:?}");
    // On from the cell that was being spoken: past the first, and not past what was queued.
    h.command("table.next-column").await;
    let next: i32 = h.last().rsplit_once(", c").and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
    assert!((2..=queued).contains(&next), "went on to c{next} with c{queued} queued");
    assert_eq!(h.last(), format!("column {}, c{next}", next + 1));
}

#[tokio::test(start_paused = true)]
async fn the_keys_for_the_ends_stay_where_the_end_already_is() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    assert_eq!(h.last(), "row 2, Ankara");
    // Already in the first column, and then already in the last.
    h.command("table.first-column").await;
    assert_eq!(h.last(), "Ankara");
    h.command("table.last-column").await;
    assert_eq!(h.last(), "Food, column 3, 300");
    h.command("table.last-column").await;
    assert_eq!(h.last(), "300");
    h.command("table.first-row").await;
    h.command("table.first-row").await;
    assert_eq!(h.last(), "Food");
}

const WIDE: u32 = 200;

fn wide(column: i32) -> NodeId {
    node(1000 + column as u32)
}

/// A second table after the first: one row of cells named c0, c1, … as wide
/// as asked. `spans` are the columns where a cell that covers three begins.
fn add_wide_table(h: &Harness, columns: i32, spans: &[i32]) {
    let table = h.provider.add(node(WIDE), Some(&node(DOCUMENT)), Role::Table, "Wide", &[]);
    let mut column = 0;
    while column < columns {
        let span = if spans.contains(&column) { 3 } else { 1 };
        let id = h.provider.add(wide(column), Some(&table), Role::Cell, &format!("c{column}"), &[]);
        h.provider.set_cell(&id, &table, 0, column, 1, span, &[], &[]);
        column += span;
    }
}

#[tokio::test(start_paused = true)]
async fn a_cell_that_covers_several_places_is_read_once_with_its_row_and_its_column() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("table.last-row").await;
    assert_eq!(h.last(), "row 4, Both");
    h.command("table.read-row").await;
    assert_eq!(h.last(), "Both, 2650");
    h.command("table.last-column").await;
    assert_eq!(h.last(), "Rent, column 2, through 3, 2650");
    h.command("table.read-column").await;
    assert_eq!(h.last(), "Rent, 900, 1100, 2650");
    h.command("table.read-row-from-here").await;
    assert_eq!(h.last(), "2650");
}

/// The words said for the cells c`from` to c`to` read along the row, the
/// first by its content and each after it with its column.
fn read_along(from: i32, to: i32, spans: &[i32]) -> Vec<String> {
    let covered = |c: i32| spans.iter().any(|start| (start + 1..start + 3).contains(&c));
    let mut out = Vec::new();
    for c in (from..to).filter(|c| !covered(*c) && *c != 20) {
        let text = if c == 30 { "blank".to_string() } else { format!("c{c}") };
        if c == from {
            out.push(text);
            continue;
        }
        let place = if spans.contains(&c) { format!("column {}, through {}", c + 1, c + 3) } else { format!("column {}", c + 1) };
        out.push(if c == 30 { place } else { format!("{place}, {text}") });
    }
    out
}

#[tokio::test(start_paused = true)]
async fn a_long_row_is_read_in_order_each_cell_once_and_a_hundred_cells_at_most() {
    let h = start();
    let spans = [10, 13, 50, 97];
    add_wide_table(&h, 130, &spans);
    // One cell went away, one says nothing, and one belongs to a program
    // inside the page that does not answer.
    h.provider.set_gone(&wide(20));
    h.provider.update(&wide(30), |s| s.name = String::new());
    let foreign = NodeId::new(":1.9", "/cell", 0);
    h.provider.add(foreign.clone(), Some(&node(WIDE)), Role::Cell, "never read", &[]);
    h.provider.set_cell(&foreign, &node(WIDE), 0, 130, 1, 1, &[], &[]);
    h.provider.set_unresponsive(":1.9", true);
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("nav.table.next").await;
    assert_eq!(h.last(), "Wide, table with 1 row and 131 columns, row 1, column 1, c0");
    // What is said of the places of the row, a cell that covers three of them once.
    let said = |from: i32, to: i32| -> String {
        let covered = |c: i32| spans.iter().any(|start| (start + 1..start + 3).contains(&c));
        let cells = (from..to).filter(|c| !covered(*c) && *c != 20).map(|c| match c {
            30 | 130 => "blank".to_string(),
            c => format!("c{c}"),
        });
        cells.collect::<Vec<_>>().join(", ")
    };
    // A hundred cells, as many as reading the row along reads (NVDA reads
    // both cell by cell): those of the first 109 places, eight of which
    // are covered by a cell before them and one of which holds none.
    h.command("table.read-row").await;
    assert_eq!(h.last(), said(0, 109));
    assert_eq!(h.last().split(", ").count(), 100);
    // From a cell further on: what the reading passes is said cell by cell,
    // and it ends at the cell of the program that does not answer.
    for _ in 0..45 {
        h.command("table.next-column").await;
    }
    assert_eq!(h.last(), "column 51, through 53, c50");
    let before = h.said().len();
    h.command("table.read-row-from-here").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(h.said()[before..], read_along(50, 130, &spans));
    h.command("table.read-row").await;
    assert_eq!(h.last(), said(0, 109));
    // From the first cell, the same hundred cells are read, and the reading is on the last of them.
    h.command("table.first-column").await;
    let before = h.said().len();
    h.command("table.read-row-from-here").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(h.said()[before..], read_along(0, 109, &spans));
    assert_eq!(h.last(), "column 109, c108");
    // Its column is the one cell.
    h.command("table.read-column").await;
    assert_eq!(h.last(), "c108");
}

#[tokio::test(start_paused = true)]
async fn a_table_whose_application_does_not_answer_is_said_so_and_the_reading_stays() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    assert_eq!(h.last(), "row 2, Ankara");
    h.provider.set_unresponsive(&node(TABLE).app, true);
    for command in ["table.read-row", "table.read-column", "table.next-row", "table.next-column", "table.last-row"] {
        h.command(command).await;
        assert_eq!(h.last(), "The application is not responding", "{command}");
    }
    h.provider.set_unresponsive(&node(TABLE).app, false);
    h.command("table.read-row").await;
    assert_eq!(h.last(), "Ankara, 900, 300");
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Rent, column 2, 900");
}

#[tokio::test(start_paused = true)]
async fn a_move_in_a_table_brings_the_cell_into_view() {
    let h = start();
    h.focus(LINK).await;
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    assert_eq!(h.last(), "row 2, Ankara");
    assert_eq!(h.provider.scrolled().last(), Some(&cell(1, 0)));
    // At an edge nothing is moved to, and nothing is asked to come into view.
    let scrolled = h.provider.scrolled().len();
    h.command("table.previous-column").await;
    assert_eq!(h.last_n(2), ["Edge of table", "Ankara"]);
    assert_eq!(h.provider.scrolled().len(), scrolled);
    // A cell that went away is passed over, and one that says nothing is said as blank.
    h.provider.set_gone(&cell(1, 1));
    h.provider.update(&cell(1, 2), |s| s.name = String::new());
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Food, column 3");
    h.command("table.read-row").await;
    assert_eq!(h.last(), "Ankara, blank");
}
