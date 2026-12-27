//! Alt+Down and Alt+Up on a combo box that does not take them itself (the
//! drop-down of GTK 4): the keys are Auri's while focus is on it or in its
//! list, and Auri clicks its button. Against the in-memory provider, a
//! recorder of the groups of keys asked for, and a key passer that records
//! what it is asked.
use auri_ax::{AxEvent, EventKind, Role, State, Toolkit};
use auri_core::{layers, Core, CoreConfig, EventQueue, KeyPass, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const OK: u32 = 10;
const LANGUAGE: u32 = 20;
const BUTTON: u32 = 21;
const POPUP: u32 = 22;
const LIST: u32 = 23;
const ENGLISH: u32 = 24;
/// A combo box of a toolkit that opens it with Alt+Down by itself.
const OTHER: u32 = 30;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    layer: Arc<Mutex<Vec<u32>>>,
    passed: Arc<Mutex<Vec<KeyPass>>>,
}

/// A window of a GTK 4 program as it reports a drop-down: the combo box,
/// the button inside it that takes the focus, and its list in a list box
/// beside the button. And a combo box of another toolkit.
fn start() -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Settings", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Settings", &[]);
    p.add(node(OK), Some(&w), Role::Button, "OK", &[State::Focusable]);
    let combo = p.add(node(LANGUAGE), Some(&w), Role::ComboBox, "Language", &[State::Expandable]);
    p.add(node(BUTTON), Some(&combo), Role::ToggleButton, "Language", &[State::Focusable]);
    let popup = p.add(node(POPUP), Some(&combo), Role::Panel, "", &[]);
    let list = p.add(node(LIST), Some(&popup), Role::List, "", &[]);
    p.add(node(ENGLISH), Some(&list), Role::ListItem, "English", &[State::Focusable]);
    for n in [OK, LANGUAGE, BUTTON, POPUP, LIST, ENGLISH] {
        p.update(&node(n), |s| s.toolkit = Toolkit::Gtk4);
    }
    p.add(node(OTHER), Some(&w), Role::ComboBox, "Size", &[State::Focusable, State::Expandable]);
    p.update(&node(OTHER), |s| s.toolkit = Toolkit::Qt);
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
    async fn command(&self, id: &str) -> Instant {
        let at = Instant::now();
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        at
    }
    fn last(&self) -> String {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).next_back().unwrap_or_default()
    }
    /// Whether the keys that open a combo box are Auri's now.
    fn opening(&self) -> bool {
        self.layer.lock().unwrap().last().is_some_and(|on| on & layers::OPEN != 0)
    }
}

#[tokio::test(start_paused = true)]
async fn the_keys_are_auris_on_a_drop_down_of_gtk_4_and_in_its_list_and_nowhere_else() {
    let h = start();
    h.focus(OK).await;
    assert!(!h.opening(), "a button takes its own keys");
    // The button of the drop-down has the focus: the user is on the combo box.
    h.focus(BUTTON).await;
    assert!(h.last().starts_with("Language, combo box"), "{}", h.last());
    assert!(h.opening());
    // In its open list.
    h.focus(ENGLISH).await;
    assert!(h.opening());
    // A combo box of a toolkit that opens it by itself keeps the keys.
    h.focus(OTHER).await;
    assert!(h.last().starts_with("Size, combo box"), "{}", h.last());
    assert!(!h.opening());
    h.focus(BUTTON).await;
    assert!(h.opening());
    h.focus(OK).await;
    assert!(!h.opening());
}

#[tokio::test(start_paused = true)]
async fn alt_down_clicks_the_button_of_the_drop_down_from_it_and_from_its_list() {
    let h = start();
    h.focus(BUTTON).await;
    h.command("focus.open-or-close").await;
    assert_eq!(h.provider.activated(), [node(BUTTON)], "the button opens it");
    // The application moves the focus into the list; there the button, found inside the combo box, closes it.
    h.focus(ENGLISH).await;
    h.command("focus.open-or-close").await;
    assert_eq!(h.provider.activated(), [node(BUTTON), node(BUTTON)]);
    assert!(h.passed.lock().unwrap().is_empty(), "a key that did its work is not passed on");
}

#[tokio::test(start_paused = true)]
async fn a_button_that_does_nothing_leaves_the_key_to_the_application() {
    let h = start();
    h.provider.set_inert(&node(BUTTON));
    h.focus(BUTTON).await;
    let at = h.command("focus.open-or-close").await;
    assert!(h.provider.activated().is_empty());
    assert!(matches!(h.passed.lock().unwrap().as_slice(), [KeyPass::Taken { at: passed }] if *passed == at));
    // Without a drop-down under the focus the command passes the key on too.
    h.focus(OK).await;
    h.command("focus.open-or-close").await;
    assert_eq!(h.passed.lock().unwrap().len(), 2);
}
