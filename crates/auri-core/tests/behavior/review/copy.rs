//! Copying what the Auri Cursor read last, and adding it to the clipboard
//! (Orca's flat review): the line, the word, the character or the object.
//! Against the in-memory provider, with paused time.
use auri_ax::{Role, State};
use auri_core::{CoreConfig, KeyCause, UserInput};
use auri_testkit::{node, MockProvider};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::support::review as support;
use support::{start_with, Harness};

const TERMINAL: u32 = 3;
const CHECK: u32 = 4;
const SAVE: u32 = 5;

/// A window: a terminal with the caret on its last line, a check box and a button under it.
fn window(p: &MockProvider) {
    let app = p.add(node(1), None, Role::Application, "Terminal", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Terminal", &[]);
    p.set_rect(&w, 0, 0, 400, 300);
    let place = |n: u32, role: Role, name: &str, states: &[State], rect: (i32, i32, i32, i32)| {
        let id = p.add(node(n), Some(&w), role, name, states);
        p.set_rect(&id, rect.0, rect.1, rect.2, rect.3);
        id
    };
    let terminal = place(TERMINAL, Role::Terminal, "", &[State::Focusable, State::MultiLine], (0, 0, 400, 100));
    p.set_text(&terminal, "$ ls\nnotes.txt  todo.txt\n\n$ ", 28);
    p.lay_out_text(&terminal, 20, 8);
    place(CHECK, Role::CheckBox, "Play sound", &[State::Focusable, State::Checked], (10, 140, 150, 20));
    place(SAVE, Role::Button, "Save", &[State::Focusable], (10, 170, 60, 20));
}

async fn start() -> Harness {
    start_with(window, TERMINAL, CoreConfig::default()).await
}

/// A command that is not one of the Auri Cursor's, as its key runs it.
async fn command(h: &Harness, id: &str) -> String {
    let before = h.said().len();
    h.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    h.said()[before..].join(" | ")
}

/// What is on the clipboard.
fn copied(h: &Harness) -> Option<String> {
    h.clipboard.lock().unwrap().last().cloned()
}

#[tokio::test(start_paused = true)]
async fn the_line_the_word_and_the_character_read_last_are_copied() {
    let h = start().await;
    h.run("home").await;
    assert_eq!(h.run("next-line").await, "notes.txt  todo.txt");
    assert_eq!(h.run("copy").await, "Copied contents to clipboard.");
    assert_eq!(copied(&h).as_deref(), Some("notes.txt  todo.txt"), "as it stands there, the two spaces too");
    let word = h.run("next-word").await;
    h.run("copy").await;
    assert_eq!(copied(&h).map(|c| c.trim().to_string()), Some(word));
    h.run("start-of-line").await;
    h.run("copy").await;
    assert_eq!(copied(&h).as_deref(), Some("n"));
}

#[tokio::test(start_paused = true)]
async fn lines_are_added_to_what_is_on_the_clipboard_whoever_put_it_there() {
    let h = start().await;
    h.run("home").await;
    h.run("copy").await;
    h.run("next-line").await;
    assert_eq!(h.run("append").await, "Appended contents to clipboard.");
    assert_eq!(copied(&h).as_deref(), Some("$ ls\nnotes.txt  todo.txt"));
    // Another program copied something since: it is added to that.
    h.clipboard.lock().unwrap().push("from elsewhere".into());
    h.run("append").await;
    assert_eq!(copied(&h).as_deref(), Some("from elsewhere\nnotes.txt  todo.txt"));
    // To an empty clipboard: the text alone.
    h.clipboard.lock().unwrap().clear();
    h.run("append").await;
    assert_eq!(copied(&h).as_deref(), Some("notes.txt  todo.txt"));
    // What is on it cannot be read: it stays, and is not taken for nothing.
    h.clipboard.lock().unwrap().push("not to be lost".into());
    h.unreadable.store(true, Ordering::SeqCst);
    assert_eq!(h.run("append").await, "The clipboard is not available");
    assert_eq!(copied(&h).as_deref(), Some("not to be lost"));
}

#[tokio::test(start_paused = true)]
async fn before_anything_was_read_the_line_the_auri_cursor_is_on_is_copied_and_said() {
    let h = start().await;
    assert_eq!(h.run("copy").await, "Copied contents to clipboard. $");
    assert_eq!(copied(&h).as_deref(), Some("$ "), "the line of the caret");
    // Brought back to the focus: the line of the caret again, not the line read before.
    h.run("home").await;
    assert_eq!(h.run("to-focus").await, "Move to focus. unlabeled, terminal");
    assert_eq!(h.run("copy").await, "Copied contents to clipboard. $");
}

#[tokio::test(start_paused = true)]
async fn what_was_read_before_the_focus_moved_away_is_not_copied() {
    let h = start().await;
    assert_eq!(h.run("home").await, "$ ls");
    h.focus(SAVE).await;
    assert_eq!(h.run("copy").await, "Copied contents to clipboard. Save");
    assert_eq!(copied(&h).as_deref(), Some("Save"));
}

#[tokio::test(start_paused = true)]
async fn what_was_read_before_other_keys_is_copied_and_said_again() {
    let h = start().await;
    let at = Instant::now();
    // The key of a command on the keypad is reported as well: it is the command's own.
    assert_eq!(h.keyed(KeyCause::Delete, "review.home", 1, at).await, "$ ls");
    assert_eq!(h.run("copy").await, "Copied contents to clipboard.");
    h.key(KeyCause::Typing).await;
    assert_eq!(h.run("copy").await, "Copied contents to clipboard. $ ls");
    assert_eq!(copied(&h).as_deref(), Some("$ ls"));
}

#[tokio::test(start_paused = true)]
async fn an_empty_line_leaves_the_clipboard_as_it_is_and_can_be_added() {
    let h = start().await;
    h.run("home").await;
    h.run("copy").await;
    h.run("next-line").await;
    assert_eq!(h.run("next-line").await, "blank");
    assert_eq!(h.run("copy").await, "No text to copy");
    assert_eq!(copied(&h).as_deref(), Some("$ ls"));
    h.run("append").await;
    assert_eq!(copied(&h).as_deref(), Some("$ ls\n"));
}

#[tokio::test(start_paused = true)]
async fn the_object_object_navigation_is_on_is_copied() {
    let h = start().await;
    h.run("home").await;
    assert_eq!(command(&h, "object.next").await, "Play sound, check box, checked");
    assert_eq!(h.run("copy").await, "Copied contents to clipboard.");
    assert_eq!(copied(&h).as_deref(), Some("Play sound"), "its name, as three presses of the navigator object copy it");
    command(&h, "object.next").await;
    h.run("append").await;
    assert_eq!(copied(&h).as_deref(), Some("Play sound\nSave"));
    // Read by the Auri Cursor since: that is what is copied.
    h.run("current-word").await;
    h.run("copy").await;
    assert_eq!(copied(&h).as_deref(), Some("Save"));
    // The navigator object asked for: it was read last.
    h.run("current-character").await;
    assert_eq!(h.run("current-object").await, "Save, button");
    h.run("copy").await;
    assert_eq!(copied(&h).as_deref(), Some("Save"));
}

#[tokio::test(start_paused = true)]
async fn the_object_the_touch_cursor_is_on_is_copied() {
    let h = start().await;
    h.run("home").await;
    command(&h, "touch.start").await;
    assert_eq!(command(&h, "touch.next").await, "Play sound, check box, checked");
    assert_eq!(h.run("copy").await, "Copied contents to clipboard.");
    assert_eq!(copied(&h).as_deref(), Some("Play sound"));
}

#[tokio::test(start_paused = true)]
async fn an_object_with_neither_name_nor_value_gives_the_line_of_its_text() {
    let h = start().await;
    command(&h, "object.next").await;
    assert_eq!(command(&h, "object.previous").await, "unlabeled, terminal");
    assert_eq!(h.run("copy").await, "Copied contents to clipboard. $");
    assert_eq!(copied(&h).as_deref(), Some("$ "));
}
