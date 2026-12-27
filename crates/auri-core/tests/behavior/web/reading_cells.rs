//! The cells of a table as the reading moves through them by line, by
//! character and reading on: what changed of their place before what they
//! hold, as the table keys say it (NVDA's table cell, `PRESCAT_CELL`, with
//! its default of headers and coordinates on), and never that a cell is a
//! header. Against the in-memory provider.
use crate::support::page;
use page::*;

const TABLE: u32 = 70;
const AFTER: u32 = 90;

fn cell(row: i32, column: i32) -> NodeId {
    node(100 + (row * 10 + column) as u32)
}

/// After the end of the page, prices by city, and a paragraph after it:
///   City    Rent  Food
///   Ankara  900   300
///   Both    1200 (covers Rent and Food)
fn with_prices(h: &Harness) {
    let p = &h.provider;
    let table = p.add(node(TABLE), Some(&node(DOCUMENT)), Role::Table, "Prices by city", &[]);
    let rows = [["City", "Rent", "Food"], ["Ankara", "900", "300"]];
    for (r, row) in rows.iter().enumerate() {
        for (c, text) in row.iter().enumerate() {
            let role = match (r, c) {
                (0, _) => Role::ColumnHeader,
                (_, 0) => Role::RowHeader,
                _ => Role::Cell,
            };
            let id = p.add(cell(r as i32, c as i32), Some(&table), role, text, &[]);
            let row_headers: Vec<&str> = if c > 0 && r > 0 { vec![row[0]] } else { vec![] };
            let column_headers: Vec<&str> = if r > 0 { vec![rows[0][c]] } else { vec![] };
            p.set_cell(&id, &table, r as i32, c as i32, 1, 1, &row_headers, &column_headers);
        }
    }
    let both = p.add(cell(2, 0), Some(&table), Role::RowHeader, "Both", &[]);
    p.set_cell(&both, &table, 2, 0, 1, 1, &[], &["City"]);
    let total = p.add(cell(2, 1), Some(&table), Role::Cell, "1200", &[]);
    p.set_cell(&total, &table, 2, 1, 1, 2, &["Both"], &["Rent"]);
    p.add(node(AFTER), Some(&node(DOCUMENT)), Role::Paragraph, "After the table.", &[]);
}

#[tokio::test(start_paused = true)]
async fn moving_by_line_says_what_changed_of_each_cell_s_place_before_what_it_holds() {
    let h = start();
    with_prices(&h);
    h.focus(END).await;
    let mut said = Vec::new();
    for _ in 0..9 {
        h.command("browse.next").await;
        said.push(h.last());
    }
    assert_eq!(
        said,
        [
            // The table entered says its size; its first cell both its row and its column.
            "table with 3 rows and 3 columns, row 1, column 1, City",
            // A header is a cell: its place, never "column header".
            "column 2, Rent",
            "column 3, Food",
            "row 2, City, column 1, Ankara",
            // The row did not change: only the column, with its header.
            "Rent, column 2, 900",
            "Food, column 3, 300",
            "row 3, City, column 1, Both",
            "Rent, column 2, through 3, 1200",
            "out of table, After the table.",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn moving_through_the_document_and_the_table_keys_keep_one_cell_said_last() {
    let h = start();
    with_prices(&h);
    h.focus(END).await;
    h.commands("browse.next", 5).await;
    assert_eq!(h.last(), "Rent, column 2, 900");
    // The table key says what changed since the line said 900: the row,
    // and the column, which the cell below covers more of.
    h.command("table.next-row").await;
    assert_eq!(h.last(), "Both, row 3, Rent, column 2, through 3, 1200");
    // And the next line what changed since the table key: nothing of the
    // row, so the column the cell after it is in.
    h.command("browse.previous").await;
    assert_eq!(h.last(), "City, column 1, Both");
    // Back into the table from below: it is entered again, and its cell
    // says both its row and its column.
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    assert_eq!(h.last(), "table with 3 rows and 3 columns, Both, row 3, Rent, column 2, through 3, 1200");
    h.command("table.previous-column").await;
    assert_eq!(h.last(), "City, column 1, Both");
}

#[tokio::test(start_paused = true)]
async fn by_character_and_reading_on_the_cells_say_their_place_too() {
    let h = start();
    with_prices(&h);
    h.focus(END).await;
    h.commands("browse.next", 6).await;
    assert_eq!(h.last(), "Food, column 3, 300");
    // Back by character into the cell before: the column, then the character.
    h.command("browse.previous-character").await;
    assert_eq!(h.last(), "Rent, column 2, 0");
    // Inside the cell nothing more is said, and nothing is asked.
    let asked = h.provider.cells_asked().len();
    h.command("browse.previous-character").await;
    assert_eq!(h.last(), "0");
    assert_eq!(h.provider.cells_asked().len(), asked);
    // Reading on from the top of the table says each cell's place as it comes to it.
    h.command("browse.bottom").await;
    h.commands("browse.previous", 2).await;
    h.command("table.first-row").await;
    assert_eq!(h.last(), "row 1, City");
    let before = h.said().len();
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(
        h.said()[before..],
        [
            "City",
            "column 2, Rent",
            "column 3, Food",
            "row 2, City, column 1, Ankara",
            "Rent, column 2, 900",
            "Food, column 3, 300",
            "row 3, City, column 1, Both",
            "Rent, column 2, through 3, 1200",
            "out of table, After the table."
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_reading_stopped_in_a_table_leaves_the_cell_being_spoken_as_the_one_said_last() {
    let h = start();
    with_prices(&h);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "table with 3 rows and 3 columns, row 1, column 1, City");
    // Each line takes ten milliseconds to say: stopped while Rent is said,
    // with the lines after it (Food, Ankara, 900) handed to speech already.
    h.input.send(UserInput::Command { id: "read.say-all".into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(15)).await;
    assert_eq!(h.last(), "Rent, column 2, 900", "lines are queued ahead of the one being spoken");
    // Down from Rent: the row changed since the cell said last, which is Rent.
    h.command("table.next-row").await;
    assert_eq!(h.last(), "Ankara, row 2, 900");
}

#[tokio::test(start_paused = true)]
async fn the_table_the_reading_was_sent_to_says_its_first_cell_with_its_place() {
    let h = start();
    with_prices(&h);
    h.focus(END).await;
    h.command("nav.table.next").await;
    // Its first line, as NVDA reads it: the reading is in the first cell.
    assert_eq!(h.last(), "Prices by city, table with 3 rows and 3 columns, row 1, column 1, City");
    h.command("browse.next").await;
    assert_eq!(h.last(), "column 2, Rent");
}

#[tokio::test(start_paused = true)]
async fn the_place_of_a_cell_is_asked_only_where_one_is_entered() {
    let h = start();
    with_prices(&h);
    h.focus(END).await;
    // From the paragraph at the end into the table: the cell entered is asked about, once.
    h.command("browse.next").await;
    assert_eq!(h.provider.cells_asked(), [cell(0, 0)]);
    // Out of the table and on through paragraphs: nothing more.
    h.command("browse.bottom").await;
    let asked = h.provider.cells_asked().len();
    h.command("browse.top").await;
    h.commands("browse.next", 3).await;
    assert_eq!(h.provider.cells_asked().len(), asked);
}

#[tokio::test(start_paused = true)]
async fn turkish_says_the_place_of_a_cell_in_nvda_s_turkish_words() {
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, language: auri_i18n::Language::Turkish, ..Default::default() });
    with_prices(&h);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "tablo 3 satır ve 3 sütun, satır 1, sütun 1, City");
    h.commands("browse.next", 3).await;
    assert_eq!(h.last(), "satır 2, City, sütun 1, Ankara");
}

/// What moving by line through the prices says, with these Document
/// Formatting settings.
async fn prices_said_with(formatting: auri_control::FormattingSettings) -> Vec<String> {
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, formatting, ..Default::default() });
    with_prices(&h);
    h.focus(END).await;
    let mut said = Vec::new();
    for _ in 0..8 {
        h.command("browse.next").await;
        said.push(h.last());
    }
    said
}

#[tokio::test(start_paused = true)]
async fn headers_and_coordinates_are_said_as_the_document_formatting_settings_say() {
    use auri_control::{FormattingSettings, TableHeaders};
    // Without coordinates: only the headers, as NVDA's includeTableCellCoords off.
    let said = prices_said_with(FormattingSettings { cell_coordinates: false, ..Default::default() }).await;
    assert_eq!(
        said,
        ["table with 3 rows and 3 columns, City", "Rent", "Food", "City, Ankara", "Rent, 900", "Food, 300", "City, Both", "Rent, 1200",]
    );
    // Headers of rows only, with coordinates.
    let said = prices_said_with(FormattingSettings { table_headers: TableHeaders::Rows, ..Default::default() }).await;
    assert_eq!(said[3..], ["row 2, column 1, Ankara", "column 2, 900", "column 3, 300", "row 3, column 1, Both", "column 2, through 3, 1200"]);
    // Neither: what the cells hold, and the table's size where it is entered.
    let said = prices_said_with(FormattingSettings { table_headers: TableHeaders::Off, cell_coordinates: false, ..Default::default() }).await;
    assert_eq!(said, ["table with 3 rows and 3 columns, City", "Rent", "Food", "Ankara", "900", "300", "Both", "1200"]);
}
