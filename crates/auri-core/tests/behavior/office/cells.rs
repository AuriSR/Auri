//! Cells of tables in the documents of LibreOffice: come to by Tab or by the
//! table keys, all of the cell is said, however many lines and paragraphs it
//! has, as NVDA and Orca say it. Against the in-memory provider.
use crate::support::office;
use office::*;

const TABLE: u32 = 200;
const LIMIT: usize = 5000;

fn at(row: u32, column: u32) -> NodeId {
    node(TABLE + 1 + row * 3 + column)
}

/// The paragraph `n` of a cell.
fn paragraph(row: u32, column: u32, n: u32) -> NodeId {
    node(TABLE + 100 + (row * 3 + column) * 10 + n)
}

/// A paragraph of more than one line: the unit of a line is the text between line breaks.
const LONG: &str = "First line of the long cell,\nsecond line of it,\nand the third.";

/// A table of two rows and three columns in the text document:
///   Name   LONG              Paris / three paragraphs
///   Bob    (nothing)         Rome
fn with_table(cfg: CoreConfig) -> Harness {
    let h = start(cfg);
    let p = &h.provider;
    let table = p.add(node(TABLE), Some(&node(TEXT_DOCUMENT)), Role::Table, "", &[]);
    p.update(&table, |s| s.libreoffice = true);
    let cells: [[&[&str]; 3]; 2] = [[&["Name"], &[LONG], &["Paris.", "", "Second one", "Third."]], [&["Bob"], &[""], &["Rome"]]];
    for (row, cells) in cells.iter().enumerate() {
        for (column, paragraphs) in cells.iter().enumerate() {
            let (row, column) = (row as u32, column as u32);
            let cell = p.add(at(row, column), Some(&table), Role::Cell, "", &[]);
            p.set_cell(&cell, &table, row as i32, column as i32, 1, 1, &[], &[]);
            p.update(&cell, |s| s.libreoffice = true);
            for (n, text) in paragraphs.iter().enumerate() {
                let states = [State::Focusable, State::Editable, State::MultiLine];
                let made = p.add(paragraph(row, column, n as u32), Some(&cell), Role::Paragraph, "", &states);
                p.set_text(&made, text, 0);
                p.update(&made, |s| s.libreoffice = true);
            }
        }
    }
    h
}

const LINE: KeyCause = KeyCause::Move { unit: MoveUnit::Line, select: false };

#[tokio::test(start_paused = true)]
async fn tab_to_a_cell_says_all_of_it() {
    let h = with_table(CoreConfig::default());
    h.focus(paragraph(0, 0, 0)).await;
    h.key(KeyCause::Focus);
    h.focus(paragraph(0, 1, 0)).await;
    assert_eq!(h.last(), "column 2, First line of the long cell, second line of it, and the third.");
    // Every paragraph, the empty ones passed over.
    h.key(KeyCause::Focus);
    h.focus(paragraph(0, 2, 0)).await;
    assert_eq!(h.last(), "column 3, Paris. Second one, Third.");
    // Back again.
    h.key(KeyCause::Focus);
    h.focus(paragraph(0, 1, 0)).await;
    assert_eq!(h.last(), "column 2, First line of the long cell, second line of it, and the third.");
    // An empty cell is blank.
    h.key(KeyCause::Focus);
    h.focus(paragraph(1, 1, 0)).await;
    assert_eq!(h.last(), "row 2, blank");
}

#[tokio::test(start_paused = true)]
async fn the_table_keys_say_all_of_the_cell() {
    let h = with_table(CoreConfig::default());
    h.focus(paragraph(0, 0, 0)).await;
    h.command("table.next-column", 1).await;
    // LibreOffice moves the focus to where the caret was put.
    h.focus(paragraph(0, 1, 0)).await;
    assert_eq!(h.last(), "column 2, First line of the long cell, second line of it, and the third.");
}

#[tokio::test(start_paused = true)]
async fn the_arrows_still_say_a_line_or_a_character() {
    let h = with_table(CoreConfig::default());
    h.focus(paragraph(0, 0, 0)).await;
    h.key(LINE);
    h.focus(paragraph(0, 1, 0)).await;
    assert_eq!(h.last(), "column 2, First line of the long cell,");
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.focus(paragraph(0, 2, 0)).await;
    assert_eq!(h.last(), "column 3, P");
    // From one paragraph of a cell to the next of it.
    h.key(LINE);
    h.focus(paragraph(0, 2, 2)).await;
    assert_eq!(h.last(), "Second one");
}

#[tokio::test(start_paused = true)]
async fn a_cell_longer_than_is_said_is_told_to_be_cut_off() {
    let h = with_table(CoreConfig::default());
    h.focus(paragraph(0, 0, 0)).await;
    h.provider.set_text(&paragraph(0, 1, 0), &"word ".repeat(LIMIT), 0);
    h.key(KeyCause::Focus);
    h.focus(paragraph(0, 1, 0)).await;
    let said = h.last();
    assert!(said.ends_with("word, the rest of this text is too long to be read here"), "{}", &said[said.len().saturating_sub(90)..]);
    assert!((LIMIT - 10..LIMIT + 100).contains(&said.chars().count()), "{}", said.chars().count());
}

#[tokio::test(start_paused = true)]
async fn what_is_left_out_of_a_long_cell_is_told_whatever_its_spaces() {
    let h = with_table(CoreConfig::default());
    h.focus(paragraph(0, 0, 0)).await;
    // White space is said as one space: what was read of it is shorter than what may be said.
    h.provider.set_text(&paragraph(0, 1, 0), &"word    ".repeat(LIMIT / 5), 0);
    h.key(KeyCause::Focus);
    h.focus(paragraph(0, 1, 0)).await;
    assert!(h.last().ends_with("word, the rest of this text is too long to be read here"));
}

#[tokio::test(start_paused = true)]
async fn a_table_key_the_program_did_not_follow_leaves_the_arrows_as_they_are() {
    let h = with_table(CoreConfig::default());
    h.focus(paragraph(0, 0, 0)).await;
    h.command("table.next-column", 1).await;
    // No focus came. Later the user goes there by line.
    tokio::time::sleep(Duration::from_secs(5)).await;
    h.key(LINE);
    h.focus(paragraph(0, 1, 0)).await;
    assert_eq!(h.last(), "column 2, First line of the long cell,");
}

#[tokio::test(start_paused = true)]
async fn a_cell_of_a_sheet_is_said_whole() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(1, 1)).await;
    let long = "seven77 ".repeat(400).trim().to_string();
    h.provider.set_text(&cell(1, 2), &long, 0);
    h.cell(cell(1, 2)).await;
    assert!(h.last().contains(&long), "{} characters", h.last().chars().count());
    // Longer than is said at once: told so.
    h.provider.set_text(&cell(2, 2), &"word ".repeat(LIMIT), 0);
    h.cell(cell(2, 2)).await;
    assert!(h.last().contains("word, the rest of this text is too long to be read here"));
}

/// The caret stands at the start of `paragraph`: Auri put it there.
async fn came_to(h: &Harness, paragraph: &NodeId) -> bool {
    use auri_ax::Provider;
    h.provider.text_state(paragraph).await.is_ok_and(|t| t.caret == 0)
}

#[tokio::test(start_paused = true)]
async fn the_table_keys_go_to_a_cell_whatever_kind_of_paragraph_it_holds() {
    let h = with_table(CoreConfig::default());
    h.provider.update(&paragraph(0, 1, 0), |s| s.role = Some(Role::Heading));
    h.provider.set_text(&paragraph(0, 1, 0), "Chapter", 3);
    h.focus(paragraph(0, 0, 0)).await;
    h.command("table.next-column", 1).await;
    assert!(came_to(&h, &paragraph(0, 1, 0)).await);
    assert!(!h.said().contains(&"Edge of table".to_string()), "{:?}", h.said());
    h.provider.update(&paragraph(1, 0, 0), |s| s.role = Some(Role::Heading));
    h.provider.set_text(&paragraph(1, 0, 0), "Part", 3);
    h.focus(paragraph(0, 0, 0)).await;
    h.command("table.next-row", 1).await;
    assert!(came_to(&h, &paragraph(1, 0, 0)).await);
    // Beyond the last row is the edge.
    h.focus(paragraph(1, 0, 0)).await;
    h.command("table.next-row", 1).await;
    assert_eq!(h.last(), "Edge of table");
}

#[tokio::test(start_paused = true)]
async fn a_cell_the_caret_cannot_be_put_in_is_not_called_the_edge() {
    let h = with_table(CoreConfig::default());
    let bare = h.provider.add(at(0, 3), Some(&node(TABLE)), Role::Cell, "", &[]);
    h.provider.set_cell(&bare, &node(TABLE), 0, 3, 1, 1, &[], &[]);
    h.focus(paragraph(0, 2, 0)).await;
    let before = h.said().len();
    h.command("table.next-column", 1).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_table_in_another_document_is_not_said_to_be_left() {
    let h = with_table(CoreConfig::default());
    let document = h.provider.add(node(900), None, Role::Document, "Slides", &[]);
    let line = h.provider.add(node(901), Some(&document), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
    h.provider.set_text(&line, "A title", 0);
    for n in [&document, &line] {
        h.provider.update(n, |s| (s.libreoffice, s.office_kind, s.office_document) = (true, Some(OfficeKind::Text), n == &document));
    }
    h.focus(paragraph(0, 0, 0)).await;
    h.focus(line).await;
    assert_eq!(h.last(), "Slides, document. A title");
}

/// The paragraph of row `row` of the part `part` of a table over three pages.
fn on_page(part: u32, row: u32) -> NodeId {
    node(1000 + part * 100 + row * 10 + 1)
}

/// A table that goes over three pages, which LibreOffice makes three tables
/// of. The heading row, which each page repeats, is a row of each; the
/// rows after it are 2 and 3, 4 and 5, 6 and 7 of the whole table.
fn over_three_pages() -> Harness {
    let h = start(CoreConfig::default());
    let p = &h.provider;
    let mut flow = Vec::new();
    for part in 0..3 {
        let table = p.add(node(1000 + part * 100), Some(&node(TEXT_DOCUMENT)), Role::Table, &format!("Prices-{}", part + 4), &[]);
        p.update(&table, |s| s.libreoffice = true);
        for row in 0..3 {
            let cell = p.add(node(1000 + part * 100 + row * 10 + 2), Some(&table), Role::Cell, "", &[]);
            let number = if row == 0 { 1 } else { part * 2 + row + 1 };
            p.set_cell(&cell, &table, row as i32, 0, 1, 1, &[], &[]);
            p.set_shown_place(&cell, Some(number as i32), None);
            p.update(&cell, |s| s.libreoffice = true);
            let made = p.add(on_page(part, row), Some(&cell), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
            p.set_text(&made, if row == 0 { "Price".to_string() } else { format!("{number}0 lira") }.as_str(), 3);
            p.update(&made, |s| s.libreoffice = true);
            flow.push(made);
        }
    }
    p.set_flow(flow);
    h
}

#[tokio::test(start_paused = true)]
async fn the_table_keys_go_on_where_the_table_goes_on_at_the_next_page() {
    let h = over_three_pages();
    h.focus(on_page(0, 2)).await;
    assert!(h.last().contains("table, with 3 rows and 1 column, row 3"), "{}", h.last());
    // Past the heading row the page repeats, and the table is not said again.
    h.command("table.next-row", 1).await;
    assert!(came_to(&h, &on_page(1, 1)).await);
    h.focus(on_page(1, 1)).await;
    assert_eq!(h.last(), "row 4, 40 lira");
    // And back, past the same row.
    h.command("table.previous-row", 1).await;
    assert!(came_to(&h, &on_page(0, 2)).await);
    h.focus(on_page(0, 2)).await;
    assert_eq!(h.last(), "row 3, 30 lira");
}

#[tokio::test(start_paused = true)]
async fn the_first_and_the_last_row_are_those_of_the_whole_table() {
    let h = over_three_pages();
    h.focus(on_page(1, 1)).await;
    h.command("table.last-row", 1).await;
    assert!(came_to(&h, &on_page(2, 2)).await);
    h.focus(on_page(2, 2)).await;
    assert_eq!(h.last(), "row 7, 70 lira");
    h.command("table.next-row", 1).await;
    assert_eq!(h.last(), "Edge of table");
    h.command("table.first-row", 1).await;
    assert!(came_to(&h, &on_page(0, 0)).await);
    h.focus(on_page(0, 0)).await;
    assert_eq!(h.last(), "row 1, Price");
}

#[tokio::test(start_paused = true)]
async fn the_arrows_too_go_on_in_the_same_table_at_the_next_page() {
    let h = over_three_pages();
    h.focus(on_page(0, 2)).await;
    h.key(LINE);
    h.focus(on_page(1, 1)).await;
    assert_eq!(h.last(), "row 4, 40 lira");
    // Another table is entered, and said with its size.
    h.provider.update(&node(1200), |s| s.name = "Names-6".into());
    h.key(LINE);
    h.focus(on_page(2, 1)).await;
    assert_eq!(h.last(), "table, with 3 rows and 1 column, row 6, column 1, 60 lira");
}

#[tokio::test(start_paused = true)]
async fn another_table_right_after_is_not_the_same_going_on() {
    let h = over_three_pages();
    h.provider.update(&node(1100), |s| s.name = "Names-5".into());
    h.focus(on_page(0, 2)).await;
    h.command("table.next-row", 1).await;
    assert_eq!(h.last(), "Edge of table");
}

#[tokio::test(start_paused = true)]
async fn a_row_and_a_column_are_read_by_what_the_cells_hold() {
    let h = with_table(CoreConfig::default());
    // LibreOffice names a cell by its address.
    for (row, column, name) in [(0, 0, "A1"), (0, 1, "B1"), (0, 2, "C1"), (1, 0, "A2"), (1, 1, "B2"), (1, 2, "C2")] {
        h.provider.update(&at(row, column), |s| s.name = name.into());
        h.provider.set_text(&at(row, column), "", 0);
    }
    h.focus(paragraph(1, 0, 0)).await;
    h.command("table.read-row", 1).await;
    assert_eq!(h.last(), "Bob, blank, Rome");
    h.command("table.read-column", 1).await;
    assert_eq!(h.last(), "Name, Bob");
    let before = h.said().len();
    h.command("table.read-row-from-here", 1).await;
    assert_eq!(h.said()[before..], ["Bob", "column 2", "column 3, Rome"]);
}

#[tokio::test(start_paused = true)]
async fn a_column_is_read_over_the_pages() {
    let h = over_three_pages();
    h.focus(on_page(1, 1)).await;
    h.command("table.read-column", 1).await;
    assert_eq!(h.last(), "Price, 20 lira, 30 lira, 40 lira, 50 lira, 60 lira, 70 lira");
    let before = h.said().len();
    h.command("table.read-column-from-here", 1).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(h.said()[before..], ["40 lira", "row 5, 50 lira", "row 6, 60 lira", "row 7, 70 lira"]);
}
