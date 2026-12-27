//! What a program shows beside the text the user writes in: a list of completions in a window of its own,
//! whose choice is told while the user stays in the text; and a selection made with the keyboard that the
//! toolkit tells by the caret alone.
use crate::support::text as support;
use support::*;

const POPUP: u32 = 50;
const PROPOSALS: u32 = 51;
const CHAR_AT: u32 = 52;
const CHARS: u32 = 53;
const WORDS: u32 = 60;
const WORD: u32 = 61;

/// A window with no name, never the active one unless `in_front`, with a table of proposals and a list of words in it.
fn with_popup(h: &Harness, in_front: bool) {
    let p = &h.provider;
    let popup = p.add(node(POPUP), Some(&node(1)), Role::Window, "", if in_front { &[State::Active] } else { &[] });
    let proposals = p.add(node(PROPOSALS), Some(&popup), Role::Table, "", &[]);
    p.add(node(CHAR_AT), Some(&proposals), Role::Cell, "charAt(int index) : char", &[State::Selectable]);
    p.add(node(CHARS), Some(&proposals), Role::Cell, "chars() : IntStream", &[State::Selectable]);
    let words = p.add(node(WORDS), Some(&popup), Role::List, "", &[State::Showing]);
    p.add(node(WORD), Some(&words), Role::ListItem, "name", &[State::Focusable, State::Selectable]);
}

/// The user presses an arrow in the text, and the list moves its choice.
async fn propose(h: &Harness, cell: u32) {
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.provider.set_selected_child(&node(PROPOSALS), Some(&node(cell)));
    h.event(EventKind::SelectedChildrenChanged(node(PROPOSALS))).await;
}

#[tokio::test(start_paused = true)]
async fn a_proposal_chosen_beside_the_text_is_said_and_the_window_is_not_said_anew() {
    let h = default();
    with_popup(&h, false);
    h.focus(NOTES).await;
    let before = h.said().len();
    propose(&h, CHAR_AT).await;
    propose(&h, CHARS).await;
    let said = h.said().split_off(before);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].ends_with("charAt(int index) : char"), "{said:?}");
    assert_eq!(said[1], "chars() : IntStream");
    // The list is gone and the user goes on in the same window.
    h.focus(BUTTON).await;
    assert_eq!(h.last(), "Save, button");
}

#[tokio::test(start_paused = true)]
async fn the_text_keeps_the_focus_when_a_proposal_ends_and_the_next_list_is_told_too() {
    let h = default();
    with_popup(&h, false);
    h.focus(NOTES).await;
    propose(&h, CHAR_AT).await;
    // The list closes: its cell is gone. The text never lost the keyboard, and nothing is said of it.
    let before = h.said().len();
    h.event(EventKind::Defunct(node(CHAR_AT))).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    propose(&h, CHARS).await;
    assert!(h.last().ends_with("chars() : IntStream"), "{:?}", h.said());
    // What is typed is still echoed: the text is still followed.
    h.type_char(NOTES, 0, 'x').await;
    assert_eq!(h.last(), "x");
}

#[tokio::test(start_paused = true)]
async fn a_selection_that_changes_with_no_key_pressed_is_no_proposal_for_the_text() {
    let h = default();
    with_popup(&h, false);
    h.focus(NOTES).await;
    let before = h.said().len();
    h.provider.set_selected_child(&node(PROPOSALS), Some(&node(CHAR_AT)));
    h.event(EventKind::SelectedChildrenChanged(node(PROPOSALS))).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_selection_in_a_list_of_the_window_in_front_is_no_proposal_for_the_text() {
    let h = default();
    with_popup(&h, true);
    h.focus(NOTES).await;
    let before = h.said().len();
    propose(&h, CHAR_AT).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_list_that_takes_the_focus_in_a_window_with_no_name_does_not_make_the_window_left_said_anew() {
    let h = default();
    with_popup(&h, false);
    h.focus(NAME).await;
    h.focus(WORD).await;
    assert!(h.last().ends_with("name"), "{:?}", h.said());
    h.focus(NAME).await;
    assert!(!h.last().contains("Form"), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_selection_made_with_the_keyboard_and_told_by_the_caret_alone_is_said() {
    let h = default();
    h.focus(NAME).await;
    // Shift+Home: the toolkit moves the caret and tells of no selection.
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: true });
    h.provider.set_text(&node(NAME), "Ada Lovelace", 0);
    h.provider.set_selection(&node(NAME), Some((0, 12)));
    h.event(EventKind::CaretMoved { node: node(NAME), offset: 0 }).await;
    assert_eq!(h.last(), "Ada Lovelace selected");
}

#[tokio::test(start_paused = true)]
async fn the_text_goes_on_after_a_completion_was_chosen_that_the_text_and_the_list_both_tell_of() {
    let h = default();
    h.focus(NOTES).await;
    // A Java editor names the chosen completion as its own item, and so does the list, one after the other.
    let list = h.provider.add(node(60), Some(&node(2)), Role::List, "", &[]);
    for (n, name) in [(61, "print"), (62, "printf"), (63, "println")] {
        let item = h.provider.add(node(n), Some(&list), Role::ListItem, name, &[State::Selected]);
        for teller in [list.clone(), node(NOTES)] {
            h.event(EventKind::ActiveDescendantChanged { node: teller, child: item.clone() }).await;
        }
        assert!(h.last().contains(name), "{}", h.last());
    }
    h.arrow(NOTES, MoveUnit::Line, 12).await;
    assert_eq!(h.last(), "Second line here.");
}
