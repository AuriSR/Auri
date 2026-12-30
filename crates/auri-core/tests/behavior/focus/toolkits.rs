//! What applications built with the desktop toolkits need said: what a
//! dialog asks when it opens, and the rows of a table. Against the
//! in-memory provider.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    log: SharedLog,
}

fn start() -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Files", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Files", &[]);
    p.add(node(10), Some(&w), Role::Button, "Delete", &[State::Focusable]);
    // A message box: two labels that label nothing, and two buttons.
    let dialog = p.add(node(20), Some(&app), Role::Dialog, "Confirm", &[]);
    p.add(node(21), Some(&dialog), Role::Label, "Delete the file?", &[]);
    p.add(node(22), Some(&dialog), Role::Label, "This cannot be undone.", &[]);
    p.add(node(23), Some(&dialog), Role::Button, "Cancel", &[State::Focusable]);
    p.add(node(24), Some(&dialog), Role::Button, "Delete", &[State::Focusable]);
    // A table of two columns that keeps the focus itself.
    let table = p.add(node(30), Some(&w), Role::Table, "Files", &[State::Focusable]);
    for (row, (name, size)) in [("report.odt", "12 KB"), ("notes.txt", "1 KB")].iter().enumerate() {
        let (a, b) = (node(31 + 2 * row as u32), node(32 + 2 * row as u32));
        p.add(a.clone(), Some(&table), Role::Cell, name, &[]);
        p.add(b.clone(), Some(&table), Role::Cell, size, &[]);
        p.set_cell(&a, &table, row as i32, 0, 1, 1, &[], &["Name"]);
        p.set_cell(&b, &table, row as i32, 1, 1, 1, &[], &["Size"]);
    }
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() });
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, log }
}

impl Harness {
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    /// The table keeps the focus and says which of its cells the user is on.
    async fn active(&self, n: u32) {
        self.queue.push(AxEvent::now(EventKind::ActiveDescendantChanged { node: node(30), child: node(n) }));
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
}

#[tokio::test(start_paused = true)]
async fn a_dialog_says_what_it_asks_when_focus_enters_it() {
    let h = start();
    h.focus(10).await;
    // The labels that label nothing are the question: after the name of the
    // dialog, before what has focus in it.
    h.focus(23).await;
    assert_eq!(h.last(), "Confirm, dialog. Delete the file? This cannot be undone. Cancel, button");
    // Moving on inside the dialog does not say it again.
    h.focus(24).await;
    assert_eq!(h.last(), "Delete, button");
    // Back in the window, and into the dialog again: it is said again.
    h.focus(10).await;
    h.focus(24).await;
    assert_eq!(h.last(), "Confirm, dialog. Delete the file? This cannot be undone. Delete, button");
}

#[tokio::test(start_paused = true)]
async fn a_row_is_read_whole_and_a_cell_with_the_heading_of_its_column() {
    let h = start();
    h.focus(30).await;
    assert_eq!(h.last(), "Files, window. Files, table");
    // Coming to a row: all of its cells.
    h.active(31).await;
    assert_eq!(h.last(), "report.odt, 12 KB");
    h.active(33).await;
    assert_eq!(h.last(), "notes.txt, 1 KB");
    // Along the row: what heads the column, then the cell.
    h.active(34).await;
    assert_eq!(h.last(), "Size, 1 KB");
    h.active(33).await;
    assert_eq!(h.last(), "Name, notes.txt");
    // A row that is selected when focus lands on the table is where the user is.
    h.focus(10).await;
    h.provider.set_selected_child(&node(30), Some(&node(31)));
    h.focus(30).await;
    assert_eq!(h.last(), "Files, table. report.odt, 12 KB");
}

#[tokio::test(start_paused = true)]
async fn the_place_of_a_row_is_said_where_the_row_is_come_to_and_not_along_it() {
    let h = start();
    for n in 31..35 {
        h.provider.update(&node(n), |cell| cell.position = Some(((n - 31) / 2 + 1, 2)));
    }
    h.focus(30).await;
    h.active(31).await;
    assert_eq!(h.last(), "report.odt, 12 KB, 1 of 2");
    h.active(33).await;
    assert_eq!(h.last(), "notes.txt, 1 KB, 2 of 2");
    h.active(34).await;
    assert_eq!(h.last(), "Size, 1 KB");
}

#[tokio::test(start_paused = true)]
async fn the_table_is_believed_about_the_cell_the_user_came_to() {
    let h = start();
    h.focus(30).await;
    h.active(31).await;
    // One toolkit reports the cell itself as focused when the row changes…
    h.focus(33).await;
    assert_eq!(h.last(), "notes.txt, 1 KB");
    // …and when the column changes it reports the cell that was left as
    // having gained focus (it has none), and names the cell that was come
    // to through the table.
    h.provider.set_focus(&node(34));
    h.queue.push(AxEvent::now(EventKind::FocusGained(node(33))));
    h.active(34).await;
    assert_eq!(h.last(), "Size, 1 KB");
    // And back: the cell that was left is reported again, the table names the other.
    h.provider.set_focus(&node(33));
    h.queue.push(AxEvent::now(EventKind::FocusGained(node(34))));
    h.active(33).await;
    assert_eq!(h.last(), "Name, notes.txt");
    assert_eq!(h.said().iter().filter(|said| said.contains("1 KB")).count(), 2, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_cell_keeps_its_own_name_when_its_row_was_read() {
    let h = start();
    h.focus(30).await;
    h.active(31).await;
    assert_eq!(h.last(), "report.odt, 12 KB");
    // The cell reports a change that is none: its name is what it was, and
    // the row that was read with it is not taken for an old name.
    let before = h.said().len();
    h.queue.push(AxEvent::now(EventKind::Changed(node(31))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_row_that_took_the_place_of_another_is_read() {
    let h = start();
    h.focus(30).await;
    h.active(31).await;
    assert_eq!(h.last(), "report.odt, 12 KB");
    // The file is deleted: another row stands where it stood, in a new object.
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.provider.set_gone(&node(31));
    let cell = h.provider.add(node(41), Some(&node(30)), Role::Cell, "todo.md", &[]);
    h.provider.update(&node(32), |s| s.name = "3 KB".into());
    h.provider.set_cell(&cell, &node(30), 0, 0, 1, 1, &[], &["Name"]);
    h.active(41).await;
    assert_eq!(h.last(), "todo.md, 3 KB");
}

#[tokio::test(start_paused = true)]
async fn an_alert_window_that_gets_no_focus_is_said_after_a_moment() {
    let h = start();
    h.focus(10).await;
    let alert = h.provider.add(node(50), Some(&node(1)), Role::Alert, "Warning", &[]);
    h.provider.add(node(51), Some(&alert), Role::Label, "The disk is almost full.", &[]);
    let before = h.said().len();
    h.queue.push(AxEvent::now(EventKind::Appeared(node(50))));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said().len(), before, "it is given time to take the focus");
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(h.last().starts_with("Warning, alert"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn a_dialog_that_asks_a_question_gets_no_full_stop_after_it() {
    let h = start();
    h.provider.update(&node(22), |s| s.name = String::new());
    h.focus(10).await;
    h.focus(23).await;
    assert_eq!(h.last(), "Confirm, dialog. Delete the file? Cancel, button");
}

#[tokio::test(start_paused = true)]
async fn what_operates_an_object_and_what_it_shows_while_empty() {
    let h = start();
    // The key of a button, as the toolkit tells it, in words.
    h.provider.update(&node(10), |s| s.shortcut = Some("alt+D".into()));
    h.focus(10).await;
    assert_eq!(h.last(), "Files, window. Delete, button, Alt+D");
    // A row in a table where several can be selected says that it is not;
    // a row with a box to tick says how the box is.
    h.provider.update(&node(31), |s| {
        s.in_multiselect = true;
        s.states = s.states.with(State::Selectable).with(State::Checkable);
    });
    h.focus(30).await;
    h.active(31).await;
    assert_eq!(h.last(), "report.odt, 12 KB, not checked, not selected");
}

#[tokio::test(start_paused = true)]
async fn a_window_that_is_given_another_title_says_it() {
    let h = start();
    h.focus(10).await;
    h.provider.update(&node(2), |s| s.name = "notes.txt - Files".into());
    h.queue.push(AxEvent::now(EventKind::Changed(node(2))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.last(), "notes.txt - Files");
    // The same title reported again says nothing.
    let before = h.said().len();
    h.queue.push(AxEvent::now(EventKind::Changed(node(2))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.said().len(), before);
    // A title that takes up the name of what the user is on says nothing either: it was just said.
    h.provider.update(&node(2), |s| s.name = "Files: Delete".into());
    h.queue.push(AxEvent::now(EventKind::Changed(node(2))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.said().len(), before);
    // A title that has the name only inside one of its words is news.
    h.provider.update(&node(2), |s| s.name = "Deleted: 3 files".into());
    h.queue.push(AxEvent::now(EventKind::Changed(node(2))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.last(), "Deleted: 3 files");
    // The next title that does not is said again.
    h.provider.update(&node(2), |s| s.name = "Files: all".into());
    h.queue.push(AxEvent::now(EventKind::Changed(node(2))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.last(), "Files: all");
}

#[tokio::test(start_paused = true)]
async fn words_in_parentheses_after_what_the_user_is_on_are_news_but_for_auri_s_own_settings() {
    let h = start();
    h.focus(10).await;
    // As "Inbox (3 unread)" in a mail program: what the parentheses say is new.
    h.provider.update(&node(2), |s| s.name = "Files: Delete (3 selected)".into());
    h.queue.push(AxEvent::now(EventKind::Changed(node(2))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.last(), "Files: Delete (3 selected)");
    // Auri's own settings window names the profile it edits after the category: that only says the category again.
    h.provider.update(&node(1), |s| s.name = "auri-ui".into());
    h.provider.update(&node(2), |s| s.name = "Auri Settings: Delete (normal configuration)".into());
    let before = h.said().len();
    h.queue.push(AxEvent::now(EventKind::Changed(node(2))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);
}

#[tokio::test(start_paused = true)]
async fn a_field_and_a_check_box_that_cannot_be_changed_are_said_to_be_read_only() {
    let h = start();
    let only_read = [State::Focusable, State::ReadOnly];
    h.provider.add(node(50), Some(&node(2)), Role::Entry, "Serial number", &only_read);
    h.provider.add(node(51), Some(&node(2)), Role::CheckBox, "Paid", &only_read);
    h.provider.add(node(52), Some(&node(2)), Role::Button, "Copy", &only_read);
    h.provider.set_text(&node(50), "AB-12", 0);
    h.focus(50).await;
    assert_eq!(h.last(), "Files, window. Serial number, edit, read only, AB-12");
    h.focus(51).await;
    assert_eq!(h.last(), "Paid, check box, not checked, read only");
    h.focus(52).await;
    assert_eq!(h.last(), "Copy, button", "nobody types into a button");
}
