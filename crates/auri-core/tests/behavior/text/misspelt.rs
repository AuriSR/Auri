//! The sound for a word that is misspelt, as it is typed. Against the
//! in-memory provider, with paused time.
use auri_ax::{AxEvent, EventKind, Role, State, TextFormat};
use auri_core::{Core, CoreConfig, EventQueue, KeyCause, UserInput};
use auri_rules::Cue;
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const NOTE: u32 = 10;
const OTHER: u32 = 11;
const PAGE: u32 = 12;
/// A field of the page.
const COMMENT: u32 = 13;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    played: Arc<Mutex<Vec<Cue>>>,
}

fn start(cfg: CoreConfig) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Notes", &[]);
    for (n, name) in [(NOTE, "Note"), (OTHER, "Other")] {
        p.add(node(n), Some(&w), Role::Entry, name, &[State::Focusable, State::Editable, State::MultiLine]);
        p.set_text(&node(n), "", 0);
    }
    let page = p.add(node(PAGE), Some(&w), Role::Document, "Post", &[State::Focusable]);
    p.add(node(COMMENT), Some(&page), Role::Entry, "Comment", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_text(&node(COMMENT), "", 0);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let played = Arc::new(Mutex::new(Vec::new()));
    let seen = played.clone();
    let cfg = CoreConfig { announce_lifecycle: false, ..cfg };
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg).with_input(keys).with_sounds(move |cue| {
        seen.lock().unwrap().push(cue);
        true
    });
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, played }
}

impl Harness {
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    /// The last character of `text` was typed just now.
    async fn typed(&self, text: &str) {
        let length = text.chars().count() as i32;
        let _ = self.input.send(UserInput::Key { cause: KeyCause::Typing, at: Instant::now() });
        self.provider.set_text(&node(NOTE), text, length);
        self.queue.push(AxEvent::now(EventKind::TextInserted { node: node(NOTE), start: length - 1, length: 1, inserted: None }));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    fn marks(&self, start: i32, end: i32) {
        self.provider.set_text_format(&node(NOTE), start, end, TextFormat { spelling_error: true, ..Default::default() });
    }
    async fn later(&self) -> usize {
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.played.lock().unwrap().iter().filter(|c| **c == Cue::Misspelt).count()
    }
}

#[tokio::test(start_paused = true)]
async fn a_misspelt_word_is_told_by_a_sound_as_it_ends_and_once() {
    let h = start(CoreConfig::default());
    h.focus(NOTE).await;
    h.typed("wrogn").await;
    assert_eq!(h.later().await, 0, "the word is not at its end");
    h.typed("wrogn ").await;
    h.marks(0, 5);
    assert_eq!(h.later().await, 1);
    h.typed("wrogn right.").await;
    assert_eq!(h.later().await, 1, "a word that is right");
}

#[tokio::test(start_paused = true)]
async fn a_checker_that_takes_its_time_is_waited_for_but_not_after_the_field_was_left() {
    let h = start(CoreConfig::default());
    h.focus(NOTE).await;
    // The field tells how its text is formatted, and marks nothing yet.
    h.provider.set_text_format(&node(NOTE), 0, 5, TextFormat::default());
    h.typed("wrogn ").await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    h.marks(0, 5);
    assert_eq!(h.later().await, 1);
    h.typed("wrogn thsi ").await;
    h.focus(OTHER).await;
    h.marks(6, 10);
    assert_eq!(h.later().await, 1, "the user is in another field");
}

#[tokio::test(start_paused = true)]
async fn nothing_is_played_with_either_setting_off() {
    let mut without = CoreConfig::default();
    without.formatting.spelling_errors = false;
    for cfg in [CoreConfig { misspelt_sound: false, ..Default::default() }, without] {
        let h = start(cfg);
        h.focus(NOTE).await;
        h.marks(0, 5);
        h.typed("wrogn ").await;
        assert_eq!(h.later().await, 0);
    }
}

#[tokio::test(start_paused = true)]
async fn a_word_that_moved_on_as_text_was_put_before_it_is_looked_at_where_it_is() {
    let h = start(CoreConfig::default());
    h.focus(NOTE).await;
    h.provider.set_text_format(&node(NOTE), 0, 20, TextFormat::default());
    h.typed("wrogn ").await;
    // A program puts a heading before it, before the checker is done.
    h.provider.set_text(&node(NOTE), "Dear all, wrogn ", 16);
    h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(NOTE), start: 0, length: 10, inserted: None }));
    tokio::time::sleep(Duration::from_millis(20)).await;
    h.marks(10, 15);
    assert_eq!(h.later().await, 1);
}

#[tokio::test(start_paused = true)]
async fn a_word_is_looked_at_too_where_the_browser_reports_late_what_ended_it() {
    let h = start(CoreConfig::default());
    h.provider.set_text(&node(COMMENT), "wrogn", 5);
    h.focus(COMMENT).await;
    h.provider.set_text_format(&node(COMMENT), 0, 5, TextFormat { spelling_error: true, ..Default::default() });
    // The space is said from the keyboard, as nothing was reported yet.
    let at = Instant::now();
    let _ = h.input.send(UserInput::Key { cause: KeyCause::Typing, at });
    let _ = h.input.send(UserInput::TypedThrough { character: ' ', at });
    tokio::time::sleep(Duration::from_millis(200)).await;
    h.provider.set_text(&node(COMMENT), "wrogn ", 6);
    h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(COMMENT), start: 5, length: 1, inserted: None }));
    assert_eq!(h.later().await, 1);
}
