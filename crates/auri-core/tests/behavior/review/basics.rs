//! The Auri Cursor in screen review, which reads the window as flat review
//! did: what each command says, NVDA's edges, repeated presses, and what
//! happens to the place when the user does something else. Against the
//! in-memory provider, with paused time.
use auri_ax::{AxEvent, EventKind, PointerAction, Role, State, Value};
use auri_core::{CoreConfig, KeyCause, MoveUnit, UserInput};
use auri_testkit::{node, MockProvider};
use std::time::{Duration, Instant};

use crate::support::review as support;
use support::{start_with, Harness};

const WINDOW: u32 = 2;
const ENTRY: u32 = 4;
const CHECK: u32 = 5;
const SLIDER: u32 = 7;
const SAVE: u32 = 8;
const CANCEL: u32 = 9;
const NOTES: u32 = 12;
const PASSWORD: u32 = 13;

/// A settings window: a labelled field with the caret in its second word, a
/// ticked check box with a label inside it, a slider, two buttons side by
/// side, two lines of text, a password field, and things that are not on screen.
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
    let check = place(CHECK, Role::CheckBox, "Play sound", &[State::Focusable, State::Checked], (10, 40, 150, 20));
    let inner = p.add(node(6), Some(&check), Role::Label, "Play sound", &[]);
    p.set_rect(&inner, 30, 40, 120, 20);
    let slider = place(SLIDER, Role::Slider, "Volume", &[State::Focusable], (10, 70, 200, 20));
    p.update(&slider, |s| s.value = Some(Value { current: 40.0, minimum: 0.0, maximum: 100.0, text: None }));
    place(SAVE, Role::Button, "Save", &[State::Focusable], (10, 100, 60, 24));
    place(CANCEL, Role::Button, "Cancel", &[State::Focusable], (80, 102, 60, 20));
    let hidden = place(10, Role::Label, "Hidden", &[], (10, 130, 50, 10));
    p.update(&hidden, |s| s.states = s.states.without(State::Showing));
    place(11, Role::Label, "Far below", &[], (10, 500, 50, 20));
    let notes = place(NOTES, Role::Text, "", &[State::MultiLine], (10, 140, 200, 40));
    p.set_text(&notes, "first line\nSecond, 2nd", 0);
    p.lay_out_text(&notes, 20, 8);
    let password = place(PASSWORD, Role::PasswordEntry, "Password", &[State::Focusable, State::Editable], (10, 200, 200, 20));
    p.set_text(&password, "hunter2", 0);
}

/// Auri on the window, the Auri Cursor in screen review (NVDA+Numpad 7 from object review).
async fn start() -> Harness {
    let h = start_with(window, ENTRY, CoreConfig::default()).await;
    assert_eq!(h.run("next-mode").await, "Screen review. Name: Ada Lovelace");
    h
}

async fn screen(h: Harness) -> Harness {
    h.run("next-mode").await;
    h
}

const TYPING: KeyCause = KeyCause::Typing;
const ARROW: KeyCause = KeyCause::Move { unit: MoveUnit::Character, select: false };

#[tokio::test(start_paused = true)]
async fn the_window_is_read_line_by_line_as_it_is_laid_out() {
    let h = start().await;
    assert_eq!(
        h.lines().await,
        ["Settings", "Name: Ada Lovelace", "checked Play sound", "slider 40", "Save Cancel", "first line", "Second, 2nd", "Password password edit",]
    );
    // What is not showing, and what lies outside the window, is not there; nor what the password field holds.
    assert!(!h.said().iter().any(|s| s.contains("Hidden") || s.contains("Far below") || s.contains("hunter")));
}

#[tokio::test(start_paused = true)]
async fn the_auri_cursor_is_on_the_word_the_caret_is_in() {
    let h = start().await;
    assert_eq!(h.run("current-word").await, "Lovelace");
    assert_eq!(h.run("current-character").await, "L");
    assert_eq!(h.run("current-line").await, "Name: Ada Lovelace");
    assert_eq!(h.provider.focus_grabs(), [], "review never moves the focus");
    assert_eq!(h.provider.caret(&node(ENTRY)), Some(4), "nor the caret");
}

#[tokio::test(start_paused = true)]
async fn words_and_characters_are_moved_over_across_pieces_and_lines() {
    let h = start().await;
    assert_eq!(h.run("previous-word").await, "Ada");
    assert_eq!(h.run("previous-word").await, "Name:");
    assert_eq!(h.run("previous-word").await, "Settings", "the word before the first of a line is the last of the line above");
    // At an edge NVDA says so, and then what the Auri Cursor is on.
    assert_eq!(h.run("previous-word").await, "Top. Settings");
    assert_eq!(h.run("previous-line").await, "Top. Settings");
    assert_eq!(h.run("above").await, "Top. Settings");
    assert_eq!(h.run("current-word").await, "Settings", "an edge leaves the Auri Cursor where it was");
    assert_eq!(h.run("next-line").await, "Name: Ada Lovelace");
    // Characters stay in their line, as NVDA's do: its start is "left", its end "right".
    assert_eq!(h.run("previous-character").await, "Left. N");
    assert_eq!(h.run("next-character").await, "a");
    assert_eq!(h.run("next-character").await, "m");
    assert_eq!(h.run("previous-character").await, "a");
    assert_eq!(h.run("end-of-line").await, "e");
    assert_eq!(h.run("next-character").await, "Right. e");
    assert_eq!(h.run("start-of-line").await, "N");
    assert_eq!(h.run("end-of-line").await, "e");
    assert_eq!(h.run("next-word").await, "checked", "the word after the last of a line is the first of the line below");
    assert_eq!(h.run("next-word").await, "Play");
    assert_eq!(h.run("end").await, "Password password edit");
    assert_eq!(h.run("next-line").await, "Bottom. Password password edit");
    assert_eq!(h.run("below").await, "Bottom. edit");
    assert_eq!(h.run("home").await, "Settings");
}

#[tokio::test(start_paused = true)]
async fn blank_white_space_and_characters_are_said_by_name() {
    let h = start_with(window, ENTRY, CoreConfig::default()).await;
    h.provider.set_text(&node(NOTES), "a b\n\n   \nZ.", 0);
    h.provider.lay_out_text(&node(NOTES), 10, 8);
    let h = screen(h).await;
    assert_eq!(h.lines().await[5..9], ["a b", "blank", "white space", "Z."]);
    assert_eq!(h.run("previous-line").await, "Z.");
    assert_eq!(h.run("current-word").await, "Z.");
    assert_eq!(h.run("current-character").await, "Z");
    assert_eq!(h.run("next-character").await, "dot");
    assert_eq!(h.run("previous-line").await, "white space");
    assert_eq!(h.run("current-word").await, "white space");
    assert_eq!(h.run("current-character").await, "space");
    assert_eq!(h.run("previous-line").await, "blank");
    assert_eq!(h.run("current-word").await, "blank");
    assert_eq!(h.run("current-character").await, "blank");
}

#[tokio::test(start_paused = true)]
async fn in_turkish_nothing_there_is_said_with_the_word_auri_uses_everywhere() {
    // NVDA's word, as in the rest of Auri; Orca's "boşluk" would be the space character's name.
    let h = start_with(window, ENTRY, CoreConfig { language: auri_i18n::Language::Turkish, ..Default::default() }).await;
    h.provider.set_text(&node(NOTES), "a\n\nb", 0);
    h.provider.lay_out_text(&node(NOTES), 10, 8);
    let h = screen(h).await;
    assert_eq!(h.lines().await[5..8], ["a", "boş", "b"]);
    assert_eq!(h.run("previous-line").await, "b");
    assert_eq!(h.run("previous-line").await, "boş");
    assert_eq!(h.run("current-character").await, "boş");
}

#[tokio::test(start_paused = true)]
async fn pressing_a_current_key_again_spells_and_then_spells_with_words() {
    let h = start().await;
    assert_eq!(h.press("current-word", 2).await, "L  o  v  e  l  a  c  e");
    assert_eq!(h.press("current-word", 3).await, "Lima  Oscar  Victor  Echo  Lima  Alfa  Charlie  Echo");
    assert_eq!(h.press("current-character", 2).await, "Lima");
    // Three times, NVDA's value of it: in decimal and in hexadecimal.
    assert_eq!(h.press("current-character", 3).await, "76, 0  x  4  c");
    assert_eq!(h.press("current-character", 4).await, "76, 0  x  4  c");
    h.run("home").await;
    assert_eq!(h.press("current-line", 2).await, "S  e  t  t  i  n  g  s");
    assert_eq!(h.press("current-line", 3).await, "Sierra  Echo  Tango  Tango  India  November  Golf  Sierra");
}

#[tokio::test(start_paused = true)]
async fn above_and_below_go_to_the_word_over_and_under() {
    let h = start().await;
    h.run("home").await;
    for _ in 0..4 {
        h.run("next-line").await;
    }
    assert_eq!(h.run("next-word").await, "Cancel");
    assert_eq!(h.run("above").await, "slider", "what is over the left edge of Cancel");
    assert_eq!(h.run("below").await, "Cancel");
    assert_eq!(h.run("below").await, "line");
}

#[tokio::test(start_paused = true)]
async fn the_object_is_reported_and_say_all_reads_on_with_the_auri_cursor_going_along() {
    let h = start().await;
    h.run("next-line").await;
    assert_eq!(h.run("current-object").await, "Play sound, check box, checked");
    // NVDA's review say all: from the line the Auri Cursor is on to the end, lines without the end of a sentence
    // spoken as one.
    let all = h.run("say-all").await;
    assert_eq!(all, "checked Play sound slider 40 Save Cancel first line Second, 2nd Password password edit");
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.run("current-line").await, "Password password edit", "the Auri Cursor went along with the speech");
}

#[tokio::test(start_paused = true)]
async fn the_auri_cursor_goes_to_the_focus_and_the_focus_to_it() {
    let h = start().await;
    h.run("next-line").await;
    // NVDA's "Move to focus", and the focus as it is said when it arrives.
    assert_eq!(h.run("to-focus").await, "Move to focus. Name:, edit");
    assert_eq!(h.run("current-word").await, "Lovelace", "at the caret");
    // In the focused field: the caret goes to where review is.
    assert_eq!(h.run("previous-word").await, "Ada");
    assert_eq!(h.run("focus-here").await, "Ada");
    assert_eq!(h.provider.caret(&node(ENTRY)), Some(0));
    // Somewhere else: focus is asked for, and its announcement says the rest.
    for _ in 0..3 {
        h.run("next-line").await;
    }
    assert_eq!(h.run("focus-here").await, "");
    assert_eq!(h.provider.focus_grabs(), [node(SAVE)]);
    // What does not take the focus leaves everything where it was.
    h.provider.refuse_focus();
    h.run("next-line").await;
    assert_eq!(h.run("focus-here").await, "Location unchanged");
}

#[tokio::test(start_paused = true)]
async fn a_click_is_the_object_s_own_action_first_and_the_pointer_after_that() {
    let h = start().await;
    for _ in 0..3 {
        h.run("next-line").await;
    }
    assert_eq!(h.run("left-click").await, "Left click");
    assert_eq!(h.provider.activated(), [node(SAVE)]);
    assert_eq!(h.provider.pointer_events(), [], "nothing was done with the pointer");
    // No context menu of its own: the pointer clicks in the middle of the button.
    assert_eq!(h.run("right-click").await, "Right click");
    assert_eq!(h.provider.pointer_events(), [(node(SAVE), 40, 112, PointerAction::RightClick)]);
    h.provider.set_offers_menu(&node(SAVE));
    assert_eq!(h.run("right-click").await, "Right click");
    assert_eq!(h.provider.context_menus(), [node(SAVE)]);
    // In text a click is made with the pointer, on the character: "l" of "line" is the seventh character.
    h.run("next-line").await;
    assert_eq!(h.run("next-word").await, "line");
    assert_eq!(h.run("left-click").await, "Left click");
    assert_eq!(h.provider.pointer_events().last(), Some(&(node(NOTES), 62, 150, PointerAction::LeftClick)));
    // Routing the pointer says nothing, as in Orca.
    assert_eq!(h.run("route-pointer").await, "");
    assert_eq!(h.provider.pointer_events().last(), Some(&(node(NOTES), 62, 150, PointerAction::Move)));
    // Where the pointer cannot be put, that is said.
    h.provider.refuse_pointer();
    assert_eq!(h.run("route-pointer").await, "The pointer cannot be used here");
}

#[tokio::test(start_paused = true)]
async fn text_is_looked_for_in_the_window_with_the_find_prompt() {
    let h = start().await;
    assert_eq!(h.run("find").await, "Type the text you wish to find");
    for c in "LINE".chars() {
        h.input.send(UserInput::Typed { character: c, at: Instant::now() }).unwrap();
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let before = h.said().len();
    h.input.send(UserInput::Command { id: "modal.accept".into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said()[before..], ["first line"]);
    assert_eq!(h.run("current-word").await, "line", "the Auri Cursor is on the word that was found");
    assert_eq!(h.run("find-next").await, "text \"LINE\" not found");
    assert_eq!(h.run("home").await, "Settings");
    assert_eq!(h.run("find-next").await, "first line");
    assert_eq!(h.run("end").await, "Password password edit");
    assert_eq!(h.run("find-previous").await, "first line");
}

#[tokio::test(start_paused = true)]
async fn looking_again_goes_past_a_place_found_inside_a_word() {
    let h = start().await;
    h.run("home").await;
    // "ass" is inside both of the first words of the last line.
    assert_eq!(h.find("ass").await, "Password password edit");
    assert_eq!(h.run("current-word").await, "Password");
    assert_eq!(h.run("find-next").await, "Password password edit");
    assert_eq!(h.run("current-word").await, "password");
    assert_eq!(h.run("find-next").await, "text \"ass\" not found");
    assert_eq!(h.run("find-previous").await, "Password password edit");
    assert_eq!(h.run("current-word").await, "Password");
}

#[tokio::test(start_paused = true)]
async fn the_keys_of_the_find_prompt_are_not_something_else_the_user_did() {
    let h = start().await;
    h.run("home").await;
    for _ in 0..5 {
        h.run("next-line").await;
    }
    assert_eq!(h.run("current-line").await, "first line", "outside the object that has focus");
    // Later than all of that, a key opens the prompt, one types into it and one accepts it.
    let at = Instant::now() + Duration::from_secs(5);
    h.keyed(KeyCause::Delete, "review.find", 1, at).await;
    h.type_keys("a", at + Duration::from_secs(1)).await;
    let found = h.keyed(KeyCause::Enter, "modal.accept", 1, at + Duration::from_secs(2)).await;
    assert_eq!(found, "Password password edit", "looked for from where the Auri Cursor is, not from the focus");
}

#[tokio::test(start_paused = true)]
async fn the_place_is_kept_while_the_user_only_reviews_and_the_window_is_not_asked_again() {
    let h = start().await;
    h.run("home").await;
    let asked = h.provider.outline_calls();
    h.run("next-line").await;
    h.run("next-word").await;
    // One question a key: whether the window still has the size it had.
    assert_eq!(h.provider.outline_calls(), asked + 2);
    // The window changes what it shows, and says so: it is looked at again, and the place is the same.
    h.provider.update(&node(SAVE), |s| s.name = "Store".into());
    h.queue.push(AxEvent::now(EventKind::Changed(node(ENTRY))));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.run("current-word").await, "Ada");
    for _ in 0..3 {
        h.run("next-line").await;
    }
    assert_eq!(h.run("current-line").await, "Store Cancel");
    // A picture that has grown old is made anew by itself.
    h.provider.update(&node(CANCEL), |s| s.name = "Abort".into());
    tokio::time::sleep(Duration::from_secs(11)).await;
    assert_eq!(h.run("current-line").await, "Store Abort");
}

#[tokio::test(start_paused = true)]
async fn the_auri_cursor_follows_the_focus_and_in_screen_review_not_the_caret() {
    let h = start().await;
    assert_eq!(h.run("next-line").await, "checked Play sound");
    // Focus moves: the Auri Cursor follows it (NVDA's "Follow system focus").
    h.focus(SAVE).await;
    assert_eq!(h.run("current-word").await, "Save");
    // A key that moves neither the focus nor a caret leaves it where it is.
    assert_eq!(h.run("next-line").await, "first line");
    h.key(ARROW).await;
    assert_eq!(h.run("current-word").await, "first");
    // In screen review the caret that moves is not followed, as in NVDA.
    h.focus(ENTRY).await;
    assert_eq!(h.run("previous-word").await, "Ada");
    h.provider.set_text(&node(ENTRY), "Ada Lovelace", 0);
    h.key(ARROW).await;
    assert_eq!(h.run("current-word").await, "Ada");
}

#[tokio::test(start_paused = true)]
async fn the_key_of_a_review_command_is_not_something_else_the_user_did() {
    let h = start().await;
    assert_eq!(h.run("next-line").await, "checked Play sound");
    // The keypad key of a command is reported as a key too, just before its command.
    for _ in 0..2 {
        let at = Instant::now();
        h.input.send(UserInput::Key { cause: KeyCause::Move { unit: MoveUnit::Line, select: false }, at }).unwrap();
        h.input.send(UserInput::Command { id: "review.next-line".into(), repeat: 1, at }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    assert_eq!(h.said().last().unwrap(), "Save Cancel");
}

#[tokio::test(start_paused = true)]
async fn an_application_that_does_not_answer_is_said_and_the_auri_cursor_looks_again() {
    let h = start().await;
    assert_eq!(h.run("current-word").await, "Lovelace");
    h.provider.set_unresponsive(auri_testkit::APP, true);
    h.key(TYPING).await;
    let started = tokio::time::Instant::now();
    h.run("next-line").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(h.said().last().unwrap(), "The application is not responding");
    assert!(started.elapsed() < Duration::from_secs(4), "one deadline, not one for every object");
    h.provider.set_unresponsive(auri_testkit::APP, false);
    assert_eq!(h.run("current-word").await, "Lovelace");
}

#[tokio::test(start_paused = true)]
async fn a_window_with_nothing_in_it_has_nothing_to_review() {
    let empty = |p: &MockProvider| {
        let app = p.add(node(1), None, Role::Application, "Empty", &[]);
        let w = p.add(node(WINDOW), Some(&app), Role::Window, "", &[State::Focusable]);
        p.update(&w, |s| s.states = s.states.without(State::Focusable));
    };
    let h = start_with(empty, WINDOW, CoreConfig::default()).await;
    assert_eq!(h.run("current-line").await, "Nothing to review");
    assert_eq!(h.run("next-mode").await, "Screen review. Nothing to review");
}

#[tokio::test(start_paused = true)]
async fn the_window_is_read_whole_on_auri_b_and_the_auri_cursor_stays_where_it_was() {
    let h = start().await;
    assert_eq!(h.run("next-line").await, "checked Play sound");
    let before = h.said().len();
    h.input.send(UserInput::Command { id: "read.foreground".into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    // Every line of it, as review reads them (NVDA's speakForeground reads all the controls of the window).
    assert_eq!(
        h.said()[before..],
        ["Settings", "Name: Ada Lovelace", "checked Play sound", "slider 40", "Save Cancel", "first line", "Second, 2nd", "Password password edit"]
    );
    assert_eq!(h.run("current-line").await, "checked Play sound", "the Auri Cursor was not moved");
}
