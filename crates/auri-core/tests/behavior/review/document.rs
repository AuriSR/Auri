//! Document review of the Auri Cursor: NVDA's review cursor in the
//! document of browse mode. It reads by line, word and character without
//! moving the reading, and follows the reading when that moves. Against
//! the in-memory provider, with paused time.
use crate::support::page;
use page::*;

/// Run a command of the Auri Cursor as its key does; what it made Auri say.
async fn review(h: &Harness, id: &str, repeat: u8) -> String {
    let before = h.said().len();
    h.input.send(UserInput::Command { id: format!("review.{id}"), repeat, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    h.said()[before..].join(" | ")
}

#[tokio::test(start_paused = true)]
async fn in_browse_mode_the_auri_cursor_reviews_the_document_without_moving_the_reading() {
    let h = start();
    h.on_intro().await;
    // The reading moved: object review became document review, where the reading is.
    assert_eq!(review(&h, "current-line", 1).await, "Auri reads the screen. See, link, the manual, for more.");
    assert_eq!(review(&h, "previous-line", 1).await, "heading level 1, Welcome");
    assert_eq!(review(&h, "previous-line", 1).await, "Top, heading level 1, Welcome");
    assert_eq!(review(&h, "next-line", 1).await, "Auri reads the screen. See, link, the manual, for more.");
    assert_eq!(review(&h, "next-word", 1).await, "reads");
    assert_eq!(review(&h, "current-word", 2).await, "r  e  a  d  s");
    assert_eq!(review(&h, "next-character", 1).await, "e");
    assert_eq!(review(&h, "start-of-line", 1).await, "A");
    assert_eq!(review(&h, "previous-character", 1).await, "Left, A");
    // The reading is where it was.
    h.command("read.line").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
    // The reading moves: the Auri Cursor follows it.
    h.command("browse.next").await;
    assert_eq!(review(&h, "current-line", 1).await, "link, Docs");
    assert_eq!(review(&h, "end", 1).await, "The end.");
    assert_eq!(review(&h, "next-line", 1).await, "Bottom, The end.");
}

#[tokio::test(start_paused = true)]
async fn the_review_modes_in_browse_mode_are_object_document_and_screen() {
    let h = start();
    h.on_intro().await;
    assert_eq!(review(&h, "current-word", 1).await, "Auri");
    assert!(review(&h, "previous-mode", 1).await.starts_with("Object review"));
    assert_eq!(review(&h, "next-mode", 1).await, "Document review, Auri reads the screen. See, link, the manual, for more.");
    // Focus mode: no document to review, and the Auri Cursor goes back to object review.
    h.command("mode.toggle").await;
    assert_eq!(review(&h, "next-mode", 1).await.split(". ").next(), Some("Screen review"));
    assert_eq!(review(&h, "previous-mode", 1).await.split(". ").next(), Some("Object review"), "document review is passed over");
}

#[tokio::test(start_paused = true)]
async fn object_navigation_in_document_review_puts_the_auri_cursor_on_the_object_in_the_document() {
    let h = start();
    h.on_intro().await;
    review(&h, "current-line", 1).await;
    // The navigator object is what the Auri Cursor is on: the paragraph; the next object is the link after it.
    let before = h.said().len();
    h.command("object.next").await;
    assert_eq!(h.said()[before..], ["Docs, link"]);
    assert_eq!(review(&h, "current-line", 1).await, "link, Docs", "document review is at it");
    h.command("read.line").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.", "the reading is where it was");
}

#[tokio::test(start_paused = true)]
async fn object_navigation_in_a_page_goes_to_what_is_scrolled_out_of_view() {
    let h = start();
    // The link after the paragraph is scrolled out of view: not showing, still there.
    h.provider.update(&node(DOCS), |s| s.states = s.states.without(State::Showing));
    h.on_intro().await;
    review(&h, "current-line", 1).await;
    let before = h.said().len();
    h.command("object.next").await;
    assert_eq!(h.said()[before..], ["Docs, link"]);
}

#[tokio::test(start_paused = true)]
async fn the_line_read_last_is_copied_and_after_the_reading_moved_the_line_it_is_on() {
    let h = start();
    h.on_intro().await;
    assert_eq!(review(&h, "previous-line", 1).await, "heading level 1, Welcome");
    assert_eq!(review(&h, "copy", 1).await, "Copied contents to clipboard.");
    assert_eq!(h.copied().as_deref(), Some("Welcome"), "the text, without what is said of it");
    h.command("browse.next").await;
    assert_eq!(review(&h, "copy", 1).await, "Copied contents to clipboard. Docs");
    assert_eq!(h.copied().as_deref(), Some("Docs"));
}
