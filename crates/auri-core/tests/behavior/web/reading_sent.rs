//! The containers said where the reading is sent: by a single key, past
//! the end of a container, from the list of elements, to text that Find
//! found; and what a landmark is, in its kind, on its single key and on
//! focus. As NVDA says them: quick navigation (`OutputReason.QUICKNAV`) and
//! the end of a container (`FOCUS`) say the containers entered with their
//! names and none left, the element's text first; Find (`doFindText`, with
//! `CARET`) says those left and entered and what the piece is first.
//! Against the in-memory provider.
use crate::support::page;
use auri_ax::PagePart;
use page::*;

const SITE: u32 = 80;
const HOME: u32 = 81;
const MAIN: u32 = 83;
const QUOTE: u32 = 88;
const FEEDBACK: u32 = 90;

/// After the end of the page: a navigation landmark named "Site" with a
/// link; a main landmark with a heading, a list of two and a block quote; a
/// region named "Feedback" with a paragraph; a paragraph after them.
fn with_landmarks(h: &Harness) {
    let p = &h.provider;
    let document = node(DOCUMENT);
    let site = p.add(node(SITE), Some(&document), Role::Landmark, "Site", &[]);
    p.update(&site, |s| s.page_part = Some(PagePart::Navigation));
    p.add(node(HOME), Some(&site), Role::Link, "Home", &[State::Focusable]);
    let main = p.add(node(MAIN), Some(&document), Role::Landmark, "", &[]);
    p.update(&main, |s| s.page_part = Some(PagePart::Main));
    p.add(node(84), Some(&main), Role::Heading, "Notes", &[]);
    p.update(&node(84), |s| s.level = Some(2));
    let colours = p.add(node(85), Some(&main), Role::List, "", &[]);
    p.update(&colours, |s| s.child_count = 2);
    p.add(node(86), Some(&colours), Role::ListItem, "red", &[]);
    p.add(node(87), Some(&colours), Role::ListItem, "blue", &[]);
    let quote = p.add(node(QUOTE), Some(&main), Role::Section, "", &[]);
    p.update(&quote, |s| s.page_part = Some(PagePart::BlockQuote));
    p.add(node(89), Some(&quote), Role::Paragraph, "Nothing about us without us.", &[]);
    let feedback = p.add(node(FEEDBACK), Some(&document), Role::Landmark, "Feedback", &[]);
    p.update(&feedback, |s| s.page_part = Some(PagePart::Region));
    p.add(node(91), Some(&feedback), Role::Paragraph, "Write to us.", &[]);
    p.add(node(92), Some(&document), Role::Paragraph, "After.", &[]);
}

#[tokio::test(start_paused = true)]
async fn quick_navigation_says_the_containers_entered_with_their_names_and_none_left() {
    let h = start();
    with_landmarks(&h);
    h.focus(END).await;
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "Site, navigation landmark, Home, link");
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "main landmark, Notes, heading level 2");
    h.command("nav.list-item.next").await;
    assert_eq!(h.last(), "list with 2 items, red");
    // Back out of the list and the landmark: nothing is said of leaving them.
    h.command("nav.link.previous").await;
    assert_eq!(h.last(), "Site, navigation landmark, Home, link");
    // The next move goes on from where the reading was sent.
    h.command("browse.next").await;
    assert_eq!(h.last(), "main landmark, heading level 2, Notes");
}

#[tokio::test(start_paused = true)]
async fn a_landmark_says_its_kind_on_its_single_key_and_on_focus() {
    let h = start();
    with_landmarks(&h);
    h.focus(END).await;
    // Each with its first line, as NVDA reads it.
    h.command("nav.landmark.next").await;
    assert_eq!(h.last(), "Site, navigation landmark, Home, link");
    h.command("nav.landmark.next").await;
    assert_eq!(h.last(), "main landmark, Notes, heading level 2");
    // A part of the page with a name of its own is a region.
    h.command("nav.landmark.next").await;
    assert_eq!(h.last(), "Feedback, region, Write to us.");
    // Focus coming into a landmark says its kind too.
    h.focus(HOME).await;
    assert_eq!(h.last(), "Site, navigation landmark. Home, link");
    // In Turkish, NVDA's words.
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, language: auri_i18n::Language::Turkish, ..Default::default() });
    with_landmarks(&h);
    h.focus(END).await;
    h.command("nav.landmark.next").await;
    assert_eq!(h.last(), "Site, dolaşım sınır imi, Home link");
    h.focus(HOME).await;
    assert_eq!(h.last(), "Site dolaşım sınır imi. Home link");
}

#[tokio::test(start_paused = true)]
async fn the_landmark_key_finds_the_landmarks_the_reading_says_and_no_others() {
    let h = start();
    with_landmarks(&h);
    let p = &h.provider;
    let document = node(DOCUMENT);
    // A form the page marks as a form landmark (Chromium marks one without
    // a name so), one it does not mark (Firefox, for one without a name),
    // and a region without a name, which is no more than what is in it.
    let form = p.add(node(93), Some(&document), Role::Form, "", &[]);
    p.update(&form, |s| s.page_part = Some(PagePart::Form));
    p.add(node(94), Some(&form), Role::Paragraph, "A form.", &[]);
    let plain = p.add(node(95), Some(&document), Role::Form, "", &[]);
    p.add(node(96), Some(&plain), Role::Paragraph, "Another form.", &[]);
    let unnamed = p.add(node(97), Some(&document), Role::Landmark, "", &[]);
    p.update(&unnamed, |s| s.page_part = Some(PagePart::Region));
    p.add(node(98), Some(&unnamed), Role::Paragraph, "A part.", &[]);
    h.focus(END).await;
    h.commands("nav.landmark.next", 3).await;
    assert_eq!(h.last(), "Feedback, region, Write to us.");
    h.command("nav.landmark.next").await;
    assert_eq!(h.last(), "form, A form.");
    h.command("nav.landmark.next").await;
    assert_eq!(h.last(), "No next landmark");
}

#[tokio::test(start_paused = true)]
async fn past_the_end_of_a_container_says_what_is_entered_and_not_what_is_left() {
    let h = start();
    with_landmarks(&h);
    h.focus(END).await;
    h.commands("browse.next", 5).await;
    assert_eq!(h.last(), "out of list, block quote, Nothing about us without us.");
    // Past the end of the landmark it is in: into the region, said with its name.
    h.command("browse.container-end").await;
    assert_eq!(h.last(), "Feedback, region, Write to us.");
    // To the start of it: the region is where the reading is already.
    h.command("browse.container-start").await;
    assert_eq!(h.last(), "Write to us.");
}

#[tokio::test(start_paused = true)]
async fn the_line_find_comes_to_is_said_as_moving_there_says_it() {
    let h = start();
    with_landmarks(&h);
    h.focus(END).await;
    h.command("find.start").await;
    h.type_text("without").await;
    h.command("modal.accept").await;
    assert_eq!(h.last(), "main landmark, block quote, without us.");
    // From there to the paragraph after the region: what is left is said
    // too, a landmark left by line excepted.
    h.command("find.start").await;
    h.type_text("After").await;
    h.command("modal.accept").await;
    assert_eq!(h.last(), "out of block quote, After.");
}

#[tokio::test(start_paused = true)]
async fn moving_to_an_element_from_the_list_of_elements_says_the_containers_entered() {
    let h = start();
    with_landmarks(&h);
    h.focus(END).await;
    h.command("elements.list").await;
    h.command("modal.next-kind").await;
    h.command("modal.last").await;
    assert_eq!(h.last(), "Notes, level 2, 3 of 3");
    h.command("modal.move").await;
    assert_eq!(h.last(), "main landmark, Notes, heading level 2");
}
