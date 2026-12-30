//! NVDA's start marker of the review cursor in screen review: NVDA+F9,
//! NVDA+Shift+F9 and NVDA+F10 (once: the text is taken, which cannot be
//! selected there; twice: copied), NVDA's reports of locations, and its
//! simple review mode. Against the in-memory provider, with paused time.
use auri_ax::{Role, State};
use auri_core::{CoreConfig, UserInput};
use auri_testkit::{node, MockProvider};
use std::time::{Duration, Instant};

use crate::support::review as support;
use support::{start_with, Harness};

const ENTRY: u32 = 4;
const NOTES: u32 = 6;

/// A window: a labelled field with the caret in its second word, a label below it, and two lines of text.
fn window(p: &MockProvider) {
    let app = p.add(node(1), None, Role::Application, "Settings", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Settings", &[]);
    p.set_rect(&w, 0, 0, 400, 300);
    let place = |n: u32, role: Role, name: &str, states: &[State], rect: (i32, i32, i32, i32)| {
        let id = p.add(node(n), Some(&w), role, name, states);
        p.set_rect(&id, rect.0, rect.1, rect.2, rect.3);
        id
    };
    let label = place(3, Role::Label, "Name:", &[], (10, 10, 50, 20));
    let entry = place(ENTRY, Role::Entry, "Name:", &[State::Focusable, State::Editable], (70, 10, 200, 20));
    p.set_label_for(&label, &entry);
    p.set_text(&entry, "Ada Lovelace", 4);
    place(5, Role::Label, "Play sound", &[], (10, 40, 150, 20));
    let notes = place(NOTES, Role::Text, "", &[State::MultiLine], (10, 140, 200, 40));
    p.set_text(&notes, "first line\nSecond", 0);
    p.lay_out_text(&notes, 20, 8);
    p.set_screen_offset(0, 0);
}

async fn start() -> Harness {
    let h = start_with(window, ENTRY, CoreConfig::default()).await;
    assert_eq!(h.run("next-mode").await, "Screen review. Name: Ada Lovelace");
    h
}

/// A command that is not one of the Auri Cursor's, as its key runs it.
async fn command(h: &Harness, id: &str, repeat: u8) -> String {
    let before = h.said().len();
    h.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    h.said()[before..].join(" | ")
}

#[tokio::test(start_paused = true)]
async fn the_text_from_the_start_marker_to_the_auri_cursor_is_copied_with_the_second_press() {
    let h = start().await;
    assert_eq!(h.run("select-copy").await, "No start marker set");
    assert_eq!(h.run("move-to-mark").await, "No start marker set");
    assert_eq!(h.run("current-character").await, "L");
    assert_eq!(h.run("mark-start").await, "Start marked");
    assert_eq!(h.run("next-line").await, "Play sound");
    assert_eq!(h.run("next-character").await, "l");
    // Once: taken, but not selected (what screen review shows cannot be); again once: NVDA's reminder.
    assert_eq!(h.run("select-copy").await, "Can't select text, press twice to copy");
    assert_eq!(h.run("select-copy").await, "Press twice to copy or reset the start marker");
    assert_eq!(h.press("select-copy", 2).await, "Copied to clipboard: Lovelace Pl", "the line break said as a space");
    assert_eq!(h.clipboard.lock().unwrap().last().map(String::as_str), Some("Lovelace\nPl"), "both characters, a line break between the lines");
    assert_eq!(h.press("select-copy", 2).await, "No start marker set", "the mark goes with the copy");
    // Back to the mark, from wherever the Auri Cursor went; a new mark starts anew.
    assert_eq!(h.run("mark-start").await, "Start marked");
    assert_eq!(h.run("home").await, "Settings");
    assert_eq!(h.run("move-to-mark").await, "l");
    assert_eq!(h.run("current-line").await, "Play sound");
    assert_eq!(h.run("previous-character").await, "P");
    assert_eq!(h.run("select-copy").await, "Can't select text, press twice to copy");
    assert_eq!(h.press("select-copy", 2).await, "Copied to clipboard: Pl");
    assert_eq!(h.clipboard.lock().unwrap().last().map(String::as_str), Some("Pl"), "backwards from the mark as well");
}

#[tokio::test(start_paused = true)]
async fn locations_are_said_as_nvda_says_them() {
    let h = start().await;
    let edges = "Object edges positioned 7.0 percent from left edge of screen, 2.0 percent from top edge of screen, width is 20.0 percent of screen, height is 4.0 percent of screen";
    // The field does not say where its characters are: how far into it, as NVDA says it then; twice, where it is.
    assert_eq!(h.run("location").await, "33%");
    assert_eq!(h.press("location", 2).await, edges);
    assert_eq!(command(&h, "read.location", 1).await, "33%");
    assert_eq!(command(&h, "read.location", 2).await, edges);
    // A text whose characters are laid out: how far into it, and where on the screen.
    assert_eq!(h.run("end").await, "Second");
    assert_eq!(h.run("start-of-line").await, "S");
    // The 12th of 17 characters, the top left corner of its box on the screen.
    assert_eq!(h.run("location").await, "65%, at 10, 160");
}

#[tokio::test(start_paused = true)]
async fn on_wayland_a_place_is_said_as_far_as_the_desktop_tells_it() {
    let cfg = || CoreConfig { wayland: true, ..Default::default() };
    let told = |p: &MockProvider| {
        window(p);
        p.set_screen_offset(100, 50);
        p.set_desktop_size(1000, 500);
    };
    let h = start_with(told, NOTES, cfg()).await;
    assert_eq!(command(&h, "read.location", 1).await, "0%, at 110, 190");
    let edges = "Object edges positioned 11.0 percent from left edge of screen, 38.0 percent from top edge of screen, width is 20.0 percent of screen, height is 8.0 percent of screen";
    assert_eq!(command(&h, "read.location", 2).await, edges);
    // Nobody tells where the window is: a place in it is none on the screen.
    let untold = |p: &MockProvider| {
        window(p);
        p.forget_screen_offset();
        p.set_desktop_size(1000, 500);
    };
    let h = start_with(untold, NOTES, cfg()).await;
    assert_eq!(command(&h, "read.location", 1).await, "0%");
    assert_eq!(command(&h, "read.location", 2).await, "No location information");
}

#[tokio::test(start_paused = true)]
async fn simple_review_mode_is_switched_and_said() {
    let h = start().await;
    assert_eq!(h.run("simple-mode").await, "Simple review mode off");
    assert_eq!(h.run("simple-mode").await, "Simple review mode on");
}
