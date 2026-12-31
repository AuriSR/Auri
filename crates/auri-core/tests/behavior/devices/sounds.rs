//! Sounds instead of words: the mode of a document (NVDA's reportPassThrough)
//! and a key kept from the page (its trapNonCommandGesture). Against the
//! in-memory provider and a made-up audio output.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::{BrowseSettings, CoreLink, CoreSettings};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, UserInput};
use auri_rules::Cue;
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const DOCUMENT: u32 = 20;
const WELCOME: u32 = 21;
const DOCS: u32 = 23;
const SEARCH: u32 = 25;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    link: CoreLink,
    log: SharedLog,
    /// Every cue the core asked to be played, heard or not.
    asked: Arc<Mutex<Vec<Cue>>>,
    /// Whether the made-up output can be heard.
    audio: Arc<AtomicBool>,
}

fn start(browse: BrowseSettings) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Browser", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Example - Browser", &[]);
    let doc = p.add(node(DOCUMENT), Some(&w), Role::Document, "Example", &[State::Focusable]);
    p.add(node(WELCOME), Some(&doc), Role::Heading, "Welcome", &[]);
    p.update(&node(WELCOME), |s| s.level = Some(1));
    p.add(node(DOCS), Some(&doc), Role::Link, "Docs", &[State::Focusable]);
    p.add(node(SEARCH), Some(&doc), Role::Entry, "Search", &[State::Focusable, State::Editable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (link, requests) = auri_control::link(8);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let audio = Arc::new(AtomicBool::new(true));
    let (seen, heard) = (asked.clone(), audio.clone());
    let cfg = CoreConfig { announce_lifecycle: false, read_on_load: false, browse, ..Default::default() };
    let core =
        Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg).with_input(input_rx).with_control(requests).with_layers(|_| {}).with_sounds(
            move |cue| {
                seen.lock().unwrap().push(cue);
                heard.load(Ordering::SeqCst)
            },
        );
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, link, log, asked, audio }
}

fn settings(browse: BrowseSettings) -> CoreSettings {
    CoreSettings {
        language: "en".into(),
        announce_lifecycle: false,
        exit_options: true,
        keep_display_on: true,
        progress_bars: auri_control::ProgressOutput::Speak,
        dynamic_content: true,
        terminal_programs: true,
        speak_command_keys: false,
        first_letter: true,
        misspelt_sound: true,
        multiple_press_timeout: 500,
        read_on_load: false,
        context: true,
        position: true,
        description: true,
        shortcut: true,
        echo_characters: true,
        echo_words: false,
        spelling: auri_control::Spelling::default(),
        said: Default::default(),
        review_follow_focus: true,
        review_follow_caret: true,
        review_follow_mouse: false,
        review_simple: true,
        browse,
        braille: Default::default(),
        mouse: Default::default(),
        screen_curtain: Default::default(),
        visual_highlight: Default::default(),
        ocr: Default::default(),
        math: Default::default(),
        controller: Default::default(),
        resources: Default::default(),
        formatting: Default::default(),
        speech: Default::default(),
        audio_ducking: Default::default(),
        keyboard: None,
        announce_reset: false,
    }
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
    async fn typed(&self, character: char) {
        self.input.send(UserInput::Typed { character, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    async fn configure(&self, browse: BrowseSettings) {
        assert!(self.link.configure(settings(browse), Duration::from_secs(5)).await, "the state owner takes the settings");
    }
    /// The lines of the transcript, skips left out.
    fn lines(&self) -> Vec<String> {
        self.log.lock().unwrap().transcript().lines().filter(|l| !l.starts_with("skip")).map(str::to_string).collect()
    }
    /// The sounds played, by name.
    fn cues(&self) -> Vec<String> {
        self.lines().iter().filter_map(|l| l.strip_prefix("cue  ")).map(str::to_string).collect()
    }
    fn said(&self) -> Vec<String> {
        self.lines().iter().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn says_a_mode(&self) -> bool {
        self.said().iter().any(|l| l.contains("Browse mode") || l.contains("Focus mode"))
    }
}

#[tokio::test(start_paused = true)]
async fn every_change_of_the_mode_is_told_by_its_sound_and_not_in_words() {
    let h = start(BrowseSettings::default());
    // Into a document on a link: browse mode, which is not told, as NVDA's
    // reportPassThrough tells a mode only when it is not the one told last
    // (browse mode before anything was told).
    h.focus(DOCS).await;
    assert_eq!(h.lines(), ["say  \"Example - Browser, window. Example, document. Docs, link\""]);
    // By hand, both ways; focus on a field; Escape; Enter on the field that has focus.
    h.command("mode.toggle").await;
    h.command("mode.toggle").await;
    h.focus(SEARCH).await;
    h.command("mode.browse").await;
    h.command("browse.activate").await;
    assert_eq!(h.cues(), ["focus-mode", "browse-mode", "focus-mode", "browse-mode", "focus-mode"]);
    assert!(!h.says_a_mode(), "{:?}", h.said());
    use Cue::*;
    assert_eq!(*h.asked.lock().unwrap(), [FocusMode, BrowseMode, FocusMode, BrowseMode, FocusMode]);
    // A sound is not what the repeat command repeats: the words said last
    // are said again, and no sound is played again.
    let (said, cues) = (h.said().len(), h.asked.lock().unwrap().len());
    h.command("speech.repeat-last").await;
    assert_eq!(h.said()[said..], ["Search, edit"]);
    assert_eq!(h.asked.lock().unwrap().len(), cues);
    assert_eq!(h.cues().len(), cues);
}

#[tokio::test(start_paused = true)]
async fn with_the_mode_sounds_off_the_mode_is_said() {
    let h = start(BrowseSettings { mode_sounds: false, ..Default::default() });
    h.focus(DOCS).await;
    h.command("mode.toggle").await;
    h.command("mode.toggle").await;
    assert_eq!(h.said()[1..], ["Focus mode", "Browse mode"]);
    assert!(h.cues().is_empty() && h.asked.lock().unwrap().is_empty(), "no sound is even asked for");
}

#[tokio::test(start_paused = true)]
async fn a_sound_that_cannot_be_heard_is_said_in_its_words() {
    let h = start(BrowseSettings::default());
    h.audio.store(false, Ordering::SeqCst);
    h.focus(DOCS).await;
    h.command("mode.toggle").await;
    h.command("mode.toggle").await;
    h.typed('z').await;
    assert_eq!(h.said()[1..], ["Focus mode", "Browse mode"], "the beep of a key without a command has no words");
    assert!(h.cues().is_empty(), "nothing was played");
    assert_eq!(h.asked.lock().unwrap().len(), 3, "each was asked for first");
    // The output is back: the next one is heard.
    h.audio.store(true, Ordering::SeqCst);
    h.command("mode.toggle").await;
    assert_eq!(h.cues(), ["focus-mode"]);
}

#[tokio::test(start_paused = true)]
async fn a_key_that_types_and_is_no_command_beeps_in_browse_mode() {
    let h = start(BrowseSettings::default());
    h.focus(DOCS).await;
    h.typed('z').await;
    h.typed('Z').await;
    assert_eq!(h.cues(), ["key-trapped", "key-trapped"]);
    assert_eq!(h.said().len(), 1, "nothing else is said: {:?}", h.said());
    // In focus mode the keys are the page's: one that still came is not beeped at.
    h.command("mode.toggle").await;
    h.typed('z').await;
    assert_eq!(h.cues(), ["key-trapped", "key-trapped", "focus-mode"]);
    let skipped = h.log.lock().unwrap().transcript().lines().any(|l| l == "skip a key that types is not kept from the page here");
    assert!(skipped);
}

#[tokio::test(start_paused = true)]
async fn the_sound_settings_are_followed_from_the_next_report_on() {
    let h = start(BrowseSettings::default());
    h.focus(DOCS).await;
    h.configure(BrowseSettings { mode_sounds: false, trap_keys: false, ..Default::default() }).await;
    h.command("mode.toggle").await;
    h.command("mode.toggle").await;
    // Not trapped: the key would have reached the page; one that came anyway is not beeped at.
    h.typed('z').await;
    assert!(h.cues().is_empty(), "{:?}", h.cues());
    assert_eq!(h.said()[1..], ["Focus mode", "Browse mode"]);
    h.configure(BrowseSettings::default()).await;
    h.typed('z').await;
    h.command("mode.toggle").await;
    assert_eq!(h.cues(), ["key-trapped", "focus-mode"]);
}
