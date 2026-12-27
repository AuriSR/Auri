//! LibreOffice: cells of a spreadsheet as NVDA says them, the selection of
//! a sheet as Orca says it, the headers the user gives a sheet, the formula
//! of a cell, paragraphs of a text come to by the key that moved there, and
//! formatting said where it changes. Against the in-memory provider.

use crate::support::office as support;
use support::*;

#[tokio::test(start_paused = true)]
async fn a_cell_says_what_it_shows_then_its_state_and_its_address_as_nvda_says_it() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(1, 1)).await;
    assert_eq!(h.last(), "2, B2");
    // A comment, a formula; and an empty cell is blank.
    h.cell(cell(2, 1)).await;
    assert_eq!(h.last(), "5, has comment, B3");
    h.cell(cell(3, 1)).await;
    assert_eq!(h.last(), "7, has formula, B4");
    h.cell(cell(3, 2)).await;
    assert_eq!(h.last(), "blank, C4");
}

#[tokio::test(start_paused = true)]
async fn a_cell_says_selected_only_when_more_than_one_is() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.provider.set_sheet_selection(&node(SHEET), SheetSelection { cells: 2, first: Some((1, 0)), last: Some((2, 0)), ..Default::default() });
    h.cell(cell(1, 0)).await;
    assert_eq!(h.last(), "Pens, selected, A2");
}

#[tokio::test(start_paused = true)]
async fn the_address_is_not_said_without_cell_coordinates() {
    let mut cfg = CoreConfig::default();
    cfg.formatting.cell_coordinates = false;
    let h = start(cfg);
    h.focus(node(SHEET)).await;
    h.cell(cell(1, 1)).await;
    assert_eq!(h.last(), "2");
}

#[tokio::test(start_paused = true)]
async fn what_a_selection_grew_by_is_said_and_then_all_of_it_on_request() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(1, 1)).await;
    // Shift+Down: the cell below joins the selection.
    h.provider.set_sheet_selection(&node(SHEET), SheetSelection { cells: 2, first: Some((1, 1)), last: Some((2, 1)), ..Default::default() });
    h.event(EventKind::SelectedChildrenChanged(node(SHEET))).await;
    assert_eq!(h.last(), "B3 5 selected");
    // Shift+Right: the column beside it.
    h.provider.set_sheet_selection(&node(SHEET), SheetSelection { cells: 4, first: Some((1, 1)), last: Some((2, 2)), ..Default::default() });
    h.event(EventKind::SelectedChildrenChanged(node(SHEET))).await;
    assert_eq!(h.last(), "C2 10 through C3 4 selected");
    // Shift+Left: taken away again.
    h.provider.set_sheet_selection(&node(SHEET), SheetSelection { cells: 2, first: Some((1, 1)), last: Some((2, 1)), ..Default::default() });
    h.event(EventKind::SelectedChildrenChanged(node(SHEET))).await;
    assert_eq!(h.last(), "C2 10 through C3 4 unselected");
    h.command("read.selection", 1).await;
    assert_eq!(h.last(), "selected B2 2 through B3 5");
}

#[tokio::test(start_paused = true)]
async fn rows_and_columns_selected_whole_are_said_by_their_numbers_and_letters() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(1, 1)).await;
    let rows = SheetSelection {
        cells: 3 * 16384,
        first: Some((1, 0)),
        last: Some((3, 16383)),
        rows: 3,
        table_rows: 1_048_576,
        table_columns: 16384,
        whole_rows: Some(vec![1, 2, 3]),
        whole_columns: Some(Vec::new()),
        ..Default::default()
    };
    h.provider.set_sheet_selection(&node(SHEET), rows);
    h.event(EventKind::SelectedChildrenChanged(node(SHEET))).await;
    assert_eq!(h.last(), "Rows 2 through 4 selected");
}

#[tokio::test(start_paused = true)]
async fn headers_the_user_gives_a_sheet_are_said_as_the_row_or_column_changes() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(0, 0)).await;
    h.command("table.set-column-headers", 1).await;
    assert_eq!(h.last(), "Set A1 as start of column headers");
    h.command("table.set-column-headers", 1).await;
    assert_eq!(h.last(), "Already set A1 as start of column headers");
    h.cell(cell(1, 0)).await;
    assert_eq!(h.last(), "Item, Pens, A2");
    // Along the row, the header of each column; down the column, none again.
    h.cell(cell(1, 1)).await;
    assert_eq!(h.last(), "Price, 2, B2");
    h.cell(cell(2, 1)).await;
    assert_eq!(h.last(), "5, has comment, B3");
    // Row headers too, from the first column.
    h.cell(cell(1, 0)).await;
    h.command("table.set-row-headers", 1).await;
    assert_eq!(h.last(), "Set A2 as start of row headers");
    h.cell(cell(2, 2)).await;
    assert_eq!(h.last(), "Paper, Count, 4, C3");
    // Twice: forgotten.
    h.cell(cell(0, 0)).await;
    h.command("table.set-column-headers", 2).await;
    assert_eq!(h.last(), "Removed A1 from column headers");
}

#[tokio::test(start_paused = true)]
async fn the_formula_and_the_comment_of_a_cell_are_read_on_request() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(3, 1)).await;
    // The cell's own word for it was cut at its colon; no line of the window says more.
    h.command("read.formula", 1).await;
    assert_eq!(h.last(), "=SUM(B2");
    h.cell(cell(2, 1)).await;
    h.command("read.comment", 1).await;
    assert_eq!(h.last(), "Bought twice");
    h.cell(cell(1, 1)).await;
    h.command("read.formula", 1).await;
    assert_eq!(h.last(), "2");
    h.command("read.comment", 1).await;
    assert_eq!(h.last(), "No comments");
}

#[tokio::test(start_paused = true)]
async fn a_paragraph_come_to_says_what_the_key_moved_by() {
    let h = start(CoreConfig::default());
    h.focus(node(HEADING)).await;
    assert!(h.last().ends_with("heading level 1, Project notes"), "{}", h.last());
    // Down to the next paragraph: its line.
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.focus(node(PARAGRAPH)).await;
    assert_eq!(h.last(), "Bold words here.");
    // Right into the list item: its character.
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.focus(node(LIST_ITEM)).await;
    assert_eq!(h.last(), "A");
    // The caret report that follows the focus is not said again.
    let before = h.said().len();
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.event(EventKind::CaretMoved { node: node(LIST_ITEM), offset: 2 }).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn formatting_is_said_where_it_changes_as_the_settings_ask() {
    let mut cfg = CoreConfig::default();
    cfg.formatting.font_attributes = true;
    let h = start(cfg);
    let plain = TextFormat { font: Some("Liberation Serif".into()), size: Some("12".into()), ..Default::default() };
    let bold = TextFormat { bold: true, ..plain.clone() };
    h.provider.set_text_format(&node(PARAGRAPH), 0, 4, bold.clone());
    h.provider.set_text_format(&node(PARAGRAPH), 4, 16, plain.clone());
    h.provider.set_text_format(&node(HEADING), 0, 13, plain.clone());
    h.focus(node(HEADING)).await;
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.focus(node(PARAGRAPH)).await;
    assert_eq!(h.last(), "bold, Bold words here.");
    h.key(KeyCause::Move { unit: MoveUnit::Word, select: false });
    h.provider.set_text(&node(PARAGRAPH), "Bold words here.", 5);
    h.event(EventKind::CaretMoved { node: node(PARAGRAPH), offset: 5 }).await;
    assert_eq!(h.last(), "no bold, words");
    // NVDA+F: all of it, whatever the settings say.
    h.command("read.formatting", 1).await;
    assert_eq!(h.last(), "Liberation Serif, 12 pt");
}

#[tokio::test(start_paused = true)]
async fn a_spelling_error_is_said_where_the_caret_comes_to_one() {
    let h = start(CoreConfig::default());
    let plain = TextFormat::default();
    let wrong = TextFormat { spelling_error: true, ..Default::default() };
    h.provider.set_text_format(&node(PARAGRAPH), 0, 5, plain.clone());
    h.provider.set_text_format(&node(PARAGRAPH), 5, 10, wrong);
    h.provider.set_text_format(&node(PARAGRAPH), 10, 16, plain);
    h.focus(node(PARAGRAPH)).await;
    h.key(KeyCause::Move { unit: MoveUnit::Word, select: false });
    h.provider.set_text(&node(PARAGRAPH), "Bold words here.", 5);
    h.event(EventKind::CaretMoved { node: node(PARAGRAPH), offset: 5 }).await;
    assert_eq!(h.last(), "spelling error, words");
    h.key(KeyCause::Move { unit: MoveUnit::Word, select: false });
    h.provider.set_text(&node(PARAGRAPH), "Bold words here.", 11);
    h.event(EventKind::CaretMoved { node: node(PARAGRAPH), offset: 11 }).await;
    assert_eq!(h.last(), "out of spelling error, here.");
}

#[tokio::test(start_paused = true)]
async fn a_formatting_key_is_answered_by_the_button_that_went_on() {
    let h = start(CoreConfig::default());
    let bar = h.provider.add(node(50), Some(&node(3)), Role::ToolBar, "Formatting", &[]);
    let bold = h.provider.add(node(51), Some(&bar), Role::ToggleButton, "Bold", &[]);
    h.provider.update(&bold, |s| s.libreoffice = true);
    h.focus(node(PARAGRAPH)).await;
    h.key(KeyCause::Format(auri_core::FormatKey::Toggle));
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(h.provider.toggles_watched().as_deref(), Some(&*node(1).app));
    h.event(EventKind::Toggled { node: bold, on: true }).await;
    assert_eq!(h.last(), "Bold on");
    // Answered once: the buttons are watched no more.
    assert_eq!(h.provider.toggles_watched(), None);
}
