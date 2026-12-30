//! Going back through what Auri said: one before the other, said again and
//! copied; recorded and copied together; and all of it in a window. Against
//! the in-memory provider, with paused time.
use super::lock_screen::NoComputer;
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::{AfterCopying, CoreLink, CoreRequest, SaidSettings};
use auri_core::{layers, Core, CoreConfig, EventQueue, HostNews, SharedLog, UserInput};
use auri_rules::Cue;
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const NAMES: [&str; 4] = ["One", "Two", "Three", "Four"];

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    news: mpsc::UnboundedSender<HostNews>,
    link: CoreLink,
    log: SharedLog,
    cues: Arc<Mutex<Vec<Cue>>>,
    /// What is on the clipboard; and whether it can be written.
    clipboard: Arc<Mutex<Option<String>>>,
    writable: Arc<Mutex<bool>>,
    opened: Arc<Mutex<Vec<String>>>,
    layers: Arc<Mutex<u32>>,
}

/// Buttons to focus; `sounds`: whether a beep can be heard.
fn start(said: SaidSettings, sounds: bool) -> Harness {
    start_as(CoreConfig { said, ..Default::default() }, sounds, false)
}

fn start_as(cfg: CoreConfig, sounds: bool, secure: bool) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Options", &[]);
    for (i, name) in NAMES.iter().enumerate() {
        p.add(node(10 + i as u32), Some(&w), Role::Button, name, &[State::Focusable]);
    }
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(5));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (news, told) = mpsc::unbounded_channel();
    let (link, requests) = auri_control::link(8);
    let cues = Arc::new(Mutex::new(Vec::new()));
    let clipboard = Arc::new(Mutex::new(None));
    let writable = Arc::new(Mutex::new(true));
    let opened = Arc::new(Mutex::new(Vec::new()));
    let mask = Arc::new(Mutex::new(0));
    let (heard, written, may, seen, switched) = (cues.clone(), clipboard.clone(), writable.clone(), opened.clone(), mask.clone());
    let mut core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..cfg })
        .with_input(input_rx)
        .with_control(requests)
        .with_host(Arc::new(NoComputer), told)
        .with_sounds(move |cue| {
            if sounds {
                heard.lock().unwrap().push(cue);
            }
            sounds
        })
        .with_clipboard(move |text| {
            let may = *may.lock().unwrap();
            if may {
                *written.lock().unwrap() = Some(text.to_string());
            }
            may
        })
        .with_interface(move |what| {
            seen.lock().unwrap().push(what.to_string());
            true
        })
        .with_layers(move |wanted| *switched.lock().unwrap() = wanted);
    if secure {
        core = core.with_secure_mode();
    }
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, news, link, log, cues, clipboard, writable, opened, layers: mask }
}

impl Harness {
    /// Focus goes to each of the buttons `which`: Auri says it.
    async fn focus(&self, which: std::ops::Range<u32>) {
        for n in which {
            self.provider.set_focus(&node(10 + n));
            self.queue.push(AxEvent::now(EventKind::FocusGained(node(10 + n))));
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }
    async fn command(&self, id: &str) -> String {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        self.last()
    }
    fn said(&self) -> Vec<String> {
        let log = self.log.lock().unwrap();
        log.entries().filter_map(|e| if let auri_core::EntryKind::Say(t) = &e.kind { Some(t.clone()) } else { None }).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    fn beeps(&self) -> Vec<Cue> {
        std::mem::take(&mut *self.cues.lock().unwrap())
    }
    fn copied(&self) -> Option<String> {
        self.clipboard.lock().unwrap().take()
    }
    async fn window(&self) -> auri_protocol::MessageDescription {
        let (tx, rx) = oneshot::channel();
        assert!(self.link.try_send(CoreRequest::MessageDescribe(tx)));
        rx.await.unwrap().expect("a text to show")
    }
}

#[tokio::test(start_paused = true)]
async fn the_keys_go_back_through_what_was_said_and_forward_again() {
    let h = start(SaidSettings::default(), true);
    h.focus(0..3).await;
    assert_eq!(h.last(), "Three, button");
    assert_eq!(h.command("said.before").await, "Two, button");
    assert_eq!(h.command("said.before").await, "Options, window. One, button");
    assert_eq!(h.beeps(), []);
    // There is none before the first: a beep, and the first again.
    assert_eq!(h.command("said.before").await, "Options, window. One, button");
    assert_eq!(h.beeps(), [Cue::beep(200.0, 100)]);
    assert_eq!(h.command("said.after").await, "Two, button");
    assert_eq!(h.command("said.after").await, "Three, button");
    assert_eq!(h.beeps(), []);
    assert_eq!(h.command("said.after").await, "Three, button");
    assert_eq!(h.beeps(), [Cue::beep(200.0, 100)]);
}

#[tokio::test(start_paused = true)]
async fn something_new_brings_the_place_back_to_the_newest() {
    let h = start(SaidSettings::default(), true);
    h.focus(0..3).await;
    h.command("said.before").await;
    h.command("said.before").await;
    h.focus(3..4).await;
    assert_eq!(h.command("said.before").await, "Three, button");
    // The last announcement of Auri, not what the keys said again, is what the repeat command repeats.
    assert_eq!(h.command("speech.repeat-last").await, "Four, button");
}

#[tokio::test(start_paused = true)]
async fn the_name_of_the_key_does_not_bring_the_place_back() {
    let h = start_as(CoreConfig { speak_command_keys: true, ..Default::default() }, true, false);
    h.focus(0..3).await;
    let back = |expected: &'static str| {
        h.input.send(UserInput::CommandKey { gesture: "shift+f11".into(), at: Instant::now() }).unwrap();
        let said = h.command("said.before");
        async move { assert_eq!(said.await, expected) }
    };
    back("Two, button").await;
    back("Options, window. One, button").await;
    assert!(h.said().iter().any(|s| s.contains("F11")), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn what_the_keys_are_at_is_copied_with_a_beep() {
    let h = start(SaidSettings::default(), true);
    h.focus(0..2).await;
    let before = h.said().len();
    h.command("said.copy").await;
    assert_eq!(h.copied().as_deref(), Some("Two, button"));
    assert_eq!(h.beeps(), [Cue::beep(1500.0, 120)]);
    assert_eq!(h.said().len(), before, "the beep alone tells it");
    h.command("said.before").await;
    h.command("said.copy").await;
    assert_eq!(h.copied().as_deref(), Some("Options, window. One, button"));
    *h.writable.lock().unwrap() = false;
    assert_eq!(h.command("said.copy").await, "The clipboard is not available");
}

#[tokio::test(start_paused = true)]
async fn what_tells_of_a_copy_is_the_user_s_choice_and_words_where_no_beep_is_heard() {
    for (after_copying, sounds, says, beeps) in [
        (AfterCopying::Nothing, true, false, 0),
        (AfterCopying::Beep, true, false, 1),
        (AfterCopying::Speak, true, true, 0),
        (AfterCopying::Both, true, true, 1),
        (AfterCopying::Beep, false, true, 0),
        (AfterCopying::Nothing, false, false, 0),
    ] {
        let h = start(SaidSettings { after_copying, ..Default::default() }, sounds);
        h.focus(0..2).await;
        let last = h.command("said.copy").await;
        assert_eq!(last == "Copied", says, "{after_copying:?}: {last}");
        assert_eq!(h.beeps().len(), beeps, "{after_copying:?}");
        // The word is none of what was said: it is not copied next.
        h.command("said.copy").await;
        assert_eq!(h.copied().as_deref(), Some("Two, button"));
    }
}

#[tokio::test(start_paused = true)]
async fn blanks_are_left_out_of_what_is_copied_where_the_user_wants_that() {
    for (trim_start, trim_end, copied) in
        [(false, false, "  Two words\n "), (true, false, "Two words\n "), (false, true, "  Two words"), (true, true, "Two words")]
    {
        let h = start(SaidSettings { trim_start, trim_end, ..Default::default() }, true);
        h.focus(0..1).await;
        h.news.send(HostNews::Message("  Two words\n ".into())).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        h.command("said.copy").await;
        assert_eq!(h.copied().as_deref(), Some(copied));
    }
}

#[tokio::test(start_paused = true)]
async fn what_is_said_while_it_is_recorded_is_copied_together() {
    let h = start(SaidSettings::default(), true);
    h.focus(0..1).await;
    assert_eq!(h.command("said.stop-recording").await, "Not currently recording speech");
    assert_eq!(h.command("said.start-recording").await, "Started recording speech");
    assert_eq!(h.command("said.start-recording").await, "Already recording speech");
    h.focus(1..4).await;
    // What the keys say again is said for the user, and is in no recording.
    h.command("said.before").await;
    *h.writable.lock().unwrap() = false;
    assert_eq!(h.command("said.stop-recording").await, "The clipboard is not available");
    *h.writable.lock().unwrap() = true;
    assert_eq!(h.command("said.stop-recording").await, "Recorded speech copied to clipboard");
    assert_eq!(h.copied().as_deref(), Some("Two, button\nThree, button\nFour, button"));
    assert_eq!(h.command("said.stop-recording").await, "Not currently recording speech");
    h.command("said.start-recording").await;
    assert_eq!(h.command("said.stop-recording").await, "No text to copy");
    assert_eq!(h.copied(), None);
}

#[tokio::test(start_paused = true)]
async fn all_of_it_is_shown_in_a_window_the_newest_first() {
    let h = start(SaidSettings::default(), true);
    assert_eq!(h.command("said.list").await, "Nothing to repeat");
    h.focus(0..3).await;
    h.command("said.list").await;
    assert_eq!(*h.opened.lock().unwrap(), ["message"]);
    let window = h.window().await;
    assert_eq!(window.title, "What Auri said");
    assert_eq!(window.text, "Three, button\nTwo, button\nOptions, window. One, button");
    // More than fits: the oldest are left out, and the last line says so.
    let long = "x".repeat(auri_protocol::MAX_MESSAGE / 3);
    for i in 0..4 {
        h.provider.update(&node(10), |s| s.name = format!("{i}{long}"));
        h.focus(0..2).await;
    }
    h.command("said.list").await;
    let text = h.window().await.text;
    assert!(text.starts_with("Two, button\n3xxx"), "{}", &text[..40]);
    assert!(text.ends_with("\nOlder announcements do not fit here"), "{}", &text[text.len() - 60..]);
    assert!(text.chars().count() <= auri_protocol::MAX_MESSAGE);
}

#[tokio::test(start_paused = true)]
async fn only_as_many_are_kept_as_the_user_wants() {
    let h = start(SaidSettings { kept: 2, ..Default::default() }, true);
    h.focus(0..4).await;
    assert_eq!(h.command("said.before").await, "Three, button");
    assert_eq!(h.command("said.before").await, "Three, button");
    assert_eq!(h.beeps().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_keys_are_the_applications_on_a_lock_screen_and_the_login_screen() {
    let on = |h: &Harness| *h.layers.lock().unwrap() & layers::SAID != 0;
    let h = start(SaidSettings::default(), true);
    h.focus(0..2).await;
    assert!(on(&h));
    h.news.send(HostNews::Locked(true)).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!on(&h));
    let before = h.said().len();
    h.command("said.before").await;
    h.command("said.copy").await;
    assert_eq!((h.said().len(), h.copied()), (before, None));
    let h = start_as(CoreConfig::default(), true, true);
    h.focus(0..2).await;
    assert!(!on(&h));
    assert_eq!(h.command("said.copy").await, "Action unavailable in secure context");
    assert_eq!(h.copied(), None);
}
