//! Settings that change while Auri runs, and the commands that open Auri's
//! own windows: against the in-memory provider and a virtual clock.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::{CoreLink, CoreRequest, CoreSettings, CoreStatus};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const PLAY: u32 = 12;
const BANNER: u32 = 13;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    link: CoreLink,
    log: SharedLog,
    /// The windows the interface was asked to open.
    opened: Arc<Mutex<Vec<String>>>,
}

/// `interface`: whether an interface can be started (`None`: there is no way to start one at all).
fn start(interface: Option<bool>) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Options", &[]);
    let group = p.add(node(3), Some(&w), Role::Panel, "Sounds", &[]);
    p.add(node(PLAY), Some(&group), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    p.update(&node(PLAY), |s| s.description = "Plays a sound at start".into());
    p.add(node(BANNER), Some(&group), Role::CheckBox, "Show banner", &[State::Focusable]);
    p.update(&node(BANNER), |s| s.description = "Shows a banner at start".into());
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (link, requests) = auri_control::link(8);
    let opened = Arc::new(Mutex::new(Vec::new()));
    let mut core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(input_rx)
        .with_control(requests);
    if let Some(starts) = interface {
        let seen = opened.clone();
        core = core.with_interface(move |what| {
            seen.lock().unwrap().push(what.to_string());
            starts
        });
    }
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, link, log, opened }
}

fn defaults() -> CoreSettings {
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
        read_on_load: true,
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
        browse: Default::default(),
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
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    async fn configure(&self, settings: CoreSettings) {
        assert!(self.link.configure(settings, Duration::from_secs(5)).await, "the state owner takes the settings");
    }
    async fn keyboard(&self) -> &'static str {
        let (tx, rx) = oneshot::channel::<CoreStatus>();
        assert!(self.link.try_send(CoreRequest::Status(tx)));
        rx.await.unwrap().keyboard
    }
    fn last(&self) -> String {
        let log = self.log.lock().unwrap();
        log.entries().filter_map(|e| if let auri_core::EntryKind::Say(t) = &e.kind { Some(t.clone()) } else { None }).last().unwrap_or_default()
    }
}

#[tokio::test(start_paused = true)]
async fn a_changed_setting_is_in_force_for_the_next_thing_auri_says() {
    let h = start(None);
    h.focus(PLAY).await;
    assert_eq!(h.last(), "Options, window. Sounds, panel. Play sound, check box, checked, Plays a sound at start");
    h.configure(CoreSettings { description: false, ..defaults() }).await;
    h.focus(BANNER).await;
    assert_eq!(h.last(), "Show banner, check box, not checked");
    h.configure(defaults()).await;
    h.focus(PLAY).await;
    assert_eq!(h.last(), "Play sound, check box, checked, Plays a sound at start");
}

#[tokio::test(start_paused = true)]
async fn a_changed_language_changes_the_messages_and_the_words_of_roles_and_states_at_once() {
    let h = start(None);
    h.focus(PLAY).await;
    h.configure(CoreSettings { language: "tr".into(), description: false, ..defaults() }).await;
    h.focus(BANNER).await;
    assert_eq!(h.last(), "Show banner onay kutusu, işaretli değil");
    h.command("no.such.command").await;
    assert_eq!(h.last(), auri_i18n::text(auri_i18n::Language::Turkish, &auri_i18n::Message::UnknownCommand));
    // A language Auri does not have changes nothing.
    h.configure(CoreSettings { language: "xx".into(), description: false, ..defaults() }).await;
    h.focus(PLAY).await;
    assert_eq!(h.last(), "Play sound onay kutusu, işaretli");
    h.configure(CoreSettings { description: false, ..defaults() }).await;
    h.focus(BANNER).await;
    assert_eq!(h.last(), "Show banner, check box, not checked");
}

#[tokio::test(start_paused = true)]
async fn the_length_of_a_line_and_of_a_page_in_a_document_change_at_once() {
    let h = start(None);
    // A document in the window: a link, and a paragraph of forty words of three letters.
    let document = h.provider.add(node(20), Some(&node(2)), Role::Document, "Words", &[State::Focusable]);
    h.provider.add(node(21), Some(&document), Role::Link, "Start", &[State::Focusable]);
    let words: Vec<String> = (1..=40).map(|n| format!("w{n:02}")).collect();
    h.provider.add(node(22), Some(&document), Role::Paragraph, &words.join(" "), &[]);
    let line = |from: usize, to: usize| words[from - 1..to].join(" ");
    h.focus(21).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), line(1, 25), "a hundred characters at most by default");
    // Twenty characters to a line: five words, where the reading is already.
    h.configure(CoreSettings { browse: auri_control::BrowseSettings { max_line_length: 20, ..Default::default() }, ..defaults() }).await;
    h.command("read.line").await;
    assert_eq!(h.last(), line(1, 5));
    h.command("browse.next").await;
    assert_eq!(h.last(), line(6, 10));
    // Five lines to a page, not twenty-five (which would go to the last line).
    let browse = auri_control::BrowseSettings { max_line_length: 20, lines_per_page: 5, ..Default::default() };
    h.configure(CoreSettings { browse, ..defaults() }).await;
    h.command("browse.next-page").await;
    assert_eq!(h.last(), line(31, 35));
    h.command("browse.previous-page").await;
    assert_eq!(h.last(), line(6, 10));
}

#[tokio::test(start_paused = true)]
async fn a_reset_is_said_and_the_keyboard_state_follows_what_was_switched() {
    let h = start(None);
    assert_eq!(h.keyboard().await, "on");
    h.configure(CoreSettings { keyboard: Some(false), ..defaults() }).await;
    assert_eq!(h.keyboard().await, "off");
    h.configure(defaults()).await;
    assert_eq!(h.keyboard().await, "off", "settings that say nothing about the keyboard leave it");
    h.configure(CoreSettings { keyboard: Some(true), announce_reset: true, ..defaults() }).await;
    assert_eq!(h.keyboard().await, "on");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(h.last(), "Configuration restored to factory defaults");
}

#[tokio::test(start_paused = true)]
async fn keys_the_user_released_stay_released_until_they_are_captured_anew() {
    let h = start(None);
    h.input.send(UserInput::KeyboardReleased).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.keyboard().await, "released");
    h.configure(CoreSettings { echo_words: true, ..defaults() }).await;
    assert_eq!(h.keyboard().await, "released", "a change that did not start the keyboard anew leaves it");
    h.configure(CoreSettings { keyboard: Some(false), ..defaults() }).await;
    assert_eq!(h.keyboard().await, "released", "keys switched off do not end it");
    h.configure(CoreSettings { keyboard: Some(true), ..defaults() }).await;
    assert_eq!(h.keyboard().await, "on");
}

#[tokio::test(start_paused = true)]
async fn the_commands_that_open_auri_s_windows_start_the_interface_and_say_nothing_when_it_starts() {
    let h = start(Some(true));
    h.focus(PLAY).await;
    let before = h.last();
    for id in ["menu.open", "settings.open", "shortcuts.open", "profiles.open", "settings.keyboard", "settings.synthesizer"] {
        h.command(id).await;
    }
    // NVDA+Control+K and S: the settings on a category, and the dialog the synthesizer is chosen in.
    assert_eq!(*h.opened.lock().unwrap(), ["menu", "settings", "shortcuts", "profiles", "settings-keyboard", "synthesizer"]);
    assert_eq!(h.last(), before, "the window speaks for itself when it has the focus");
}

#[tokio::test(start_paused = true)]
async fn an_interface_that_cannot_be_started_is_said() {
    let h = start(Some(false));
    h.command("menu.open").await;
    assert_eq!(h.last(), "The Auri menu could not be opened");
    assert_eq!(*h.opened.lock().unwrap(), ["menu"]);
    // Without any way to start one, the old answer stays.
    let h = start(None);
    h.command("settings.open").await;
    assert_eq!(h.last(), "The Auri menu is not available in this version");
}
