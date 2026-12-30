//! Behavior of the state owner against the in-memory provider, with paused time.
//! Each test asserts on the transcript: what was said, and what was deliberately not.
use auri_ax::{AxEvent, EventKind, NodeId, Protection, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog};
use auri_speech::recording::{Recording, RecordingBackend};
use auri_testkit::{node, MockProvider, APP};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    recording: Recording,
    log: SharedLog,
    stop: Option<oneshot::Sender<()>>,
    task: Option<tokio::task::JoinHandle<auri_core::Stats>>,
}

const WINDOW: u32 = 2;
const GROUP: u32 = 3;
const NAME: u32 = 10;
const PASSWORD: u32 = 11;
const PLAY: u32 = 12;
const BANNER: u32 = 13;
const SAVE: u32 = 14;
const UNLABELED: u32 = 15;

fn tree() -> MockProvider {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(WINDOW), Some(&app), Role::Window, "Settings", &[]);
    let filler = p.add(node(4), Some(&w), Role::Filler, "", &[]);
    p.add(node(NAME), Some(&filler), Role::Entry, "Name", &[State::Focusable, State::Editable]);
    p.update(&node(NAME), |s| s.protection = Protection::Possible);
    p.add(node(PASSWORD), Some(&filler), Role::PasswordEntry, "Password", &[State::Focusable, State::Editable]);
    p.update(&node(PASSWORD), |s| s.protection = Protection::Protected);
    let g = p.add(node(GROUP), Some(&filler), Role::Grouping, "Notifications", &[]);
    p.add(node(PLAY), Some(&g), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    p.add(node(BANNER), Some(&g), Role::CheckBox, "Show banner", &[State::Focusable]);
    p.add(node(SAVE), Some(&filler), Role::Button, "Save", &[State::Focusable]);
    p.add(node(UNLABELED), Some(&filler), Role::Button, "", &[State::Focusable]);
    p
}

impl Harness {
    fn start(provider: MockProvider, speak: Duration) -> Self {
        Self::start_with(provider, speak, CoreConfig { announce_lifecycle: false, ..Default::default() }, 1024)
    }
    fn start_with(provider: MockProvider, speak: Duration, cfg: CoreConfig, capacity: usize) -> Self {
        let queue = Arc::new(EventQueue::new(capacity));
        let (backend, recording) = RecordingBackend::new(speak);
        let (tx, rx) = mpsc::unbounded_channel();
        let speech = auri_speech::spawn(backend, tx);
        let core = Core::new(Arc::new(provider.clone()), queue.clone(), speech, rx, cfg);
        let log = core.log();
        let (stop, stopped) = oneshot::channel::<()>();
        let task = tokio::spawn(core.run(async move {
            let _ = stopped.await;
        }));
        Harness { provider, queue, recording, log, stop: Some(stop), task: Some(task) }
    }
    fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
    }
    fn push(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
    }
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    fn transcript(&self) -> String {
        self.log.lock().unwrap().transcript()
    }
    fn said(&self) -> Vec<String> {
        self.recording.texts()
    }
    async fn finish(&mut self) -> auri_core::Stats {
        let _ = self.stop.take().unwrap().send(());
        self.task.take().unwrap().await.unwrap()
    }
}

#[tokio::test(start_paused = true)]
async fn focus_is_announced_with_newly_entered_context() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(NAME);
    h.settle().await;
    h.focus(PLAY);
    h.settle().await;
    h.focus(BANNER);
    h.settle().await;
    h.focus(SAVE);
    h.settle().await;
    assert_eq!(
        h.transcript(),
        "say  \"Settings, window. Name, edit\"\n\
         say  \"Notifications, grouping. Play sound, check box, checked\"\n\
         say  \"Show banner, check box, not checked\"\n\
         say  \"Save, button\"\n"
    );
}

#[tokio::test(start_paused = true)]
async fn duplicate_focus_events_produce_one_announcement() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(SAVE);
    tokio::time::sleep(Duration::from_millis(5)).await;
    h.focus(SAVE);
    h.settle().await;
    assert_eq!(h.transcript(), "say  \"Settings, window. Save, button\"\nskip duplicate focus event for the same object\n");
    assert_eq!(h.said().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn focus_lost_is_never_announced() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(SAVE);
    h.settle().await;
    h.push(EventKind::FocusLost(node(SAVE)));
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn the_same_focus_reported_again_later_is_not_said_again_unless_its_window_was_left() {
    // NVDA drops a focus event that repeats the focus it has (isDuplicateIAccessibleEvent).
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(SAVE);
    h.settle().await;
    h.focus(SAVE);
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Save, button"]);
    assert!(h.transcript().contains("skip focus report of what has the focus already"), "{}", h.transcript());
    // Its window left and come back to: said again.
    h.push(EventKind::WindowDeactivated(node(WINDOW)));
    h.settle().await;
    h.focus(SAVE);
    h.settle().await;
    assert_eq!(h.said().len(), 2, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_key_of_the_desktop_that_takes_the_keyboard_for_a_moment_does_not_say_the_focus_again() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(SAVE);
    h.settle().await;
    let again = async || {
        h.push(EventKind::WindowActivated(node(WINDOW)));
        h.focus(SAVE);
        h.settle().await;
    };
    h.push(EventKind::WindowDeactivated(node(WINDOW)));
    tokio::time::sleep(Duration::from_millis(40)).await;
    again().await;
    assert_eq!(h.said().len(), 1, "{:?}", h.said());
    // Back in the same window through the switcher, as quickly: said again.
    h.push(EventKind::WindowDeactivated(node(WINDOW)));
    let title = "Settings".to_string();
    h.push(EventKind::Announcement { node: auri_ax::NodeId { app: ":1.99".into(), path: "/label".into(), generation: 0 }, text: title, assertive: true, live: false });
    tokio::time::sleep(Duration::from_millis(40)).await;
    again().await;
    assert_eq!(h.said().last().map(String::as_str), Some("Save, button"));
    assert_eq!(h.said().len(), 3, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn rapid_focus_changes_announce_only_the_latest_and_leave_no_stale_speech() {
    let h = Harness::start(tree(), Duration::from_millis(300));
    h.focus(NAME);
    tokio::time::sleep(Duration::from_millis(50)).await;
    // three focus changes arrive faster than they can be processed
    h.focus(PLAY);
    h.focus(BANNER);
    h.focus(SAVE);
    tokio::time::sleep(Duration::from_secs(2)).await;
    let said = h.said();
    assert_eq!(said.first().map(String::as_str), Some("Settings, window. Name, edit"));
    assert_eq!(said.last().map(String::as_str), Some("Save, button"));
    assert!(!said.iter().any(|s| s.contains("Play sound") || s.contains("Show banner")), "{said:?}");
    let log = h.log.lock().unwrap();
    let fates: Vec<_> = log.entries().filter(|e| matches!(e.kind, auri_core::EntryKind::Say(_))).map(|e| e.fate).collect();
    assert_eq!(fates, vec![Some(auri_speech::Fate::Superseded), Some(auri_speech::Fate::Spoken)]);
    assert_eq!(log.entries().filter(|e| matches!(e.kind, auri_core::EntryKind::Skip("focus event superseded by a newer one"))).count(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_row_of_a_tree_says_its_level_only_when_it_changed() {
    let p = tree();
    let filler = node(4);
    let files = p.add(node(20), Some(&filler), Role::Tree, "Files", &[]);
    for (n, name, level) in [(21, "src", 1), (22, "main.rs", 2), (23, "lib.rs", 2), (24, "docs", 1)] {
        p.add(node(n), Some(&files), Role::TreeItem, name, &[State::Focusable]);
        p.update(&node(n), |s| s.level = Some(level));
    }
    let h = Harness::start(p, Duration::from_millis(10));
    for n in [21, 22] {
        h.focus(n);
        h.settle().await;
    }
    // A change on the row is read without its level (as AT-SPI reads it):
    // the row after it still knows the level it came from.
    h.provider.update(&node(22), |s| s.level = None);
    h.push(EventKind::Changed(node(22)));
    h.settle().await;
    for n in [23, 24, SAVE, 24] {
        h.focus(n);
        h.settle().await;
    }
    // Said when the tree is come into, and when the level changes; not
    // along one level. Come into the tree again, it is said again.
    assert_eq!(
        h.said(),
        vec![
            "Settings, window. Files, tree. level 1, src",
            "level 2, main.rs",
            "lib.rs",
            "level 1, docs",
            "Save, button",
            "Files, tree. level 1, docs",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_slow_object_is_abandoned_when_focus_moves_on() {
    let p = tree();
    p.set_delay(&node(NAME), Duration::from_millis(500));
    let h = Harness::start(p, Duration::from_millis(10));
    h.focus(NAME);
    tokio::time::sleep(Duration::from_millis(50)).await;
    h.focus(SAVE);
    h.settle().await;
    assert_eq!(h.transcript(), "skip focus event superseded while its object was being read\nsay  \"Settings, window. Save, button\"\n");
}

#[tokio::test(start_paused = true)]
async fn an_unreadable_first_focus_target_is_read_again() {
    let p = tree();
    p.set_unreadable(&node(SAVE), 2);
    let h = Harness::start(p, Duration::from_millis(10));
    h.focus(SAVE);
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn a_row_whose_words_are_not_there_yet_is_read_again() {
    let p = tree();
    let list = p.add(node(20), Some(&node(WINDOW)), Role::List, "Voices", &[]);
    p.add(node(21), Some(&list), Role::ListItem, "", &[State::Focusable]);
    let h = Harness::start(p, Duration::from_millis(10));
    h.focus(21);
    // The list has just made the row: its label is in it a moment after it takes the focus.
    tokio::time::sleep(Duration::from_millis(20)).await;
    h.provider.update(&node(21), |s| {
        s.name = "Turkish".into();
        s.child_count = 1;
    });
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Voices, list. Turkish"]);
}

#[tokio::test(start_paused = true)]
async fn a_row_that_stays_without_words_is_said_as_it_is() {
    let p = tree();
    let list = p.add(node(20), Some(&node(WINDOW)), Role::List, "Voices", &[]);
    p.add(node(21), Some(&list), Role::ListItem, "", &[State::Focusable]);
    let h = Harness::start(p, Duration::from_millis(10));
    h.focus(21);
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Voices, list. unlabeled, list item"]);
}

#[tokio::test(start_paused = true)]
async fn a_target_that_stays_unreadable_is_resolved_through_the_active_window() {
    let p = tree();
    p.set_active_window(Some(&node(WINDOW)));
    let h = Harness::start(p, Duration::from_millis(10));
    h.settle().await;
    // the event names an object that never becomes readable, while focus really is on Save
    h.provider.set_unreadable(&node(UNLABELED), 99);
    h.provider.set_focus(&node(SAVE));
    h.push(EventKind::FocusGained(node(UNLABELED)));
    h.settle().await;
    assert!(h.said().last().unwrap().ends_with("Save, button"), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_disappearing_object_is_skipped_without_error() {
    let p = tree();
    let h = Harness::start(p, Duration::from_millis(10));
    h.provider.set_gone(&node(SAVE));
    h.push(EventKind::FocusGained(node(SAVE)));
    h.settle().await;
    assert_eq!(h.transcript(), "skip focused object disappeared\n");
    h.focus(BANNER);
    h.settle().await;
    assert!(h.said()[0].ends_with("Show banner, check box, not checked"));
}

#[tokio::test(start_paused = true)]
async fn an_application_that_exits_is_forgotten_and_focus_recovers() {
    let p = tree();
    let other = NodeId::new(":1.9", "/x/1", 0);
    let other_app = p.add(NodeId::new(":1.9", "/x/0", 0), None, Role::Application, "Other", &[]);
    let other_win = p.add(NodeId::new(":1.9", "/x/2", 0), Some(&other_app), Role::Window, "Other window", &[]);
    p.add(other.clone(), Some(&other_win), Role::Button, "Go", &[State::Focusable]);
    let h = Harness::start(p, Duration::from_millis(10));
    h.focus(SAVE);
    h.settle().await;
    h.provider.remove_application(APP);
    h.push(EventKind::ApplicationGone(APP.into()));
    h.settle().await;
    h.provider.set_focus(&other);
    h.push(EventKind::FocusGained(other));
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Save, button", "Other window, window. Go, button"]);
}

#[tokio::test(start_paused = true)]
async fn a_hung_application_is_reported_once_and_does_not_block_others() {
    let p = tree();
    let other = NodeId::new(":1.9", "/x/1", 0);
    let other_app = p.add(NodeId::new(":1.9", "/x/0", 0), None, Role::Application, "Other", &[]);
    p.add(other.clone(), Some(&other_app), Role::Button, "Go", &[State::Focusable]);
    let h = Harness::start(p, Duration::from_millis(10));
    h.provider.set_unresponsive(APP, true);
    h.focus(SAVE);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    h.focus(NAME);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    // focus in another application is announced normally while the first is still hung
    h.provider.set_focus(&other);
    h.push(EventKind::FocusGained(other));
    h.settle().await;
    assert_eq!(h.said(), vec!["Fixture is not responding", "Go, button"]);
    assert!(h.transcript().contains("skip application still not responding"));
    // once it answers again, it is announced normally
    h.provider.set_unresponsive(APP, false);
    h.focus(SAVE);
    h.settle().await;
    assert!(h.said().last().unwrap().ends_with("Save, button"));
}

#[tokio::test(start_paused = true)]
async fn window_activation_without_a_focus_event_presents_the_focused_object() {
    let p = tree();
    p.set_focus(&node(SAVE));
    let h = Harness::start(p, Duration::from_millis(10));
    h.push(EventKind::WindowActivated(node(WINDOW)));
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn window_activation_followed_by_focus_is_announced_once() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.push(EventKind::WindowActivated(node(WINDOW)));
    tokio::time::sleep(Duration::from_millis(20)).await;
    h.focus(SAVE);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said(), vec!["Settings, window. Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn a_window_with_nothing_focused_is_presented_by_itself() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.push(EventKind::WindowActivated(node(WINDOW)));
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window"]);
}

#[tokio::test(start_paused = true)]
async fn returning_to_a_window_announces_it_again() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(SAVE);
    h.settle().await;
    h.push(EventKind::WindowDeactivated(node(WINDOW)));
    h.settle().await;
    h.focus(SAVE);
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Save, button", "Settings, window. Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn startup_presents_the_active_window_and_lifecycle_messages() {
    let p = tree();
    p.set_active_window(Some(&node(WINDOW)));
    p.set_focus(&node(NAME));
    let mut h = Harness::start_with(p, Duration::from_millis(10), CoreConfig::default(), 1024);
    h.settle().await;
    let stats = h.finish().await;
    assert_eq!(h.said(), vec!["Auri ready", "Settings, window. Name, edit", "Auri exiting"]);
    assert!(stats.clean_exit);
    assert_eq!(stats.announcements, 3);
}

#[tokio::test(start_paused = true)]
async fn a_lost_platform_connection_is_waited_out_and_what_is_active_is_said_again() {
    let p = tree();
    let mut h = Harness::start(p.clone(), Duration::from_millis(10));
    h.push(EventKind::Disconnected);
    h.settle().await;
    // The platform may say so more than once while it tries again: said once.
    h.push(EventKind::Disconnected);
    h.settle().await;
    assert_eq!(h.said(), vec!["Accessibility connection lost"]);
    // Connected again: said, and what is active now is presented.
    p.set_active_window(Some(&node(WINDOW)));
    p.set_focus(&node(NAME));
    h.push(EventKind::Reconnected);
    h.settle().await;
    let stats = h.finish().await;
    assert_eq!(h.said(), vec!["Accessibility connection lost", "Accessibility connection restored", "Settings, window. Name, edit"]);
    assert!(stats.clean_exit);
}

#[tokio::test(start_paused = true)]
async fn an_event_storm_is_bounded_and_the_last_focus_is_announced() {
    let mut h = Harness::start_with(tree(), Duration::from_millis(10), CoreConfig { announce_lifecycle: false, ..Default::default() }, 64);
    for i in 0..100_000u32 {
        let n = [NAME, PLAY, BANNER][(i % 3) as usize];
        h.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        if i % 3 == 0 {
            h.queue.push(AxEvent::now(EventKind::FocusLost(node(n))));
        }
    }
    assert!(h.queue.len() <= 64);
    h.focus(SAVE);
    h.settle().await;
    assert_eq!(h.said().last().map(String::as_str), Some("Settings, window. Save, button"));
    let stats = h.finish().await;
    assert!(stats.events_shed > 100_000, "{stats:?}");
    // the storm produced a bounded number of provider reads, not one per event
    assert!(h.provider.snapshot_calls() < 2_000, "{}", h.provider.snapshot_calls());
}

#[tokio::test(start_paused = true)]
async fn text_entries_are_announced_without_content_and_unlabeled_controls_are_not_silent() {
    let h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(PASSWORD);
    h.settle().await;
    h.focus(UNLABELED);
    h.settle().await;
    assert_eq!(h.said(), vec!["Settings, window. Password, password edit", "unlabeled, button"]);
}

#[tokio::test(start_paused = true)]
async fn latency_is_recorded_for_announcements() {
    let mut h = Harness::start(tree(), Duration::from_millis(10));
    h.focus(SAVE);
    h.settle().await;
    let stats = h.finish().await;
    assert!(stats.latency_ms_p50.is_some());
}
