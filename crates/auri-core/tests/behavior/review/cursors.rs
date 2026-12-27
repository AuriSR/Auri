//! The Touch Cursor, as DSR has it (JAWS's): where it starts, how it moves,
//! what it says, and how it ends. Against the in-memory provider, with
//! paused time.
use auri_ax::{Role, State, Value};
use auri_core::{CoreConfig, UserInput};
use auri_testkit::{node, MockProvider};
use std::time::{Duration, Instant};

use crate::support::review as support;
use support::{start_with, Harness};

const WINDOW: u32 = 2;
const ENTRY: u32 = 4;
const CHECK: u32 = 5;
const SAVE: u32 = 8;
const CANCEL: u32 = 9;
const TITLE: u32 = 14;

/// A window: a heading, a labelled field, a check box, a slider, two
/// buttons in a panel called nothing, something hidden.
fn window(p: &MockProvider) {
    let app = p.add(node(1), None, Role::Application, "Settings", &[]);
    let w = p.add(node(WINDOW), Some(&app), Role::Window, "Settings", &[]);
    p.set_rect(&w, 0, 0, 400, 300);
    let place = |n: u32, parent: u32, role: Role, name: &str, states: &[State], rect: (i32, i32, i32, i32)| {
        let id = p.add(node(n), Some(&node(parent)), role, name, states);
        p.set_rect(&id, rect.0, rect.1, rect.2, rect.3);
        id
    };
    place(TITLE, WINDOW, Role::Heading, "Sound", &[], (10, 0, 100, 10));
    let label = place(3, WINDOW, Role::Label, "Name:", &[], (10, 10, 50, 20));
    let entry = place(ENTRY, WINDOW, Role::Entry, "Name:", &[State::Focusable, State::Editable], (70, 10, 200, 20));
    p.set_label_for(&label, &entry);
    p.set_text(&entry, "Ada Lovelace", 4);
    place(CHECK, WINDOW, Role::CheckBox, "Play sound", &[State::Focusable, State::Checked], (10, 40, 150, 20));
    let slider = place(7, WINDOW, Role::Slider, "Volume", &[State::Focusable], (10, 70, 200, 20));
    p.update(&slider, |s| s.value = Some(Value { current: 40.0, minimum: 0.0, maximum: 100.0, text: None }));
    place(20, WINDOW, Role::Panel, "", &[], (10, 100, 200, 30));
    place(SAVE, 20, Role::Button, "Save", &[State::Focusable], (10, 100, 60, 24));
    place(CANCEL, 20, Role::Button, "Cancel", &[State::Focusable], (80, 102, 60, 20));
    let hidden = place(10, WINDOW, Role::Label, "Hidden", &[], (10, 130, 50, 10));
    p.update(&hidden, |s| s.states = s.states.without(State::Showing));
}

async fn start() -> Harness {
    start_with(window, ENTRY, CoreConfig::default()).await
}

/// Run a command as its key does, and return what it made Auri say.
async fn command(h: &Harness, id: &str, repeat: u8) -> String {
    let before = h.said().len();
    h.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    h.said()[before..].join(" | ")
}

#[tokio::test(start_paused = true)]
async fn the_touch_cursor_goes_through_what_says_something_in_the_order_of_the_window() {
    let h = start().await;
    assert_eq!(command(&h, "touch.start", 1).await, "touch cursor, Name:, edit", "it starts on the focus");
    let mut said = Vec::new();
    for _ in 0..5 {
        said.push(command(&h, "touch.next", 1).await);
    }
    // The panel called nothing is passed over, and so is what is not showing; no wrapping.
    assert_eq!(said, ["Play sound, check box, checked", "Volume, slider, 40", "Save, button", "Cancel, button", "no next"]);
    assert_eq!(command(&h, "touch.previous", 1).await, "Save, button");
    assert_eq!(command(&h, "touch.first", 1).await, "Sound, heading");
    assert_eq!(command(&h, "touch.previous", 1).await, "no previous", "the window itself is no stop");
    assert_eq!(command(&h, "touch.last", 1).await, "Cancel, button");
    assert_eq!(command(&h, "touch.current", 1).await, "Cancel, button");
    assert!(h.provider.focus_grabs().is_empty(), "moving never moves the focus");
}

#[tokio::test(start_paused = true)]
async fn up_and_down_go_to_the_kind_chosen_with_the_page_keys() {
    let h = start().await;
    command(&h, "touch.start", 1).await;
    // Headings first, as the cursor is turned on.
    assert_eq!(command(&h, "touch.previous-of-kind", 1).await, "Sound, heading");
    assert_eq!(command(&h, "touch.next-of-kind", 1).await, "no next");
    assert_eq!(command(&h, "touch.next-kind", 1).await, "list items");
    assert_eq!(command(&h, "touch.next-kind", 1).await, "buttons");
    assert_eq!(command(&h, "touch.next-of-kind", 1).await, "Save, button");
    // Back past the first kind: the last.
    for _ in 0..3 {
        command(&h, "touch.previous-kind", 1).await;
    }
    assert_eq!(command(&h, "touch.previous-kind", 1).await, "form fields");
    assert_eq!(command(&h, "touch.previous-of-kind", 1).await, "Volume, slider, 40");
}

#[tokio::test(start_paused = true)]
async fn advanced_navigation_goes_through_parents_children_and_siblings() {
    let h = start().await;
    command(&h, "touch.start", 1).await;
    assert_eq!(command(&h, "touch.advanced", 1).await, "advanced navigation on");
    assert_eq!(command(&h, "touch.previous-of-kind", 1).await, "Settings, window", "Up: the object around");
    assert_eq!(command(&h, "touch.previous-of-kind", 1).await, "no parent", "never past the window");
    assert_eq!(command(&h, "touch.next-of-kind", 1).await, "Sound, heading", "Down: the first object inside");
    assert_eq!(command(&h, "touch.next-of-kind", 1).await, "no child");
    assert_eq!(command(&h, "touch.next", 1).await, "Name:, text", "Right: the next sibling, whatever it is");
    assert_eq!(command(&h, "touch.previous", 1).await, "Sound, heading");
    // Page Down: the last object; nothing is passed over in advanced navigation, not even what is hidden.
    assert_eq!(command(&h, "touch.next-kind", 1).await, "Hidden, text");
    // The panel called nothing is reached too.
    assert_eq!(command(&h, "touch.previous", 1).await, "panel");
    assert_eq!(command(&h, "touch.next-of-kind", 1).await, "Save, button");
    assert_eq!(command(&h, "cursor.report", 1).await, "touch cursor active, advanced navigation on");
    assert_eq!(command(&h, "touch.advanced", 1).await, "advanced navigation off");
}

#[tokio::test(start_paused = true)]
async fn the_touch_cursor_activates_and_goes_on_from_a_new_focus() {
    let h = start().await;
    command(&h, "touch.start", 1).await;
    command(&h, "touch.last", 1).await;
    assert_eq!(command(&h, "touch.activate", 1).await, "", "what it does is said by what comes of it");
    assert_eq!(h.provider.activated(), [node(CANCEL)]);
    // Nothing to press, and no focus taken: DSR's words.
    h.provider.set_inert(&node(TITLE));
    h.provider.refuse_focus();
    command(&h, "touch.first", 1).await;
    assert_eq!(command(&h, "touch.activate", 1).await, "cannot activate");
    // The focus moves: the next key goes on from it.
    h.focus(CHECK).await;
    assert_eq!(command(&h, "touch.next", 1).await, "Volume, slider, 40");
    assert_eq!(command(&h, "touch.to-focus", 1).await, "Play sound, check box, checked");
    // Keypad Plus: back to the PC cursor.
    assert_eq!(command(&h, "cursor.pc", 1).await, "PC cursor");
    assert_eq!(command(&h, "touch.next", 1).await, "That command is not available in this version");
    assert_eq!(command(&h, "cursor.report", 1).await, "PC cursor active");
    // With the Touch Cursor off, the focus goes to the Auri Cursor: it is on the focus already.
    assert_eq!(command(&h, "cursor.route-in", 1).await, "Location unchanged");
}

#[tokio::test(start_paused = true)]
async fn the_touch_cursor_goes_to_the_focus_when_what_it_was_in_goes_away() {
    let h = start().await;
    command(&h, "touch.start", 1).await;
    command(&h, "touch.last", 1).await;
    // The panel and its buttons are drawn anew: what the cursor was on is gone.
    for gone in [20, SAVE, CANCEL] {
        h.provider.set_gone(&node(gone));
    }
    assert_eq!(command(&h, "touch.previous", 1).await, "Name:, edit", "back on the focus, and said");
}

#[tokio::test(start_paused = true)]
async fn the_touch_cursor_goes_off_without_a_word_when_the_focus_cannot_be_read() {
    let h = start().await;
    command(&h, "touch.start", 1).await;
    // The focus moves to something that is gone by the next key.
    h.focus(CHECK).await;
    h.provider.set_gone(&node(CHECK));
    assert_eq!(command(&h, "touch.next", 1).await, "");
    assert_eq!(command(&h, "cursor.report", 1).await, "PC cursor active");
}

/// Run a command of NVDA's object navigation as its key does.
async fn object(h: &Harness, id: &str) -> String {
    command(h, &format!("object.{id}"), 1).await
}

#[tokio::test(start_paused = true)]
async fn object_navigation_goes_as_nvda_s_simple_review_mode_goes() {
    let h = start().await;
    // From the focus, through its siblings; the panel called nothing is passed over, and what is hidden.
    assert_eq!(object(&h, "next").await, "Play sound, check box, checked");
    assert_eq!(object(&h, "next").await, "Volume, slider, 40");
    assert_eq!(object(&h, "next").await, "Save, button");
    assert_eq!(object(&h, "next").await, "Cancel, button");
    assert_eq!(object(&h, "next").await, "No next");
    // Around: past the panel, the window; then nothing around it.
    assert_eq!(object(&h, "parent").await, "Settings, window");
    assert_eq!(object(&h, "parent").await, "No containing object");
    assert_eq!(object(&h, "first-child").await, "Sound, heading");
    assert_eq!(object(&h, "previous").await, "No previous");
    assert_eq!(object(&h, "first-child").await, "No objects inside");
    // The flattened view: on through what is inside, and back out.
    assert_eq!(object(&h, "previous-in-flow").await, "Settings, window");
    assert_eq!(object(&h, "next-in-flow").await, "Sound, heading");
    assert_eq!(h.provider.focus_grabs(), [], "the focus is not moved");
}

#[tokio::test(start_paused = true)]
async fn the_navigator_object_is_what_the_auri_cursor_reads_and_presses() {
    let h = start().await;
    for _ in 0..3 {
        object(&h, "next").await;
    }
    // Object review reads the navigator object; NVDA+Numpad 5 says it, twice spelled, three times copied.
    assert_eq!(command(&h, "review.current-line", 1).await, "Save");
    assert_eq!(command(&h, "review.current-object", 1).await, "Save, button");
    assert_eq!(command(&h, "review.current-object", 2).await, "S  a  v  e");
    assert_eq!(command(&h, "review.current-object", 3).await, "Copied to clipboard");
    assert_eq!(h.clipboard.lock().unwrap().last().map(String::as_str), Some("Save"));
    // NVDA+Numpad Enter presses it.
    assert_eq!(object(&h, "activate").await, "Activate");
    assert_eq!(h.provider.activated(), [node(SAVE)]);
    // In screen review the Auri Cursor is at it in the window.
    command(&h, "review.next-mode", 1).await;
    assert_eq!(command(&h, "review.current-line", 1).await, "Save Cancel");
    // The focus moves: the navigator object is the focus again.
    h.focus(CHECK).await;
    assert_eq!(object(&h, "next").await, "Volume, slider, 40");
}

#[tokio::test(start_paused = true)]
async fn object_navigation_goes_past_what_an_outline_lists_and_past_what_went_away() {
    let h = start().await;
    // Outlines list three objects inside an object at most, as the platform's list 300.
    h.provider.set_outline_cap(3);
    assert_eq!(object(&h, "next").await, "Play sound, check box, checked", "the third of the window, listed");
    assert_eq!(object(&h, "next").await, "Volume, slider, 40", "the fourth, asked by its index");
    // What went away on the way is passed over, and the walk goes on.
    h.provider.set_gone(&node(SAVE));
    assert_eq!(object(&h, "next").await, "Cancel, button");
    assert_eq!(object(&h, "previous").await, "Volume, slider, 40");
    // Around Cancel, past the panel called nothing: the window.
    assert_eq!(object(&h, "next").await, "Cancel, button");
    assert_eq!(object(&h, "parent").await, "Settings, window");
}

#[tokio::test(start_paused = true)]
async fn the_mouse_sends_the_auri_cursor_to_its_object_also_after_the_focus_moved() {
    let h = start().await;
    assert_eq!(command(&h, "review.current-line", 1).await, "Ada Lovelace");
    h.focus(CHECK).await;
    h.provider.set_screen_offset(100, 50);
    *h.pointer.lock().unwrap() = Some((100 + 100, 50 + 110));
    assert_eq!(command(&h, "review.to-pointer", 1).await, "Move navigator object to mouse. Cancel, button");
    assert_eq!(command(&h, "review.current-line", 1).await, "Cancel", "not back on the focus");
    assert_eq!(command(&h, "review.current-object", 1).await, "Cancel, button");
}

#[tokio::test(start_paused = true)]
async fn with_simple_review_mode_off_object_navigation_goes_to_every_object() {
    let h = start().await;
    assert_eq!(command(&h, "review.simple-mode", 1).await, "Simple review mode off");
    assert_eq!(object(&h, "next").await, "Play sound, check box, checked");
    assert_eq!(object(&h, "next").await, "Volume, slider, 40");
    // The panel called nothing is gone to, and into; and what is hidden.
    let panel = object(&h, "next").await;
    assert_eq!(object(&h, "first-child").await, "Save, button");
    assert_eq!(object(&h, "parent").await, panel);
    let hidden = object(&h, "next").await;
    assert!(hidden.contains("Hidden"), "{hidden}");
    // NVDA's flattened view walks as simple review mode does, whatever the mode: past the panel.
    assert_eq!(object(&h, "previous").await, panel);
    assert_eq!(object(&h, "previous").await, "Volume, slider, 40");
    assert_eq!(object(&h, "next-in-flow").await, "Save, button");
    assert_eq!(command(&h, "review.simple-mode", 1).await, "Simple review mode on");
}
