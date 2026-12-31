//! Braille in a Remote Access session, as the state owner shares it:
//! controlled, what it writes goes to the controlling computer, sized to
//! its display, and that display's keys run here; controlling, the display
//! here shows the other computer's cells and its keys go there.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_braille::brlapi::Display;
use auri_braille::{DisplayKeys, DisplayNews, Key, Out};
use auri_core::{Core, CoreConfig, EventQueue, RemoteOutput, RemoteRequest, SharedLog, UserInput};
use auri_remote::BrailleGesture;
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const PLAY: u32 = 12;
const SAVE: u32 = 13;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    log: SharedLog,
    news: mpsc::UnboundedSender<DisplayNews>,
    out: mpsc::UnboundedReceiver<Out>,
    remote: mpsc::Sender<RemoteOutput>,
    requests: mpsc::UnboundedReceiver<RemoteRequest>,
    input: mpsc::UnboundedSender<UserInput>,
}

fn start() -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Settings", &[]);
    p.add(node(PLAY), Some(&w), Role::CheckBox, "Play sound when a long message arrives", &[State::Focusable, State::Checked]);
    p.add(node(SAVE), Some(&w), Role::Button, "Save", &[State::Focusable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (out_tx, out) = mpsc::unbounded_channel();
    let (news, news_rx) = mpsc::unbounded_channel();
    let (requests_tx, requests) = mpsc::unbounded_channel();
    let (remote, remote_rx) = mpsc::channel(auri_core::REMOTE_OUTPUTS);
    let (input, input_rx) = mpsc::unbounded_channel();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..CoreConfig::default() })
        .with_braille(out_tx, news_rx)
        .with_display_keys(DisplayKeys::default())
        .with_remote(requests_tx, remote_rx)
        .with_input(input_rx);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, log, news, out, remote, requests, input }
}

impl Harness {
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }
    async fn remote(&self, output: RemoteOutput) {
        self.remote.send(output).await.unwrap();
        self.settle().await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        self.settle().await;
    }
    async fn key(&self, key: Key) {
        self.news.send(DisplayNews::Key(key)).unwrap();
        self.settle().await;
    }
    fn frames(&mut self) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        while let Ok(out) = self.out.try_recv() {
            if let Out::Show(f) = out {
                frames.push(f.cells);
            }
        }
        frames
    }
    fn requests(&mut self) -> Vec<RemoteRequest> {
        std::iter::from_fn(|| self.requests.try_recv().ok()).collect()
    }
    /// The cells sent to the controlling computer, in order.
    fn sent(&mut self) -> Vec<Vec<u8>> {
        self.requests()
            .into_iter()
            .filter_map(|r| match r {
                RemoteRequest::Braille(cells) => Some(cells),
                _ => None,
            })
            .collect()
    }
    fn shown(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("brl  \"")).map(|l| l.rsplit_once("\" ").map_or(l, |(text, _)| text).to_string()).collect()
    }
}

#[tokio::test(start_paused = true)]
async fn controlled_without_a_display_it_writes_for_the_leader_s_and_runs_its_keys() {
    let mut h = start();
    h.focus(PLAY).await;
    assert!(h.sent().is_empty(), "nothing goes while no leader has a display");
    h.remote(RemoteOutput::BrailleSize(Some(20))).await;
    let sent = h.sent();
    let first = sent.last().expect("the window goes to the leader").clone();
    assert_eq!(first.len(), 20);
    assert!(h.frames().is_empty(), "no display here");
    // The leader pans: the next window goes.
    let pan = BrailleGesture::key("brltty", "fwinrt", Some("braille.scroll-forward"), None);
    h.remote(RemoteOutput::BrailleInput(pan)).await;
    let next = h.sent();
    assert!(next.last().is_some_and(|cells| *cells != first), "{next:?}");
    assert_eq!(h.shown().len(), 2, "{:?}", h.shown());
    // The leader goes: nothing is written any more, also of what comes to the focus.
    h.remote(RemoteOutput::BrailleSize(None)).await;
    h.focus(SAVE).await;
    assert!(h.sent().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_display_that_goes_away_with_its_computer_scrolls_no_more() {
    let h = start();
    let field = h.provider.add(node(30), Some(&node(2)), Role::Entry, "Notes", &[State::Focusable, State::Editable, State::MultiLine]);
    h.provider.set_text(&field, "One.\nTwo.\nThree.\nFour.", 0);
    h.focus(30).await;
    h.remote(RemoteOutput::BrailleSize(Some(20))).await;
    h.command("braille.auto-scroll").await;
    h.remote(RemoteOutput::BrailleSize(None)).await;
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert_eq!(h.provider.caret(&field), Some(0));
}

#[tokio::test(start_paused = true)]
async fn controlling_its_display_shows_the_other_computer_and_its_keys_go_there() {
    let mut h = start();
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(PLAY).await;
    let told = h.requests();
    assert!(told.contains(&RemoteRequest::Display { name: "brltty".into(), cells: 40 }), "{told:?}");
    let own = h.frames().last().cloned().expect("the focus is shown");
    h.remote(RemoteOutput::ReceivingBraille(true)).await;
    h.remote(RemoteOutput::Braille(vec![1, 2, 3])).await;
    let mut theirs = vec![1, 2, 3];
    theirs.resize(40, 0);
    assert_eq!(h.frames().last(), Some(&theirs));
    // Its keys and its dots go there.
    h.key(Key::PanForward).await;
    h.key(Key::Route(5)).await;
    h.key(Key::Dots { dots: 0x01, space: false, held: Default::default() }).await;
    let keys: Vec<BrailleGesture> = h
        .requests()
        .into_iter()
        .filter_map(|r| match r {
            RemoteRequest::BrailleKey(g) => Some(g),
            _ => None,
        })
        .collect();
    assert_eq!(keys.len(), 3, "{keys:?}");
    assert_eq!((keys[0].id.as_deref(), keys[0].command()), (Some("fwinrt"), Some("braille.scroll-forward")));
    assert_eq!((keys[1].routing, keys[1].command()), (Some(5), Some("braille.route-to")));
    assert_eq!((keys[2].dots, keys[2].command()), (0x01, Some(auri_remote::braille::DOTS_SCRIPT)));
    assert!(h.frames().is_empty(), "nothing of its own is written meanwhile");
    // Control comes home: its own window again.
    h.remote(RemoteOutput::ReceivingBraille(false)).await;
    assert_eq!(h.frames().last(), Some(&own));
}

#[tokio::test(start_paused = true)]
async fn controlling_the_braille_keyboard_types_there_with_the_application_here_asleep() {
    let mut h = start();
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(PLAY).await;
    h.command("app.sleep").await;
    h.remote(RemoteOutput::ReceivingBraille(true)).await;
    h.requests();
    // The other computer has the keys, as NVDA hands every gesture to Remote Access before its sleep mode.
    h.key(Key::Dots { dots: 0x01, space: false, held: Default::default() }).await;
    let keys = h.requests().into_iter().filter(|r| matches!(r, RemoteRequest::BrailleKey(_))).count();
    assert_eq!(keys, 1);
}

#[tokio::test(start_paused = true)]
async fn a_controlling_computer_with_a_display_of_the_same_size_gets_what_is_shown_at_once() {
    let mut h = start();
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(PLAY).await;
    assert!(h.sent().is_empty());
    // The same size as the display here: nothing to lay out again, and still the window goes.
    h.remote(RemoteOutput::BrailleSize(Some(40))).await;
    assert_eq!(h.sent().last().map(Vec::len), Some(40));
}

#[tokio::test(start_paused = true)]
async fn controlling_a_key_typed_with_modifiers_held_is_pressed_there() {
    // BrlAPI's codes: a command of the block of dots typed, with Control held; Backspace with Control.
    const CONTROL: u64 = 0x04 << 32;
    const DOT_1: u64 = 0x2000_0000 | (0x22 << 16) | 0x01;
    let mut h = start();
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(PLAY).await;
    h.remote(RemoteOutput::ReceivingBraille(true)).await;
    h.requests();
    h.key(auri_braille::keys::decode(DOT_1 | CONTROL).expect("dot 1 with Control")).await;
    h.key(auri_braille::keys::decode(0xFF08 | CONTROL).expect("Backspace with Control")).await;
    let pressed: Vec<_> = h
        .requests()
        .into_iter()
        .filter_map(|r| match r {
            RemoteRequest::BrailleKey(g) => g.emulated_key(),
            _ => None,
        })
        .collect();
    assert_eq!(pressed, [("a".to_string(), vec!["control"]), ("backspace".to_string(), vec!["control"])]);
}

#[tokio::test(start_paused = true)]
async fn controlling_no_more_of_the_other_computer_s_speech_is_spelled_than_so_much() {
    let h = start();
    h.focus(PLAY).await;
    let part = auri_remote::speech::Part { text: "!".repeat(5000), language: None, spell: true };
    h.remote(RemoteOutput::Speak { parts: vec![part], interrupt: false }).await;
    let log = h.log.lock().unwrap();
    let said = log.entries().filter_map(|e| match &e.kind {
        auri_core::EntryKind::Say(text) => Some(text.clone()),
        _ => None,
    });
    let spelled = said.last().expect("the other computer's speech was said");
    assert_eq!(spelled.split("  ").count(), auri_remote::speech::MAX_SPELLED);
}
