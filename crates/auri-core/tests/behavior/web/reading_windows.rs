//! The windows of browse mode in Auri's interface: the list of elements and
//! looking for text, as the control server asks the state owner for them,
//! and what is done and said when focus comes back to the page. Against
//! the in-memory provider, with an interface that records what it is asked.
use crate::support::page;
use auri_control::CoreRequest;
use auri_protocol::{ElementItem, ElementsAct, ElementsListing, FindDescription, FindRun, RpcError, MAX_LINE};
use page::*;

/// What has the focus in a window of the interface: another application.
fn in_the_window(n: u32) -> NodeId {
    NodeId::new(":1.9", format!("/ui/{n}"), 0)
}

impl Harness {
    /// Focus goes into the window of the interface that was asked for.
    async fn window_has_focus(&self, title: &str) {
        let (app, window, list) = (in_the_window(1), in_the_window(2), in_the_window(3));
        self.provider.add(app.clone(), None, Role::Application, "auri-ui", &[]);
        self.provider.add(window.clone(), Some(&app), Role::Dialog, title, &[]);
        self.provider.add(list.clone(), Some(&window), Role::ListItem, "an item", &[State::Focusable]);
        self.provider.set_focus(&list);
        self.queue.push(AxEvent::now(EventKind::FocusGained(list)));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn list(&self, kind: Option<&str>) -> Result<ElementsListing, RpcError> {
        let kind = kind.map(str::to_string);
        self.ask(|reply| CoreRequest::ElementsList { kind, reply }).await
    }
    async fn act(&self, listing: u64, item: usize, activate: bool) -> Result<(), RpcError> {
        self.ask(|reply| CoreRequest::ElementsAct { act: ElementsAct { listing, item, activate }, reply }).await
    }
    async fn find(&self, text: &str, case_sensitive: bool) -> Result<(), RpcError> {
        let run = FindRun { text: text.into(), case_sensitive };
        self.ask(|reply| CoreRequest::FindRun { run, reply }).await
    }
    async fn described(&self) -> FindDescription {
        self.ask(CoreRequest::FindDescribe).await
    }
    /// What was said from the `n`th thing said on.
    fn said_since(&self, n: usize) -> Vec<String> {
        self.said().into_iter().skip(n).collect()
    }
}

fn labels(listing: &ElementsListing) -> Vec<(String, Option<u32>)> {
    listing.items.iter().map(|i| (i.label.clone(), i.level)).collect()
}

#[tokio::test(start_paused = true)]
async fn the_list_of_elements_is_a_window_that_lists_the_page_it_was_opened_from() {
    let h = start_windowed(CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }, true);
    h.focus(DOCS).await;
    let before = h.said().len();
    h.command("elements.list").await;
    assert_eq!(h.opened(), ["elements"]);
    assert_eq!(h.said().len(), before, "the window says itself what it is");
    assert_eq!(h.layers() & layers::MODAL, 0, "the keys are the window's, not a spoken list's");
    h.window_has_focus("Elements List").await;
    // Opened on links, on the element the reading is on.
    let links = h.list(None).await.expect("the links");
    assert_eq!((links.kind.as_str(), labels(&links), links.selected), ("link", vec![("the manual".into(), None), ("Docs".into(), None)], Some(1)));
    // Headings with their levels, on the one before the reading.
    let headings = h.list(Some("heading")).await.expect("the headings");
    assert_eq!(labels(&headings), [("Welcome".into(), Some(1)), ("Install".into(), Some(2))]);
    assert_eq!(headings.selected, Some(0));
    assert!(headings.listing > links.listing);
    let fields = h.list(Some("form-field")).await.expect("the form fields");
    assert_eq!(labels(&fields), [("Search, edit".into(), None), ("Agree, check box, not checked".into(), None)]);
    // Only the listing given last can be acted on, and only on what it holds.
    assert!(h.act(headings.listing, 1, false).await.is_err(), "not the listing given last");
    assert!(h.act(fields.listing, 9, false).await.is_err(), "no such element");
    let headings = h.list(Some("heading")).await.expect("the headings again");
    // Move to: done when focus is back in the page; a heading is moved to even when asked to be activated.
    h.act(headings.listing, 1, true).await.expect("acted on");
    let closed = h.said().len();
    h.focus(DOCS).await;
    assert_eq!(h.said_since(closed), ["Example - Browser, window", "Install, heading level 2"], "the window the page is in, then the element");
    assert!(h.provider.activated().is_empty());
    // Reading the line is caret movement to NVDA: what it is comes first.
    h.command("read.line").await;
    assert_eq!(h.last(), "heading level 2, Install", "the reading is there");
    // The list opens on the kind acted on last, on the element the reading is on.
    h.command("elements.list").await;
    h.window_has_focus("Elements List").await;
    let again = h.list(None).await.expect("the headings");
    assert_eq!((again.kind.as_str(), again.selected), ("heading", Some(1)));
}

#[tokio::test(start_paused = true)]
async fn activate_presses_a_link_and_cancel_comes_back_quietly() {
    let h = start_windowed(CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }, true);
    h.focus(DOCS).await;
    h.command("browse.previous").await;
    let on_intro = h.last();
    // Cancel: nothing chosen. Back in the page, only the window is said, not
    // the page, nor the mode, and the reading is where it was.
    h.command("elements.list").await;
    h.window_has_focus("Elements List").await;
    let closed = h.said().len();
    h.focus(DOCS).await;
    assert_eq!(h.said_since(closed), ["Example - Browser, window"]);
    h.command("read.line").await;
    assert_eq!(h.last(), on_intro, "the reading stayed where it was");
    // What is chosen after focus came back is done at once.
    h.command("elements.list").await;
    h.window_has_focus("Elements List").await;
    let links = h.list(Some("link")).await.expect("the links");
    assert_eq!(links.selected, Some(0), "the link in the line the reading is on");
    h.focus(DOCS).await;
    h.act(links.listing, 0, true).await.expect("acted on");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.provider.activated(), [node(MANUAL)]);
    // The window is gone: it cannot be acted on again, nor listed.
    assert!(h.act(links.listing, 0, true).await.is_err());
    assert!(h.list(None).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn what_is_chosen_waits_for_the_page_only_for_a_while() {
    let h = start_windowed(CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }, true);
    h.focus(DOCS).await;
    h.command("elements.list").await;
    h.window_has_focus("Elements List").await;
    let links = h.list(None).await.expect("the links");
    h.act(links.listing, 0, false).await.expect("acted on");
    // Focus does not come back to the page in time: nothing is done when it does later.
    tokio::time::sleep(Duration::from_secs(6)).await;
    h.command("speech.stop").await;
    let later = h.said().len();
    h.focus(DOCS).await;
    assert!(!h.said_since(later).iter().any(|s| s.contains("the manual")), "{:?}", h.said_since(later));
}

#[tokio::test(start_paused = true)]
async fn find_is_a_window_and_the_reading_goes_to_the_start_of_what_was_found() {
    let h = start_windowed(CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }, true);
    h.focus(DOCS).await;
    h.command("browse.top").await;
    h.command("find.start").await;
    assert_eq!(h.opened(), ["find"]);
    assert_eq!(h.described().await, FindDescription { text: String::new(), case_sensitive: false, history: Some(Vec::new()) });
    h.window_has_focus("Find").await;
    h.find("SCREEN", false).await.expect("looked for");
    let closed = h.said().len();
    h.focus(DOCS).await;
    assert_eq!(h.said_since(closed), ["Example - Browser, window", "screen. See, link, the manual, for more."]);
    // The reading is at the start of what was found; nothing is selected.
    h.command("browse.next-character").await;
    assert_eq!(h.last(), "c");
    h.command("select.copy").await;
    assert_eq!(h.last(), "No selection");
    // The window starts with what was looked for last, and the history.
    assert_eq!(h.described().await, FindDescription { text: "SCREEN".into(), case_sensitive: false, history: Some(vec!["SCREEN".into()]) });
    // Capitals count: "Screen" is not in the page. A window says so, Auri does not.
    h.command("find.start").await;
    h.window_has_focus("Find").await;
    h.find("Screen", true).await.expect("looked for");
    let closed = h.said().len();
    h.focus(DOCS).await;
    assert_eq!(h.opened(), ["find", "find", "not-found"]);
    assert_eq!(h.said_since(closed), ["Example - Browser, window"], "the message is the window's");
    // Find next takes the text and the capitals of last time; the history has it once.
    let before = h.said().len();
    h.command("find.next").await;
    assert_eq!(h.opened(), ["find", "find", "not-found", "not-found"], "not found again");
    assert_eq!(h.said().len(), before, "the message is the window's");
    let described = h.described().await;
    assert_eq!((described.text.as_str(), described.case_sensitive), ("Screen", true));
    assert_eq!(described.history, Some(vec!["Screen".to_string()]), "once, whatever its capitals");
}

#[tokio::test(start_paused = true)]
async fn finding_again_starts_past_the_reading_and_back_before_it() {
    let h = start_windowed(CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }, true);
    // Each place the text is in reads otherwise.
    h.provider.set_content(&node(LONG), "One lazy dog. Two lazy cats. Three lazy owls.");
    h.focus(DOCS).await;
    h.command("browse.top").await;
    h.command("find.start").await;
    h.window_has_focus("Find").await;
    h.find("lazy", false).await.expect("looked for");
    h.focus(DOCS).await;
    assert_eq!(h.last(), "lazy dog. Two lazy cats. Three lazy owls.");
    // A selection there is let go of without a word.
    h.command("select.next-word").await;
    let before = h.said().len();
    h.command("find.next").await;
    assert_eq!(h.said_since(before), ["lazy cats. Three lazy owls."], "the next one, and nothing of the selection");
    h.command("select.copy").await;
    assert_eq!(h.last(), "No selection");
    // The place the reading is on is not found again, either way.
    h.command("find.next").await;
    assert_eq!(h.last(), "lazy owls.");
    h.command("find.previous").await;
    assert_eq!(h.last(), "lazy cats. Three lazy owls.");
    h.command("find.previous").await;
    assert_eq!(h.last(), "lazy dog. Two lazy cats. Three lazy owls.");
    assert_eq!(h.opened(), ["find"], "each was found");
    let before = h.said().len();
    h.command("find.previous").await;
    assert_eq!(h.opened(), ["find", "not-found"], "nothing before the first");
    assert_eq!(h.said().len(), before, "the message is the window's");
}

#[tokio::test(start_paused = true)]
async fn without_the_search_history_nothing_is_kept_but_the_last_text() {
    let mut cfg = CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() };
    cfg.browse.find_history = false;
    let h = start_windowed(cfg, true);
    h.focus(DOCS).await;
    h.command("find.start").await;
    h.window_has_focus("Find").await;
    h.find("manual", false).await.expect("looked for");
    h.focus(DOCS).await;
    assert_eq!(h.described().await, FindDescription { text: "manual".into(), case_sensitive: false, history: None });
    // An empty text is not looked for, nor remembered.
    h.command("find.start").await;
    h.window_has_focus("Find").await;
    h.find("", false).await.expect("nothing to look for");
    h.focus(DOCS).await;
    assert_eq!(h.described().await.text, "manual");
}

#[tokio::test(start_paused = true)]
async fn where_no_window_can_be_shown_the_list_and_the_prompt_are_spoken() {
    let h = start_windowed(CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }, false);
    h.focus(DOCS).await;
    h.command("elements.list").await;
    assert_eq!(h.opened(), ["elements"], "a window was asked for");
    assert_eq!(h.last(), "Elements list. Links, 2 items. Docs, 2 of 2");
    assert_eq!(h.layers(), layers::MODAL);
    assert!(h.list(None).await.is_err(), "there is no window to list for");
    h.command("modal.cancel").await;
    h.command("find.start").await;
    assert_eq!(h.last(), "Type the text you wish to find");
    h.type_text("nowhere").await;
    h.command("modal.accept").await;
    assert_eq!(h.last(), "text \"nowhere\" not found");
    assert_eq!(h.opened(), ["elements", "find", "not-found"]);
}

#[tokio::test(start_paused = true)]
async fn a_window_that_does_not_come_is_spoken_instead() {
    let h = start_windowed(CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }, true);
    h.focus(DOCS).await;
    // The interface took the request, but no window asks for anything, and the focus stays in the page.
    let before = h.said().len();
    h.command("elements.list").await;
    assert_eq!(h.said().len(), before, "nothing yet: the window may still come");
    tokio::time::sleep(Duration::from_secs(3)).await;
    h.command("speech.stop").await;
    assert_eq!(h.last(), "Elements list. Links, 2 items. Docs, 2 of 2", "spoken instead");
    assert_eq!(h.layers(), layers::MODAL);
    assert!(h.list(None).await.is_err(), "a window that comes now gets nothing");
    h.command("modal.cancel").await;
    // A window that asks in time is not spoken over, however long it stays open.
    h.command("find.start").await;
    assert!(h.described().await.history.is_some());
    tokio::time::sleep(Duration::from_secs(5)).await;
    h.command("speech.stop").await;
    assert_ne!(h.last(), "Type the text you wish to find");
    assert_eq!(h.layers() & layers::MODAL, 0, "the keys are not those of a spoken prompt");
}

#[tokio::test(start_paused = true)]
async fn the_list_fits_on_a_line_of_the_protocol_whatever_the_names_are_made_of() {
    let h = start_windowed(CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }, true);
    // Names of quotes, which are escaped on the line, and a control character, which says nothing.
    for n in 0..400 {
        h.provider.add(node(1000 + n), Some(&node(DOCUMENT)), Role::Link, &format!("{}\u{1}{n}", "\"".repeat(190)), &[State::Focusable]);
    }
    h.focus(DOCS).await;
    h.command("elements.list").await;
    h.window_has_focus("Elements List").await;
    let links = h.list(None).await.expect("the links");
    let used: usize = links.items.iter().map(ElementItem::encoded_len).sum();
    assert!(used <= MAX_LINE * 3 / 4, "{used} bytes for {} links", links.items.len());
    assert!(links.more, "more than were listed");
    assert_eq!(links.items[2].label, format!("{} 0", "\"".repeat(190)), "the control character is a space");
}

#[tokio::test(start_paused = true)]
async fn a_page_that_cannot_be_read_is_said_and_its_window_no_longer_waited_for() {
    let h = start_windowed(CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }, true);
    h.focus(DOCS).await;
    // The window asks for the first listing: Auri says why there is none, and the window is not shown.
    h.command("elements.list").await;
    h.provider.set_unresponsive(&node(DOCUMENT).app, true);
    let before = h.said().len();
    assert!(h.list(None).await.is_err());
    assert_eq!(h.said_since(before), ["The application is not responding"]);
    h.provider.set_unresponsive(&node(DOCUMENT).app, false);
    assert!(h.list(None).await.is_err(), "the window is not waited for");
    // Nothing is spoken instead of it later.
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.said().len(), before + 1);
    // An open window asks for another kind: the same, and it closes.
    h.command("elements.list").await;
    h.window_has_focus("Elements List").await;
    let links = h.list(None).await.expect("the links");
    h.provider.set_unresponsive(&node(DOCUMENT).app, true);
    assert!(h.list(Some("heading")).await.is_err());
    assert_eq!(h.last(), "The application is not responding");
    h.provider.set_unresponsive(&node(DOCUMENT).app, false);
    assert!(h.act(links.listing, 0, false).await.is_err(), "the window is no longer Auri's");
}
