//! What NVDA says of web content beyond roles and states, as Auri says it
//! in browse mode: the current one of a set, what the page calls an object
//! in place of its role, how a header sorts, what is wrong with what was
//! entered, details, text marked as inserted, deleted or highlighted,
//! meters, the numbers the page gives the rows and columns of a table, and
//! keeping the desktop awake while reading on. Against the in-memory
//! provider.
use crate::support::page;
use auri_ax::{Current, Details, Sort, Value};
use page::*;

const PARA: u32 = 80;

/// A paragraph after the end of the page, its text `text`, with these
/// objects inside it: (start, end, role, node).
fn paragraph(h: &Harness, text: &str, inside: &[(usize, usize, Role, u32)]) {
    let p = h.provider.add(node(PARA), Some(&node(DOCUMENT)), Role::Paragraph, "", &[]);
    h.provider.set_content(&p, text);
    for (start, end, role, id) in inside {
        let o = h.provider.add(node(*id), Some(&p), *role, &text.chars().skip(*start).take(end - start).collect::<String>(), &[]);
        h.provider.set_inline(&p, *start, *end, &o);
    }
}

fn marked(h: &Harness) {
    paragraph(h, "Text added words and removed words and marked words end.", &[(5, 16, Role::Insertion, 81), (21, 34, Role::Deletion, 82), (39, 51, Role::Mark, 83)]);
}

#[tokio::test(start_paused = true)]
async fn text_marked_as_inserted_deleted_or_highlighted_is_said_to_be_so() {
    let h = start();
    marked(&h);
    h.focus(END).await;
    h.command("browse.next").await;
    // NVDA's words where each starts, and where the highlight ends.
    assert_eq!(h.last(), "Text, inserted, added words and, deleted, removed words and, highlighted, marked words, out of highlighted, end.");
    // Moving by word out of what is inserted says it was left (NVDA: only by word or character).
    h.command("browse.line-start").await;
    h.commands("browse.next-word", 3).await;
    assert_eq!(h.last(), "out of inserted, and");
}

#[tokio::test(start_paused = true)]
async fn the_document_formatting_settings_keep_marked_text_plain() {
    let mut cfg = CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() };
    cfg.formatting.revisions = false;
    cfg.formatting.highlight = false;
    let h = start_as(cfg);
    marked(&h);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Text added words and removed words and marked words end.");
}

#[tokio::test(start_paused = true)]
async fn a_description_written_to_be_heard_is_said_when_reading_by_line() {
    let h = start();
    h.provider.update(&node(DOCS), |s| s.description = "Opens in a new tab".into());
    h.provider.update(&node(MANUAL), |s| (s.description, s.description_for_hearing) = ("As a PDF".into(), true));
    h.focus(INTRO).await;
    // A link in the text of a paragraph.
    h.command("nav.link.next").await;
    h.command("read.line").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, As a PDF, the manual, for more.");
    // A title, or the text a field is described by, would be said at every line.
    h.command("nav.link.next").await;
    h.command("read.line").await;
    assert_eq!(h.last(), "link, Docs");
    h.provider.update(&node(DOCS), |s| s.description_for_hearing = true);
    h.command("read.line").await;
    assert_eq!(h.last(), "link, Opens in a new tab, Docs");
}

#[tokio::test(start_paused = true)]
async fn the_current_one_of_a_set_is_said_among_its_states() {
    let h = start();
    h.provider.update(&node(DOCS), |s| s.current = Some(Current::Page));
    h.focus(INTRO).await;
    h.commands("nav.link.next", 2).await;
    assert_eq!(h.last(), "Docs, link, current page");
    h.provider.update(&node(DOCS), |s| s.current = Some(Current::Item));
    h.command("read.line").await;
    assert_eq!(h.last(), "link, current, Docs");
}

#[tokio::test(start_paused = true)]
async fn what_the_page_calls_an_object_is_said_in_place_of_its_role() {
    let h = start();
    h.provider.update(&node(INSTALL), |s| s.role_description = Some("chapter".into()));
    h.focus(INTRO).await;
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "Install, chapter, level 2");
}

#[tokio::test(start_paused = true)]
async fn what_is_wrong_with_what_was_entered_is_said_last_and_details_are_told() {
    let h = start();
    h.provider.update(&node(SEARCH), |s| {
        s.states = s.states.with(State::InvalidEntry);
        s.error_message = Some("Type at least three letters.".into());
    });
    h.provider.update(&node(AGREE), |s| s.details = Some(Details::Comment));
    h.focus(INTRO).await;
    h.command("nav.edit.next").await;
    assert_eq!(h.last(), "Search, edit, invalid entry, Type at least three letters.");
    h.command("nav.check-box.next").await;
    assert_eq!(h.last(), "Agree, check box, not checked, has comment");
    // Without the state of an invalid entry, no message of what is wrong.
    h.provider.update(&node(SEARCH), |s| s.states = s.states.without(State::InvalidEntry));
    h.command("nav.edit.previous").await;
    assert_eq!(h.last(), "Search, edit");
}

#[tokio::test(start_paused = true)]
async fn a_meter_in_a_line_is_said_as_a_level_bar_with_its_value() {
    let h = start();
    paragraph(&h, "Level: \u{fffc} done.", &[(7, 8, Role::LevelBar, 84)]);
    h.provider.update(&node(84), |s| {
        s.name = String::new();
        s.value = Some(Value { current: 6.0, minimum: 0.0, maximum: 10.0, text: Some("6".into()) });
    });
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Level:, level bar, 6, done.");
}

#[tokio::test(start_paused = true)]
async fn a_table_says_the_numbers_the_page_gives_its_rows_and_columns_and_a_header_how_it_sorts() {
    let h = start();
    let table = h.provider.add(node(70), Some(&node(DOCUMENT)), Role::Table, "Prices", &[]);
    for (i, (role, name)) in [(Role::ColumnHeader, "Name"), (Role::ColumnHeader, "Age"), (Role::Cell, "Ann"), (Role::Cell, "30")].iter().enumerate() {
        let cell = h.provider.add(node(71 + i as u32), Some(&table), *role, name, &[]);
        h.provider.set_cell(&cell, &table, (i / 2) as i32, (i % 2) as i32, 1, 1, &[], &[]);
        h.provider.set_shown_place(&cell, Some(10 + (i / 2) as i32), Some(2 + (i % 2) as i32));
    }
    h.provider.update(&node(71), |s| s.sort = Some(Sort::Ascending));
    h.provider.set_shown_size(&table, Some(100), Some(5));
    h.focus(DOCS).await;
    h.command("nav.table.next").await;
    assert_eq!(h.last(), "Prices, table with 100 rows and 5 columns, row 10, column 2, sorted ascending, Name");
    h.command("table.next-row").await;
    assert!(h.last().starts_with("row 11"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn the_desktop_is_kept_awake_while_auri_reads_on_by_itself() {
    let h = start();
    h.focus(DOCS).await;
    h.command("read.say-all").await;
    // Kept awake from the start of the reading to its end, here the end of the page.
    assert_eq!(*h.reading_on.lock().unwrap(), [true, false]);
    // With the setting off, it is not kept awake.
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, keep_display_on: false, ..Default::default() });
    h.focus(DOCS).await;
    h.command("read.say-all").await;
    assert!(h.reading_on.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_details_of_what_the_reading_is_on_are_read_on_request() {
    let h = start();
    h.provider.update(&node(AGREE), |s| s.details = Some(Details::Comment));
    h.provider.set_details_text(&node(AGREE), "Read the terms first.");
    h.focus(INTRO).await;
    h.command("read.details").await;
    assert_eq!(h.last(), "No additional details");
    h.command("nav.check-box.next").await;
    h.command("read.details").await;
    assert_eq!(h.last(), "Read the terms first.");
}

#[tokio::test(start_paused = true)]
async fn a_landmark_that_holds_words_of_its_own_says_them() {
    let h = start();
    let region = h.provider.add(node(85), Some(&node(DOCUMENT)), Role::Landmark, "First", &[]);
    h.provider.set_content(&region, "Slide text");
    h.provider.update(&region, |s| s.role_description = Some("slide".into()));
    h.focus(END).await;
    h.command("browse.next").await;
    // Before, only "First, slide" was said, and its words never.
    assert_eq!(h.last(), "First, slide, Slide text");
}

#[tokio::test(start_paused = true)]
async fn what_marked_text_holds_is_read_and_no_word_is_lost_beside_it() {
    let h = start();
    // "same" inserted, then the same word plain; a link inside a highlight.
    paragraph(&h, "same same and see the docs here.", &[(0, 4, Role::Insertion, 81), (14, 27, Role::Mark, 83), (18, 27, Role::Link, 84)]);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "inserted, same same and, highlighted, see, link, the docs, out of highlighted, here.");
    // A highlight that ends where the line does is left there too, as NVDA
    // says the end of a container within what it reads.
    let h = start();
    paragraph(&h, "Third line is highlighted", &[(14, 25, Role::Mark, 83)]);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Third line is, highlighted, highlighted, out of highlighted");
}

#[tokio::test(start_paused = true)]
async fn a_line_that_starts_inside_a_highlight_does_not_say_it_again() {
    let mut cfg = CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() };
    // Short lines: the highlight runs over two of them.
    cfg.browse.max_line_length = 20;
    let h = start_as(cfg);
    paragraph(&h, "Some words then a long highlighted part ends here.", &[(16, 39, Role::Mark, 83)]);
    h.focus(END).await;
    h.command("browse.next").await;
    let first = h.last();
    assert!(first.contains("highlighted") && !first.contains("out of"), "{first}");
    // The line inside it says only its words; the line it ends on leaves it.
    h.command("browse.next").await;
    assert_eq!(h.last(), "long highlighted");
    h.command("browse.next").await;
    let third = h.last();
    assert!(third.contains("out of highlighted") && !third.starts_with("highlighted"), "{third}");
}

#[tokio::test(start_paused = true)]
async fn a_landmark_with_words_is_named_where_it_is_entered_and_not_on_each_line() {
    let mut cfg = CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() };
    cfg.browse.max_line_length = 20;
    let h = start_as(cfg);
    let region = h.provider.add(node(85), Some(&node(DOCUMENT)), Role::Landmark, "First", &[]);
    h.provider.set_content(&region, "Slide text that runs over two lines");
    h.provider.update(&region, |s| s.role_description = Some("slide".into()));
    h.focus(END).await;
    h.command("browse.next").await;
    let entered = h.last();
    assert!(entered.starts_with("First, slide, "), "{entered}");
    h.command("browse.next").await;
    let second = h.last();
    assert!(!second.contains("First") && !second.contains("slide,"), "named again: {second}");
    // Sent there by quick navigation: named, with its first line, and Down goes on from there.
    h.command("browse.top").await;
    h.command("nav.landmark.next").await;
    assert_eq!(h.last(), entered);
    h.command("browse.next").await;
    assert_eq!(h.last(), second);
}
