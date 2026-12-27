//! LibreOffice: where the focus is taken to be (the current cell of a sheet
//! by its Name Box, what holds the caret of a root pane, the line a cell is
//! edited in), what is passed over while a cell is typed into, a selection
//! left by an arrow, the window of the spelling checker, the formula as the
//! input line writes it, and text selected into a paragraph. Against the
//! in-memory provider.

use crate::support::office as support;
use auri_ax::{InputLine, SpellingError};
use support::*;

#[tokio::test(start_paused = true)]
async fn a_sheet_given_the_focus_is_the_cell_its_name_box_names() {
    let h = start(CoreConfig::default());
    // A sheet counts as selected only what is marked: nothing, here.
    h.provider.set_sheet_cursor(&node(SHEET), &cell(1, 1));
    h.focus(node(SHEET)).await;
    assert!(h.last().ends_with("2, B2"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn a_selection_left_by_an_arrow_goes_without_a_word() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(1, 1)).await;
    h.provider.set_sheet_selection(&node(SHEET), SheetSelection { cells: 2, first: Some((1, 1)), last: Some((2, 1)), ..Default::default() });
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: true });
    h.event(EventKind::SelectedChildrenChanged(node(SHEET))).await;
    assert_eq!(h.last(), "B3 5 selected");
    // Down without Shift: the selection is gone, and the cell come to is said.
    h.provider.set_sheet_selection(&node(SHEET), SheetSelection { cells: 1, first: Some((3, 1)), last: Some((3, 1)), ..Default::default() });
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.event(EventKind::SelectedChildrenChanged(node(SHEET))).await;
    h.cell(cell(3, 1)).await;
    assert!(!h.said().iter().any(|s| s.contains("unselected")), "{:?}", h.said());
    assert_eq!(h.last(), "7, has formula, B4");
}

#[tokio::test(start_paused = true)]
async fn the_root_pane_of_libreoffice_stands_for_what_holds_the_caret_and_no_other_does() {
    let h = start(CoreConfig::default());
    let pane = h.provider.add(node(60), Some(&node(3)), Role::Filler, "writer.odt — LibreOffice Writer", &[State::Focusable]);
    h.provider.update(&pane, |s| s.libreoffice = true);
    h.provider.set_caret_holder(&pane, &node(PARAGRAPH));
    h.focus(pane).await;
    assert!(h.last().ends_with("Bold words here."), "{}", h.last());
    // Another application's pane called as its window is is itself.
    let app = h.provider.add(node(70), None, Role::Application, "other", &[]);
    let window = h.provider.add(node(71), Some(&app), Role::Window, "Notes", &[]);
    let other = h.provider.add(node(72), Some(&window), Role::Filler, "Notes", &[State::Focusable]);
    h.provider.set_caret_holder(&other, &node(PARAGRAPH));
    let before = h.said().len();
    h.focus(other).await;
    assert!(h.said()[before..].iter().all(|s| !s.contains("Bold words")), "{:?}", h.said());
}

/// The line a cell is edited in ("Cell B2" with its paragraph) and the
/// input line of the window (a paragraph in a tool bar).
fn edit_lines(h: &Harness) -> (NodeId, NodeId) {
    let panel = h.provider.add(node(80), Some(&node(SHEET_DOCUMENT)), Role::Panel, "Cell B2", &[State::Focusable]);
    let line = h.provider.add(node(81), Some(&panel), Role::Paragraph, "", &[State::Focusable, State::Editable]);
    h.provider.set_text(&line, "26", 1);
    let bar = h.provider.add(node(82), Some(&node(2)), Role::ToolBar, "Formula Tool Bar", &[]);
    let input = h.provider.add(node(83), Some(&bar), Role::Paragraph, "", &[State::Focusable, State::Editable]);
    h.provider.set_text(&input, "26", 1);
    for n in [&panel, &line, &bar, &input] {
        h.provider.update(n, |s| s.libreoffice = true);
    }
    (panel, input)
}

#[tokio::test(start_paused = true)]
async fn what_is_typed_into_a_cell_is_followed_where_it_is_typed() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(1, 1)).await;
    let (panel, input) = edit_lines(&h);
    h.key(KeyCause::Typing);
    h.focus(panel.clone()).await;
    assert_eq!(h.last(), "2");
    // LibreOffice moves the focus to the input line and back: neither is said.
    let before = h.said().len();
    h.key(KeyCause::Typing);
    h.focus(input).await;
    h.key(KeyCause::Typing);
    h.focus(panel).await;
    assert!(h.said()[before..].iter().all(|s| !s.contains("26")), "{:?}", &h.said()[before..]);
}

#[tokio::test(start_paused = true)]
async fn a_shape_in_a_sheet_is_no_line_a_cell_is_edited_in() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(1, 1)).await;
    let shape = h.provider.add(node(90), Some(&node(SHEET_DOCUMENT)), Role::Panel, "Shape 1", &[State::Focusable]);
    let text = h.provider.add(node(91), Some(&shape), Role::Paragraph, "", &[State::Focusable, State::Editable]);
    h.provider.set_text(&text, "Note", 0);
    h.provider.update(&shape, |s| s.libreoffice = true);
    h.provider.update(&text, |s| s.libreoffice = true);
    h.focus(shape).await;
    assert!(h.last().contains("Shape 1"), "{}", h.last());
    // Back on the sheet: its cell is said as any cell come to.
    h.focus(node(SHEET)).await;
    h.cell(cell(2, 1)).await;
    assert!(h.last().ends_with("5, has comment, B3"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn the_formula_is_read_whole_from_the_input_line_of_its_cell() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(3, 1)).await;
    h.provider.set_input_line(&node(2), InputLine { address: Some("B4".into()), text: "=SUM(B2:B3)".into() });
    h.command("read.formula", 1).await;
    assert_eq!(h.last(), "=SUM(B2:B3)");
    // A line still of another cell is not taken for this one's.
    h.provider.set_input_line(&node(2), InputLine { address: Some("B3".into()), text: "=SUM(B2:B3)".into() });
    h.command("read.formula", 1).await;
    assert_eq!(h.last(), "=SUM(B2");
}

#[tokio::test(start_paused = true)]
async fn a_third_press_of_the_key_for_headers_does_nothing() {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(0, 0)).await;
    h.command("table.set-column-headers", 1).await;
    let before = h.said().len();
    h.command("table.set-column-headers", 3).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn the_spelling_checker_says_its_error_and_the_next_one_where_it_is_another() {
    let h = start(CoreConfig::default());
    let dialog = h.provider.add(node(40), Some(&node(1)), Role::Dialog, "Spelling: English (USA)", &[]);
    let ignore = h.provider.add(node(41), Some(&dialog), Role::Button, "Ignore Once", &[State::Focusable]);
    h.provider.update(&dialog, |s| s.libreoffice = true);
    h.provider.update(&ignore, |s| s.libreoffice = true);
    let error = |at: i32| SpellingError { word: "pens".into(), at, sentence: "pens and pens".into(), ..Default::default() };
    h.provider.set_spelling_error(&dialog, Some(error(0)));
    h.focus(ignore).await;
    let first = h.said().join(" | ");
    assert!(first.contains("pens"), "{first}");
    // Ignore Once: the same word, further on, is the next error.
    let before = h.said().len();
    h.provider.set_spelling_error(&dialog, Some(error(9)));
    h.key(KeyCause::Enter);
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(h.said().len(), before + 1, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn text_selected_into_a_paragraph_is_said_selected() {
    let h = start(CoreConfig::default());
    h.focus(node(HEADING)).await;
    h.provider.set_text(&node(PARAGRAPH), "Bold words here.", 4);
    h.provider.set_selection(&node(PARAGRAPH), Some((0, 4)));
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: true });
    h.focus(node(PARAGRAPH)).await;
    assert_eq!(h.last(), "Bold selected");
}

#[tokio::test(start_paused = true)]
async fn the_caret_gone_from_a_paragraph_without_a_focus_is_looked_for() {
    let h = start(CoreConfig::default());
    h.focus(node(HEADING)).await;
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.focus(node(PARAGRAPH)).await;
    // Control+End into the last cell of a table: the paragraph left says its
    // caret is nowhere, and no focus follows.
    h.provider.set_caret_holder(&node(TEXT_DOCUMENT), &node(LIST_ITEM));
    h.key(KeyCause::Move { unit: MoveUnit::DocumentEdge, select: false });
    h.event(EventKind::CaretMoved { node: node(PARAGRAPH), offset: -1 }).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(h.last(), "• Apples");
}

#[tokio::test(start_paused = true)]
async fn another_slide_is_said_by_its_name_and_its_title() {
    let h = start(CoreConfig::default());
    let window = h.provider.add(node(30), Some(&node(1)), Role::Window, "impress.odp — LibreOffice Impress", &[]);
    let slides = h.provider.add(node(31), Some(&window), Role::Document, "impress - LibreOffice Presentation", &[State::Focusable]);
    h.provider.update(&window, |s| s.libreoffice = true);
    h.provider.update(&slides, |s| {
        s.libreoffice = true;
        s.office_kind = Some(OfficeKind::Presentation);
        s.office_document = true;
    });
    let place = |name: &str, title: &str| auri_ax::DocumentPlace { page_name: Some(name.into()), title: Some(title.into()), ..Default::default() };
    h.provider.set_document_place(&slides, place("Slide1", "First slide title"));
    h.focus(slides.clone()).await;
    assert!(h.last().contains("Slide1, First slide title"), "{}", h.last());
    // Page Down moves no focus: the presentation's name changes.
    h.provider.set_document_place(&slides, place("Slide2", "Second slide title"));
    h.event(EventKind::Changed(slides.clone())).await;
    assert_eq!(h.last(), "Slide2, Second slide title");
    // The same slide again says nothing.
    let before = h.said().len();
    h.event(EventKind::Changed(slides)).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn an_empty_paragraph_come_to_is_blank() {
    let h = start(CoreConfig::default());
    let empty = h.provider.add(node(25), Some(&node(TEXT_DOCUMENT)), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
    h.provider.set_text(&empty, "", 0);
    h.provider.update(&empty, |s| s.libreoffice = true);
    h.focus(node(HEADING)).await;
    for unit in [MoveUnit::Line, MoveUnit::Paragraph, MoveUnit::Word, MoveUnit::Character] {
        h.key(KeyCause::Move { unit, select: false });
        h.focus(empty.clone()).await;
        assert_eq!(h.last(), "blank", "{unit:?}");
        h.key(KeyCause::Move { unit, select: false });
        h.focus(node(PARAGRAPH)).await;
    }
    // Into the document anew, on an empty paragraph: blank too.
    h.focus(node(SHEET)).await;
    h.focus(empty).await;
    assert!(h.last().ends_with("blank"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn what_stands_for_an_object_keeps_to_the_punctuation_after_it() {
    let h = start(CoreConfig::default());
    let noted = h.provider.add(node(26), Some(&node(TEXT_DOCUMENT)), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
    h.provider.set_text(&noted, "And a note\u{fffc}. A\u{fffc}picture", 0);
    h.provider.update(&noted, |s| s.libreoffice = true);
    h.provider.set_embedded(&noted, vec![auri_ax::Embedded::Comment, auri_ax::Embedded::Object { role: Role::Image, name: "Logo".into() }]);
    h.focus(node(HEADING)).await;
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.focus(noted).await;
    assert_eq!(h.last(), "And a note comment. A Logo picture");
}

#[tokio::test(start_paused = true)]
async fn a_heading_is_said_as_nvda_says_it_in_a_text() {
    let h = start(CoreConfig::default());
    let second = h.provider.add(node(27), Some(&node(TEXT_DOCUMENT)), Role::Heading, "", &[State::Focusable, State::Editable, State::MultiLine]);
    h.provider.set_text(&second, "Goals", 0);
    h.provider.update(&second, |s| {
        s.libreoffice = true;
        s.level = Some(1);
    });
    h.focus(node(HEADING)).await;
    // A character into another heading of the same level: its text only.
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.focus(second.clone()).await;
    assert_eq!(h.last(), "G");
    // A line into it: the heading said.
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.focus(node(PARAGRAPH)).await;
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.focus(second.clone()).await;
    assert_eq!(h.last(), "heading level 1, Goals");
    // A character from a paragraph into a heading: its level is new there.
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.focus(node(PARAGRAPH)).await;
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.focus(second).await;
    assert_eq!(h.last(), "heading level 1, G");
}
