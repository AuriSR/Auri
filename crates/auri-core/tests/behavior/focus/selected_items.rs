//! Items selected and unselected while the user stays on them: Control+Space,
//! and Space where it selects. Against the in-memory provider, with paused time.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, KeyCause, MoveUnit, UserInput};
use auri_speech::recording::{Recording, RecordingBackend};
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const FILES: u32 = 20;
const REPORT: u32 = 21;
const NOTES: u32 = 22;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    recording: Recording,
    input: mpsc::UnboundedSender<UserInput>,
    _stop: oneshot::Sender<()>,
}

impl Harness {
    fn start() -> Harness {
        let p = MockProvider::new();
        let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
        let w = p.add(node(2), Some(&app), Role::Window, "Files", &[]);
        let files = p.add(node(FILES), Some(&w), Role::List, "Folder", &[State::Focusable]);
        p.add(node(REPORT), Some(&files), Role::ListItem, "report.odt", &[State::Focusable, State::Selectable]);
        p.add(node(NOTES), Some(&files), Role::ListItem, "notes.txt", &[State::Focusable, State::Selectable]);
        let queue = Arc::new(EventQueue::new(64));
        let (backend, recording) = RecordingBackend::new(Duration::from_millis(10));
        let (tx, rx) = mpsc::unbounded_channel();
        let speech = auri_speech::spawn(backend, tx);
        let (input, keys) = mpsc::unbounded_channel();
        let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
            .with_input(keys);
        let (stop, stopped) = oneshot::channel::<()>();
        tokio::spawn(core.run(async move {
            let _ = stopped.await;
        }));
        Harness { provider: p, queue, recording, input, _stop: stop }
    }
    async fn key(&self, cause: KeyCause) {
        let _ = self.input.send(UserInput::Key { cause, at: Instant::now() });
        let _ = self.input.send(UserInput::KeyReleased { at: Instant::now() });
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    fn select(&self, n: u32, selected: bool) {
        self.provider.update(&node(n), |s| s.states = if selected { s.states.with(State::Selected) } else { s.states.without(State::Selected) });
    }
    fn push(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
    }
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.push(EventKind::FocusGained(node(n)));
        self.settle().await;
    }
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    fn said_after(&self, n: usize) -> Vec<String> {
        self.recording.texts().split_off(n)
    }
}

#[tokio::test(start_paused = true)]
async fn an_item_the_user_selects_or_unselects_says_it() {
    for cause in [KeyCause::Shortcut, KeyCause::Typing] {
        let h = Harness::start();
        h.focus(REPORT).await;
        for selected in [true, false] {
            h.key(cause).await;
            h.select(REPORT, selected);
            h.push(EventKind::Changed(node(REPORT)));
            h.push(EventKind::SelectedChildrenChanged(node(FILES)));
            h.settle().await;
        }
        assert_eq!(h.said_after(1), ["selected", "not selected"]);
    }
}

#[tokio::test(start_paused = true)]
async fn a_list_that_tells_only_of_its_selection_has_the_item_read_again() {
    let h = Harness::start();
    h.focus(REPORT).await;
    h.key(KeyCause::Shortcut).await;
    h.select(REPORT, true);
    h.push(EventKind::SelectedChildrenChanged(node(FILES)));
    h.settle().await;
    assert_eq!(h.said_after(1), ["selected"]);
}

#[tokio::test(start_paused = true)]
async fn moving_through_a_list_says_the_items_and_not_that_they_are_selected() {
    let h = Harness::start();
    h.focus(REPORT).await;
    // The list selects the item it moved to after it said it has the focus.
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false }).await;
    h.focus(NOTES).await;
    h.select(NOTES, true);
    h.push(EventKind::Changed(node(NOTES)));
    h.settle().await;
    assert_eq!(h.said_after(1), ["notes.txt"]);
    // A letter goes to another item: what is left is unselected first.
    h.key(KeyCause::Typing).await;
    h.select(NOTES, false);
    h.push(EventKind::Changed(node(NOTES)));
    tokio::time::sleep(Duration::from_millis(6)).await;
    h.focus(REPORT).await;
    assert_eq!(h.said_after(2), ["report.odt"]);
}

#[tokio::test(start_paused = true)]
async fn in_a_list_that_keeps_the_focus_a_letter_goes_to_the_item_that_is_selected_now() {
    let h = Harness::start();
    h.provider.set_selected_child(&node(FILES), Some(&node(REPORT)));
    h.select(REPORT, true);
    h.focus(FILES).await;
    assert_eq!(h.said_after(0).last().map(String::as_str), Some("Files, window. Folder, list. report.odt"));
    // Only the list tells: that what is selected in it changed.
    h.key(KeyCause::Typing).await;
    h.select(REPORT, false);
    h.select(NOTES, true);
    h.provider.set_selected_child(&node(FILES), Some(&node(NOTES)));
    h.push(EventKind::SelectedChildrenChanged(node(FILES)));
    h.settle().await;
    assert_eq!(h.said_after(1), ["notes.txt"]);
    // Unselected where it is, it says that.
    h.key(KeyCause::Shortcut).await;
    h.select(NOTES, false);
    h.provider.set_selected_child(&node(FILES), None);
    h.push(EventKind::SelectedChildrenChanged(node(FILES)));
    h.settle().await;
    assert_eq!(h.said_after(2), ["not selected"]);
}

#[tokio::test(start_paused = true)]
async fn a_shortcut_that_goes_to_another_item_says_that_item_alone() {
    let h = Harness::start();
    h.select(REPORT, true);
    h.focus(REPORT).await;
    h.key(KeyCause::Shortcut).await;
    h.select(REPORT, false);
    h.push(EventKind::Changed(node(REPORT)));
    tokio::time::sleep(Duration::from_millis(6)).await;
    h.focus(NOTES).await;
    assert_eq!(h.said_after(1), ["notes.txt"]);
}
