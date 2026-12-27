//! Keys of browse mode that go on to the page, as the Windows screen reader
//! passes them: the context menu key and its kind to what the reading is
//! on, Alt+Down on a control that opens, Tab past the last element, and
//! the next key. Against the in-memory provider and a key passer that
//! records what it is asked.
use auri_ax::{AxEvent, EventKind, NodeId, Role, State};
use auri_core::{layers, Core, CoreConfig, EventQueue, KeyPass, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const DOCUMENT: u32 = 20;
const WELCOME: u32 = 21;
const DOCS: u32 = 23;
const SIZE: u32 = 24;
const OPTIONS: u32 = 25;
const MEDIUM: u32 = 26;
const ABOUT: u32 = 27;
const END: u32 = 28;
/// A context menu, in a window of its own without a name (as browsers show it).
const POPUP: u32 = 50;
const MENU: u32 = 51;
const OPEN: u32 = 52;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    layer: Arc<Mutex<Vec<u32>>>,
    /// Every key the core asked to pass on, in order.
    passed: Arc<Mutex<Vec<KeyPass>>>,
}

/// A page: a heading, a paragraph, a link, a combo box that is collapsed
/// (its list inside it), a link, and a paragraph after the last link.
fn start() -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Browser", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Example - Browser", &[]);
    let doc = p.add(node(DOCUMENT), Some(&w), Role::Document, "Example", &[State::Focusable]);
    p.add(node(WELCOME), Some(&doc), Role::Heading, "Welcome", &[]);
    p.update(&node(WELCOME), |s| s.level = Some(1));
    p.add(node(22), Some(&doc), Role::Paragraph, "", &[]);
    p.set_content(&node(22), "Auri reads the screen.");
    p.add(node(DOCS), Some(&doc), Role::Link, "Docs", &[State::Focusable]);
    // Collapsed as a browser reports it: it can be expanded, and is not.
    let size = p.add(node(SIZE), Some(&doc), Role::ComboBox, "Size", &[State::Focusable, State::Expandable]);
    let options = p.add(node(OPTIONS), Some(&size), Role::Menu, "", &[]);
    p.add(node(MEDIUM), Some(&options), Role::MenuItem, "Medium", &[State::Focusable]);
    p.add(node(ABOUT), Some(&doc), Role::Link, "About", &[State::Focusable]);
    p.add(node(END), Some(&doc), Role::Paragraph, "The end.", &[]);
    let popup = p.add(node(POPUP), Some(&app), Role::Window, "", &[]);
    let menu = p.add(node(MENU), Some(&popup), Role::Menu, "", &[]);
    p.add(node(OPEN), Some(&menu), Role::MenuItem, "Open link in new tab", &[State::Focusable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let layer = Arc::new(Mutex::new(Vec::new()));
    let switches = layer.clone();
    let passed = Arc::new(Mutex::new(Vec::new()));
    let asked = passed.clone();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(input_rx)
        .with_layers(move |on| switches.lock().unwrap().push(on))
        .with_key_passing(move |pass| asked.lock().unwrap().push(pass));
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, layer, passed }
}

impl Harness {
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    /// Run a command as its key does; returns when the key was pressed.
    async fn command(&self, id: &str) -> Instant {
        let at = Instant::now();
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        at
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    /// The keys passed on since the last call.
    fn passed(&self) -> Vec<KeyPass> {
        std::mem::take(&mut *self.passed.lock().unwrap())
    }
    /// True when the keys that move the reading are Auri's: browse mode.
    fn browsing(&self) -> bool {
        self.layer.lock().unwrap().last().copied().unwrap_or(0) & layers::MOVE != 0
    }
}

#[tokio::test(start_paused = true)]
async fn the_keys_of_the_page_give_focus_to_what_the_reading_is_on_and_go_on_to_it() {
    let h = start();
    h.focus(DOCS).await;
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "About, link");
    // Shift+F10 on the link the reading is on: it gets the focus, and the key goes to it.
    let before = h.said().len();
    let at = h.command("browse.pass-through").await;
    assert_eq!(h.provider.focus_grabs(), [node(ABOUT)]);
    assert_eq!(h.passed(), [KeyPass::Taken { at }]);
    // Its focus report is Auri's own doing: not said again, and the mode stays.
    h.focus(ABOUT).await;
    assert_eq!(h.said().len(), before, "nothing is said: {:?}", &h.said()[before..]);
    assert!(h.browsing());
    // On what has the focus already, the key goes on at once.
    let at = h.command("browse.pass-through").await;
    assert_eq!(h.provider.focus_grabs(), [node(ABOUT)]);
    assert_eq!(h.passed(), [KeyPass::Taken { at }]);
    // On text that nothing around takes focus: the key goes on, focus stays.
    h.command("browse.top").await;
    let at = h.command("browse.pass-through").await;
    assert_eq!(h.provider.focus_grabs(), [node(ABOUT)]);
    assert_eq!(h.passed(), [KeyPass::Taken { at }]);
}

#[tokio::test(start_paused = true)]
async fn tab_past_the_last_element_is_the_browsers() {
    let h = start();
    h.focus(ABOUT).await;
    // The reading past the last thing that takes focus: Tab goes to the
    // browser, which takes focus to its own controls. Nothing is said.
    h.command("browse.next").await;
    assert_eq!(h.last(), "The end.");
    let before = h.said().len();
    let at = h.command("browse.tab-next").await;
    assert_eq!(h.passed(), [KeyPass::Taken { at }]);
    assert!(h.provider.focus_grabs().is_empty(), "no going around to the first element");
    assert_eq!(h.said().len(), before);
    // Shift+Tab before the first one, the same.
    h.command("browse.top").await;
    let at = h.command("browse.tab-previous").await;
    assert_eq!(h.passed(), [KeyPass::Taken { at }]);
    assert!(h.provider.focus_grabs().is_empty());
    // With something after the reading, Tab gives it the focus, as before.
    h.command("browse.tab-next").await;
    assert_eq!(h.provider.focus_grabs(), [node(DOCS)]);
    assert!(h.passed().is_empty());
}

#[tokio::test(start_paused = true)]
async fn alt_down_opens_a_collapsed_combo_box_in_focus_mode_until_it_closes_again() {
    let h = start();
    h.focus(DOCS).await;
    h.command("nav.combo-box.next").await;
    assert!(h.last().starts_with("Size, combo box"), "{}", h.last());
    let at = h.command("browse.next-sentence").await;
    // It gets the focus first, and then the key.
    assert_eq!(h.provider.focus_grabs(), [node(SIZE)]);
    assert_eq!(h.passed(), [KeyPass::Taken { at }]);
    assert_eq!(h.last(), "Focus mode");
    assert!(!h.browsing());
    // The report of the focus Auri gave it changes nothing.
    let before = h.said().len();
    h.focus(SIZE).await;
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);
    assert!(!h.browsing());
    // The key opens it, and focus goes into its open list, inside it: still focus mode.
    h.provider.update(&node(SIZE), |s| s.states = s.states.with(State::Expanded));
    h.focus(MEDIUM).await;
    assert!(!h.said()[before..].iter().any(|s| s.contains("mode")), "{:?}", &h.said()[before..]);
    assert!(!h.browsing());
    // The list closed (the combo box is collapsed again), and focus is back on it: browse mode.
    h.provider.update(&node(SIZE), |s| s.states = s.states.without(State::Expanded));
    h.focus(SIZE).await;
    assert_eq!(h.last(), "Browse mode");
    assert!(h.browsing());
    // Focus on it again later is no closing any more: a combo box gets focus mode, as always.
    h.focus(DOCS).await;
    h.focus(SIZE).await;
    assert_eq!(h.last(), "Focus mode");
}

#[tokio::test(start_paused = true)]
async fn alt_down_on_a_control_that_is_open_or_on_text_is_not_an_opening() {
    let h = start();
    h.focus(DOCS).await;
    // On text: no control there takes the key; the keys move by sentence.
    h.command("browse.top").await;
    let before = h.said().len();
    h.command("browse.next-sentence").await;
    h.command("browse.previous-sentence").await;
    assert!(h.passed().is_empty());
    assert!(h.provider.focus_grabs().is_empty());
    assert_eq!(h.said().len(), before + 2, "each key says a sentence");
    // On a combo box that is open already: the key goes to it, and browse mode stays.
    h.provider.update(&node(SIZE), |s| s.states = s.states.with(State::Expanded));
    h.command("nav.combo-box.next").await;
    let at = h.command("browse.previous-sentence").await;
    assert_eq!(h.passed(), [KeyPass::Taken { at }]);
    assert!(h.browsing());
    assert!(!h.last().contains("mode"), "{}", h.last());
    // The report of the focus it was given leaves browse mode as it is.
    h.focus(SIZE).await;
    assert!(h.browsing());
    // In focus mode the keys are not Auri's: nothing happens.
    h.command("mode.toggle").await;
    assert!(!h.browsing());
    h.command("browse.next-sentence").await;
    assert!(h.passed().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_next_key_goes_to_the_application() {
    let h = start();
    h.focus(DOCS).await;
    h.command("input.pass-next-key").await;
    assert_eq!(h.passed(), [KeyPass::Next]);
    assert_eq!(h.last(), "Pass next key through");
}

#[tokio::test(start_paused = true)]
async fn a_context_menu_the_key_opened_is_where_the_keys_go() {
    let h = start();
    h.focus(DOCS).await;
    // A menu that comes on screen with no key passed on is nothing to do with the page.
    h.queue.push(AxEvent::now(EventKind::Appeared(node(MENU))));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(h.browsing());
    // Shift+F10, and the browser shows its menu without giving anything in it focus
    // (Firefox): the menu is the focus, and the keys are its own.
    h.command("browse.pass-through").await;
    h.queue.push(AxEvent::now(EventKind::Appeared(node(MENU))));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(h.last().ends_with("menu"), "{}", h.last());
    assert!(!h.browsing());
    // Down reaches it: its first item.
    h.focus(OPEN).await;
    assert!(h.last().starts_with("Open link in new tab"), "{}", h.last());
    // Escape closes it: back on the link, in browse mode.
    h.focus(DOCS).await;
    assert!(h.browsing());
}

#[tokio::test(start_paused = true)]
async fn escape_goes_to_a_menu_of_the_page_that_has_the_focus_itself() {
    let h = start();
    // A page that keeps the focus on its menu, and only names the item it is on.
    let menu = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::Menu, "Options", &[State::Focusable]);
    h.provider.add(node(61), Some(&menu), Role::MenuItem, "Bold", &[State::Focusable]);
    h.focus(60).await;
    assert!(!h.browsing());
    assert_eq!(*h.layer.lock().unwrap().last().unwrap() & layers::ESCAPE, 0, "the page closes its menu");
    h.focus(DOCS).await;
    assert!(h.browsing());
}

#[tokio::test(start_paused = true)]
async fn a_window_with_nothing_focused_that_holds_a_menu_gives_the_menu_focus_from_a_page() {
    let h = start();
    h.focus(DOCS).await;
    // A window of another program, and one of the browser with no key
    // pressed, that come up with a menu in them: nothing to do with the page.
    let other = |n: u32| NodeId::new(":1.9", format!("/other/{n}"), 0);
    let app = h.provider.add(other(1), None, Role::Application, "Other", &[]);
    let popup = h.provider.add(other(2), Some(&app), Role::Window, "", &[]);
    h.provider.add(other(3), Some(&popup), Role::Menu, "", &[]);
    let before = h.said().len();
    for window in [popup, node(POPUP)] {
        h.queue.push(AxEvent::now(EventKind::WindowActivated(window)));
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);
    assert!(h.browsing());
    // Chromium activates the window of its context menu and focuses nothing in it.
    h.command("browse.pass-through").await;
    h.queue.push(AxEvent::now(EventKind::WindowActivated(node(POPUP))));
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert!(h.last().ends_with("menu"), "{}", h.last());
    assert!(!h.browsing());
}

#[tokio::test(start_paused = true)]
async fn in_native_selection_mode_copying_is_the_browser_s_as_nvda_sends_the_key_on() {
    let h = start();
    h.focus(DOCS).await;
    h.command("browse.top").await;
    h.command("browse.native-selection").await;
    assert_eq!(h.last(), "Native app selection mode enabled");
    h.passed();
    // Nothing selected: Auri says so, and the key is not passed.
    h.command("select.copy").await;
    assert_eq!(h.last(), "No selection");
    assert!(h.passed().is_empty());
    h.command("select.next-word").await;
    let at = h.command("select.copy").await;
    assert_eq!(h.passed(), [KeyPass::Taken { at }]);
}
