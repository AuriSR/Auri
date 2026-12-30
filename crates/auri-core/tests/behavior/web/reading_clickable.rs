//! "clickable" where the reading enters the outermost element whose first
//! action is a click and that says nothing else of itself (NVDA's
//! `inClickable` in `getTextInfoSpeech`, told here from the click action
//! of the element), and what that costs. Against the in-memory
//! provider.
use crate::support::page;
use page::*;

const PANEL: u32 = 60;
const CLICK: u32 = 61;
const ALSO: u32 = 62;
const PLAIN: u32 = 63;
const FRUIT: u32 = 64;
const LAST: u32 = 67;

/// After the end of the page: a section the page does something with when
/// it is clicked, holding two paragraphs (the first clickable too); a plain
/// paragraph; a clickable list of two; a last paragraph.
fn with_clickables(h: &Harness) {
    let p = &h.provider;
    let document = node(DOCUMENT);
    let panel = p.add(node(PANEL), Some(&document), Role::Section, "", &[]);
    p.set_actions(&panel, &["click"]);
    p.add(node(CLICK), Some(&panel), Role::Paragraph, "Click this text", &[]);
    p.set_actions(&node(CLICK), &["click"]);
    p.add(node(ALSO), Some(&panel), Role::Paragraph, "And this.", &[]);
    p.add(node(PLAIN), Some(&document), Role::Paragraph, "Plain.", &[]);
    let fruit = p.add(node(FRUIT), Some(&document), Role::List, "", &[]);
    p.update(&fruit, |s| s.child_count = 2);
    p.set_actions(&fruit, &["click"]);
    p.add(node(65), Some(&fruit), Role::ListItem, "apple", &[]);
    p.add(node(66), Some(&fruit), Role::ListItem, "pear", &[]);
    p.add(node(LAST), Some(&document), Role::Paragraph, "Last.", &[]);
}

#[tokio::test(start_paused = true)]
async fn the_outermost_element_entered_that_does_something_when_clicked_says_so() {
    let h = start();
    with_clickables(&h);
    h.focus(END).await;
    let mut said = Vec::new();
    for _ in 0..6 {
        h.command("browse.next").await;
        said.push(h.last());
    }
    assert_eq!(
        said,
        [
            // Once, for the section: the paragraph inside it is clickable too.
            "clickable, Click this text",
            // Inside it still: nothing is entered.
            "And this.",
            "Plain.",
            // A container that says what it is says it among its states.
            "list, clickable, with 2 items, apple",
            "pear",
            "out of list, Last.",
        ]
    );
    // Back up into the section from below, by character.
    h.command("browse.top").await;
    h.command("browse.bottom").await;
    h.commands("browse.previous", 3).await;
    h.command("browse.previous-character").await;
    assert_eq!(h.last(), "clickable, dot");
}

#[tokio::test(start_paused = true)]
async fn only_what_is_entered_and_may_be_clickable_is_asked() {
    let h = start();
    with_clickables(&h);
    h.provider.set_actions(&node(DOCS), &["click"]);
    h.focus(END).await;
    // Into the section: it and the paragraph, one question each, at once.
    h.command("browse.next").await;
    assert_eq!(h.provider.clicks_asked(), [node(PANEL), node(CLICK)]);
    // To the paragraph beside it: that paragraph only.
    h.command("browse.next").await;
    assert_eq!(h.provider.clicks_asked()[2..], [node(ALSO)]);
    // A link is plainly clickable: neither asked nor said so.
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "link, Docs");
    assert!(!h.provider.clicks_asked().contains(&node(DOCS)));
    // Without context, nothing is asked.
    let h = start_as(CoreConfig {
        announce_lifecycle: false,
        read_on_load: false,
        settings: auri_rules::Settings { context: false, ..Default::default() },
        ..Default::default()
    });
    with_clickables(&h);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Click this text");
    assert!(h.provider.clicks_asked().is_empty());
    // With NVDA's Document Formatting setting "Clickable" off: neither said nor asked.
    let h = start_as(CoreConfig {
        announce_lifecycle: false,
        read_on_load: false,
        formatting: auri_control::FormattingSettings { clickable: false, ..Default::default() },
        ..Default::default()
    });
    with_clickables(&h);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Click this text");
    h.commands("browse.next", 3).await;
    assert_eq!(h.last(), "list with 2 items, apple");
    assert!(h.provider.clicks_asked().is_empty());
}

#[tokio::test(start_paused = true)]
async fn turkish_says_clickable_in_nvda_s_turkish_word() {
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, language: auri_i18n::Language::Turkish, ..Default::default() });
    with_clickables(&h);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "tıklanabilir, Click this text");
}

#[tokio::test(start_paused = true)]
async fn enter_on_what_does_nothing_when_pressed_clicks_it_at_its_middle() {
    let h = start();
    with_clickables(&h);
    // "Plain." does nothing when pressed, and is on the screen.
    h.provider.set_inert(&node(PLAIN));
    h.provider.set_rect(&node(PLAIN), 10, 20, 100, 31);
    h.focus(END).await;
    h.commands("browse.next", 3).await;
    assert_eq!(h.last(), "Plain.");
    let before = h.said().len();
    h.command("browse.activate").await;
    // NVDA's `_activateNVDAObject`: the middle of where it is, rounded.
    assert_eq!(h.provider.pointer_events(), [(node(PLAIN), 60, 36, auri_ax::PointerAction::LeftClick)]);
    assert_eq!(h.said().len(), before, "a click is said by what it changes, not by a message");
}

#[tokio::test(start_paused = true)]
async fn what_is_not_on_the_screen_leaves_enter_to_what_it_is_in() {
    let h = start();
    with_clickables(&h);
    // "And this." does nothing when pressed and has no place on the
    // screen: the section it is in is pressed instead.
    h.provider.set_inert(&node(ALSO));
    h.focus(END).await;
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "And this.");
    h.command("browse.activate").await;
    assert_eq!(h.provider.activated(), [node(PANEL)]);
    assert!(h.provider.pointer_events().is_empty());
}

#[tokio::test(start_paused = true)]
async fn enter_where_nothing_can_be_pressed_or_clicked_says_so() {
    let h = start();
    with_clickables(&h);
    // Nothing to press, no place on the screen, and the document around it is never pressed.
    h.provider.set_inert(&node(PLAIN));
    h.focus(END).await;
    h.commands("browse.next", 3).await;
    h.command("browse.activate").await;
    assert_eq!(h.last(), "Nothing to activate here");
    assert!(h.provider.activated().is_empty());
    // On the screen, where the pointer cannot be moved (a session that does not let Auri): the same.
    h.provider.set_rect(&node(PLAIN), 10, 20, 100, 30);
    h.provider.refuse_pointer();
    let before = h.said().len();
    h.command("browse.activate").await;
    let said = h.said();
    assert_eq!(said[before..], ["Nothing to activate here"], "said again for this Enter");
    assert!(h.provider.pointer_events().is_empty());
}

#[tokio::test(start_paused = true)]
async fn enter_never_clicks_where_auri_may_not_move_the_pointer() {
    // A Wayland session: Auri does not move the pointer there.
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, wayland: true, ..Default::default() });
    h.provider.without_pointer();
    with_clickables(&h);
    h.provider.set_inert(&node(PLAIN));
    h.provider.set_rect(&node(PLAIN), 10, 20, 100, 30);
    h.focus(END).await;
    h.commands("browse.next", 3).await;
    h.command("browse.activate").await;
    assert!(h.provider.pointer_events().is_empty());
    assert_eq!(h.last(), "Nothing to activate here");
}
