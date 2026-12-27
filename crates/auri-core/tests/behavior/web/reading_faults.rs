//! The reading position when things go wrong or change under it: a page
//! that redraws, a piece that goes away, a table command between two line
//! moves, and what is protected. Against the in-memory provider.
use crate::support::page;
use page::*;

#[tokio::test(start_paused = true)]
async fn a_line_move_after_a_table_command_goes_on_from_the_cell() {
    let h = start();
    let table = h.provider.add(node(70), Some(&node(DOCUMENT)), Role::Table, "Prices", &[]);
    for (i, name) in ["a1", "b1", "a2", "b2"].iter().enumerate() {
        let cell = h.provider.add(node(71 + i as u32), Some(&table), Role::Cell, name, &[]);
        h.provider.set_cell(&cell, &table, (i / 2) as i32, (i % 2) as i32, 1, 1, &[], &[]);
    }
    h.focus(DOCS).await;
    h.command("nav.table.next").await;
    // Its first line: the place of the first cell, then what it holds.
    assert_eq!(h.last(), "Prices, table with 2 rows and 2 columns, row 1, column 1, a1");
    // The table command moves the reading; the next line is the one after
    // the cell it came to, not after the cell it was in before.
    h.command("table.next-row").await;
    assert!(h.last().contains("a2"), "{}", h.last());
    // Moving on into the next cell says what changed of its place since the table command said a2.
    h.command("browse.next").await;
    assert_eq!(h.last(), "column 2, b2");
}

#[tokio::test(start_paused = true)]
async fn asking_for_the_line_reads_what_is_there_now() {
    let h = start();
    h.on_intro().await;
    h.provider.set_content(&node(INTRO), "Auri reads documents too.");
    h.command("read.line").await;
    assert_eq!(h.last(), "Auri reads documents too.");
    // What was read is not kept for ever either: after a while it is read again.
    h.provider.set_content(&node(INTRO), "Third wording.");
    tokio::time::sleep(Duration::from_secs(11)).await;
    h.command("browse.line-end").await;
    assert_eq!(h.last(), "dot");
    h.command("browse.previous-word").await;
    assert_eq!(h.last(), "wording");
}

#[tokio::test(start_paused = true)]
async fn a_piece_that_went_away_sends_the_reading_to_where_it_can_go_on() {
    let h = start();
    h.on_intro().await;
    h.provider.set_gone(&node(INTRO));
    h.command("browse.next").await;
    // Not "could not be read" at every key: the reading goes on.
    assert_eq!(h.last(), "link, Docs");
}

#[tokio::test(start_paused = true)]
async fn a_place_the_page_took_out_sends_the_reading_to_what_held_it() {
    let h = start();
    h.focus(AGREE).await;
    // Into the list, onto its second item.
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "two");
    // The page draws that item anew: the one the reading is on is in no document any more.
    h.provider.set_gone(&node(LIST + 2));
    // The line is asked for: the reading is in the list still, on what is there.
    h.command("read.line").await;
    assert_eq!(h.last(), "one");
    h.command("browse.next").await;
    assert_eq!(h.last(), "three");
}

#[tokio::test(start_paused = true)]
async fn a_page_that_took_everything_out_is_read_from_its_top() {
    let h = start();
    h.focus(AGREE).await;
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "two");
    // The page puts itself together anew: the list and what is in it are gone.
    for gone in [LIST, LIST + 1, LIST + 2, LIST + 3] {
        h.provider.set_gone(&node(gone));
    }
    // The reading had left the focus behind: it goes to where the focus is, which is still there.
    h.command("read.line").await;
    assert_eq!(h.last(), "check box, not checked, Agree");
    // And with the focus gone too, to the top of the document.
    h.provider.set_gone(&node(AGREE));
    h.command("read.line").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
}

#[tokio::test(start_paused = true)]
async fn what_cannot_be_read_is_not_said() {
    let h = start();
    h.on_intro().await;
    let before = h.said();
    // What the reading is on goes away as Enter is pressed on it.
    h.provider.set_gone(&node(INTRO));
    h.command("browse.activate").await;
    assert_eq!(h.said(), before, "nothing is said about what could not be read");
    assert!(h.log.lock().unwrap().transcript().contains("skip what was asked for could not be read"));
    // The next key finds the place anew.
    h.command("browse.next").await;
    assert_eq!(h.last(), "link, Docs");
}

#[tokio::test(start_paused = true)]
async fn an_application_that_stops_answering_is_said_not_taken_for_the_end() {
    let h = start();
    h.on_intro().await;
    h.provider.set_unresponsive(&node(INTRO).app, true);
    h.command("nav.heading.next").await;
    assert!(!h.last().starts_with("No next"), "{}", h.last());
    h.command("browse.next").await;
    assert!(!h.last().contains("Docs"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn nothing_protected_is_copied_found_or_listed() {
    let h = start();
    let secret = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::PasswordEntry, "Password", &[State::Focusable, State::Editable]);
    h.provider.set_content(&secret, "hunter2");
    h.focus(DOCS).await;
    h.command("select.all").await;
    h.command("select.copy").await;
    let copied = h.copied().unwrap_or_default();
    assert!(copied.contains("The end."), "{copied}");
    assert!(!copied.contains("hunter2"), "{copied}");
    // Looking for it finds nothing: it is not text of the page.
    h.command("find.start").await;
    h.type_text("hunter2").await;
    h.command("modal.accept").await;
    assert_eq!(h.last(), "text \"hunter2\" not found");
    h.command("elements.list").await;
    h.commands("modal.next-kind", 5).await;
    let said = h.said();
    assert!(said.iter().filter(|line| line.contains("hunter2")).count() == 1, "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn closing_a_list_says_where_the_reading_is() {
    let h = start();
    h.on_intro().await;
    h.command("elements.list").await;
    h.command("modal.cancel").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
}
