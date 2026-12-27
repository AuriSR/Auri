//! An online editor that draws its own document: an application part of a page, which takes its keys in a
//! frame that is not on screen and says what it has to say by itself.
use crate::support::page;
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_testkit::node;
use page::*;
use std::time::Duration;

const EDITOR: u32 = 200;
const KEYS_FRAME: u32 = 201;
const KEYS: u32 = 202;
const SHOWN_FRAME: u32 = 203;
const SHOWN_LINK: u32 = 204;

/// The application part of the page, with a frame for the keys and a frame that shows something.
fn with_editor(h: &Harness, keys_frame_shows: bool) {
    let p = &h.provider;
    let editor = p.add(node(EDITOR), Some(&node(DOCUMENT)), Role::Unknown(78), "", &[]);
    let frame = p.add(node(KEYS_FRAME), Some(&editor), Role::Document, "", &[State::Focusable]);
    if !keys_frame_shows {
        p.update(&frame, |s| s.states = s.states.without(State::Showing));
    }
    // What the editor gives the focus in it is no field: a part that stands for where the caret is.
    p.add(node(KEYS), Some(&frame), Role::Panel, "", &[State::Focusable]);
    let shown = p.add(node(SHOWN_FRAME), Some(&editor), Role::Document, "Help", &[State::Focusable]);
    p.add(node(SHOWN_LINK), Some(&shown), Role::Link, "Shortcuts", &[State::Focusable]);
}

#[tokio::test(start_paused = true)]
async fn the_frame_an_application_takes_its_keys_in_is_part_of_the_application_and_keeps_the_keys() {
    let h = start();
    with_editor(&h, false);
    h.focus(DOCS).await;
    assert!(h.layers() > 0, "browse mode on the page");
    h.focus(KEYS).await;
    assert_eq!(h.layers(), 0, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_frame_of_an_application_that_is_on_screen_is_still_read_in_browse_mode() {
    let h = start();
    with_editor(&h, true);
    h.focus(SHOWN_LINK).await;
    assert!(h.layers() > 0, "{:?}", h.said());
    h.focus(KEYS).await;
    assert!(h.layers() > 0, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn lines_an_application_adds_at_one_moment_are_each_said_once() {
    let h = start();
    with_editor(&h, false);
    h.focus(KEYS).await;
    let announce = |text: &str| AxEvent::now(EventKind::Announcement { node: node(EDITOR), text: text.into(), assertive: false, live: true });
    // Line by line, then the whole.
    let before = h.said().len();
    h.queue.push(announce("Ada is editing this paragraph."));
    h.queue.push(announce("Second line"));
    h.queue.push(announce("Ada is editing this paragraph. Second line"));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.said()[before..], ["Ada is editing this paragraph.", "Second line"]);
    // The whole, then line by line.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let before = h.said().len();
    h.queue.push(announce("Ada left. Third line"));
    h.queue.push(announce("Ada left."));
    h.queue.push(announce("Third line"));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.said()[before..], ["Ada left. Third line"]);
    // One line first, then the whole: only what is new of it.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let before = h.said().len();
    h.queue.push(announce("Fourth line"));
    h.queue.push(announce("Fourth line Fifth"));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.said()[before..], ["Fourth line", "Fifth"]);
    // A number that stands inside another is no part of it.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let before = h.said().len();
    h.queue.push(announce("1"));
    h.queue.push(announce("10"));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.said()[before..], ["1", "10"]);
    // All of what was asked is what a repetition is told by: the whole again, a moment later, is one.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let before = h.said().len();
    h.queue.push(announce("First"));
    h.queue.push(announce("First Second"));
    tokio::time::sleep(Duration::from_millis(100)).await;
    h.queue.push(announce("First Second"));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said()[before..], ["First", "Second"]);
    // Later, words that are part of what was said before are news.
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.queue.push(announce("line"));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.last(), "line");
}
