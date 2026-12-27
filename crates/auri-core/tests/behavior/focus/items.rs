//! Items inside the control that has focus: active descendants, selected
//! children, combo boxes, and the popup windows that come and go around them.
//! Against the in-memory provider, with paused time.
use auri_ax::{AxEvent, EventKind, NodeId, Role, State, Value};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog};
use auri_speech::recording::{Recording, RecordingBackend};
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

const WINDOW: u32 = 2;
const SAVE: u32 = 10;
const FILES: u32 = 20;
const REPORT: u32 = 21;
const NOTES: u32 = 22;
const SRC: u32 = 23;
const LANGUAGE: u32 = 30;
const LANGUAGE_BUTTON: u32 = 31;
const LANGUAGE_LIST: u32 = 32;
const TURKISH: u32 = 34;
const NOTEBOOK: u32 = 40;
const TABS: u32 = 42;
const GENERAL: u32 = 43;
const PRIVACY: u32 = 44;
const POPUP: u32 = 50;
const POPUP_MENU: u32 = 51;
const POPUP_ITEM: u32 = 52;

fn combo_value(text: &str) -> Option<Value> {
    Some(Value { current: 0.0, minimum: 0.0, maximum: 0.0, text: Some(text.into()) })
}

fn tree() -> MockProvider {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(WINDOW), Some(&app), Role::Window, "Settings", &[]);
    p.add(node(SAVE), Some(&w), Role::Button, "Save", &[State::Focusable]);
    // A table that keeps focus while its rows become the active descendant.
    let files = p.add(node(FILES), Some(&w), Role::Table, "Files", &[State::Focusable]);
    p.add(node(REPORT), Some(&files), Role::Cell, "report.odt", &[State::Focusable, State::Selectable]);
    p.add(node(NOTES), Some(&files), Role::Cell, "notes.txt", &[State::Focusable, State::Selectable]);
    p.add(node(SRC), Some(&files), Role::Cell, "src", &[State::Focusable, State::Selectable, State::Expandable]);
    // A combo box whose focusable part is a button inside it, and whose items are in a nested list.
    let language = p.add(node(LANGUAGE), Some(&w), Role::ComboBox, "Language", &[State::Expandable]);
    p.update(&language, |s| s.value = combo_value("English"));
    p.add(node(LANGUAGE_BUTTON), Some(&language), Role::ToggleButton, "", &[State::Focusable]);
    let list = p.add(node(LANGUAGE_LIST), Some(&language), Role::List, "", &[]);
    p.add(node(33), Some(&list), Role::ListItem, "English", &[State::Selectable, State::Selected]);
    p.add(node(TURKISH), Some(&list), Role::ListItem, "Turkish", &[State::Selectable]);
    // A tab strip nested in an unnamed container that is what takes focus.
    let notebook = p.add(node(NOTEBOOK), Some(&w), Role::Grouping, "", &[State::Focusable]);
    let header = p.add(node(41), Some(&notebook), Role::Panel, "", &[]);
    let tabs = p.add(node(TABS), Some(&header), Role::TabList, "", &[]);
    p.add(node(GENERAL), Some(&tabs), Role::Tab, "General", &[State::Selectable, State::Selected]);
    p.add(node(PRIVACY), Some(&tabs), Role::Tab, "Privacy", &[State::Selectable]);
    // A popup that is a top-level window of its own, without a name.
    let popup = p.add(node(POPUP), Some(&app), Role::Window, "", &[]);
    let menu = p.add(node(POPUP_MENU), Some(&popup), Role::Menu, "", &[]);
    p.add(node(POPUP_ITEM), Some(&menu), Role::MenuItem, "Copy", &[State::Focusable]);
    p
}

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    recording: Recording,
    log: SharedLog,
    _stop: oneshot::Sender<()>,
}

impl Harness {
    fn start(provider: MockProvider) -> Self {
        let queue = Arc::new(EventQueue::new(1024));
        let (backend, recording) = RecordingBackend::new(Duration::from_millis(10));
        let (tx, rx) = mpsc::unbounded_channel();
        let speech = auri_speech::spawn(backend, tx);
        let core = Core::new(Arc::new(provider.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() });
        let log = core.log();
        let (stop, stopped) = oneshot::channel::<()>();
        tokio::spawn(core.run(async move {
            let _ = stopped.await;
        }));
        Harness { provider, queue, recording, log, _stop: stop }
    }
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.push(EventKind::FocusGained(node(n)));
        self.settle().await;
    }
    fn push(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
    }
    async fn active(&self, container: u32, child: u32) {
        self.push(EventKind::ActiveDescendantChanged { node: node(container), child: node(child) });
        self.settle().await;
    }
    async fn select(&self, container: u32, child: u32) {
        self.provider.set_selected_child(&node(container), Some(&node(child)));
        self.push(EventKind::SelectedChildrenChanged(node(container)));
        self.settle().await;
    }
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    fn said(&self) -> Vec<String> {
        self.recording.texts()
    }
    fn said_after(&self, n: usize) -> Vec<String> {
        self.said().split_off(n)
    }
    fn transcript(&self) -> String {
        self.log.lock().unwrap().transcript()
    }
}

fn other(n: u32) -> NodeId {
    NodeId::new(":1.9", format!("/x/{n}"), 0)
}

#[tokio::test(start_paused = true)]
async fn the_active_descendant_of_the_focused_container_is_presented_without_repeating_context() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    h.active(FILES, REPORT).await;
    h.active(FILES, NOTES).await;
    h.active(FILES, SRC).await;
    assert_eq!(h.said(), vec!["Settings, window. Files, table", "report.odt", "notes.txt", "src, collapsed"]);
}

#[tokio::test(start_paused = true)]
async fn an_active_descendant_of_a_container_without_focus_is_ignored_and_costs_no_query() {
    let h = Harness::start(tree());
    h.focus(SAVE).await;
    let reads = h.provider.snapshot_calls();
    h.active(FILES, REPORT).await;
    assert_eq!(h.said().len(), 1);
    assert_eq!(h.provider.snapshot_calls(), reads);
}

#[tokio::test(start_paused = true)]
async fn the_container_reporting_focus_again_does_not_replace_its_active_item() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    h.active(FILES, NOTES).await;
    // Toolkits repeat the focus of the container after each row change, at any distance.
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.focus(FILES).await;
    assert_eq!(h.said_after(1), vec!["notes.txt"]);
    // The active item is what has focus now: its changes are watched and said.
    assert_eq!(h.provider.change_watch(), Some(node(NOTES)));
    h.active(FILES, SRC).await;
    h.provider.update(&node(SRC), |s| s.states = s.states.with(State::Expanded));
    h.push(EventKind::Changed(node(SRC)));
    h.settle().await;
    assert_eq!(h.said_after(2), vec!["src, collapsed", "expanded"]);
}

#[tokio::test(start_paused = true)]
async fn rapid_active_descendant_changes_present_only_the_last() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    let reads = h.provider.snapshot_calls();
    h.push(EventKind::ActiveDescendantChanged { node: node(FILES), child: node(REPORT) });
    h.push(EventKind::ActiveDescendantChanged { node: node(FILES), child: node(NOTES) });
    h.push(EventKind::ActiveDescendantChanged { node: node(FILES), child: node(SRC) });
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["src, collapsed"]);
    // One item and its ancestors were read, not three.
    assert!(h.provider.snapshot_calls() - reads <= 4, "{}", h.provider.snapshot_calls() - reads);
}

#[tokio::test(start_paused = true)]
async fn moving_focus_away_ends_the_active_item() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    h.active(FILES, NOTES).await;
    h.focus(SAVE).await;
    // A late report from the table that was left.
    h.active(FILES, SRC).await;
    assert_eq!(h.said_after(2), vec!["Save, button"]);
    // Coming back announces the table again.
    h.focus(FILES).await;
    assert_eq!(h.said_after(3), vec!["Files, table"]);
}

#[tokio::test(start_paused = true)]
async fn the_button_inside_a_combo_box_is_presented_as_the_combo_box() {
    let h = Harness::start(tree());
    h.provider.set_focus(&node(LANGUAGE_BUTTON));
    h.push(EventKind::FocusGained(node(LANGUAGE_BUTTON)));
    tokio::time::sleep(Duration::from_millis(20)).await;
    // The button's duplicate focus report is still recognized as one.
    h.push(EventKind::FocusGained(node(LANGUAGE_BUTTON)));
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Language, combo box, English, collapsed"]);
    assert!(h.transcript().contains("skip duplicate focus event for the same object"), "{}", h.transcript());
    // Changes of the combo box are what is watched.
    assert_eq!(h.provider.change_watch(), Some(node(LANGUAGE)));
}

#[tokio::test(start_paused = true)]
async fn choosing_another_item_in_a_closed_combo_box_says_the_new_value_once() {
    let h = Harness::start(tree());
    h.focus(LANGUAGE_BUTTON).await;
    // The application reports it three ways: the nested list, the combo box, and a property change.
    h.provider.update(&node(LANGUAGE), |s| s.value = combo_value("Turkish"));
    h.provider.set_selected_child(&node(LANGUAGE_LIST), Some(&node(TURKISH)));
    h.push(EventKind::SelectedChildrenChanged(node(LANGUAGE_LIST)));
    h.push(EventKind::Changed(node(LANGUAGE)));
    h.push(EventKind::SelectedChildrenChanged(node(LANGUAGE)));
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["Turkish"]);
}

#[tokio::test(start_paused = true)]
async fn a_selection_change_in_a_container_nested_in_the_focused_one_presents_the_item() {
    let h = Harness::start(tree());
    h.provider.set_selected_child(&node(TABS), Some(&node(GENERAL)));
    h.focus(NOTEBOOK).await;
    // An unnamed container that only holds the selection is presented by its selected item.
    assert_eq!(h.said(), vec!["Settings, window. tab list. General, tab, selected"]);
    h.provider.update(&node(GENERAL), |s| s.states = s.states.without(State::Selected));
    h.provider.update(&node(PRIVACY), |s| s.states = s.states.with(State::Selected));
    h.select(TABS, PRIVACY).await;
    assert_eq!(h.said_after(1), vec!["Privacy, tab, selected"]);
}

#[tokio::test(start_paused = true)]
async fn selection_changes_elsewhere_are_ignored() {
    let h = Harness::start(tree());
    h.focus(SAVE).await;
    let reads = h.provider.snapshot_calls();
    h.select(TABS, PRIVACY).await;
    h.select(LANGUAGE_LIST, TURKISH).await;
    assert_eq!(h.said().len(), 1);
    // A button holds no selection: nothing was asked.
    assert_eq!(h.provider.snapshot_calls(), reads);
}

#[tokio::test(start_paused = true)]
async fn a_window_that_is_left_and_entered_again_at_once_is_not_announced_again() {
    let h = Harness::start(tree());
    h.focus(SAVE).await;
    // A popover inside the window makes the toolkit report the window as left and entered.
    h.push(EventKind::WindowDeactivated(node(WINDOW)));
    h.push(EventKind::WindowActivated(node(WINDOW)));
    tokio::time::sleep(Duration::from_millis(60)).await;
    h.focus(FILES).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said(), vec!["Settings, window. Save, button", "Files, table"]);
}

#[tokio::test(start_paused = true)]
async fn focus_arriving_in_the_window_just_reported_as_left_keeps_its_context() {
    let h = Harness::start(tree());
    h.focus(LANGUAGE_BUTTON).await;
    // A popup takes the activation; focus moves to an item that still belongs to the window.
    h.push(EventKind::WindowDeactivated(node(WINDOW)));
    tokio::time::sleep(Duration::from_millis(30)).await;
    h.focus(TURKISH).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said_after(1), vec!["list. Turkish"]);
}

#[tokio::test(start_paused = true)]
async fn a_window_that_stays_left_is_announced_again_on_return() {
    let h = Harness::start(tree());
    h.focus(SAVE).await;
    h.push(EventKind::WindowDeactivated(node(WINDOW)));
    h.settle().await;
    assert_eq!(h.provider.change_watch(), None);
    h.focus(SAVE).await;
    assert_eq!(h.said(), vec!["Settings, window. Save, button", "Settings, window. Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn focus_in_another_window_while_one_is_being_left_announces_the_new_window() {
    let p = tree();
    let app = p.add(other(0), None, Role::Application, "Other", &[]);
    let w = p.add(other(1), Some(&app), Role::Window, "Editor", &[]);
    p.add(other(2), Some(&w), Role::Button, "Run", &[State::Focusable]);
    let h = Harness::start(p);
    h.focus(SAVE).await;
    h.push(EventKind::WindowDeactivated(node(WINDOW)));
    h.provider.set_focus(&other(2));
    h.push(EventKind::FocusGained(other(2)));
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["Editor, window. Run, button"]);
    // The first window is left for good: returning announces it.
    h.focus(SAVE).await;
    assert_eq!(h.said_after(2), vec!["Settings, window. Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn an_unnamed_popup_window_with_nothing_focused_is_not_announced() {
    let h = Harness::start(tree());
    h.focus(SAVE).await;
    h.push(EventKind::WindowActivated(node(POPUP)));
    h.settle().await;
    assert_eq!(h.said().len(), 1);
    assert!(h.transcript().contains("skip activated window has no name and nothing in it has focus"), "{}", h.transcript());
    // What gains focus inside it is announced as usual.
    h.focus(POPUP_ITEM).await;
    assert_eq!(h.said_after(1), vec!["menu. Copy"]);
}

#[tokio::test(start_paused = true)]
async fn the_containers_repeated_focus_report_does_not_hide_its_active_item() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    // A row becomes active, and the toolkit reports the focus of the table once more right behind it.
    h.push(EventKind::ActiveDescendantChanged { node: node(FILES), child: node(REPORT) });
    h.push(EventKind::FocusGained(node(FILES)));
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["report.odt"]);
}

#[tokio::test(start_paused = true)]
async fn a_combo_box_whose_button_is_wrapped_in_a_container_is_still_the_combo_box() {
    let p = tree();
    let wrapped = p.add(node(60), Some(&node(WINDOW)), Role::ComboBox, "Country", &[State::Expandable]);
    let filler = p.add(node(61), Some(&wrapped), Role::Filler, "", &[]);
    p.add(node(62), Some(&filler), Role::ToggleButton, "", &[State::Focusable]);
    let h = Harness::start(p);
    h.focus(62).await;
    assert_eq!(h.said(), vec!["Settings, window. Country, combo box, collapsed"]);
}

#[tokio::test(start_paused = true)]
async fn an_active_item_of_a_text_field_does_not_end_the_following_of_its_text() {
    // A search field that keeps focus and points at a suggestion.
    let p = tree();
    let search = p.add(node(70), Some(&node(WINDOW)), Role::Entry, "Search", &[State::Focusable, State::Editable]);
    p.set_text(&search, "re", 2);
    let suggestions = p.add(node(71), Some(&node(WINDOW)), Role::List, "", &[]);
    p.add(node(72), Some(&suggestions), Role::ListItem, "report.odt", &[State::Selectable]);
    let h = Harness::start(p);
    h.focus(70).await;
    assert_eq!(h.provider.text_watch(), Some(node(70)));
    h.active(70, 72).await;
    assert_eq!(h.said_after(1), vec!["list. report.odt"]);
    // The user is still typing into the field: its text is still followed.
    assert_eq!(h.provider.text_watch(), Some(node(70)));
}

#[tokio::test(start_paused = true)]
async fn a_selection_report_does_not_move_the_user_off_the_active_row() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    h.active(FILES, SRC).await;
    // The user toggles the selection of the row they are on. Another row was
    // selected before: the first selected child is not where the user is.
    h.select(FILES, REPORT).await;
    assert_eq!(h.said_after(1), vec!["src, collapsed"]);
    assert_eq!(h.provider.change_watch(), Some(node(SRC)));
}

#[tokio::test(start_paused = true)]
async fn an_item_passed_by_while_it_was_read_is_not_said() {
    let h = Harness::start(tree());
    h.focus(FILES).await;
    // The application answers slowly, and its list reports the next item meanwhile.
    h.provider.set_delay(&node(REPORT), Duration::from_millis(40));
    h.push(EventKind::ActiveDescendantChanged { node: node(FILES), child: node(REPORT) });
    tokio::time::sleep(Duration::from_millis(10)).await;
    h.provider.set_delay(&node(REPORT), Duration::ZERO);
    h.push(EventKind::ActiveDescendantChanged { node: node(FILES), child: node(SRC) });
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["src, collapsed"]);
    assert!(!h.transcript().contains("report.odt"), "it was not begun and cut off either: {}", h.transcript());
}

#[tokio::test(start_paused = true)]
async fn a_view_that_shows_another_folder_says_the_item_it_selects_there() {
    let p = tree();
    let view = p.add(node(60), Some(&node(WINDOW)), Role::Panel, "Icon View", &[State::Focusable, State::Focused]);
    p.add(node(61), Some(&view), Role::ListItem, "letter.txt", &[State::Focusable]);
    p.add(node(62), Some(&view), Role::ListItem, "docs", &[State::Focusable]);
    let h = Harness::start(p);
    h.focus(61).await;
    h.provider.update(&node(60), |s| s.states = s.states.with(State::Focused));
    h.provider.set_gone(&node(61));
    h.push(EventKind::Defunct(node(61)));
    h.settle().await;
    // Nothing is said of the view that stays; the folder the user came from is selected in it.
    h.select(60, 62).await;
    assert_eq!(h.said_after(1), vec!["docs"]);
}

/// A list of messages: the canvas (70) has the focus, the list beside it (71)
/// never says it has it, and a page of another process (81) shows the message.
fn mail() -> MockProvider {
    let p = tree();
    p.add(node(70), Some(&node(WINDOW)), Role::Panel, "", &[State::Focusable]);
    let list = p.add(node(71), Some(&node(WINDOW)), Role::Table, "Messages", &[]);
    p.add(node(72), Some(&list), Role::ListItem, "Ada, The engine is ready", &[State::Focusable]);
    p.add(node(73), Some(&list), Role::ListItem, "Bob, Lunch", &[State::Focusable]);
    p.add(other(81), Some(&node(WINDOW)), Role::Document, "Message", &[State::Focusable]);
    p.set_selected_child(&node(70), Some(&node(72)));
    p
}

#[tokio::test(start_paused = true)]
async fn a_list_whose_canvas_has_the_focus_says_the_message_its_cursor_comes_to() {
    let h = Harness::start(mail());
    h.focus(70).await;
    h.active(71, 73).await;
    h.active(71, 72).await;
    assert_eq!(h.said(), vec!["Settings, window. Messages, table. Ada, The engine is ready", "Bob, Lunch", "Ada, The engine is ready"]);
}

#[tokio::test(start_paused = true)]
async fn a_page_beside_the_list_that_says_it_has_the_focus_does_not_take_the_user_there() {
    let h = Harness::start(mail());
    h.focus(70).await;
    h.active(71, 73).await;
    h.push(EventKind::FocusGained(other(81)));
    h.settle().await;
    h.active(71, 72).await;
    assert_eq!(h.said_after(1), vec!["Bob, Lunch", "Ada, The engine is ready"]);
    // The canvas says it has it no more: the user went to the page.
    h.provider.update(&node(70), |s| s.states = s.states.without(State::Focused));
    h.push(EventKind::FocusGained(other(81)));
    h.settle().await;
    assert_eq!(h.said_after(3), vec!["Message, document"]);
}

#[tokio::test(start_paused = true)]
async fn what_a_gtk_4_window_is_filled_with_after_it_came_is_said() {
    let p = tree();
    p.update(&node(WINDOW), |s| s.toolkit = auri_ax::Toolkit::Gtk4);
    let h = Harness::start(p);
    h.push(EventKind::WindowActivated(node(WINDOW)));
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window"]);
    // It takes the focus without a word of it.
    h.provider.set_focus(&node(SAVE));
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(h.said_after(1), vec!["Save, button"]);
}

#[path = "rows_gone.rs"]
mod rows_gone;
