//! The row the user is on goes away with all the rows of its list: another folder is shown there.
use super::*;

/// A row says itself that it has the focus, beside the list it is in, as GTK 3 has it of a row it was asked about before.
async fn row_focused(h: &Harness, row: u32) {
    h.provider.update(&node(row), |s| s.states = s.states.with(State::Focused));
    h.push(EventKind::FocusGained(node(row)));
    h.settle().await;
}

/// The rows of a list go and others come, as in a file chooser that shows another folder: `gone`
/// says so, and the list, which has the focus all along, names its new row right behind it. Without
/// rows GTK 3 gives the list no role.
fn another_folder(h: &Harness, gone: u32, now: u32) {
    h.provider.set_gone(&node(gone));
    h.provider.update(&node(FILES), |s| s.role = Some(Role::Unknown(67)));
    h.push(EventKind::Defunct(node(gone)));
    h.push(EventKind::ActiveDescendantChanged { node: node(FILES), child: node(now) });
}

#[tokio::test(start_paused = true)]
async fn a_list_that_shows_another_folder_goes_on_saying_its_rows() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    h.active(FILES, REPORT).await;
    another_folder(&h, REPORT, NOTES);
    h.settle().await;
    h.active(FILES, SRC).await;
    // The list was not left: it is not said anew.
    assert_eq!(h.said_after(1), vec!["report.odt", "notes.txt", "src, collapsed"]);
}

#[tokio::test(start_paused = true)]
async fn a_list_whose_row_said_itself_that_it_has_the_focus_goes_on_too() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    row_focused(&h, REPORT).await;
    another_folder(&h, REPORT, NOTES);
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["report.odt", "notes.txt"]);
}

#[tokio::test(start_paused = true)]
async fn a_row_of_a_tree_that_goes_with_the_row_it_is_under_leaves_the_user_in_the_tree() {
    let p = tree();
    let folders = p.add(node(60), Some(&node(WINDOW)), Role::Tree, "Folders", &[State::Focusable]);
    let home = p.add(node(61), Some(&folders), Role::TreeItem, "home", &[State::Focusable]);
    p.add(node(62), Some(&home), Role::TreeItem, "music", &[State::Focusable]);
    p.add(node(63), Some(&folders), Role::TreeItem, "srv", &[State::Focusable]);
    let h = Harness::start(p);
    h.focus(60).await;
    row_focused(&h, 62).await;
    h.provider.set_gone(&node(61));
    h.provider.set_gone(&node(62));
    h.push(EventKind::Defunct(node(62)));
    h.settle().await;
    assert_eq!(h.provider.change_watch(), Some(node(60)));
    h.active(60, 63).await;
    assert_eq!(h.said().last().map(String::as_str), Some("srv"));
}

#[tokio::test(start_paused = true)]
async fn a_list_too_busy_to_answer_while_it_fills_is_still_where_the_user_is() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    h.active(FILES, REPORT).await;
    h.provider.set_gone(&node(REPORT));
    h.provider.set_unresponsive(&node(FILES).app, true);
    h.push(EventKind::Defunct(node(REPORT)));
    // Longer than an answer is waited for.
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.provider.set_unresponsive(&node(FILES).app, false);
    h.active(FILES, NOTES).await;
    assert_eq!(h.said_after(1), vec!["report.odt", "notes.txt"]);
}

#[tokio::test(start_paused = true)]
async fn a_list_without_the_focus_does_not_keep_the_user_when_its_row_goes() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    row_focused(&h, REPORT).await;
    // The list lost the keyboard, and nothing says yet where it went.
    h.provider.set_focus(&node(SAVE));
    h.push(EventKind::Defunct(node(REPORT)));
    h.settle().await;
    assert_eq!(h.provider.change_watch(), None);
    h.active(FILES, NOTES).await;
    assert_eq!(h.said_after(1), vec!["report.odt"]);
}
