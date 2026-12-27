//! Going back to a page the browser kept: Chromium puts the page back in its
//! window as it was and reports that it has loaded, but no focus, neither of
//! the page nor of the link in it that has the focus still. The page that was
//! left is out of the window and goes on answering for a while.
use crate::support::pages as support;
use support::*;

const NEXT: &str = "https://example.com/next";

/// The page 20 with its second link followed to the page 40, where the
/// reading is; what the browser has of 20 is out of its window.
async fn followed(cfg: CoreConfig) -> Harness {
    let h = start(cfg);
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("nav.link.next", 2).await;
    assert_eq!(h.last(), "Elsewhere, link");
    h.command("browse.activate").await;
    h.provider.put_under(&node(20), None);
    page(&h.provider, 40, NEXT);
    h.provider.update(&node(40), |s| s.name = "Next".into());
    h.loads(40).await;
    assert!(h.said().iter().any(|s| s == "Next, document"), "{:?}", h.said());
    h
}

/// The browser goes back to the page 20: only its load is reported.
async fn back(h: &Harness) {
    h.provider.put_under(&node(40), None);
    h.provider.put_under(&node(20), Some(&node(2)));
    h.provider.set_focus(&node(20 + ELSEWHERE));
    h.push(EventKind::DocumentLoaded(node(20))).await;
}

#[tokio::test(start_paused = true)]
async fn a_page_gone_back_to_is_come_to_without_a_focus_report() {
    let h = followed(quiet()).await;
    let before = h.said().len();
    back(&h).await;
    assert_eq!(h.said_since(before), ["Guide, document. Elsewhere, link"]);
    // The keys read the page that is there now, from where the reading was in it.
    h.command("read.line").await;
    assert_eq!(h.last(), "link, Elsewhere");
    h.command("browse.next").await;
    assert_eq!(h.last(), "heading level 2, Later part");
}

#[tokio::test(start_paused = true)]
async fn a_page_gone_back_to_starts_where_the_reading_was_not_where_its_focus_was_left() {
    let h = followed(quiet()).await;
    back(&h).await;
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "Search, edit");
    tokio::time::sleep(Duration::from_secs(2)).await;
    // Forward, and back once more: the link has the focus in it still.
    h.provider.put_under(&node(20), None);
    h.provider.put_under(&node(40), Some(&node(2)));
    h.provider.set_focus(&node(40));
    h.push(EventKind::DocumentLoaded(node(40))).await;
    assert_eq!(h.last(), "Next, document");
    back(&h).await;
    h.command("read.line").await;
    assert_eq!(h.last(), "Search, edit");
}

#[tokio::test(start_paused = true)]
async fn a_page_gone_back_to_is_read_on_as_any_page_that_has_loaded() {
    let h = followed(CoreConfig::default()).await;
    let before = h.said().len();
    back(&h).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let said = h.said_since(before);
    assert_eq!(said, ["Guide, document. Elsewhere, link", "link, Elsewhere", "heading level 2, Later part", "Search, edit", "The end."]);
}

#[tokio::test(start_paused = true)]
async fn a_focus_report_that_comes_with_the_load_is_said_once() {
    let h = followed(quiet()).await;
    let before = h.said().len();
    h.provider.put_under(&node(40), None);
    h.provider.put_under(&node(20), Some(&node(2)));
    h.provider.set_focus(&node(20));
    h.queue.push(AxEvent::now(EventKind::DocumentLoaded(node(20))));
    tokio::time::sleep(Duration::from_millis(30)).await;
    h.push(EventKind::FocusGained(node(20))).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said_since(before).iter().filter(|s| s.starts_with("Guide, document")).count(), 1, "{:?}", h.said_since(before));
}

#[tokio::test(start_paused = true)]
async fn a_page_that_loads_beside_the_one_being_read_is_not_come_to() {
    // Another tab, a side bar: the page being read is in its window still.
    let h = followed(quiet()).await;
    let before = h.said().len();
    h.provider.put_under(&node(20), Some(&node(2)));
    h.push(EventKind::DocumentLoaded(node(20))).await;
    // A frame of the page being read.
    document(&h.provider, 60, "https://example.com/frame");
    h.provider.put_under(&node(60), Some(&node(40)));
    h.push(EventKind::DocumentLoaded(node(60))).await;
    // A page that is not in the window, or not on screen, though the one read has gone.
    h.provider.put_under(&node(20), None);
    h.provider.put_under(&node(40), None);
    h.push(EventKind::DocumentLoaded(node(20))).await;
    h.provider.put_under(&node(20), Some(&node(2)));
    h.provider.update(&node(20), |s| s.states = s.states.without(State::Showing));
    h.push(EventKind::DocumentLoaded(node(20))).await;
    assert!(h.said_since(before).is_empty(), "{:?}", h.said_since(before));
}

#[tokio::test(start_paused = true)]
async fn a_page_gone_back_to_is_come_to_whatever_else_loads_at_the_same_time() {
    let h = followed(quiet()).await;
    let before = h.said().len();
    h.provider.put_under(&node(40), None);
    h.provider.put_under(&node(20), Some(&node(2)));
    h.provider.set_focus(&node(20 + ELSEWHERE));
    // A frame of the page, and a page in a tab that is not in front, right before it and right after it.
    document(&h.provider, 60, "https://example.com/frame");
    h.provider.put_under(&node(60), Some(&node(20)));
    document(&h.provider, 80, "https://example.com/tab");
    h.provider.update(&node(80), |s| s.states = s.states.without(State::Showing));
    for loaded in [80, 20, 60, 80] {
        h.queue.push(AxEvent::now(EventKind::DocumentLoaded(node(loaded))));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said_since(before), ["Guide, document. Elsewhere, link"]);
}

#[tokio::test(start_paused = true)]
async fn a_page_gone_back_to_while_the_user_is_elsewhere_says_nothing() {
    // In the address bar, which the page does not take the focus from.
    let h = followed(quiet()).await;
    h.focus(BAR).await;
    let before = h.said().len();
    h.provider.put_under(&node(40), None);
    h.provider.put_under(&node(20), Some(&node(2)));
    h.push(EventKind::DocumentLoaded(node(20))).await;
    assert!(h.said_since(before).is_empty(), "{:?}", h.said_since(before));
}
