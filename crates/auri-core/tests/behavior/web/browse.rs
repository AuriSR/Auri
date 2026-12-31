//! Reading documents: browse mode and focus mode, quick navigation, and
//! moving through what a document holds. Against the in-memory provider.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const BACK: u32 = 10;
const DOCUMENT: u32 = 20;
const WELCOME: u32 = 21;
const INTRO: u32 = 22;
const DOCS: u32 = 23;
const INSTALL: u32 = 24;
const SEARCH: u32 = 25;
const GO: u32 = 26;
const USAGE: u32 = 27;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    /// Every switch of the groups of browse keys, in order.
    layer: Arc<Mutex<Vec<u32>>>,
}

fn start() -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Browser", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Example - Browser", &[]);
    p.add(node(BACK), Some(&w), Role::Button, "Back", &[State::Focusable]);
    let doc = p.add(node(DOCUMENT), Some(&w), Role::Document, "Example", &[State::Focusable]);
    p.add(node(WELCOME), Some(&doc), Role::Heading, "Welcome", &[]);
    p.update(&node(WELCOME), |s| s.level = Some(1));
    p.add(node(INTRO), Some(&doc), Role::Paragraph, "", &[]);
    p.set_content(&node(INTRO), "Auri reads the screen.");
    p.add(node(DOCS), Some(&doc), Role::Link, "Docs", &[State::Focusable]);
    p.add(node(INSTALL), Some(&doc), Role::Heading, "Install", &[]);
    p.update(&node(INSTALL), |s| s.level = Some(2));
    p.add(node(SEARCH), Some(&doc), Role::Entry, "Search", &[State::Focusable, State::Editable]);
    p.add(node(GO), Some(&doc), Role::Button, "Go", &[State::Focusable]);
    p.add(node(USAGE), Some(&doc), Role::Heading, "Usage", &[]);
    p.update(&node(USAGE), |s| s.level = Some(2));
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let layer = Arc::new(Mutex::new(Vec::new()));
    let switches = layer.clone();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(input_rx)
        .with_layers(move |on| switches.lock().unwrap().push(on));
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, layer }
}

impl Harness {
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    /// The groups of keys that are Auri's now.
    fn layers(&self) -> u32 {
        // The keypad of flat review is Auri's whatever has focus: these are the groups of browse mode.
        self.layer.lock().unwrap().last().copied().unwrap_or(0) & !(auri_core::layers::REVIEW | auri_core::layers::SAID)
    }
    /// True when the keys that move the reading are Auri's: browse mode.
    fn layer_on(&self) -> bool {
        self.layers() & auri_core::layers::MOVE != 0
    }
}

#[tokio::test(start_paused = true)]
async fn a_document_is_read_in_browse_mode_and_typed_into_in_focus_mode() {
    let h = start();
    // The browser's own controls are no document: nothing is said about modes.
    h.focus(BACK).await;
    assert_eq!(h.said(), ["Example - Browser, window. Back, button"]);
    assert!(!h.layer_on());
    // Into the page: the keys of browse mode are taken. The mode is not
    // said: NVDA tells a mode only when it is not the one told last, and
    // browse mode is that before anything was told.
    h.focus(DOCS).await;
    assert_eq!(h.said()[1..], ["Example, document. Docs, link"]);
    assert!(h.layer_on());
    // A field to type into: its keys belong to the page.
    h.focus(SEARCH).await;
    assert_eq!(h.last(), "Focus mode");
    assert!(!h.layer_on());
    // Moving on inside the page says the mode only when it changes.
    h.focus(GO).await;
    assert_eq!(h.last(), "Browse mode");
    let before = h.said().len();
    h.focus(DOCS).await;
    assert_eq!(h.said()[before..], ["Docs, link"]);
    // Out of the page: the keys are given back.
    h.focus(BACK).await;
    assert!(!h.layer_on());
}

#[tokio::test(start_paused = true)]
async fn single_keys_move_to_the_next_and_previous_element_of_a_kind() {
    let h = start();
    h.focus(DOCS).await;
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "Install, heading level 2");
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "Usage, heading level 2");
    // No wrapping: the end is said.
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "No next heading");
    h.command("nav.heading.previous").await;
    assert_eq!(h.last(), "Install, heading level 2");
    h.command("nav.heading.previous").await;
    assert_eq!(h.last(), "Welcome, heading level 1");
    h.command("nav.heading.previous").await;
    assert_eq!(h.last(), "No previous heading");
    // By level, and other kinds, from where the reading is now.
    h.command("nav.heading-2.next").await;
    assert_eq!(h.last(), "Install, heading level 2");
    h.command("nav.heading-1.next").await;
    assert_eq!(h.last(), "No next heading at level 1");
    h.command("nav.button.next").await;
    assert_eq!(h.last(), "Go, button");
    h.command("nav.link.previous").await;
    assert_eq!(h.last(), "Docs, link");
    h.command("nav.table.next").await;
    assert_eq!(h.last(), "No next table");
}

#[tokio::test(start_paused = true)]
async fn arriving_brings_the_element_into_view_and_leaves_the_focus_where_it_is() {
    let h = start();
    h.focus(DOCS).await;
    assert_eq!(h.layers() & auri_core::layers::TAB, 0, "the reading is where the focus is: Tab is the browser's");
    h.command("nav.button.next").await;
    assert_eq!(h.provider.scrolled(), [node(GO)]);
    // Reading never moves the focus: nothing is asked of the application.
    assert_eq!(h.provider.focus_grabs(), Vec::<auri_ax::NodeId>::new());
    // From now on Tab goes on from where the reading is.
    assert_ne!(h.layers() & auri_core::layers::TAB, 0);
    h.command("nav.heading.next").await;
    h.command("nav.edit.previous").await;
    assert_eq!(h.last(), "Search, edit");
    assert_eq!(h.provider.focus_grabs(), Vec::<auri_ax::NodeId>::new());
    assert!(h.layer_on(), "moving by single keys never leaves browse mode");
}

#[tokio::test(start_paused = true)]
async fn the_mode_key_switches_and_holds_the_mode() {
    let h = start();
    h.focus(BACK).await;
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Not in a document");
    h.focus(DOCS).await;
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Focus mode");
    assert!(!h.layer_on());
    // Chosen by hand, it stays whatever gets focus.
    h.focus(GO).await;
    assert_eq!(h.last(), "Go, button");
    assert!(!h.layer_on());
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Browse mode");
    assert!(h.layer_on());
    // And from then on the mode follows the focus again.
    h.focus(SEARCH).await;
    assert_eq!(h.last(), "Focus mode");
}

#[tokio::test(start_paused = true)]
async fn up_and_down_read_the_document_piece_by_piece() {
    let h = start();
    h.focus(DOCS).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "heading level 2, Install");
    h.command("browse.previous").await;
    assert_eq!(h.last(), "link, Docs");
    h.command("browse.previous").await;
    assert_eq!(h.last(), "Auri reads the screen.");
    h.command("browse.previous").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
    // At the top the same piece is read again.
    let before = h.said().len();
    h.command("browse.previous").await;
    assert_eq!(h.said()[before..], ["heading level 1, Welcome"]);
    for _ in 0..6 {
        h.command("browse.next").await;
    }
    assert_eq!(h.last(), "heading level 2, Usage");
    h.command("browse.next").await;
    assert_eq!(h.last(), "heading level 2, Usage");
}

#[tokio::test(start_paused = true)]
async fn enter_on_a_field_that_refuses_the_focus_presses_it() {
    let h = start();
    h.focus(DOCS).await;
    h.provider.refuse_focus();
    h.command("nav.edit.next").await;
    h.command("browse.activate").await;
    // Asked for the focus first, and pressed when that was refused.
    assert_eq!(h.provider.focus_grabs().last(), Some(&node(SEARCH)));
    assert_eq!(h.provider.activated(), [node(SEARCH)]);
}

#[tokio::test(start_paused = true)]
async fn enter_activates_what_the_reading_is_on() {
    let h = start();
    h.focus(DOCS).await;
    // On a link or a button: its action.
    h.command("nav.button.next").await;
    h.command("browse.activate").await;
    assert_eq!(h.provider.activated(), [node(GO)]);
    // On a field to type into: focus goes to it, and with the focus the mode follows.
    h.command("nav.edit.previous").await;
    h.command("browse.activate").await;
    assert_eq!(h.provider.focus_grabs().last(), Some(&node(SEARCH)));
    assert_eq!(h.provider.activated(), [node(GO)]);
    h.focus(SEARCH).await;
    assert_eq!(h.last(), "Focus mode");
    assert!(!h.layer_on());
}

#[tokio::test(start_paused = true)]
async fn choosing_focus_mode_by_hand_puts_focus_where_the_reading_is() {
    let h = start();
    h.focus(DOCS).await;
    h.command("nav.edit.next").await;
    assert_eq!(h.provider.focus_grabs(), Vec::<auri_ax::NodeId>::new());
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Focus mode");
    assert_eq!(h.provider.focus_grabs(), [node(SEARCH)]);
}

#[tokio::test(start_paused = true)]
async fn a_list_is_announced_by_its_size_not_by_reading_all_of_it() {
    let h = start();
    let list = h.provider.add(node(40), Some(&node(DOCUMENT)), Role::List, "", &[]);
    h.provider.set_content(&list, "one two three");
    for (i, name) in ["one", "two", "three"].iter().enumerate() {
        h.provider.add(node(41 + i as u32), Some(&list), Role::ListItem, name, &[]);
    }
    h.provider.update(&list, |s| s.child_count = 3);
    h.focus(DOCS).await;
    h.command("nav.list.next").await;
    // With its first line, as NVDA reads it: the reading is on its first item.
    assert_eq!(h.last(), "list with 3 items, one");
    h.command("nav.list-item.next").await;
    assert_eq!(h.last(), "two");
}

#[tokio::test(start_paused = true)]
async fn a_search_field_that_opens_suggestions_is_found_as_an_edit_field() {
    let h = start();
    // A field that text is typed into and that expands: a combo box by role.
    h.provider.add(node(50), Some(&node(DOCUMENT)), Role::ComboBox, "City", &[State::Focusable, State::Editable, State::Expandable]);
    // A combo box that only chooses is not a field to type into.
    h.provider.add(node(51), Some(&node(DOCUMENT)), Role::ComboBox, "Country", &[State::Focusable, State::Expandable]);
    h.focus(GO).await;
    h.command("nav.edit.next").await;
    assert_eq!(h.last(), "City, combo box, collapsed");
    h.command("nav.edit.next").await;
    assert_eq!(h.last(), "No next edit field");
    // Both are combo boxes for the key that looks for those.
    h.command("nav.combo-box.next").await;
    assert_eq!(h.last(), "Country, combo box, collapsed");
    h.command("nav.combo-box.previous").await;
    assert_eq!(h.last(), "City, combo box, collapsed");
}

#[tokio::test(start_paused = true)]
async fn a_suggestion_of_a_search_field_does_not_end_focus_mode() {
    let h = start();
    let field = h.provider.add(node(50), Some(&node(DOCUMENT)), Role::ComboBox, "City", &[State::Focusable, State::Editable, State::Expandable]);
    let list = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::List, "", &[]);
    // As one browser exposes it: the suggestion itself takes no focus.
    let item = h.provider.add(node(61), Some(&list), Role::ListItem, "Ankara", &[State::Selectable]);
    h.focus(50).await;
    assert_eq!(h.last(), "Focus mode");
    h.queue.push(AxEvent::now(EventKind::ActiveDescendantChanged { node: field, child: item }));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(h.last().contains("Ankara"), "{}", h.last());
    assert!(!h.layer_on(), "the arrow keys still belong to the field");
}

#[tokio::test(start_paused = true)]
async fn a_suggestion_that_is_reported_as_focused_keeps_focus_mode_too() {
    let h = start();
    h.provider.add(node(50), Some(&node(DOCUMENT)), Role::ComboBox, "City", &[State::Focusable, State::Editable, State::Expandable]);
    let list = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::List, "", &[]);
    h.provider.add(node(61), Some(&list), Role::ListItem, "Ankara", &[State::Selectable]);
    h.focus(50).await;
    // Another browser reports the suggestion as the focused object.
    h.focus(61).await;
    assert!(!h.layer_on());
    assert!(!h.said().contains(&"Browse mode".to_string()), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_password_field_is_never_read_piece_by_piece() {
    let h = start();
    let secret = h.provider.add(node(70), Some(&node(DOCUMENT)), Role::PasswordEntry, "", &[State::Focusable, State::Editable]);
    h.provider.update(&secret, |s| s.protection = auri_ax::Protection::Protected);
    h.provider.set_content(&secret, "hunter2");
    h.focus(GO).await;
    for _ in 0..3 {
        h.command("browse.next").await;
    }
    h.command("nav.edit.next").await;
    assert!(!h.said().iter().any(|s| s.contains("hunter2")), "{:?}", h.said());
    assert!(h.said().iter().any(|s| s.contains("password edit")), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn focus_that_cannot_be_read_gives_the_keys_back() {
    let h = start();
    h.focus(DOCS).await;
    assert!(h.layer_on());
    // Focus goes to something of the browser's own that does not answer.
    h.provider.set_gone(&node(BACK));
    h.focus(BACK).await;
    assert!(!h.layer_on(), "letters must reach whatever has focus now");
}

#[tokio::test(start_paused = true)]
async fn an_item_of_a_control_outside_the_page_gives_the_keys_back() {
    let h = start();
    // A tab strip of the browser itself: its container takes focus, a tab is selected in it.
    let strip = h.provider.add(node(80), Some(&node(2)), Role::TabList, "", &[State::Focusable]);
    let tab = h.provider.add(node(81), Some(&strip), Role::Tab, "Example", &[State::Selectable, State::Selected]);
    h.provider.set_selected_child(&strip, Some(&tab));
    h.focus(DOCS).await;
    assert!(h.layer_on());
    h.focus(80).await;
    assert!(!h.layer_on());
}

#[tokio::test(start_paused = true)]
async fn enter_on_the_field_that_already_has_focus_gives_focus_mode() {
    let h = start();
    h.focus(SEARCH).await;
    assert_eq!(h.last(), "Focus mode");
    h.command("mode.toggle").await;
    h.command("mode.toggle").await;
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Browse mode");
    assert!(h.layer_on());
    // No focus report will come: the field has focus already.
    h.command("browse.activate").await;
    assert_eq!(h.last(), "Focus mode");
    assert!(!h.layer_on());
}

#[tokio::test(start_paused = true)]
async fn a_list_box_that_keeps_the_focus_itself_gets_focus_mode() {
    let h = start();
    h.provider.add(node(90), Some(&node(DOCUMENT)), Role::List, "Fruit", &[State::Focusable]);
    h.focus(DOCS).await;
    h.focus(90).await;
    assert_eq!(h.last(), "Focus mode");
    assert!(!h.layer_on());
}

/// A program built like a web page: its window is one document, and all of
/// it but the part meant for reading declares itself an application.
fn start_program() -> Harness {
    let h = start();
    let p = &h.provider;
    let app = p.add(node(100), None, Role::Application, "Editor", &[]);
    let w = p.add(node(101), Some(&app), Role::Window, "Editor", &[]);
    let page = p.add(node(102), Some(&w), Role::Document, "Editor", &[State::Focusable]);
    let workbench = p.add(node(103), Some(&page), Role::Unknown(78), "", &[]);
    p.add(node(104), Some(&workbench), Role::Button, "Explorer", &[State::Focusable]);
    p.add(node(105), Some(&workbench), Role::Link, "Open folder", &[State::Focusable]);
    let help = p.add(node(106), Some(&workbench), Role::Document, "Getting started", &[State::Focusable]);
    p.add(node(107), Some(&help), Role::Link, "Learn the basics", &[State::Focusable]);
    h
}

#[tokio::test(start_paused = true)]
async fn a_program_that_is_an_application_all_over_keeps_its_keys() {
    let h = start_program();
    // Coming in, on the page itself or on something in it: no word about
    // modes, and no key is Auri's, Escape included.
    h.provider.update(&node(102), |s| s.application_document = true);
    h.focus(102).await;
    assert_eq!(h.said(), ["Editor, window. Editor, document"]);
    assert_eq!(h.layers(), 0);
    h.focus(104).await;
    assert_eq!(h.last(), "Explorer, button");
    assert_eq!(h.layers(), 0);
    h.focus(105).await;
    assert_eq!(h.last(), "Open folder, link");
    assert_eq!(h.layers(), 0);
    // A document inside it is there to be read: browse mode. Nothing was
    // said of the focus mode of the application, so browse mode is still
    // the mode told last, and is not told again (NVDA's reportPassThrough).
    h.focus(107).await;
    assert_eq!(h.last(), "Getting started, document. Learn the basics, link");
    assert!(h.layer_on());
    h.focus(104).await;
    assert_eq!(h.last(), "Focus mode");
    assert_eq!(h.layers(), 0);
    // Browse mode chosen by hand stays, though focus moves on in the application.
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Browse mode");
    h.focus(105).await;
    assert!(h.layer_on());
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Focus mode");
    assert_eq!(h.layers(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_document_that_is_edited_as_a_whole_has_no_modes() {
    let h = start();
    let p = &h.provider;
    // The body of a message being written: a document that is one text field.
    let body = p.add(node(110), Some(&node(2)), Role::Document, "Message body", &[State::Focusable, State::Editable]);
    p.add(node(111), Some(&body), Role::Paragraph, "Dear Ada", &[State::Editable]);
    h.focus(110).await;
    assert_eq!(h.said().len(), 1, "{:?}", h.said());
    assert_eq!(h.layers(), 0, "every key is typing");
    h.focus(111).await;
    assert_eq!(h.layers(), 0);
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Not in a document");
}

#[tokio::test(start_paused = true)]
async fn a_grid_whose_cells_take_focus_is_moved_through_with_its_own_keys() {
    let h = start();
    // A list of messages: rows and cells that take focus. A table that is only read: cells that do not.
    let grid = h.provider.add(node(120), Some(&node(DOCUMENT)), Role::Table, "Messages", &[]);
    h.provider.add(node(121), Some(&grid), Role::Cell, "Notes on the engine", &[State::Focusable]);
    let table = h.provider.add(node(130), Some(&node(DOCUMENT)), Role::Table, "Prices", &[]);
    h.provider.add(node(131), Some(&table), Role::Cell, "900", &[]);
    h.focus(DOCS).await;
    h.focus(121).await;
    assert_eq!(h.last(), "Focus mode");
    assert!(!h.layer_on(), "the arrow keys belong to the grid");
    h.focus(DOCS).await;
    assert_eq!(h.last(), "Browse mode");
}

#[tokio::test(start_paused = true)]
async fn the_focus_on_a_document_inside_the_page_says_nothing_and_leaves_the_reading() {
    let h = start();
    let frame = h.provider.add(node(30), Some(&node(DOCUMENT)), Role::Window, "Delivery", &[]);
    let inner = h.provider.add(node(31), Some(&frame), Role::Document, "Returns", &[State::Focusable]);
    h.provider.add(node(32), Some(&inner), Role::Paragraph, "", &[]);
    h.provider.set_content(&node(32), "Within 14 days.");
    h.focus(DOCS).await;
    let before = h.said().len();
    // A frame that loaded another page gives the focus to its document: the Windows screen reader ignores it.
    h.focus(31).await;
    assert_eq!(h.said().len(), before);
    assert!(h.layer_on());
    // The reading is still on the link.
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "Install, heading level 2");
}
