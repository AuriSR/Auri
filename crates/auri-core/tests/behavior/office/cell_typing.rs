//! LibreOffice: what is said of the keys typed into a cell while the
//! program completes it from the cells above, and reports the focus of its
//! input line again and again. The reports are those LibreOffice 26.8 sends.

use crate::support::office as support;
use auri_ax::ChangedText;
use support::*;

const LINE: u32 = 81;
const INPUT: u32 = 83;

/// On the empty cell C4, with the lines it will be edited in: "Cell C4"
/// with its paragraph, and "Input line" with the window's.
async fn on_a_cell() -> Harness {
    let h = start(CoreConfig::default());
    h.focus(node(SHEET)).await;
    h.cell(cell(3, 2)).await;
    let bar = h.provider.add(node(82), Some(&node(2)), Role::ToolBar, "Formula Tool Bar", &[]);
    let box_ = h.provider.add(node(84), Some(&bar), Role::Panel, "Input line", &[State::Focusable]);
    h.provider.add(node(INPUT), Some(&box_), Role::Paragraph, "", &[State::Focusable, State::Editable]);
    let panel = h.provider.add(node(80), Some(&node(SHEET_DOCUMENT)), Role::Panel, "Cell C4", &[State::Focusable]);
    h.provider.add(node(LINE), Some(&panel), Role::Paragraph, "", &[State::Focusable, State::Editable]);
    for n in [80, LINE, 82, INPUT, 84] {
        h.provider.update(&node(n), |s| s.libreoffice = true);
    }
    h.provider.update(&box_, |s| s.child_count = 1);
    h
}

impl Harness {
    fn shows(&self, text: &str, caret: i32) {
        self.provider.set_text(&node(LINE), text, caret);
        self.provider.set_text(&node(INPUT), text, text.chars().count() as i32);
    }
    /// These reports in one go, as LibreOffice sends them, and what was said then.
    async fn reports(&self, kinds: Vec<EventKind>) -> Vec<String> {
        let before = self.said().len();
        for kind in kinds {
            self.queue.push(AxEvent::now(kind));
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.said().split_off(before)
    }
}

fn caret(offset: i32) -> EventKind {
    EventKind::CaretMoved { node: node(LINE), offset }
}
fn came(start: i32, text: &str) -> EventKind {
    let length = text.chars().count() as i32;
    EventKind::TextInserted { node: node(LINE), start, length, inserted: ChangedText::new(text, length) }
}
fn went(start: i32, text: &str) -> EventKind {
    let length = text.chars().count() as i32;
    EventKind::TextDeleted { node: node(LINE), start, length, removed: ChangedText::new(text, length) }
}
fn focus_flips() -> Vec<EventKind> {
    let mut kinds = vec![EventKind::FocusGained(node(80))];
    for _ in 0..8 {
        kinds.extend([EventKind::FocusGained(node(84)), EventKind::FocusGained(node(INPUT))]);
    }
    kinds
}

#[tokio::test(start_paused = true)]
async fn a_cell_typed_into_is_followed_though_the_input_line_says_it_has_the_focus() {
    let h = on_a_cell().await;
    // The sheet says all the while that it has it, too.
    h.provider.update(&node(SHEET), |s| s.states = s.states.with(State::Focused));
    h.key(KeyCause::Typing);
    h.shows("Total", 1);
    h.provider.set_focus(&node(INPUT));
    assert_eq!(h.reports(focus_flips()).await, ["T"]);
    // The next flips say nothing.
    h.key(KeyCause::Typing);
    h.shows("Tx", 2);
    let mut kinds = vec![went(1, "otal"), came(1, "x"), caret(2)];
    kinds.extend(focus_flips().split_off(1));
    assert_eq!(h.reports(kinds).await, ["x"]);
}

#[tokio::test(start_paused = true)]
async fn what_is_typed_over_a_completion_is_said_and_the_completion_is_not() {
    let h = on_a_cell().await;
    h.key(KeyCause::Typing);
    h.shows("new", 1);
    h.focus(node(80)).await;
    assert_eq!(h.last(), "n");
    // "e": what is left of the completion is taken out and put back.
    h.key(KeyCause::Typing);
    h.shows("new", 2);
    assert_eq!(h.reports(vec![caret(1), went(2, "w"), caret(2), caret(3), came(2, "w"), caret(2)]).await, ["e"]);
    // "w": the caret goes on.
    h.key(KeyCause::Typing);
    h.shows("new", 3);
    assert_eq!(h.reports(vec![caret(2), caret(3)]).await, ["w"]);
    // "x": typed as anywhere.
    h.key(KeyCause::Typing);
    h.shows("newx", 4);
    assert_eq!(h.reports(vec![came(3, "x"), caret(4)]).await, ["x"]);
    h.key(KeyCause::Backspace);
    h.shows("new", 3);
    assert_eq!(h.reports(vec![caret(3), went(3, "x")]).await, ["x"]);
}

#[tokio::test(start_paused = true)]
async fn another_completion_is_not_taken_for_what_was_typed() {
    let h = on_a_cell().await;
    h.key(KeyCause::Typing);
    h.shows("apple", 1);
    h.focus(node(80)).await;
    h.key(KeyCause::Typing);
    h.shows("apricot", 2);
    assert_eq!(h.reports(vec![caret(1), went(2, "ple"), caret(2), came(2, "ricot"), caret(7), caret(2)]).await, ["p"]);
}

#[tokio::test(start_paused = true)]
async fn all_that_was_typed_before_the_line_of_a_cell_was_read_is_said_once() {
    let h = on_a_cell().await;
    (0..3).for_each(|_| h.key(KeyCause::Typing));
    h.shows("new", 3);
    let said = h.reports(vec![EventKind::FocusGained(node(80)), came(1, "e"), caret(2), came(2, "w"), caret(3)]).await;
    assert_eq!(said, ["n, e, w"]);
}

#[tokio::test(start_paused = true)]
async fn a_cell_edited_in_the_input_line_only_says_what_is_typed() {
    let h = on_a_cell().await;
    h.key(KeyCause::Typing);
    h.shows("5", 1);
    h.provider.set_focus(&node(INPUT));
    assert_eq!(h.reports(vec![EventKind::FocusGained(node(INPUT))]).await, ["5"]);
}

#[tokio::test(start_paused = true)]
async fn the_input_line_that_only_shows_something_else_does_not_have_the_focus() {
    let h = on_a_cell().await;
    h.shows("again", 5);
    h.provider.update(&node(SHEET), |s| s.states = s.states.with(State::Focused));
    // Ctrl+Z: the cell the change was in, then the line that shows it, at once or while the cell is read.
    for (wait, to, called) in [(0, cell(2, 1), "B3"), (20, cell(1, 1), "B2")] {
        h.key(KeyCause::Shortcut);
        h.provider.set_delay(&to, Duration::from_millis(wait * 2));
        h.queue.push(AxEvent::now(EventKind::ActiveDescendantChanged { node: node(SHEET), child: to }));
        let before = h.said().len();
        tokio::time::sleep(Duration::from_millis(wait)).await;
        h.reports(focus_flips().split_off(1)).await;
        let said = h.said().split_off(before);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].ends_with(called), "{said:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_cell_found_from_the_find_bar_does_not_take_the_user_to_the_input_line() {
    let h = on_a_cell().await;
    let find = h.provider.add(node(90), Some(&node(82)), Role::Entry, "Find", &[State::Focusable, State::Focused, State::Editable]);
    h.provider.update(&find, |s| s.libreoffice = true);
    h.focus(find).await;
    h.shows("Total", 5);
    h.key(KeyCause::Enter);
    let mut kinds = vec![EventKind::ActiveDescendantChanged { node: node(SHEET), child: cell(3, 0) }];
    kinds.extend(focus_flips().split_off(1));
    assert_eq!(h.reports(kinds).await, Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn the_input_line_gone_to_is_read_and_followed_though_its_box_reports_the_focus() {
    let h = on_a_cell().await;
    h.shows("=1+2", 4);
    h.key(KeyCause::Shortcut);
    h.provider.set_focus(&node(84));
    assert_eq!(h.reports(vec![EventKind::FocusGained(node(84))]).await, ["Formula Tool Bar, tool bar. Input line, =1+2"]);
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.provider.set_text(&node(INPUT), "=1+2", 3);
    assert_eq!(h.reports(vec![EventKind::CaretMoved { node: node(INPUT), offset: 3 }]).await, ["2"]);
    // Its reports are of a text it showed long before.
    h.key(KeyCause::Typing);
    h.provider.set_text(&node(INPUT), "=1+x2", 4);
    let (gone, new) = (ChangedText::new("A2=A3", 5), ChangedText::new("1+x2", 4));
    let kinds = vec![
        EventKind::CaretMoved { node: node(INPUT), offset: 4 },
        EventKind::TextDeleted { node: node(INPUT), start: 1, length: 5, removed: gone },
        EventKind::TextInserted { node: node(INPUT), start: 1, length: 4, inserted: new },
    ];
    assert_eq!(h.reports(kinds).await, ["x"]);
}
