//! The Auri Cursor as NVDA's review cursor: its review modes, how it
//! follows the focus and the caret (and does not, with NVDA's settings
//! off), the object under the mouse, and document review in browse mode.
//! Against the in-memory provider, with paused time.
use auri_ax::{Role, State};
use auri_core::{CoreConfig, KeyCause, MoveUnit};
use auri_testkit::{node, MockProvider};

use crate::support::review as support;
use support::start_with;

const WINDOW: u32 = 2;
const ENTRY: u32 = 4;
const CHECK: u32 = 5;
const SAVE: u32 = 8;
const CANCEL: u32 = 9;

const ARROW: KeyCause = KeyCause::Move { unit: MoveUnit::Character, select: false };

/// A window: a labelled field with the caret in its second word, a check
/// box, and two buttons side by side.
fn window(p: &MockProvider) {
    let app = p.add(node(1), None, Role::Application, "Settings", &[]);
    let w = p.add(node(WINDOW), Some(&app), Role::Window, "Settings", &[]);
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
    place(CHECK, Role::CheckBox, "Play sound", &[State::Focusable, State::Checked], (10, 40, 150, 20));
    place(SAVE, Role::Button, "Save", &[State::Focusable], (10, 100, 60, 24));
    place(CANCEL, Role::Button, "Cancel", &[State::Focusable], (80, 102, 60, 20));
}

#[tokio::test(start_paused = true)]
async fn object_review_reads_the_object_that_has_focus() {
    let h = start_with(window, ENTRY, CoreConfig::default()).await;
    assert_eq!(h.lines().await, ["Ada Lovelace"]);
    assert_eq!(h.run("previous-line").await, "Top. Ada Lovelace");
    // The focus moves: so does the Auri Cursor, to the object that has it.
    h.focus(CHECK).await;
    assert_eq!(h.run("current-line").await, "checked Play sound");
}

#[tokio::test(start_paused = true)]
async fn the_review_modes_go_in_nvda_s_order_and_document_review_only_in_browse_mode() {
    let h = start_with(window, ENTRY, CoreConfig::default()).await;
    assert_eq!(h.run("previous-mode").await, "No previous review mode");
    assert_eq!(h.run("next-mode").await, "Screen review. Name: Ada Lovelace");
    assert_eq!(h.run("next-mode").await, "No next review mode");
    assert_eq!(h.run("previous-line").await, "Settings");
    // NVDA's: object review of the object the Auri Cursor was on, here the window's title.
    assert_eq!(h.run("previous-mode").await, "Object review. Settings");
    assert_eq!(h.run("next-line").await, "Name: Ada Lovelace", "the window, read as a whole");
    assert_eq!(h.run("to-focus").await, "Move to focus. Name:, edit");
    assert_eq!(h.run("current-line").await, "Ada Lovelace");
    // The mode stays when the focus moves.
    h.run("next-mode").await;
    h.focus(SAVE).await;
    assert_eq!(h.run("current-line").await, "Save Cancel");
}

#[tokio::test(start_paused = true)]
async fn the_modes_are_said_in_nvda_s_turkish_words() {
    let h = start_with(window, ENTRY, CoreConfig { language: auri_i18n::Language::Turkish, ..Default::default() }).await;
    assert_eq!(h.run("next-mode").await, "Ekran incelemesi. Name: Ada Lovelace");
    assert_eq!(h.run("next-mode").await, "İleride bir inceleme kipi bulunmuyor");
    assert_eq!(h.run("previous-mode").await, "Nesne incelemesi. Ada Lovelace");
    assert_eq!(h.run("previous-mode").await, "Geride inceleme kipi yok");
}

#[tokio::test(start_paused = true)]
async fn object_review_follows_the_caret_when_it_moves_and_only_then() {
    let h = start_with(window, ENTRY, CoreConfig::default()).await;
    assert_eq!(h.run("previous-word").await, "Ada");
    // A key that leaves the caret where it is leaves the Auri Cursor where it is.
    h.key(ARROW).await;
    assert_eq!(h.run("current-word").await, "Ada");
    // The caret moves: the Auri Cursor goes with it (NVDA's "Follow system caret").
    h.provider.set_text(&node(ENTRY), "Ada Lovelace", 8);
    h.key(ARROW).await;
    assert_eq!(h.run("current-word").await, "Lovelace");
}

#[tokio::test(start_paused = true)]
async fn with_nvda_s_settings_off_the_auri_cursor_stays_where_it_is() {
    let cfg = CoreConfig { review_follow_focus: false, review_follow_caret: false, ..Default::default() };
    let h = start_with(window, ENTRY, cfg).await;
    assert_eq!(h.run("previous-word").await, "Ada");
    h.provider.set_text(&node(ENTRY), "Ada Lovelace", 8);
    h.key(ARROW).await;
    assert_eq!(h.run("current-word").await, "Ada", "the caret is not followed");
    h.focus(SAVE).await;
    assert_eq!(h.run("current-line").await, "Ada Lovelace", "nor the focus: object review stays on the field");
    // Brought to the focus by its command.
    assert_eq!(h.run("to-focus").await, "Move to focus. Save, button");
    assert_eq!(h.run("current-line").await, "Save");
}

#[tokio::test(start_paused = true)]
async fn the_auri_cursor_goes_to_the_object_under_the_mouse() {
    let h = start_with(window, ENTRY, CoreConfig::default()).await;
    // Where the session does not tell where the pointer is (Wayland), it cannot.
    assert_eq!(h.run("to-pointer").await, "The pointer cannot be used here");
    // The window lies at 100, 50 on the screen; the pointer is on Cancel.
    h.provider.set_screen_offset(100, 50);
    *h.pointer.lock().unwrap() = Some((100 + 100, 50 + 110));
    assert_eq!(h.run("to-pointer").await, "Move navigator object to mouse. Cancel, button");
    assert_eq!(h.run("current-line").await, "Cancel", "object review of what is under the mouse");
    assert_eq!(h.provider.focus_grabs(), [], "the focus is not moved");
    // The focus moves: the Auri Cursor follows it again.
    h.focus(CHECK).await;
    assert_eq!(h.run("current-line").await, "checked Play sound");
}
