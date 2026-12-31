//! A text of Qt that is only read: its arrows scroll, and Auri moves the
//! caret in their place. Against the in-memory provider.
use crate::support::page;
use auri_ax::{StateSet, Toolkit};
use auri_core::layers;
use page::*;

const HELP: u32 = 60;
const TEXT: &str = "One, two.\nA longer line.\n\nEnd.";

/// A window beside the page with such a text, the focus in it.
async fn help(change: impl FnOnce(&mut auri_ax::Snapshot)) -> Harness {
    let h = start();
    let p = &h.provider;
    let states = [State::Focusable, State::MultiLine, State::ReadOnly];
    let field = p.add(node(HELP), Some(&node(2)), Role::Entry, "Help", &states);
    p.update(&field, |s| {
        s.toolkit = Toolkit::Qt;
        change(s);
    });
    p.set_text(&field, TEXT, 0);
    h.focus(HELP).await;
    h
}

/// The key that runs `command` was pressed, and the application tells where the caret is now.
async fn moved(h: &Harness, command: &str) -> (i32, String) {
    let before = h.provider.caret(&node(HELP));
    h.command(command).await;
    let caret = h.provider.caret(&node(HELP)).unwrap();
    if before != Some(caret) {
        h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(HELP), offset: caret }));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    (caret, h.last())
}

fn at(caret: i32, said: &str) -> (i32, String) {
    (caret, said.to_string())
}

#[tokio::test(start_paused = true)]
async fn the_keys_that_move_a_caret_move_it_and_say_what_it_comes_to() {
    let h = help(|_| {}).await;
    assert_ne!(h.layers() & layers::READ_ONLY, 0, "the keys are Auri's");
    assert_eq!(moved(&h, "browse.next").await, at(10, "A longer line."));
    assert_eq!(moved(&h, "browse.next-character").await, at(11, "space"));
    assert_eq!(moved(&h, "browse.next-character").await, at(12, "l"));
    assert_eq!(moved(&h, "browse.next-word").await, at(19, "line."));
    // The same column of the line before, or its end where it is shorter.
    assert_eq!(moved(&h, "browse.previous").await, at(9, "One, two."));
    assert_eq!(moved(&h, "browse.previous-word").await, at(5, "two."));
    assert_eq!(moved(&h, "browse.line-start").await, at(0, "O"));
    assert_eq!(moved(&h, "browse.line-end").await, at(9, "blank"));
    assert_eq!(moved(&h, "browse.bottom").await, at(30, "End."));
    assert_eq!(moved(&h, "browse.previous").await, at(25, "blank"));
    assert_eq!(moved(&h, "browse.top").await, at(0, "One, two."));
}

#[tokio::test(start_paused = true)]
async fn at_the_edge_what_the_caret_is_on_is_said_again() {
    let h = help(|_| {}).await;
    let before = h.said().len();
    assert_eq!(moved(&h, "browse.previous").await, at(0, "One, two."));
    assert_eq!(moved(&h, "browse.previous-character").await, at(0, "O"));
    assert_eq!(h.said().len(), before + 2);
}

#[tokio::test(start_paused = true)]
async fn lines_told_without_their_line_break_are_gone_through_too() {
    let h = help(|_| {}).await;
    h.provider.set_lines_without_break(true);
    for (caret, line) in [(10, "A longer line."), (25, "blank"), (26, "End."), (26, "End.")] {
        assert_eq!(moved(&h, "browse.next").await, at(caret, line));
    }
    assert_eq!(moved(&h, "browse.previous").await, at(25, "blank"));
}

#[tokio::test(start_paused = true)]
async fn the_keys_of_a_text_whose_application_moves_the_caret_are_left_to_it() {
    let typed_into = help(|s| s.states = StateSet::of(&[State::Focusable, State::MultiLine, State::Editable])).await;
    let of_gtk = help(|s| s.toolkit = Toolkit::Gtk3).await;
    let one_line = help(|s| s.states = StateSet::of(&[State::Focusable, State::ReadOnly])).await;
    for h in [typed_into, of_gtk, one_line] {
        assert_eq!(h.layers() & layers::READ_ONLY, 0);
        h.command("browse.next").await;
        assert_eq!(h.provider.caret(&node(HELP)), Some(0));
    }
    // And they are given back when the focus leaves such a text.
    let h = help(|_| {}).await;
    h.focus(DOCS).await;
    assert_eq!(h.layers() & layers::READ_ONLY, 0);
}
