//! What is selected, and the text it is in edited: typed over, cut, deleted.

use crate::support::text as support;
use support::*;

const ALL: KeyCause = KeyCause::Shortcut;

/// The keys of an application's shortcut selected this much.
async fn selected(h: &Harness, n: u32, from: i32, to: i32) -> String {
    h.select(n, ALL, Some((from, to))).await;
    h.last()
}

#[tokio::test(start_paused = true)]
async fn what_was_typed_over_a_selection_is_selected_as_a_whole_though_the_change_is_not_reported() {
    let h = default();
    h.focus(NAME).await;
    assert_eq!(selected(&h, NAME, 0, 12).await, "Ada Lovelace selected");
    // GTK 4: what is typed takes its place, and nothing is said of the selection.
    h.key(KeyCause::Typing);
    h.provider.set_text(&node(NAME), "G", 1);
    h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(NAME), start: 0, length: 12, removed: None }));
    h.event(EventKind::TextInserted { node: node(NAME), start: 0, length: 1, inserted: None }).await;
    for (at, c) in "race Hopper".chars().enumerate() {
        h.type_char(NAME, at + 1, c).await;
    }
    assert_eq!(selected(&h, NAME, 0, 12).await, "Grace Hopper selected");
}

#[tokio::test(start_paused = true)]
async fn a_selection_that_is_cut_is_said_to_be_removed_whichever_is_reported_first() {
    for selection_first in [false, true] {
        let h = default();
        h.focus(NAME).await;
        assert_eq!(selected(&h, NAME, 0, 4).await, "Ada selected");
        let before = h.said().len();
        h.key(KeyCause::Shortcut);
        h.provider.set_text(&node(NAME), "Lovelace", 0);
        h.provider.set_selection(&node(NAME), None);
        let mut reports = [EventKind::TextDeleted { node: node(NAME), start: 0, length: 4, removed: None }, EventKind::SelectionChanged(node(NAME))];
        if selection_first {
            reports.reverse();
        }
        for report in reports {
            h.queue.push(AxEvent::now(report));
        }
        h.settle().await;
        assert_eq!(h.said()[before..], ["selection removed"], "selection first: {selection_first}");
    }
}

#[tokio::test(start_paused = true)]
async fn delete_with_a_selection_says_the_character_it_brought_to_the_caret() {
    let h = default();
    h.focus(NOTES).await;
    // More than the line of the caret: what was read of that is gone with it.
    let length = NOTES_TEXT.chars().count();
    h.select(NOTES, ALL, Some((0, length as i32))).await;
    h.remove(NOTES, KeyCause::Delete, 0, length, 0).await;
    assert_eq!(h.last(), "blank");
    let h = default();
    h.focus(NOTES).await;
    h.select(NOTES, ALL, Some((0, 6))).await;
    h.remove(NOTES, KeyCause::Delete, 0, 6, 0).await;
    assert_eq!(h.last(), "l");
    // Control+Delete says the word.
    h.remove(NOTES, KeyCause::Delete, 0, 2, 0).await;
    assert_eq!(h.last(), "ne.");
}
