//! NVDA+K: the destination of the link where the reading is. Once it is
//! said; twice it is shown in a window of its own, which asks what it
//! shows and has it copied, or said where no window can be shown. Against
//! the in-memory provider, with an interface that records what it is asked.
use crate::support::page;
use auri_control::CoreRequest;
use auri_protocol::MessageDescription;
use page::*;

const ADDRESS: &str = "https://example.org/docs?page=2";

fn quiet() -> CoreConfig {
    CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }
}

impl Harness {
    async fn pressed_times(&self, id: &str, repeat: u8) -> String {
        self.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.last()
    }
}

#[tokio::test(start_paused = true)]
async fn the_destination_is_said_once_and_shown_in_a_window_twice_which_copies_it() {
    let h = start_windowed(quiet(), true);
    h.provider.set_address(&node(DOCS), ADDRESS);
    h.focus(DOCS).await;
    assert_eq!(h.pressed_times("read.link-destination", 1).await, ADDRESS);
    let before = h.said().len();
    h.pressed_times("read.link-destination", 2).await;
    assert_eq!(h.opened(), ["message"]);
    assert_eq!(h.said().len(), before, "the window says itself what it is");
    let shown = h.ask(CoreRequest::MessageDescribe).await;
    assert_eq!(shown, Some(MessageDescription { title: "Destination of: Docs".into(), text: ADDRESS.into() }));
    assert!(h.ask(|reply| CoreRequest::MessageCopy { text: ADDRESS.into(), reply }).await);
    assert_eq!(h.copied().as_deref(), Some(ADDRESS));
    assert_eq!(h.last(), "Copied to clipboard");
    // A window opened before copies its own text, not the one shown last.
    assert!(h.ask(|reply| CoreRequest::MessageCopy { text: "https://example.org/older".into(), reply }).await);
    assert_eq!(h.copied().as_deref(), Some("https://example.org/older"));
    // Three times: nothing more, as NVDA.
    let before = h.said().len();
    h.pressed_times("read.link-destination", 3).await;
    assert_eq!((h.said().len(), h.opened().len()), (before, 1));
}

#[tokio::test(start_paused = true)]
async fn not_a_link_and_a_link_that_leads_nowhere_are_said_in_nvda_s_words() {
    let h = start_windowed(quiet(), true);
    h.focus(DOCS).await;
    assert_eq!(h.pressed_times("read.link-destination", 1).await, "Link has no apparent destination");
    h.command("browse.next").await;
    assert_eq!(h.pressed_times("read.link-destination", 1).await, "Not a link.");
    // Nothing shown: there is no window to ask.
    assert!(h.ask(CoreRequest::MessageDescribe).await.is_none());
}

#[tokio::test(start_paused = true)]
async fn a_destination_as_long_as_a_document_is_shown_by_its_start() {
    let h = start_windowed(quiet(), true);
    let long = format!("data:text/plain,{}", "a".repeat(100_000));
    h.provider.set_address(&node(DOCS), &long);
    h.focus(DOCS).await;
    h.pressed_times("read.link-destination", 1).await;
    h.pressed_times("read.link-destination", 2).await;
    let shown = h.ask(CoreRequest::MessageDescribe).await.expect("a message");
    assert_eq!(shown.text.chars().count(), auri_protocol::MAX_MESSAGE);
    assert!(long.starts_with(&shown.text));
}

#[tokio::test(start_paused = true)]
async fn where_no_window_can_be_shown_the_destination_is_said_twice_too() {
    let h = start_windowed(quiet(), false);
    h.provider.set_address(&node(DOCS), ADDRESS);
    h.focus(DOCS).await;
    assert_eq!(h.pressed_times("read.link-destination", 2).await, ADDRESS);
    assert_eq!(h.opened(), ["message"]);
}
