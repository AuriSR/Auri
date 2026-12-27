//! A page that is edited as a whole, as the message written in Evolution is:
//! a box around it takes the focus for it, and it is read as one field.
//! Against the in-memory provider.

use crate::support::office as support;
use support::*;

const SUBJECT: u32 = 72;
const BOX: u32 = 73;
const BODY: u32 = 74;

/// The window a message is written in: its subject and, in a box, its text.
fn composer() -> Harness {
    let h = start(CoreConfig::default());
    let app = h.provider.add(node(70), None, Role::Application, "mail", &[]);
    let window = h.provider.add(node(71), Some(&app), Role::Window, "Compose Message", &[]);
    let subject = h.provider.add(node(SUBJECT), Some(&window), Role::Entry, "Subject", &[State::Focusable, State::Editable]);
    h.provider.set_text(&subject, "", 0);
    let around = h.provider.add(node(BOX), Some(&window), Role::Filler, "", &[State::Focusable]);
    let body = h.provider.add(node(BODY), Some(&around), Role::Entry, "", &[State::Focusable, State::Editable, State::MultiLine]);
    h.provider.update(&body, |s| s.edited_page = true);
    h.provider.set_text(&body, "Dear all,\nHello", 0);
    h.provider.set_caret_holder(&around, &body);
    h
}

#[tokio::test(start_paused = true)]
async fn a_box_with_the_focus_stands_for_the_message_written_in_it() {
    let h = composer();
    h.focus(node(SUBJECT)).await;
    h.focus(node(BOX)).await;
    assert_eq!(h.last(), "edit, multi-line, Dear all,");
    // Its page may name it a moment later: it was said.
    let before = h.said().len();
    h.focus(node(BODY)).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // Left and come back to, it is said again.
    h.focus(node(SUBJECT)).await;
    h.focus(node(BOX)).await;
    assert_eq!(h.last(), "edit, multi-line, Dear all,");
    assert_eq!(h.said().len(), before + 2, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn the_text_of_an_edited_page_is_looked_at_after_a_key() {
    let h = composer();
    h.focus(node(SUBJECT)).await;
    h.key(KeyCause::Typing);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(h.provider.keys_told(), 0);
    h.focus(node(BOX)).await;
    h.key(KeyCause::Typing);
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(h.provider.keys_told(), 2);
}
