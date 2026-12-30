//! Fields that report an edit at the end of their text with no place (-1),
//! as those of GNOME Shell do.
use crate::support::text as support;
use support::*;

/// The application's text and caret; and the report of what was put in, with no place and no text.
fn typed_at_the_end(h: &Harness, text: &str) {
    let whole = format!("{}{text}", h.text(NAME));
    h.provider.set_text(&node(NAME), &whole, whole.chars().count() as i32);
    h.input.send(UserInput::Key { cause: KeyCause::Typing, at: Instant::now() }).unwrap();
    let length = text.chars().count() as i32;
    h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(NAME), start: -1, length, inserted: None }));
}

fn echo() -> Harness {
    start(CoreConfig { echo_characters: true, echo_words: false, ..Default::default() })
}

#[tokio::test(start_paused = true)]
async fn what_is_typed_at_the_end_of_a_field_that_tells_no_place_is_echoed() {
    let h = echo();
    h.focus(NAME).await;
    let before = h.said().len();
    typed_at_the_end(&h, "x");
    h.settle().await;
    assert_eq!(h.one_new(before), "x");
    typed_at_the_end(&h, "y");
    h.settle().await;
    assert_eq!(h.one_new(before + 1), "y");
}

#[tokio::test(start_paused = true)]
async fn each_character_typed_at_the_end_is_its_own_also_when_the_field_already_holds_the_next() {
    let h = echo();
    h.focus(NAME).await;
    let before = h.said().len();
    // Both are in the text before the first report is handled.
    typed_at_the_end(&h, "x");
    typed_at_the_end(&h, "y");
    h.settle().await;
    assert_eq!(h.said()[before..], ["x", "y"]);
}

#[tokio::test(start_paused = true)]
async fn the_end_is_counted_on_after_something_was_deleted() {
    let h = echo();
    h.focus(NAME).await;
    typed_at_the_end(&h, "x");
    h.settle().await;
    let whole = h.text(NAME);
    let last = whole.chars().count() as i32 - 1;
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(NAME), &whole[..whole.len() - 1], last);
    h.event(EventKind::TextDeleted { node: node(NAME), start: last, length: 1, removed: None }).await;
    let before = h.said().len();
    typed_at_the_end(&h, "z");
    h.settle().await;
    assert_eq!(h.one_new(before), "z");
}

#[tokio::test(start_paused = true)]
async fn the_caret_at_the_end_of_a_field_that_tells_no_place_is_said() {
    let h = echo();
    h.focus(NAME).await;
    let whole = h.text(NAME);
    let last = whole.chars().count() as i32 - 1;
    h.provider.set_text(&node(NAME), &whole, last);
    h.event(EventKind::CaretMoved { node: node(NAME), offset: last }).await;
    let before = h.said().len();
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.provider.set_text(&node(NAME), &whole, last + 1);
    h.event(EventKind::CaretMoved { node: node(NAME), offset: -1 }).await;
    assert_eq!(h.one_new(before), "blank");
}
