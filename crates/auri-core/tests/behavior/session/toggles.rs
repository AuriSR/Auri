//! NVDA's global commands that switch a setting: typed characters and
//! words (NVDA+2, NVDA+3), dynamic content changes (NVDA+5), the caret and
//! the focus moving the review cursor (NVDA+6, NVDA+7), progress bar
//! output (NVDA+U), and command keys (NVDA+4). Each is said in NVDA's
//! words, kept, and in force at once. Against the in-memory provider, with
//! paused time.
use auri_ax::{AxEvent, EventKind, Role, State, Value};
use auri_control::SettingValue;
use auri_core::{Core, CoreConfig, EventQueue, KeyCause, MoveUnit, SharedLog, UserInput};
use auri_rules::Cue;
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const TERMINAL: u32 = 10;
const BAR: u32 = 11;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    saved: Arc<Mutex<Vec<(&'static str, SettingValue)>>>,
    cues: Arc<Mutex<Vec<Cue>>>,
}

async fn start() -> Harness {
    start_speaking(Duration::from_millis(10)).await
}

/// With each utterance taking `taking` to be spoken.
async fn start_speaking(taking: Duration) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Terminal", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Terminal", &[]);
    p.add(node(TERMINAL), Some(&w), Role::Terminal, "Terminal", &[State::Focusable, State::MultiLine]);
    p.set_text(&node(TERMINAL), "$ ", 2);
    p.add(node(BAR), Some(&w), Role::ProgressBar, "Copying", &[State::Showing]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(taking);
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let (saved, cues) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (kept, heard) = (saved.clone(), cues.clone());
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(keys)
        .with_saving(move |key, value| kept.lock().unwrap().push((key, value)))
        .with_sounds(move |cue| {
            heard.lock().unwrap().push(cue);
            true
        });
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    let h = Harness { provider: p, queue, input, log, saved, cues };
    h.provider.set_focus(&node(TERMINAL));
    h.queue.push(AxEvent::now(EventKind::FocusGained(node(TERMINAL))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    h
}

impl Harness {
    async fn command(&self, id: &str) -> String {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.last()
    }
    /// The user presses a key of this kind, and the terminal then shows `text` with the caret at `caret`.
    async fn key(&self, cause: KeyCause, text: &str, caret: i32) {
        self.input.send(UserInput::Key { cause, at: Instant::now() }).unwrap();
        self.provider.set_text(&node(TERMINAL), text, caret);
        self.queue.push(AxEvent::now(EventKind::TextInserted { node: node(TERMINAL), start: 0, length: 1, inserted: None }));
        self.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(TERMINAL), offset: caret }));
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    async fn event(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn progress(&self, percent: f64) {
        self.provider.update(&node(BAR), |s| s.value = Some(Value { current: percent, minimum: 0.0, maximum: 100.0, text: None }));
        self.event(EventKind::ProgressChanged(node(BAR))).await;
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    fn kept(&self) -> Option<(&'static str, SettingValue)> {
        self.saved.lock().unwrap().last().cloned()
    }
    /// The input layer names a command key, just before it reports the key.
    fn named(&self, gesture: &str) {
        self.input.send(UserInput::CommandKey { gesture: gesture.into(), at: Instant::now() }).unwrap();
    }
    /// What became of what was said as `text`.
    fn fate(&self, text: &str) -> Option<auri_speech::Fate> {
        let log = self.log.lock().unwrap();
        log.entries().filter(|e| matches!(&e.kind, auri_core::EntryKind::Say(t) if t == text)).last().and_then(|e| e.fate)
    }
    fn beeps(&self) -> Vec<Cue> {
        self.cues.lock().unwrap().iter().copied().filter(|c| matches!(c, Cue::Beep { .. })).collect()
    }
}

fn text(value: &str) -> SettingValue {
    SettingValue::Text(value.into())
}

#[tokio::test(start_paused = true)]
async fn typed_characters_and_words_go_off_and_on_in_nvda_s_words_and_are_kept() {
    let h = start().await;
    assert_eq!(h.command("speech.typed-characters").await, "Speak typed characters Off");
    assert_eq!(h.kept(), Some(("keyboard.echo", text("none"))));
    // Not echoed any more.
    let before = h.said().len();
    h.key(KeyCause::Typing, "$ l", 3).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    assert_eq!(h.command("speech.typed-words").await, "Speak typed words Only in edit controls");
    assert_eq!(h.kept(), Some(("keyboard.echo", text("words"))));
    assert_eq!(h.command("speech.typed-characters").await, "Speak typed characters Only in edit controls");
    assert_eq!(h.kept(), Some(("keyboard.echo", text("both"))));
    h.key(KeyCause::Typing, "$ ls", 4).await;
    assert_eq!(h.last(), "s");
    assert_eq!(h.command("speech.typed-words").await, "Speak typed words Off");
    assert_eq!(h.kept(), Some(("keyboard.echo", text("characters"))));
}

#[tokio::test(start_paused = true)]
async fn with_dynamic_content_changes_off_what_a_command_writes_and_live_regions_are_not_said() {
    let h = start().await;
    h.key(KeyCause::Enter, "$ ls\nnotes.txt\n$ ", 17).await;
    assert!(h.last().contains("notes.txt"), "{:?}", h.said());
    assert_eq!(h.command("speech.dynamic-content").await, "report dynamic content changes off");
    assert_eq!(h.kept(), Some(("presentation.dynamic_content", SettingValue::Bool(false))));
    let before = h.said().len();
    h.key(KeyCause::Enter, "$ ls\nnotes.txt\n$ date\nMon Dec  7\n$ ", 31).await;
    let live = |live| EventKind::Announcement { node: node(TERMINAL), text: "3 new messages".into(), assertive: false, live };
    h.event(live(true)).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // What an application asks to be said is not dynamic content.
    h.event(live(false)).await;
    assert_eq!(h.last(), "3 new messages");
    // The line the caret moves to is still read: the command recalled from the history.
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false }, "$ ls\nnotes.txt\n$ date\nMon Dec  7\n$ date", 35).await;
    assert_eq!(h.last(), "date");
    assert_eq!(h.command("speech.dynamic-content").await, "report dynamic content changes on");
    h.event(live(true)).await;
    assert_eq!(h.said().iter().filter(|s| *s == "3 new messages").count(), 2);
}

#[tokio::test(start_paused = true)]
async fn progress_bar_output_goes_through_nvda_s_modes_and_beeps_rise_with_the_progress() {
    let h = start().await;
    assert_eq!(h.command("speech.progress-bars").await, "Beep for progress bar updates");
    assert_eq!(h.kept(), Some(("presentation.progress_bar_output", text("beep"))));
    let before = h.said().len();
    h.progress(0.0).await;
    h.progress(25.0).await;
    // The same percent again does not beep again.
    h.progress(25.0).await;
    assert_eq!(h.beeps(), [Cue::beep(110.0, 40), Cue::beep(220.0, 40)]);
    assert_eq!(h.said().len(), before, "beeps only: {:?}", h.said());
    assert_eq!(h.command("speech.progress-bars").await, "Beep and speak progress bar updates");
    h.progress(50.0).await;
    assert_eq!(h.beeps().last(), Some(&Cue::beep(440.0, 40)));
    assert_eq!(h.last(), "Copying, 50 percent");
    assert_eq!(h.command("speech.progress-bars").await, "No progress bar updates");
    h.progress(100.0).await;
    assert_eq!((h.beeps().len(), h.last().as_str()), (3, "No progress bar updates"));
    assert_eq!(h.command("speech.progress-bars").await, "Speak progress bar updates");
    assert_eq!(h.kept(), Some(("presentation.progress_bar_output", text("speak"))));
}

#[tokio::test(start_paused = true)]
async fn the_focused_progress_bar_beeps_and_is_said_only_as_the_output_says() {
    let h = start().await;
    h.provider.update(&node(BAR), |s| s.states = s.states.with(State::Focusable));
    h.provider.set_focus(&node(BAR));
    h.event(EventKind::FocusGained(node(BAR))).await;
    assert_eq!(h.command("speech.progress-bars").await, "Beep for progress bar updates");
    let before = h.said().len();
    // The focused object's value changed: reported as a change of the object watched.
    h.provider.update(&node(BAR), |s| s.value = Some(Value { current: 50.0, minimum: 0.0, maximum: 100.0, text: None }));
    h.event(EventKind::Changed(node(BAR))).await;
    assert_eq!(h.beeps(), [Cue::beep(440.0, 40)]);
    assert_eq!(h.said().len(), before, "beeps only: {:?}", h.said());
    // Speaking it, its value is said as any focused value is, without a beep.
    h.command("speech.progress-bars").await;
    h.command("speech.progress-bars").await;
    assert_eq!(h.command("speech.progress-bars").await, "Speak progress bar updates");
    h.provider.update(&node(BAR), |s| s.value = Some(Value { current: 75.0, minimum: 0.0, maximum: 100.0, text: None }));
    h.event(EventKind::Changed(node(BAR))).await;
    assert_eq!(h.beeps().len(), 1);
    assert!(h.last().contains("75"), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn the_caret_and_the_focus_moving_the_review_cursor_go_off_and_on() {
    let h = start().await;
    assert_eq!(h.command("review.follow-caret").await, "caret moves review cursor off");
    assert_eq!(h.kept(), Some(("review.follow_caret", SettingValue::Bool(false))));
    assert_eq!(h.command("review.follow-focus").await, "focus moves navigator object off");
    assert_eq!(h.kept(), Some(("review.follow_focus", SettingValue::Bool(false))));
    assert_eq!(h.command("review.follow-caret").await, "caret moves review cursor on");
    assert_eq!(h.command("review.follow-focus").await, "focus moves navigator object on");
}

#[tokio::test(start_paused = true)]
async fn command_keys_are_named_before_what_they_do_and_are_not_cut_off_by_it() {
    let h = start().await;
    h.key(KeyCause::Enter, "$ ls\nnotes.txt\n$ ", 17).await;
    // Off: nothing more is said.
    h.named("up");
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false }, "$ ls\nnotes.txt\n$ ", 5).await;
    assert!(!h.said().iter().any(|s| s.contains("arrow")), "{:?}", h.said());
    assert_eq!(h.command("speech.command-keys").await, "speak command keys on");
    assert_eq!(h.kept(), Some(("keyboard.speak_command_keys", SettingValue::Bool(true))));
    let before = h.said().len();
    h.named("down");
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false }, "$ ls\nnotes.txt\n$ ", 15).await;
    let said: Vec<String> = h.said().into_iter().skip(before).collect();
    assert_eq!(said.first().map(String::as_str), Some("Down arrow"), "{said:?}");
    assert!(said.len() > 1, "what the key brought is said too: {said:?}");
    assert_eq!(h.fate("Down arrow"), Some(auri_speech::Fate::Spoken), "not cut off by the line");
    // An Auri chord: its name, then its command.
    h.named("auri+5");
    assert_eq!(h.command("speech.dynamic-content").await, "report dynamic content changes off");
    assert_eq!(h.said().iter().rev().nth(1).map(String::as_str), Some("Auri+5"));
    assert_eq!(h.fate("Auri+5"), Some(auri_speech::Fate::Spoken));
    // A key that types is never named: what it brings interrupts as it always did.
    let before = h.said().len();
    h.key(KeyCause::Typing, "$ ls\nnotes.txt\n$ l", 18).await;
    assert_eq!(h.said().into_iter().skip(before).collect::<Vec<_>>(), ["l"]);
    assert_eq!(h.command("speech.command-keys").await, "speak command keys off");
    let before = h.said().len();
    h.named("down");
    h.command("speech.dynamic-content").await;
    assert_eq!(h.said().len(), before + 1, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_command_key_named_cuts_off_what_the_key_before_brought_and_is_not_repeated() {
    let h = start_speaking(Duration::from_secs(5)).await;
    h.command("speech.command-keys").await;
    h.key(KeyCause::Enter, "$ ls\nnotes.txt\n$ ", 17).await;
    h.named("down");
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false }, "$ ls\nnotes.txt\n$ ", 15).await;
    // Down arrow is still being said, its line waits: Auri+5 cuts it off, as NVDA's name does.
    h.named("auri+5");
    h.command("speech.dynamic-content").await;
    assert_ne!(h.fate("Down arrow"), Some(auri_speech::Fate::Spoken), "{:?}", h.said());
    // Repeat last repeats the last announcement, never the name of a key.
    h.named("auri+x");
    h.command("speech.repeat-last").await;
    assert!(!h.last().starts_with("Auri+"), "{:?}", h.said());
}
