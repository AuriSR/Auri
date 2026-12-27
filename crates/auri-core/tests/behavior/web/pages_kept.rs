//! Where the reading was in a page, kept by the page's address, as the
//! Windows screen reader keeps it: a page loaded again starts there, also
//! one that is still loading when focus arrives in it, one left for another
//! page before the reading had rested, and one that changes its address as
//! it is read.
use crate::support::pages as support;
use support::*;

#[tokio::test(start_paused = true)]
async fn the_reading_starts_where_it_was_when_a_page_of_that_address_loads_again() {
    let h = start(CoreConfig::default());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "The second paragraph.");
    // Where the reading is is kept a moment after it rests.
    tokio::time::sleep(Duration::from_secs(2)).await;
    // The page is loaded again: a new document, at the same address.
    h.provider.set_gone(&node(20));
    page(&h.provider, 40, ADDRESS);
    let before = h.said().len();
    h.loads(40).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let said = h.said_since(before);
    assert_eq!(said[..2], ["Guide, document", "The second paragraph."], "{said:?}");
    // And it is read from there to its end.
    assert_eq!(said.last().map(String::as_str), Some("The end."));
}

#[tokio::test(start_paused = true)]
async fn the_place_is_kept_by_address_and_only_for_pages_of_the_web() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("browse.next", 3).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    // Another address: from the top.
    page(&h.provider, 40, "https://example.com/other");
    h.loads(40).await;
    h.command("read.line").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
    // An address of no page of the web: nothing is kept for it.
    let h = start(quiet());
    page(&h.provider, 20, "about:guide");
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("browse.next", 3).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    page(&h.provider, 40, "about:guide");
    h.loads(40).await;
    h.command("read.line").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
}

#[tokio::test(start_paused = true)]
async fn following_a_link_keeps_the_place_at_once() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("nav.link.next").await;
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "Elsewhere, link");
    // Enter right away: the page is left before the reading had rested.
    h.command("browse.activate").await;
    h.provider.set_gone(&node(20));
    page(&h.provider, 40, ADDRESS);
    h.loads(40).await;
    h.command("read.line").await;
    assert_eq!(h.last(), "link, Elsewhere");
}

#[tokio::test(start_paused = true)]
async fn a_page_still_loading_when_focus_arrives_starts_where_the_reading_was_once_it_has_loaded() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "The second paragraph.");
    tokio::time::sleep(Duration::from_secs(2)).await;
    // Loaded again, and still loading well after focus has arrived on it:
    // focus on the page itself is no place to keep.
    h.provider.set_gone(&node(20));
    page(&h.provider, 40, ADDRESS);
    h.provider.update(&node(40), |s| s.states = s.states.with(State::Busy));
    h.focus(40).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(h.last(), "Loading document...");
    // The reading moves in what is there so far, and rests.
    h.command("browse.next").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    // Loaded: the page starts where the reading was before it was loaded again.
    h.provider.update(&node(40), |s| s.states = s.states.without(State::Busy));
    h.push(EventKind::DocumentLoaded(node(40))).await;
    h.command("read.line").await;
    assert_eq!(h.last(), "The second paragraph.");
    // One that says it is loaded but is empty when focus arrives, and has
    // its content well after: it starts there too.
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.provider.set_gone(&node(20));
    document(&h.provider, 40, ADDRESS);
    h.focus(40).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    content(&h.provider, 40, ADDRESS);
    h.push(EventKind::DocumentLoaded(node(40))).await;
    h.command("read.line").await;
    assert_eq!(h.last(), "The second paragraph.");
}

#[tokio::test(start_paused = true)]
async fn the_place_is_kept_when_focus_goes_to_another_page_before_the_reading_has_rested() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "The second paragraph.");
    // At once to a page in another tab, onto a link there: the reading moves in that page.
    page(&h.provider, 40, "https://example.com/other");
    h.focus(40 + ELSEWHERE).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    // The first page, loaded again, starts where the reading was in it.
    h.provider.set_gone(&node(20));
    page(&h.provider, 60, ADDRESS);
    h.loads(60).await;
    h.command("read.line").await;
    assert_eq!(h.last(), "The second paragraph.");
}

#[tokio::test(start_paused = true)]
async fn a_page_that_changes_its_address_as_it_is_read_is_known_by_its_new_address() {
    let new = "https://example.com/guide/part";
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    // The page rewrites its address; the reading moves on in the same paragraph.
    h.provider.set_address(&node(20), new);
    h.command("browse.next-word").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    // A page loaded at the new address starts there.
    h.provider.set_gone(&node(20));
    page(&h.provider, 40, new);
    h.loads(40).await;
    h.command("read.line").await;
    assert_eq!(h.last(), "The second paragraph.");
}

#[tokio::test(start_paused = true)]
async fn a_piece_the_page_draws_anew_keeps_the_reading_at_its_place() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "The second paragraph.");
    h.commands("browse.next-word", 2).await;
    assert_eq!(h.last(), "paragraph");
    // The reading rests: where it is is kept.
    tokio::time::sleep(Duration::from_secs(2)).await;
    // The page draws the paragraph anew: another object, in the same place.
    h.provider.draw_anew(&node(20 + SECOND), node(90), "The second paragraph, drawn anew.");
    h.command("read.line").await;
    assert_eq!(h.last(), "The second paragraph, drawn anew.");
    // At the same character, as NVDA keeps the caret: the next word is the one after it.
    h.command("browse.next-word").await;
    assert_eq!(h.last(), "comma");
    h.command("browse.next-word").await;
    assert_eq!(h.last(), "drawn");
    // And drawn anew once more, from the place kept for the new one.
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.provider.draw_anew(&node(90), node(91), "Drawn a third time.");
    h.command("read.line").await;
    assert_eq!(h.last(), "Drawn a third time.");
}
