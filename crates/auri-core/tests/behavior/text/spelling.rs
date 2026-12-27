//! A character said by itself and a text that is spelled, as NVDA says
//! them: a capital told by the pitch, by "cap" and by a beep, as the
//! settings have it; what is another way of writing something told
//! "normalized"; the word of a letter said a second after the cursor moved
//! onto it. Against the in-memory provider, with paused time.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::Spelling;
use auri_core::{Core, CoreConfig, EventQueue, KeyCause, MoveUnit, SharedLog, UserInput};
use auri_rules::Cue;
use auri_speech::recording::{Recording, RecordingBackend};
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const ENTRY: u32 = 3;

struct Harness {
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    recording: Recording,
    cues: Arc<Mutex<Vec<Cue>>>,
    provider: MockProvider,
    queue: Arc<EventQueue>,
}

/// Auri on a text field that holds `text`, the Auri Cursor on its first character.
async fn start(text: &str, spelling: Spelling) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Notes", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Notes", &[]);
    p.set_rect(&w, 0, 0, 400, 300);
    let entry = p.add(node(ENTRY), Some(&w), Role::Entry, "", &[State::Focusable, State::Editable]);
    p.set_rect(&entry, 10, 10, 200, 20);
    p.set_text(&entry, text, 0);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let cues = Arc::new(Mutex::new(Vec::new()));
    let seen = cues.clone();
    let cfg = CoreConfig { announce_lifecycle: false, spelling, ..Default::default() };
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg).with_input(keys).with_sounds(move |cue| {
        seen.lock().unwrap().push(cue);
        true
    });
    let core = core.with_screen_size(|| Some((1000, 500)));
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    p.set_focus(&node(ENTRY));
    queue.push(AxEvent::now(EventKind::FocusGained(node(ENTRY))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    Harness { input, log, recording, cues, provider: p, queue }
}

impl Harness {
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    /// Run a command of the Auri Cursor, and return what it made Auri say.
    async fn press(&self, id: &str, repeat: u8) -> String {
        let before = self.said().len();
        self.input.send(UserInput::Command { id: format!("review.{id}"), repeat, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.said()[before..].join(" | ")
    }
    /// What went to the synthesizer since `from`: each part with the change of its pitch.
    fn spoken(&self, from: usize) -> Vec<(String, i8)> {
        self.recording.utterances()[from..].iter().map(|part| (part.text.trim().to_string(), part.pitch)).collect()
    }
    fn beeps(&self) -> usize {
        self.cues.lock().unwrap().iter().filter(|cue| matches!(cue, Cue::Beep { millihertz: 2_000_000, ms: 50, .. })).count()
    }
}

fn part(text: &str, pitch: i8) -> (String, i8) {
    (text.to_string(), pitch)
}

#[tokio::test(start_paused = true)]
async fn a_capital_is_told_by_the_pitch_alone_as_nvda_tells_it_by_default() {
    let h = start("Ab", Spelling::default()).await;
    let from = h.recording.utterances().len();
    assert_eq!(h.press("current-character", 1).await, "A");
    assert_eq!(h.press("next-character", 1).await, "b");
    assert_eq!(h.spoken(from), [part("A", 30), part("b", 0)]);
    assert_eq!(h.beeps(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_capital_is_told_by_cap_and_by_a_beep_where_they_are_chosen() {
    let how = Spelling { capital_pitch_change: 0, say_cap: true, beep_for_capitals: true, ..Default::default() };
    let h = start("Ab", how).await;
    let from = h.recording.utterances().len();
    assert_eq!(h.press("current-character", 1).await, "cap A");
    assert_eq!(h.beeps(), 1);
    assert_eq!(h.press("next-character", 1).await, "b");
    assert_eq!(h.beeps(), 1, "a small letter has no beep");
    assert_eq!(h.spoken(from), [part("cap A", 0), part("b", 0)]);
}

#[tokio::test(start_paused = true)]
async fn what_is_spelled_is_said_a_character_at_a_time_each_capital_told() {
    let how = Spelling { beep_for_capitals: true, ..Default::default() };
    let h = start("aB;C", how).await;
    let from = h.recording.utterances().len();
    // NVDA's names of the symbols, whatever the symbol level; no comma is put between.
    assert_eq!(h.press("current-line", 2).await, "a  B  semi  C");
    assert_eq!(h.spoken(from), [part("a", 0), part("B", 30), part("semi", 0), part("C", 30)]);
    assert_eq!(h.beeps(), 2, "the beep of each capital, as speech came to it");
}

#[tokio::test(start_paused = true)]
async fn another_way_of_writing_something_is_said_as_that_and_told_normalized() {
    let h = start("ﬁ", Spelling::default()).await;
    assert_eq!(h.press("current-character", 1).await, "f i normalized");
    let h = start("ﬁ", Spelling { report_normalized: false, ..Default::default() }).await;
    assert_eq!(h.press("current-character", 1).await, "f i");
}

#[tokio::test(start_paused = true)]
async fn the_word_of_a_letter_is_said_a_second_after_the_cursor_moved_onto_it() {
    let h = start("Lb.", Spelling { delayed_descriptions: true, ..Default::default() }).await;
    let from = h.recording.utterances().len();
    assert_eq!(h.press("current-character", 1).await, "L");
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(h.spoken(from), [part("L", 30)], "not before a second is over");
    tokio::time::sleep(Duration::from_millis(400)).await;
    // The capital by the pitch only: no "cap", no beep.
    assert_eq!(h.spoken(from), [part("L", 30), part("Lima", 30)]);

    // A key pressed within the second: the word is not said.
    let from = h.recording.utterances().len();
    assert_eq!(h.press("next-character", 1).await, "b");
    h.input.send(UserInput::Key { cause: KeyCause::Move { unit: MoveUnit::Character, select: false }, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(h.spoken(from), [part("b", 0)]);

    // What has no word has none said.
    let from = h.recording.utterances().len();
    assert_eq!(h.press("next-character", 1).await, "dot");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(h.spoken(from), [part("dot", 0)]);
}

#[tokio::test(start_paused = true)]
async fn without_the_setting_no_word_is_said_after_the_letter() {
    let h = start("Lb", Spelling::default()).await;
    let from = h.recording.utterances().len();
    assert_eq!(h.press("current-character", 1).await, "L");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(h.spoken(from), [part("L", 30)]);
}

#[tokio::test(start_paused = true)]
async fn a_capital_that_is_removed_is_told_as_one_the_cursor_moved_onto() {
    let h = start("aBc", Spelling::default()).await;
    let from = h.recording.utterances().len();
    let before = h.said().len();
    // Backspace after the B.
    h.input.send(UserInput::Key { cause: KeyCause::Backspace, at: Instant::now() }).unwrap();
    h.provider.set_text(&node(ENTRY), "ac", 1);
    h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(ENTRY), start: 1, length: 1, removed: None }));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said()[before..].join(" | "), "B");
    assert_eq!(h.spoken(from), [part("B", 30)]);
}
