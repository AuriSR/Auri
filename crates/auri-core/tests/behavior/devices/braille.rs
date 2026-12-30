//! Braille as the state owner shows it, on a display of 40 cells that is
//! only channels: what NVDA shows of the focus, the caret's line, the
//! messages, and what the display's keys do.
use auri_ax::{AxEvent, EventKind, Protection, Role, State};
use auri_braille::brlapi::Display;
use auri_braille::{DisplayKeys, DisplayNews, Key, Out};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const WINDOW: u32 = 2;
const PLAY: u32 = 12;
const BANNER: u32 = 13;
const NOTES: u32 = 20;
const PASSWORD: u32 = 21;
const NOTES_TEXT: &str = "First line of the notes, which is long enough to pan.\nSecond line.\nThird.";

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    news: mpsc::UnboundedSender<DisplayNews>,
    out: mpsc::UnboundedReceiver<Out>,
}

fn start(cfg: CoreConfig) -> Harness {
    start_with(cfg, DisplayKeys::default())
}

/// With the display's keys bound by `keys`.
fn start_with(cfg: CoreConfig, keys: DisplayKeys) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(WINDOW), Some(&app), Role::Window, "Settings", &[]);
    let g = p.add(node(3), Some(&w), Role::Grouping, "Notifications", &[]);
    p.add(node(PLAY), Some(&g), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    p.add(node(BANNER), Some(&g), Role::CheckBox, "Show banner", &[State::Focusable]);
    p.set_rect(&w, 0, 0, 600, 300);
    let notes = p.add(node(NOTES), Some(&w), Role::Entry, "Notes", &[State::Focusable, State::Editable, State::MultiLine]);
    p.update(&notes, |s| s.protection = Protection::Possible);
    p.set_text(&notes, NOTES_TEXT, 0);
    // Laid out on the screen, for the Auri Cursor.
    p.set_rect(&notes, 10, 140, 560, 80);
    p.lay_out_text(&notes, 20, 8);
    p.add(node(PASSWORD), Some(&w), Role::PasswordEntry, "Password", &[State::Focusable, State::Editable]);
    p.update(&node(PASSWORD), |s| s.protection = Protection::Protected);
    p.set_text(&node(PASSWORD), "hunter2", 7);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (out_tx, out) = mpsc::unbounded_channel();
    let (news, news_rx) = mpsc::unbounded_channel();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..cfg })
        .with_input(input_rx)
        .with_braille(out_tx, news_rx)
        .with_display_keys(keys)
        .with_input_help(|_| true);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, news, out }
}

fn connected() -> Harness {
    let h = start(CoreConfig::default());
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h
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
    async fn key(&self, key: Key) {
        self.news.send(DisplayNews::Key(key)).unwrap();
        self.settle().await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        self.settle().await;
    }
    /// The application moved the caret of `n` to `to`.
    async fn caret(&self, n: u32, to: i32) {
        let text = self.provider.text(&node(n)).unwrap_or_default();
        self.provider.set_text(&node(n), &text, to);
        self.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(n), offset: to }));
        self.settle().await;
    }
    /// The text of each window written to the display, in order.
    fn shown(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("brl  \"")).map(|l| l.rsplit_once("\" ").map_or(l, |(text, _)| text).to_string()).collect()
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.shown().last().cloned().unwrap_or_default()
    }
    /// The frames written, the dots of the cursor added (when it is up).
    fn frames(&mut self) -> Vec<auri_braille::Frame> {
        let mut frames = Vec::new();
        while let Ok(out) = self.out.try_recv() {
            if let Out::Show(f) = out {
                frames.push(f);
            }
        }
        frames
    }
}

#[tokio::test(start_paused = true)]
async fn without_a_display_nothing_is_shown() {
    let mut h = start(CoreConfig::default());
    h.focus(PLAY).await;
    assert!(h.shown().is_empty());
    assert!(h.frames().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_focus_is_shown_after_its_containers_and_a_new_container_is_held_at_the_left() {
    let mut h = connected();
    h.focus(PLAY).await;
    // The containers fill what the object leaves, from a word's start: here not all of them fit.
    assert_eq!(h.last(), "Notifications grp Play sound ⣏⣿⣹ chk");
    // Back: from the start, as far as the display goes (NVDA's window overlaps the one after).
    h.key(Key::PanBack).await;
    assert_eq!(h.last(), "Settings wnd Notifications grp Play");
    let frame = h.frames().pop().expect("a frame");
    assert_eq!(frame.cells.len(), 40);
    // In the same containers: the object is at the left of the display.
    h.focus(BANNER).await;
    assert_eq!(h.last(), "Show banner ⣏⣀⣹ chk");
    // Back with the containers before it.
    h.key(Key::PanBack).await;
    assert_eq!(h.last(), "Settings wnd Notifications grp Show");
}

#[tokio::test(start_paused = true)]
async fn the_caret_line_is_shown_and_the_display_keys_move_the_caret() {
    let mut h = connected();
    h.focus(NOTES).await;
    // A multi-line field: its line at the left of the display, the cursor on its first cell.
    assert_eq!(h.last(), "First line of the notes, which is long");
    // Panning goes on in the line, and at its end to the next line.
    h.key(Key::PanForward).await;
    assert_eq!(h.last(), "enough to pan.");
    h.key(Key::PanForward).await;
    let second = NOTES_TEXT.find("Second").unwrap() as i32;
    assert_eq!(h.provider.caret(&node(NOTES)), Some(second));
    h.caret(NOTES, second).await;
    assert_eq!(h.last(), "Second line.");
    // A routing key puts the caret on its cell.
    h.key(Key::Route(7)).await;
    assert_eq!(h.provider.caret(&node(NOTES)), Some(second + 7));
    // The cell after the line: the caret at its end, and the cursor shown there.
    h.key(Key::Route("Second line.".len() as u16)).await;
    let end = second + "Second line.".len() as i32;
    assert_eq!(h.provider.caret(&node(NOTES)), Some(end));
    h.caret(NOTES, end).await;
    h.frames();
    h.caret(NOTES, end - 1).await;
    h.caret(NOTES, end).await;
    // On the blank cell right after the line's last.
    let frame = h.frames().pop().unwrap();
    let at = frame.cursor.map(|(at, _)| at).unwrap();
    assert!(frame.cells[at] == 0 && frame.cells[at - 1] != 0 && frame.cells[at + 1..].iter().all(|c| *c == 0), "{frame:?}");
    // Back at the start of a line: the end of the line before.
    h.caret(NOTES, second).await;
    h.key(Key::PanBack).await;
    assert_eq!(h.provider.caret(&node(NOTES)), Some(second - 1));
    // Line up: the start of the line before.
    h.caret(NOTES, second).await;
    h.key(Key::LineUp).await;
    assert_eq!(h.provider.caret(&node(NOTES)), Some(0));
}

#[tokio::test(start_paused = true)]
async fn a_protected_field_shows_no_text() {
    let h = connected();
    h.focus(PASSWORD).await;
    let shown = h.last();
    assert!(!shown.contains("hunter2"), "{shown}");
    assert_eq!(shown, "Settings wnd Password pwdedt");
}

#[tokio::test(start_paused = true)]
async fn a_routing_key_over_the_object_activates_it() {
    let h = connected();
    h.focus(PLAY).await;
    h.focus(BANNER).await;
    h.key(Key::Route(2)).await;
    assert_eq!(h.provider.activated(), vec![node(BANNER)]);
}

#[tokio::test(start_paused = true)]
async fn a_message_is_shown_for_its_time_and_a_routing_key_dismisses_it() {
    let h = connected();
    h.focus(PLAY).await;
    h.command("braille.tether").await;
    assert_eq!(h.last(), "Braille tethered to focus");
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(h.last(), "Notifications grp Play sound ⣏⣿⣹ chk");
    h.command("braille.tether").await;
    assert_eq!(h.last(), "Braille tethered to review");
    h.key(Key::Route(0)).await;
    assert!(h.provider.activated().is_empty(), "the key only dismisses the message");
    assert_ne!(h.last(), "Braille tethered to review");
}

#[tokio::test(start_paused = true)]
async fn messages_can_be_kept_off_the_display() {
    let mut cfg = CoreConfig::default();
    cfg.braille.messages = auri_control::BrailleMessages::Off;
    let h = start(cfg);
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(PLAY).await;
    h.command("braille.tether").await;
    assert_eq!(h.last(), "Notifications grp Play sound ⣏⣿⣹ chk");
}

#[tokio::test(start_paused = true)]
async fn a_lost_display_is_written_to_no_more_and_a_new_one_gets_everything_again() {
    let mut h = connected();
    h.focus(PLAY).await;
    h.frames();
    h.news.send(DisplayNews::Lost).unwrap();
    h.focus(BANNER).await;
    assert!(h.frames().is_empty());
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 20, rows: 1 })).unwrap();
    h.settle().await;
    let frames = h.frames();
    assert_eq!(frames.last().map(|f| f.cells.len()), Some(20));
}

#[tokio::test(start_paused = true)]
async fn a_display_connected_after_the_focus_came_shows_the_focus_with_its_containers() {
    let h = start(CoreConfig::default());
    h.focus(PLAY).await;
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.settle().await;
    assert_eq!(h.last(), "Notifications grp Play sound ⣏⣿⣹ chk");
}

#[tokio::test(start_paused = true)]
async fn tethered_automatically_the_display_follows_the_auri_cursor_until_the_focus_moves() {
    let h = connected();
    h.focus(NOTES).await;
    h.command("review.next-line").await;
    let reviewed = h.last();
    assert!(reviewed.contains("Second line."), "{reviewed}");
    // The display's keys move the Auri Cursor now, not the caret.
    h.key(Key::LineDown).await;
    assert!(h.last().contains("Third."), "{}", h.last());
    assert_eq!(h.provider.caret(&node(NOTES)), Some(0));
    // A toggle moves nothing: the display stays with the Auri Cursor.
    h.command("review.follow-caret").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(h.last().contains("Third."), "{}", h.last());
    // The caret moving brings it back to the focus.
    h.caret(NOTES, 1).await;
    assert_eq!(h.last(), "First line of the notes, which is long");
    // Tethered to the focus, review commands leave the display alone.
    h.command("braille.tether").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    h.command("review.next-line").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.last(), "First line of the notes, which is long");
}

#[tokio::test(start_paused = true)]
async fn the_display_s_keys_run_what_they_are_bound_to_say_themselves_in_input_help_and_can_be_waited_for() {
    let keys = DisplayKeys::default();
    let h = start_with(CoreConfig::default(), keys.clone());
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(NOTES).await;
    assert_eq!(h.last(), "First line of the notes, which is long");
    // The user gave the line key another command, and BRLTTY's home key one.
    keys.set([("lndn".to_string(), "read.focus".to_string()), ("home".to_string(), "braille.next-line".to_string())]);
    h.key(Key::LineDown).await;
    assert_eq!(h.provider.caret(&node(NOTES)), Some(0), "the line key moves nothing now");
    h.key(Key::Command("home")).await;
    assert_eq!(h.provider.caret(&node(NOTES)), Some(54));
    // As the application reports the caret moved: the display is on the second line, where a
    // command that ran would move it (the next line 67, the line before 0, back within the line 53).
    h.caret(NOTES, 54).await;
    let shown = h.last();
    // A key bound to nothing does nothing.
    h.key(Key::PanBack).await;
    assert_eq!((h.last(), h.provider.caret(&node(NOTES))), (shown, Some(54)));
    // Waited for by the window of input gestures: it is that key, and runs nothing.
    let waited = keys.wait();
    h.key(Key::Command("home")).await;
    assert_eq!(waited.try_recv(), Ok("home"));
    assert_eq!(h.provider.caret(&node(NOTES)), Some(54));
    keys.stop_waiting();
    // In input help: the key's name and what it does, and nothing done.
    keys.set(auri_braille::keys::BUILT_IN.iter().map(|(k, c)| (k.to_string(), c.to_string())));
    h.command("help.input").await;
    let before = h.said().len();
    h.key(Key::LineUp).await;
    assert_eq!(h.said()[before..], ["lnup. Moves the braille display to the previous line"]);
    assert_eq!(h.provider.caret(&node(NOTES)), Some(54));
}

#[tokio::test(start_paused = true)]
async fn a_display_of_two_rows_shows_the_line_on_both_each_broken_at_a_space() {
    let mut h = start(CoreConfig::default());
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 20, rows: 2 })).unwrap();
    h.focus(NOTES).await;
    // Twenty cells and twenty more: the line goes on from the first row on the second
    // ("First line of the " with its capital sign, then "notes, which is long").
    assert_eq!(h.last(), "First line of the notes, which is long");
    let frame = h.frames().pop().expect("a frame");
    assert_eq!(frame.cells.len(), 40);
    // The routing key over the n of "notes", at the start of the second row, puts the caret there.
    h.key(Key::Route(20)).await;
    assert_eq!(h.provider.caret(&node(NOTES)), Some(18));
}

#[tokio::test(start_paused = true)]
async fn a_display_key_given_auri_s_quit_stops_auri() {
    let keys = DisplayKeys::default();
    let h = start_with(CoreConfig::default(), keys.clone());
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(NOTES).await;
    keys.set([("home".to_string(), "auri.quit".to_string())]);
    h.key(Key::Command("home")).await;
    // Auri is gone: nothing takes what the display says any more.
    assert!(h.news.send(DisplayNews::Lost).is_err());
}

/// A screen whose text is two lines, for content recognition.
struct TwoLines;

impl auri_core::Recognizer for TwoLines {
    fn recognize(
        &self,
        area: auri_core::ScreenArea,
        _: &str,
    ) -> futures_util::future::BoxFuture<'static, Result<auri_core::Recognition, auri_core::RecognitionError>> {
        let word = |text: &str, x: i32, y: i32| auri_core::RecognizedWord { text: text.into(), rect: auri_ax::Rect::new(x, y, 40, 20) };
        let lines = vec![vec![word("Save", 0, 0), word("file", 50, 0)], vec![word("Cancel", 0, 30)]];
        Box::pin(async move { Ok(auri_core::Recognition { lines, area }) })
    }
    fn languages(&self) -> futures_util::future::BoxFuture<'static, Vec<String>> {
        Box::pin(async { Vec::new() })
    }
    fn click(&self, _: auri_core::ScreenArea, _: i32, _: i32) -> futures_util::future::BoxFuture<'static, bool> {
        Box::pin(async { false })
    }
}

#[tokio::test(start_paused = true)]
async fn a_recognition_result_is_shown_by_line_and_its_keys_move_its_caret() {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(WINDOW), Some(&app), Role::Window, "Settings", &[]);
    p.add(node(PLAY), Some(&w), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    p.set_rect(&node(PLAY), 10, 20, 120, 24);
    p.set_screen_offset(0, 0);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (out_tx, out) = mpsc::unbounded_channel();
    let (news, news_rx) = mpsc::unbounded_channel();
    let cfg = CoreConfig { announce_lifecycle: false, ..CoreConfig::default() };
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg)
        .with_input(input_rx)
        .with_braille(out_tx, news_rx)
        .with_recognizer(Arc::new(TwoLines));
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    let h = Harness { provider: p, queue, input, log, news, out };
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(PLAY).await;
    h.command("ocr.recognize").await;
    assert_eq!(h.last(), "Save file");
    // The display's keys go through the lines of the result.
    h.key(Key::LineDown).await;
    assert_eq!(h.last(), "Cancel");
    h.key(Key::LineUp).await;
    assert_eq!(h.last(), "Save file");
    // A routing key puts its caret there: the next word is read from it.
    h.key(Key::Route(6)).await;
    h.command("result.next-character").await;
    assert_eq!(h.said().last().map(String::as_str), Some("l"));
}

#[tokio::test(start_paused = true)]
async fn a_display_s_key_pressed_again_soon_is_pressed_twice_as_nvda_counts_it() {
    let keys = DisplayKeys::default();
    keys.set(auri_braille::keys::BUILT_IN.iter().map(|(k, c)| (k.to_string(), c.to_string())));
    let h = start_with(CoreConfig::default(), keys);
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(NOTES).await;
    let before = h.said().len();
    // The Auri Cursor's line, then (pressed again at once) spelled; after another key, said again.
    h.key(Key::SayLine).await;
    h.key(Key::SayLine).await;
    h.key(Key::LineUp).await;
    h.key(Key::SayLine).await;
    let said = h.said()[before..].to_vec();
    assert_eq!(said.len(), 3, "{said:?}");
    assert_ne!(said[1], said[0], "spelled the second time: {said:?}");
    assert_eq!(said[2], said[0]);
}

#[tokio::test(start_paused = true)]
async fn a_keyboard_command_between_two_presses_of_a_display_s_key_counts_them_apart() {
    let keys = DisplayKeys::default();
    keys.set(auri_braille::keys::BUILT_IN.iter().map(|(k, c)| (k.to_string(), c.to_string())));
    let h = start_with(CoreConfig { multiple_press_timeout: Duration::from_secs(5), ..CoreConfig::default() }, keys);
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(NOTES).await;
    let before = h.said().len();
    // NVDA counts the presses of every script together: another one in between, from the keyboard, starts anew.
    h.key(Key::SayLine).await;
    h.command("read.line").await;
    h.key(Key::SayLine).await;
    let said = h.said()[before..].to_vec();
    assert_eq!(said.first(), said.last(), "said again, not spelled: {said:?}");
}

#[tokio::test(start_paused = true)]
async fn in_input_help_the_display_still_pans_as_nvda_s_does() {
    let keys = DisplayKeys::default();
    keys.set(auri_braille::keys::BUILT_IN.iter().map(|(k, c)| (k.to_string(), c.to_string())));
    let h = start_with(CoreConfig::default(), keys);
    h.news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    h.focus(NOTES).await;
    h.command("help.input").await;
    let shown = h.last();
    h.key(Key::PanForward).await;
    assert_ne!(h.last(), shown, "panned");
    assert!(!h.said().iter().any(|s| s.contains("Scrolls")), "{:?}", h.said());
}
