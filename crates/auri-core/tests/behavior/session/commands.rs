//! Commands run by the state owner, against the in-memory provider.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, Heartbeat, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const WINDOW: u32 = 2;
const PLAY: u32 = 12;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    heartbeat: Arc<Heartbeat>,
    clipboard: Arc<std::sync::Mutex<Option<String>>>,
    recording: auri_speech::recording::Recording,
    task: tokio::task::JoinHandle<auri_core::Stats>,
}

fn start() -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(WINDOW), Some(&app), Role::Window, "Settings", &[]);
    let g = p.add(node(3), Some(&w), Role::Grouping, "Notifications", &[]);
    p.add(node(PLAY), Some(&g), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    p.add(node(13), Some(&g), Role::CheckBox, "Show banner", &[State::Focusable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let heartbeat = Arc::new(Heartbeat::default());
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(input_rx)
        .with_heartbeat(heartbeat.clone());
    let clipboard = Arc::new(std::sync::Mutex::new(None));
    let slot = clipboard.clone();
    let core = core.with_clipboard(move |text| {
        *slot.lock().unwrap() = Some(text.to_string());
        true
    });
    let log = core.log();
    let task = tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, heartbeat, clipboard, recording, task }
}

impl Harness {
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }
    async fn command(&self, id: &str, repeat: u8) {
        self.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
        self.settle().await;
    }
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
}

#[tokio::test(start_paused = true)]
async fn report_focus_reads_the_focused_object_fresh_and_twice_spells_its_name() {
    let h = start();
    h.provider.set_active_window(Some(&node(WINDOW)));
    h.focus(PLAY).await;
    h.focus(13).await;
    assert_eq!(h.last(), "Show banner, check box, not checked");
    // The object, not its surroundings, and not a repetition of the last speech.
    h.command("read.focus", 1).await;
    assert_eq!(h.last(), "Show banner, check box, not checked");
    // The object changed meanwhile: the command reads it fresh.
    h.provider.update(&node(13), |s| s.states = s.states.with(State::Checked));
    h.command("read.focus", 1).await;
    assert_eq!(h.last(), "Show banner, check box, checked");
    // Pressed twice: the name, spelled. Never the application name.
    h.command("read.focus", 2).await;
    assert_eq!(h.last(), "S  h  o  w  space  b  a  n  n  e  r");
}

#[tokio::test(start_paused = true)]
async fn report_focus_is_not_the_same_as_repeating_speech() {
    let h = start();
    h.focus(PLAY).await;
    h.command("read.window-title", 1).await;
    // The last thing said is now a window title; focus is still the check box.
    h.command("read.focus", 1).await;
    assert_eq!(h.last(), "Play sound, check box, checked");
}

#[tokio::test(start_paused = true)]
async fn the_commands_that_were_misleading_aliases_are_gone() {
    let h = start();
    h.focus(PLAY).await;
    for id in ["read.current", "read.where-am-i"] {
        h.command(id, 1).await;
        assert_eq!(h.last(), "Unknown command", "{id}");
    }
    assert!(auri_core::lookup_command("nav.object-current").is_none(), "navigator object reporting waits for the navigator object");
}

#[tokio::test(start_paused = true)]
async fn reading_commands_say_so_when_there_is_nothing_to_read() {
    let h = start();
    h.provider.set_active_window(None);
    h.command("read.focus", 1).await;
    assert_eq!(h.last(), "No focus");
    h.command("read.window-title", 1).await;
    assert_eq!(h.last(), "No title");
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "No text here");
    h.command("read.selection", 1).await;
    assert_eq!(h.last(), "No selection");
    h.command("read.say-all", 1).await;
    assert_eq!(h.last(), "No text here");
    h.command("speech.repeat-last", 1).await;
    assert_eq!(h.last(), "Nothing to repeat");
}

#[tokio::test(start_paused = true)]
async fn window_title_once_twice_three_times() {
    let h = start();
    h.provider.set_active_window(Some(&node(WINDOW)));
    h.focus(PLAY).await;
    h.command("read.window-title", 1).await;
    assert_eq!(h.last(), "Settings");
    h.command("read.window-title", 2).await;
    assert_eq!(h.last(), "S  e  t  t  i  n  g  s");
    h.command("read.window-title", 3).await;
    assert_eq!(h.last(), "Copied to clipboard");
    assert_eq!(h.clipboard.lock().unwrap().as_deref(), Some("Settings"));
    // A window without a title is known by its application.
    h.provider.update(&node(WINDOW), |s| s.name.clear());
    h.command("read.window-title", 1).await;
    assert_eq!(h.last(), "Fixture");
}

#[tokio::test(start_paused = true)]
async fn repeat_repeats_the_last_announcement_not_command_results() {
    let h = start();
    h.provider.set_active_window(Some(&node(WINDOW)));
    h.focus(PLAY).await;
    h.command("read.window-title", 1).await;
    h.command("speech.repeat-last", 1).await;
    assert_eq!(h.last(), "Settings, window. Notifications, grouping. Play sound, check box, checked");
    h.command("speech.repeat-last", 1).await;
    assert_eq!(h.last(), "Settings, window. Notifications, grouping. Play sound, check box, checked");
}

#[tokio::test(start_paused = true)]
async fn a_command_interrupts_speech_and_a_newer_command_replaces_an_older_result() {
    let h = start();
    h.provider.set_active_window(Some(&node(WINDOW)));
    h.focus(PLAY).await;
    // Three commands with no time for any of them to be spoken.
    for id in ["read.focus", "read.window-title", "read.focus"] {
        h.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    // The last result is the one that is spoken to the end; nothing follows it.
    let sent = h.recording.texts();
    assert_eq!(sent.last().map(String::as_str), Some("Play sound, check box, checked"), "{sent:?}");
    let log = h.log.lock().unwrap();
    let fates: Vec<_> = log.entries().filter_map(|e| e.fate).collect();
    assert_eq!(fates.last(), Some(&auri_speech::Fate::Spoken));
    assert!(fates.iter().filter(|f| **f == auri_speech::Fate::Spoken).count() <= 2, "earlier results were cut off or replaced: {fates:?}");
}

#[tokio::test(start_paused = true)]
async fn a_command_about_a_hung_application_answers_instead_of_waiting() {
    let h = start();
    h.focus(PLAY).await;
    h.provider.set_unresponsive(auri_testkit::APP, true);
    h.command("read.focus", 1).await;
    // One call deadline passes, no more.
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.last(), "The application is not responding");
}

#[tokio::test(start_paused = true)]
async fn unknown_unbound_and_placeholder_commands_answer() {
    let h = start();
    h.command("no.such-command", 1).await;
    assert_eq!(h.last(), "Unknown command");
    h.input.send(UserInput::Unbound).unwrap();
    h.settle().await;
    assert_eq!(h.last(), "Unknown command", "a key without a command says nothing");
    h.command("menu.open", 1).await;
    assert_eq!(h.last(), "The Auri menu is not available in this version");
    h.input.send(UserInput::CapsLock { on: true }).unwrap();
    h.settle().await;
    assert_eq!(h.last(), "Caps Lock on");
    // The other locks, by their own keys, as NVDA says the state of a toggle key.
    h.input.send(UserInput::NumLock { on: false }).unwrap();
    h.settle().await;
    assert_eq!(h.last(), "Num Lock off");
    h.input.send(UserInput::ScrollLock { on: true }).unwrap();
    h.settle().await;
    assert_eq!(h.last(), "Scroll Lock on");
    h.input.send(UserInput::KeyboardReleased).unwrap();
    h.settle().await;
    assert!(h.last().starts_with("Keyboard released"));
}

#[tokio::test(start_paused = true)]
async fn quit_stops_the_core_cleanly_and_counts_commands() {
    let h = start();
    h.focus(PLAY).await;
    h.command("read.focus", 1).await;
    h.input.send(UserInput::Command { id: "auri.quit".into(), repeat: 1, at: Instant::now() }).unwrap();
    let stats = tokio::time::timeout(Duration::from_secs(10), h.task).await.expect("core stops").unwrap();
    assert!(stats.clean_exit);
    assert_eq!(stats.commands_run, 2);
}

#[tokio::test(start_paused = true)]
async fn the_state_owner_keeps_beating_while_idle_and_a_lost_input_layer_is_reported_once() {
    let h = start();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let first = h.heartbeat.beats();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let later = h.heartbeat.beats();
    assert!(later >= first + 4, "idle for three seconds: {first} then {later} beats");
    let Harness { input, log, heartbeat, .. } = h;
    drop(input);
    tokio::time::sleep(Duration::from_secs(2)).await;
    let t = log.lock().unwrap().transcript();
    assert_eq!(t.matches("Auri lost the keyboard").count(), 1, "{t}");
    assert!(heartbeat.beats() > later, "still beating after the input layer went away");
}

#[tokio::test(start_paused = true)]
async fn a_hold_whose_end_was_never_reported_stops_explaining_events() {
    async fn away_and_back(h: &Harness) {
        h.provider.set_active_window(None);
        h.queue.push(AxEvent::now(EventKind::WindowDeactivated(node(WINDOW))));
        tokio::time::sleep(Duration::from_millis(400)).await;
        h.provider.set_active_window(Some(&node(WINDOW)));
        h.queue.push(AxEvent::now(EventKind::WindowActivated(node(WINDOW))));
        h.queue.push(AxEvent::now(EventKind::FocusGained(node(PLAY))));
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let h = start();
    h.provider.set_active_window(Some(&node(WINDOW)));
    h.focus(PLAY).await;
    let before = h.said().len();
    // The modifier went down long ago and its release never arrived.
    let long_ago = Instant::now().checked_sub(Duration::from_secs(120)).expect("clock");
    h.input.send(UserInput::AuriModifier { held: true, at: long_ago }).unwrap();
    h.settle().await;
    away_and_back(&h).await;
    assert_eq!(h.said().len(), before + 1, "returning to the window is announced: {:?}", h.said());
    // Losing the keyboard ends a hold too.
    h.input.send(UserInput::AuriModifier { held: true, at: Instant::now() }).unwrap();
    h.input.send(UserInput::KeyboardLost).unwrap();
    h.settle().await;
    away_and_back(&h).await;
    assert!(h.last().ends_with("Play sound, check box, checked"), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn window_reports_caused_by_holding_the_auri_modifier_are_not_announced() {
    let h = start();
    h.provider.set_active_window(Some(&node(WINDOW)));
    h.focus(PLAY).await;
    let before = h.said().len();
    // The modifier goes down; the application says its window lost focus.
    h.input.send(UserInput::AuriModifier { held: true, at: Instant::now() }).unwrap();
    h.settle().await;
    h.queue.push(AxEvent::now(EventKind::WindowDeactivated(node(WINDOW))));
    h.settle().await;
    // A command typed meanwhile still knows where focus is.
    h.command("read.focus", 1).await;
    assert_eq!(h.last(), "Play sound, check box, checked");
    h.command("read.window-title", 1).await;
    assert_eq!(h.last(), "Settings");
    // The modifier goes up; the application says the window and the object have focus again.
    h.input.send(UserInput::AuriModifier { held: false, at: Instant::now() }).unwrap();
    h.queue.push(AxEvent::now(EventKind::WindowActivated(node(WINDOW))));
    h.queue.push(AxEvent::now(EventKind::FocusGained(node(PLAY))));
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said().len(), before + 2, "only the two command results were spoken: {:?}", h.said());
    let t = h.log.lock().unwrap().transcript();
    assert_eq!(t.matches("caused by Auri's own key").count(), 3, "{t}");
    // A real focus change during the hold is still announced.
    h.input.send(UserInput::AuriModifier { held: true, at: Instant::now() }).unwrap();
    h.focus(13).await;
    assert_eq!(h.last(), "Show banner, check box, not checked");
}
