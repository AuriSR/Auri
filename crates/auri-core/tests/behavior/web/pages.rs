//! What browse mode knows of a page, as the Windows screen reader keeps it:
//! a page still loading, a page that has loaded read once all of it
//! answers, the page read anew, the browser's caret, a dialog
//! read as a document of its own, a link to a place in the same page, and the
//! settings of browse mode on page load and of automatic focus mode. Where
//! the reading was in a page of the same address is in `pages_kept.rs`.
use crate::support::pages as support;
use support::*;

#[tokio::test(start_paused = true)]
async fn a_page_that_loads_again_because_the_pointer_asked_where_a_character_is_says_nothing() {
    // Chromium builds its tree anew, busy and loaded, the first time it is asked that.
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.provider.set_window(9, &node(2));
    h.provider.set_rect(&node(20), 0, 0, 1000, 800);
    h.provider.set_rect(&node(20 + FIRST), 0, 40, 400, 20);
    h.point(9, 10, 45).await;
    assert_eq!(h.last(), "The first paragraph.");
    let before = h.said().len();
    h.push(EventKind::DocumentLoaded(node(20))).await;
    assert!(h.said_since(before).is_empty(), "{:?}", h.said_since(before));
}

#[tokio::test(start_paused = true)]
async fn a_page_still_loading_a_second_later_says_so() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.provider.update(&node(20), |s| s.states = s.states.with(State::Busy));
    h.focus(20).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.last(), "Loading document...");
    // Nothing of a kind yet while it loads; when it has loaded, there is none.
    h.command("nav.button.next").await;
    assert_eq!(h.last(), "Loading");
    h.provider.update(&node(20), |s| s.states = s.states.without(State::Busy));
    h.push(EventKind::DocumentLoaded(node(20))).await;
    h.command("nav.button.next").await;
    assert_eq!(h.last(), "No next button");
    // A page that loads within the second says nothing of it.
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.provider.update(&node(20), |s| s.states = s.states.with(State::Busy));
    h.focus(20).await;
    h.push(EventKind::DocumentLoaded(node(20))).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!h.said().iter().any(|s| s == "Loading document..."), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_page_that_has_loaded_is_read_once_all_of_it_answers() {
    // Firefox reports the load with the focus of the page, in either order,
    // a few milliseconds before all of the page answers: until then its
    // first heading has no text, and nothing is reported when it has.
    for focus_first in [true, false] {
        let h = start(CoreConfig::default());
        page(&h.provider, 20, ADDRESS);
        h.provider.update(&node(20 + WELCOME), |s| s.name = String::new());
        h.provider.set_focus(&node(20));
        let (focus, loaded) = (EventKind::FocusGained(node(20)), EventKind::DocumentLoaded(node(20)));
        let (first, then) = if focus_first { (focus, loaded) } else { (loaded, focus) };
        h.queue.push(AxEvent::now(first));
        h.queue.push(AxEvent::now(then));
        tokio::time::sleep(Duration::from_millis(5)).await;
        h.provider.update(&node(20 + WELCOME), |s| s.name = "Welcome".into());
        tokio::time::sleep(Duration::from_secs(2)).await;
        let said = h.said();
        assert_eq!(said.get(1).map(String::as_str), Some("heading level 1, Welcome"), "focus first: {focus_first}, {said:?}");
        assert_eq!(said.last().map(String::as_str), Some("The end."));
    }
}

#[tokio::test(start_paused = true)]
async fn a_page_that_was_read_is_not_read_again_when_focus_comes_back_to_it() {
    // Chromium says once more that the page has loaded while a menu of its window is open.
    let h = start(CoreConfig::default());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.last(), "The end.");
    h.focus(BAR).await;
    h.push(EventKind::DocumentLoaded(node(20))).await;
    let before = h.said().len();
    h.focus(20).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.said_since(before), ["Guide, document"]);
}

#[tokio::test(start_paused = true)]
async fn refresh_reads_the_page_anew_and_says_the_line_where_the_reading_is() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    h.provider.update(&node(20 + SECOND), |s| s.name = "The second paragraph, changed.".into());
    let before = h.said().len();
    h.command("browse.refresh").await;
    assert_eq!(h.said_since(before), ["Refreshed", "The second paragraph, changed."]);
    assert_eq!(h.provider.refreshed(), [node(20)]);
    // A page read when it had loaded that loads again was refreshed too.
    let before = h.said().len();
    h.push(EventKind::DocumentLoaded(node(20))).await;
    assert_eq!(h.said_since(before), ["Refreshed", "The second paragraph, changed."]);
    // Outside a document there is nothing to refresh.
    h.focus(BAR).await;
    h.command("browse.refresh").await;
    assert_eq!(h.last(), "Not in a document");
}

#[tokio::test(start_paused = true)]
async fn another_page_loaded_in_the_same_document_is_read_from_its_top() {
    // MSHTML's pages under Wine keep their document from one page to the next.
    let h = start(CoreConfig::default());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    h.provider.set_address(&node(20), "https://example.com/next");
    h.provider.update(&node(20 + WELCOME), |s| s.name = "Thanks".into());
    let before = h.said().len();
    h.push(EventKind::DocumentLoaded(node(20))).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let said = h.said_since(before);
    assert!(!said.iter().any(|s| s == "Refreshed"), "{said:?}");
    assert_eq!(said.first().map(String::as_str), Some("heading level 1, Thanks"), "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn the_reading_follows_the_caret_of_the_browser_to_its_line() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    // A link to a place in the page was followed: the browser focuses the
    // document, which says nothing, and puts its caret on the place.
    h.focus(20).await;
    assert_eq!(h.last(), "heading level 1, Welcome");
    h.push(caret(20 + LATER)).await;
    assert_eq!(h.last(), "heading level 2, Later part");
    h.command("browse.next").await;
    assert_eq!(h.last(), "Search, edit");
    // On the line the reading is on: nothing; outside the document: nothing.
    let before = h.said().len();
    h.push(caret(20 + SEARCH)).await;
    h.push(caret(BAR)).await;
    assert_eq!(h.said().len(), before);
    // The caret of a field that has no focus is no place to read.
    h.command("browse.top").await;
    let before = h.said().len();
    h.push(caret(20 + SEARCH)).await;
    assert_eq!(h.said().len(), before);
    // In focus mode the caret is the page's own.
    h.command("mode.toggle").await;
    let before = h.said().len();
    h.push(caret(20 + WELCOME)).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn a_caret_that_comes_with_a_focus_report_is_left_to_the_focus() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    // Chromium moves its caret into a field just before it reports the field's focus.
    let before = h.said().len();
    h.queue.push(AxEvent::now(caret(20 + SEARCH)));
    tokio::time::sleep(Duration::from_millis(10)).await;
    h.focus(20 + SEARCH).await;
    assert_eq!(h.said_since(before), ["Search, edit", "Focus mode"]);
}

#[tokio::test(start_paused = true)]
async fn where_the_caret_went_while_focus_was_away_is_where_the_reading_goes_back_to() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    // The browser's find bar has focus and selects a match in the page.
    h.focus(BAR).await;
    let before = h.said().len();
    h.push(caret(20 + LATER)).await;
    assert_eq!(h.said().len(), before, "the page is not read while focus is in the find bar");
    h.focus(20).await;
    assert_eq!(h.last(), "heading level 2, Later part");
    h.command("browse.next").await;
    assert_eq!(h.last(), "Search, edit");
    // Where the caret went in one program is nothing to a page of another.
    h.focus(BAR).await;
    h.push(caret(20 + END)).await;
    let other = |n: u32| NodeId::new(":1.9", format!("/reader/{n}"), 0);
    let app = h.provider.add(other(1), None, Role::Application, "Reader", &[]);
    let window = h.provider.add(other(2), Some(&app), Role::Window, "Book - Reader", &[]);
    let book = h.provider.add(other(3), Some(&window), Role::Document, "Book", &[State::Focusable]);
    h.provider.add(other(4), Some(&book), Role::Paragraph, "A page of the book.", &[]);
    h.provider.set_focus(&book);
    h.push(EventKind::FocusGained(book)).await;
    assert!(!h.provider.positions_asked().contains(&node(20 + END)), "{:?}", h.provider.positions_asked());
}

#[tokio::test(start_paused = true)]
async fn a_link_to_a_place_in_the_same_page_is_said_as_any_link() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.command("browse.top").await;
    h.commands("browse.next", 3).await;
    assert_eq!(h.last(), "Go to the, link, later part, now.");
    h.command("browse.top").await;
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "later part, link");
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "Elsewhere, link");
    h.focus(20 + LATER_LINK).await;
    assert_eq!(h.last(), "later part, link");
    // The first focus in a page just come to; the page's address is asked for once.
    let h = start(quiet());
    page(&h.provider, 40, ADDRESS);
    h.focus(40 + LATER_LINK).await;
    assert!(h.last().ends_with("later part, link"), "{}", h.last());
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "Elsewhere, link");
    assert_eq!(h.provider.addresses_asked(), 1);
}

/// A page with a dialog in it.
fn page_with_dialog(p: &MockProvider) {
    let d = p.add(node(20), Some(&node(2)), Role::Document, "Shop", &[State::Focusable]);
    p.set_address(&d, ADDRESS);
    p.add(node(21), Some(&d), Role::Heading, "Shop", &[]);
    p.update(&node(21), |s| s.level = Some(1));
    p.add(node(22), Some(&d), Role::Button, "Open settings", &[State::Focusable]);
    let dialog = p.add(node(30), Some(&d), Role::Dialog, "Settings", &[]);
    p.add(node(31), Some(&dialog), Role::Heading, "Settings", &[]);
    p.update(&node(31), |s| s.level = Some(2));
    p.add(node(32), Some(&dialog), Role::Paragraph, "Choose how pages are read.", &[]);
    p.add(node(33), Some(&dialog), Role::CheckBox, "Read aloud", &[State::Focusable]);
    p.add(node(34), Some(&dialog), Role::Button, "Close", &[State::Focusable]);
    p.add(node(40), Some(&d), Role::Heading, "After the dialog", &[]);
    p.update(&node(40), |s| s.level = Some(2));
}

#[tokio::test(start_paused = true)]
async fn a_dialog_on_a_page_is_read_as_a_document_of_its_own() {
    let h = start(quiet());
    page_with_dialog(&h.provider);
    h.focus(22).await;
    assert_eq!(h.last(), "Guide - Browser, window. Shop, document. Open settings, button");
    // Focus moves into the dialog: the mode is the same, and is not said again.
    h.focus(33).await;
    assert!(h.last().ends_with("Read aloud, check box, not checked"), "{}", h.last());
    assert_eq!(h.layers() & layers::MOVE, layers::MOVE, "browse mode in the dialog");
    // The arrows and the edges of the document are the dialog's.
    h.command("browse.top").await;
    assert_eq!(h.last(), "heading level 2, Settings");
    h.command("browse.previous").await;
    assert_eq!(h.last(), "heading level 2, Settings");
    h.command("browse.bottom").await;
    assert_eq!(h.last(), "button, Close");
    h.command("browse.next").await;
    assert_eq!(h.last(), "button, Close");
    // So is quick navigation.
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "No next heading");
    h.command("nav.heading.previous").await;
    assert_eq!(h.last(), "Settings, heading level 2");
    h.command("nav.button.previous").await;
    assert_eq!(h.last(), "No previous button");
    // Back on the page, the page is the document again.
    h.focus(22).await;
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "Settings, heading level 2");
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "After the dialog, heading level 2");
    // Browse mode all along: never told (it is the mode told last, from the start).
    assert_eq!(h.said().iter().filter(|s| *s == "Browse mode").count(), 0, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn with_browse_mode_on_page_load_off_a_page_starts_in_focus_mode() {
    let mut cfg = quiet();
    cfg.browse.on_page_load = false;
    let h = start(cfg);
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    assert_eq!(h.last(), "Focus mode");
    assert_eq!(h.layers() & layers::MOVE, 0, "the keys are the page's");
    // Focus moving onto a link does not bring browse mode.
    h.focus(20 + ELSEWHERE).await;
    assert_eq!(h.layers() & layers::MOVE, 0);
    // Chosen by hand, browse mode follows the focus from then on.
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Browse mode");
    h.focus(20 + SEARCH).await;
    assert_eq!(h.last(), "Focus mode");
    h.focus(20 + ELSEWHERE).await;
    assert_eq!(h.last(), "Browse mode");
    // Another page starts in focus mode again.
    page(&h.provider, 60, "https://example.com/next");
    h.loads(60).await;
    assert_eq!(h.last(), "Focus mode");
}

#[tokio::test(start_paused = true)]
async fn with_focus_mode_on_focus_change_off_focus_does_not_switch_the_mode() {
    let mut cfg = quiet();
    cfg.browse.focus_mode_on_focus_change = false;
    let h = start(cfg);
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    assert_eq!(h.last(), "Guide - Browser, window. Guide, document");
    h.focus(20 + SEARCH).await;
    assert_eq!(h.last(), "Search, edit");
    assert_eq!(h.layers() & layers::MOVE, layers::MOVE, "still browse mode");
    // Enter on the field still gives it focus mode.
    h.command("browse.activate").await;
    assert_eq!(h.last(), "Focus mode");
    h.command("mode.browse").await;
    assert_eq!(h.last(), "Browse mode");
}

#[tokio::test(start_paused = true)]
async fn with_focus_mode_on_caret_move_the_reading_onto_a_field_gives_it_focus_mode() {
    let h = start(quiet());
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.focus(20 + LATER_LINK).await;
    h.commands("browse.next", 3).await;
    assert_eq!(h.last(), "Search, edit");
    assert!(!h.provider.focus_grabs().contains(&node(20 + SEARCH)), "off by default");
    let mut cfg = quiet();
    cfg.browse.focus_mode_on_caret_move = true;
    let h = start(cfg);
    page(&h.provider, 20, ADDRESS);
    h.loads(20).await;
    h.focus(20 + LATER_LINK).await;
    h.commands("browse.next", 3).await;
    assert_eq!(h.last(), "Search, edit");
    assert_eq!(h.provider.focus_grabs().last(), Some(&node(20 + SEARCH)));
    // The field's focus report switches to focus mode; the field is not said again.
    let before = h.said().len();
    h.focus(20 + SEARCH).await;
    assert_eq!(h.said_since(before), ["Focus mode"]);
    assert_eq!(h.layers() & layers::MOVE, 0);
}
