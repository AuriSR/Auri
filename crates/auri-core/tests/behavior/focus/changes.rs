//! Changes on the object the user is on: its states, value, and name.
//! Against the in-memory provider, with paused time. Each test asserts on what
//! was said, and on what was deliberately not.
use auri_ax::{AxEvent, EventKind, Role, State, Value};
use auri_core::{Core, CoreConfig, EntryKind, EventQueue, KeyCause, MoveUnit, SharedLog, UserInput};
use auri_speech::recording::{Recording, RecordingBackend};
use auri_speech::Fate;
use auri_testkit::{node, MockProvider, APP};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

const WINDOW: u32 = 2;
const PLAY: u32 = 12;
const BANNER: u32 = 13;
const SAVE: u32 = 14;
const VOLUME: u32 = 16;
const BOLD: u32 = 17;

fn tree() -> MockProvider {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(WINDOW), Some(&app), Role::Window, "Settings", &[]);
    let filler = p.add(node(4), Some(&w), Role::Filler, "", &[]);
    p.add(node(PLAY), Some(&filler), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    p.add(node(BANNER), Some(&filler), Role::CheckBox, "Show banner", &[State::Focusable]);
    p.add(node(SAVE), Some(&filler), Role::Button, "Save", &[State::Focusable]);
    p.add(node(VOLUME), Some(&filler), Role::Slider, "Volume", &[State::Focusable]);
    p.update(&node(VOLUME), |s| s.value = Some(Value { current: 40.0, minimum: 0.0, maximum: 100.0, text: None }));
    p.add(node(BOLD), Some(&filler), Role::ToggleButton, "Bold", &[State::Focusable]);
    p
}

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    recording: Recording,
    log: SharedLog,
    input: mpsc::UnboundedSender<UserInput>,
    _stop: oneshot::Sender<()>,
}

impl Harness {
    fn start(provider: MockProvider, speak: Duration) -> Self {
        Self::with(provider, speak, CoreConfig::default())
    }
    fn with(provider: MockProvider, speak: Duration, cfg: CoreConfig) -> Self {
        let queue = Arc::new(EventQueue::new(1024));
        let (backend, recording) = RecordingBackend::new(speak);
        let (tx, rx) = mpsc::unbounded_channel();
        let speech = auri_speech::spawn(backend, tx);
        let (input, keys) = mpsc::unbounded_channel();
        let core = Core::new(Arc::new(provider.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..cfg }).with_input(keys);
        let log = core.log();
        let (stop, stopped) = oneshot::channel::<()>();
        tokio::spawn(core.run(async move {
            let _ = stopped.await;
        }));
        Harness { provider, queue, recording, log, input, _stop: stop }
    }
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }
    /// The user presses an arrow key, which goes to the application.
    fn arrow(&self) {
        let cause = KeyCause::Move { unit: MoveUnit::Character, select: false };
        self.input.send(UserInput::Key { cause, at: std::time::Instant::now() }).unwrap();
    }
    fn push(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
    }
    /// The application changes the object and reports it.
    fn change(&self, n: u32, f: impl FnOnce(&mut auri_ax::Snapshot)) {
        self.provider.update(&node(n), f);
        self.push(EventKind::Changed(node(n)));
    }
    fn set_volume(&self, v: f64) {
        self.change(VOLUME, |s| s.value = Some(Value { current: v, minimum: 0.0, maximum: 100.0, text: None }));
    }
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    fn said(&self) -> Vec<String> {
        self.recording.texts()
    }
    /// What was said after the first `n` utterances.
    fn said_after(&self, n: usize) -> Vec<String> {
        self.said().split_off(n)
    }
    fn fates(&self) -> Vec<(String, Option<Fate>)> {
        let log = self.log.lock().unwrap();
        log.entries().filter_map(|e| if let EntryKind::Say(t) = &e.kind { Some((t.clone(), e.fate)) } else { None }).collect()
    }
}

#[tokio::test(start_paused = true)]
async fn a_check_box_toggled_while_focused_says_its_new_state() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(PLAY).await;
    h.change(PLAY, |s| s.states = s.states.without(State::Checked));
    h.settle().await;
    h.change(PLAY, |s| s.states = s.states.with(State::Checked));
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Play sound, check box, checked", "not checked", "checked"]);
}

#[tokio::test(start_paused = true)]
async fn a_toggle_button_pressed_while_focused_says_pressed() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(BOLD).await;
    h.change(BOLD, |s| s.states = s.states.with(State::Pressed));
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["pressed"]);
}

#[tokio::test(start_paused = true)]
async fn a_report_that_changes_nothing_is_silent() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(PLAY).await;
    // Toolkits repeat the current state when an object gains focus.
    h.push(EventKind::Changed(node(PLAY)));
    h.settle().await;
    assert_eq!(h.said().len(), 1);
    assert_eq!(h.log.lock().unwrap().transcript(), "say  \"Settings, window. Play sound, check box, checked\"\n");
}

#[tokio::test(start_paused = true)]
async fn a_change_is_measured_against_what_was_last_said() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(PLAY).await;
    h.change(PLAY, |s| s.states = s.states.without(State::Checked));
    h.settle().await;
    // The same state reported again is not a change any more.
    h.push(EventKind::Changed(node(PLAY)));
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["not checked"]);
}

#[tokio::test(start_paused = true)]
async fn changes_of_objects_without_focus_are_not_presented_and_cost_no_query() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(SAVE).await;
    let reads = h.provider.snapshot_calls();
    h.change(PLAY, |s| s.states = s.states.without(State::Checked));
    h.settle().await;
    assert_eq!(h.said().len(), 1);
    assert_eq!(h.provider.snapshot_calls(), reads);
    // The window the user is in is the one exception: its new title is said.
    h.change(WINDOW, |s| s.name = "Settings — changed".into());
    h.settle().await;
    assert_eq!(h.said().last().map(String::as_str), Some("Settings — changed"));
}

#[tokio::test(start_paused = true)]
async fn a_value_change_says_the_new_value() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(VOLUME).await;
    h.set_volume(50.0);
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Volume, slider, 40", "50"]);
}

#[tokio::test(start_paused = true)]
async fn a_name_change_says_the_new_name() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(SAVE).await;
    h.change(SAVE, |s| s.name = "Saved".into());
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["Saved"]);
}

#[tokio::test(start_paused = true)]
async fn several_reports_at_once_read_the_object_once_and_say_the_latest() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(VOLUME).await;
    let reads = h.provider.snapshot_calls();
    h.set_volume(50.0);
    h.set_volume(60.0);
    h.set_volume(70.0);
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["70"]);
    assert_eq!(h.provider.snapshot_calls(), reads + 1);
}

#[tokio::test(start_paused = true)]
async fn a_change_on_the_object_being_left_is_not_said() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(PLAY).await;
    // A radio group reports the old button as unchecked just before focus moves on.
    h.change(PLAY, |s| s.states = s.states.without(State::Checked));
    h.provider.set_focus(&node(SAVE));
    h.push(EventKind::FocusGained(node(SAVE)));
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn a_change_waits_for_the_focus_announcement_instead_of_cutting_it() {
    let h = Harness::start(tree(), Duration::from_millis(300));
    h.provider.set_focus(&node(PLAY));
    h.push(EventKind::FocusGained(node(PLAY)));
    tokio::time::sleep(Duration::from_millis(50)).await;
    h.change(PLAY, |s| s.states = s.states.without(State::Checked));
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        h.fates(),
        vec![("Settings, window. Play sound, check box, checked".to_string(), Some(Fate::Spoken)), ("not checked".to_string(), Some(Fate::Spoken))]
    );
}

#[tokio::test(start_paused = true)]
async fn a_newer_change_replaces_one_that_is_still_being_spoken() {
    let h = Harness::start(tree(), Duration::from_millis(300));
    h.focus(VOLUME).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    // The user holds an arrow key on the slider: it ends on the last value.
    h.arrow();
    h.set_volume(50.0);
    tokio::time::sleep(Duration::from_millis(50)).await;
    h.arrow();
    h.set_volume(60.0);
    tokio::time::sleep(Duration::from_secs(2)).await;
    let fates = h.fates();
    assert_eq!(fates[1], ("50".to_string(), Some(Fate::Superseded)));
    assert_eq!(fates[2], ("60".to_string(), Some(Fate::Spoken)));
}

#[tokio::test(start_paused = true)]
async fn a_value_that_changes_by_itself_never_cuts_itself_off() {
    // The seek bar of something that is playing: no key of the user moves it.
    let h = Harness::start(tree(), Duration::from_millis(300));
    h.focus(VOLUME).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    h.set_volume(50.0);
    tokio::time::sleep(Duration::from_millis(50)).await;
    h.set_volume(60.0);
    tokio::time::sleep(Duration::from_millis(50)).await;
    h.set_volume(70.0);
    tokio::time::sleep(Duration::from_secs(2)).await;
    // The sentence being spoken is finished; of those that waited, the latest is said.
    assert_eq!(
        h.fates()[1..],
        [("50".to_string(), Some(Fate::Spoken)), ("60".to_string(), Some(Fate::Superseded)), ("70".to_string(), Some(Fate::Spoken))]
    );
    // The words the application gives for a value are what is said.
    h.change(VOLUME, |s| s.value = Some(Value { current: 80.0, minimum: 0.0, maximum: 100.0, text: Some("1 Minutes 20 Seconds".into()) }));
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("1 Minutes 20 Seconds"));
    // The number moves on and the words stay: nothing is said.
    let before = h.said().len();
    h.change(VOLUME, |s| s.value = Some(Value { current: 81.0, minimum: 0.0, maximum: 100.0, text: Some("1 Minutes 20 Seconds".into()) }));
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn moving_focus_drops_a_change_that_is_still_being_spoken() {
    let h = Harness::start(tree(), Duration::from_millis(300));
    h.focus(PLAY).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    h.change(PLAY, |s| s.states = s.states.without(State::Checked));
    tokio::time::sleep(Duration::from_millis(50)).await;
    h.provider.set_focus(&node(SAVE));
    h.push(EventKind::FocusGained(node(SAVE)));
    tokio::time::sleep(Duration::from_secs(2)).await;
    let fates = h.fates();
    assert_eq!(fates[1].0, "not checked");
    assert_ne!(fates[1].1, Some(Fate::Spoken));
    assert_eq!(fates[2], ("Save, button".to_string(), Some(Fate::Spoken)));
}

#[tokio::test(start_paused = true)]
async fn returning_to_an_object_says_its_current_state_not_a_change() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(PLAY).await;
    h.focus(SAVE).await;
    // It changes while focus is elsewhere.
    h.change(PLAY, |s| s.states = s.states.without(State::Checked));
    h.settle().await;
    h.focus(PLAY).await;
    // A late report of that change arrives after focus came back.
    h.push(EventKind::Changed(node(PLAY)));
    h.settle().await;
    assert_eq!(h.said_after(2), vec!["Play sound, check box, not checked"]);
}

#[tokio::test(start_paused = true)]
async fn an_application_that_stops_answering_during_a_change_is_reported() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(PLAY).await;
    h.provider.set_unresponsive(APP, true);
    h.push(EventKind::Changed(node(PLAY)));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(h.said_after(1), vec!["Fixture is not responding"]);
}

#[tokio::test(start_paused = true)]
async fn only_the_focused_object_is_watched_for_changes() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    assert_eq!(h.provider.change_watch(), None);
    h.focus(PLAY).await;
    assert_eq!(h.provider.change_watch(), Some(node(PLAY)));
    h.focus(SAVE).await;
    assert_eq!(h.provider.change_watch(), Some(node(SAVE)));
    // Leaving the window ends it.
    h.push(EventKind::WindowDeactivated(node(WINDOW)));
    h.settle().await;
    assert_eq!(h.provider.change_watch(), None);
}

#[tokio::test(start_paused = true)]
async fn a_focused_object_that_disappears_is_no_longer_watched() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(PLAY).await;
    h.push(EventKind::Defunct(node(PLAY)));
    h.settle().await;
    assert_eq!(h.provider.change_watch(), None);
    h.focus(SAVE).await;
    h.push(EventKind::ApplicationGone(APP.into()));
    h.settle().await;
    assert_eq!(h.provider.change_watch(), None);
}

#[tokio::test(start_paused = true)]
async fn a_repeated_focus_report_of_the_same_object_does_not_hide_its_change() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.provider.set_focus(&node(PLAY));
    h.push(EventKind::FocusGained(node(PLAY)));
    tokio::time::sleep(Duration::from_millis(20)).await;
    h.change(PLAY, |s| s.states = s.states.without(State::Checked));
    // Not focus moving on: the object that already has it, reported again.
    h.push(EventKind::FocusGained(node(PLAY)));
    h.settle().await;
    assert_eq!(h.said_after(1), vec!["not checked"]);
}

#[tokio::test(start_paused = true)]
async fn focus_that_was_lost_again_before_it_was_read_is_not_said() {
    // A Wayland session.
    let h = Harness::with(tree(), Duration::from_millis(10), CoreConfig { pointer: false, ..Default::default() });
    h.focus(SAVE).await;
    let before = h.said().len();
    // GNOME Shell, on the way to a workspace without a window.
    h.queue.push(AxEvent::now(EventKind::FocusGained(node(VOLUME))));
    h.queue.push(AxEvent::now(EventKind::FocusLost(node(VOLUME))));
    h.settle().await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // One toolkit tells that focus was lost of what has it.
    h.provider.set_focus(&node(VOLUME));
    h.queue.push(AxEvent::now(EventKind::FocusGained(node(VOLUME))));
    h.queue.push(AxEvent::now(EventKind::FocusLost(node(VOLUME))));
    h.settle().await;
    assert_eq!(h.said().last().map(String::as_str), Some("Volume, slider, 40"));
    // On X11 it is also said to be lost when a program takes the keyboard for a moment: Auri, for a new shortcut.
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(SAVE).await;
    h.queue.push(AxEvent::now(EventKind::FocusGained(node(VOLUME))));
    h.queue.push(AxEvent::now(EventKind::FocusLost(node(VOLUME))));
    h.settle().await;
    assert_eq!(h.said().last().map(String::as_str), Some("Volume, slider, 40"));
}
