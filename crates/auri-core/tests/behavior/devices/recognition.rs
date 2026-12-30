//! NVDA's content recognition, as the state owner works it: the navigator
//! object recognized where it is on the screen, its result read by line,
//! word and character, a word clicked, the result left by Escape or by the
//! focus moving, refreshed by hand and by itself, and the language cycled.
use auri_ax::{AxEvent, EventKind, PointerAction, Rect, Role, State};
use auri_control::{OcrSettings, SettingValue};
use auri_core::{Core, CoreConfig, EventQueue, Recognition, RecognitionError, RecognizedLine, RecognizedWord, Recognizer, ScreenArea, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use futures_util::future::BoxFuture;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const PLAY: u32 = 12;
const BANNER: u32 = 13;
const PICTURE: u32 = 14;

/// A screen whose text is what the test says, and what it was asked.
struct Screen {
    text: Mutex<Result<Vec<RecognizedLine>, RecognitionError>>,
    /// All of the screen is recognized: nothing tells where the window is.
    whole: Mutex<Option<ScreenArea>>,
    asked: Mutex<Vec<(ScreenArea, String)>>,
    clicked: Mutex<Vec<(ScreenArea, i32, i32)>>,
}

struct Fake(Arc<Screen>);

impl Recognizer for Fake {
    fn recognize(&self, area: ScreenArea, language: &str) -> BoxFuture<'static, Result<Recognition, RecognitionError>> {
        self.0.asked.lock().unwrap().push((area, language.to_string()));
        let area = self.0.whole.lock().unwrap().unwrap_or(area);
        let found = self.0.text.lock().unwrap().clone().map(|lines| Recognition { lines, area });
        Box::pin(async move { found })
    }
    fn languages(&self) -> BoxFuture<'static, Vec<String>> {
        Box::pin(async { vec!["deu".to_string(), "eng".to_string(), "tur".to_string()] })
    }
    fn click(&self, area: ScreenArea, x: i32, y: i32) -> BoxFuture<'static, bool> {
        self.0.clicked.lock().unwrap().push((area, x, y));
        Box::pin(async { true })
    }
}

/// Lines of words, each word 40 pixels wide and 20 high, 10 apart, the lines 30 apart, from (100, 200).
fn lines(text: &[&str]) -> Vec<RecognizedLine> {
    text.iter()
        .enumerate()
        .map(|(row, line)| {
            line.split(' ')
                .enumerate()
                .map(|(column, word)| RecognizedWord { text: word.into(), rect: Rect::new(100 + 50 * column as i32, 200 + 30 * row as i32, 40, 20) })
                .collect()
        })
        .collect()
}

struct Harness {
    screen: Arc<Screen>,
    recording: auri_speech::recording::Recording,
    layers: Arc<Mutex<Vec<u32>>>,
    queue: Arc<EventQueue>,
    provider: MockProvider,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    kept: Arc<Mutex<Vec<(&'static str, SettingValue)>>>,
    _stop: oneshot::Sender<()>,
    heard: Mutex<u64>,
}

fn start(ocr: OcrSettings) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Options", &[]);
    p.add(node(PLAY), Some(&w), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    p.add(node(BANNER), Some(&w), Role::CheckBox, "Show banner", &[State::Focusable]);
    p.add(node(PICTURE), Some(&w), Role::Image, "Chart", &[]);
    p.set_rect(&node(2), 0, 0, 400, 300);
    p.set_rect(&node(PLAY), 10, 20, 120, 24);
    p.set_rect(&node(BANNER), 10, 50, 130, 24);
    p.set_screen_offset(90, 180);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let screen = Arc::new(Screen {
        text: Mutex::new(Ok(lines(&["Save file", "Cancel"]))),
        whole: Mutex::default(),
        asked: Mutex::default(),
        clicked: Mutex::default(),
    });
    let kept = Arc::new(Mutex::new(Vec::new()));
    let keep = kept.clone();
    let layers = Arc::new(Mutex::new(Vec::new()));
    let switched = layers.clone();
    let cfg = CoreConfig { announce_lifecycle: false, ocr, ..Default::default() };
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg)
        .with_input(input_rx)
        .with_saving(move |key, value| keep.lock().unwrap().push((key, value)))
        .with_layers(move |wanted| switched.lock().unwrap().push(wanted))
        .with_recognizer(Arc::new(Fake(screen.clone())));
    let log = core.log();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::spawn(core.run(async move {
        let _ = stopped.await;
    }));
    Harness { screen, recording, layers, queue, provider: p, input, log, kept, _stop: stop, heard: Mutex::new(0) }
}

impl Harness {
    async fn focus(&self, id: u32) {
        self.provider.set_focus(&node(id));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(id))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    /// What was said since the last look.
    fn heard(&self) -> Vec<String> {
        let log = self.log.lock().unwrap();
        let mut seen = self.heard.lock().unwrap();
        let said = log
            .entries()
            .filter(|e| e.seq > *seen)
            .filter_map(|e| match &e.kind {
                auri_core::EntryKind::Say(t) => Some(t.clone()),
                _ => None,
            })
            .collect();
        *seen = log.last_seq();
        said
    }
    fn asked(&self) -> Vec<(ScreenArea, String)> {
        std::mem::take(&mut *self.screen.asked.lock().unwrap())
    }
    /// The result of the focus, read.
    async fn recognized(&self) {
        self.focus(PLAY).await;
        self.heard();
        self.command("ocr.recognize").await;
    }
}

#[tokio::test(start_paused = true)]
async fn the_navigator_object_is_recognized_where_it_is_and_its_result_has_the_focus() {
    let h = start(OcrSettings::default());
    h.recognized().await;
    assert_eq!(h.asked(), [(ScreenArea::Screen(Rect::new(100, 200, 120, 24)), "eng".to_string())]);
    assert_eq!(h.heard(), ["Recognizing", "Result, document, Save file"]);
    // Already in it: NVDA says so, and recognizes nothing.
    h.command("ocr.recognize").await;
    assert_eq!(h.heard(), ["Already in a content recognition result"]);
    assert!(h.asked().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_result_is_read_by_line_word_and_character() {
    let h = start(OcrSettings::default());
    h.recognized().await;
    h.heard();
    h.command("result.next-word").await;
    h.command("result.next-character").await;
    h.command("result.next-line").await;
    h.command("result.next-line").await;
    h.command("result.line-end").await;
    h.command("result.first-line").await;
    h.command("result.previous-character").await;
    assert_eq!(h.heard(), ["file", "i", "Cancel", "Cancel", "l", "Save file", "S"]);
    // NVDA+L reads the line; find has nothing to find in it.
    h.command("read.line").await;
    h.command("find.start").await;
    assert_eq!(h.heard(), ["Save file", "Not supported in this document"]);
}

#[tokio::test(start_paused = true)]
async fn a_word_is_clicked_in_its_middle_and_between_words_nothing_is() {
    let h = start(OcrSettings::default());
    h.recognized().await;
    h.command("result.next-word").await;
    h.command("result.activate").await;
    // The word at (150, 200), 40 by 20, on a window placed at (90, 180).
    let clicked: Vec<_> = h.provider.pointer_events().into_iter().filter(|e| e.3 == PointerAction::LeftClick).collect();
    assert_eq!(clicked, [(node(PLAY), 80, 30, PointerAction::LeftClick)]);
    h.command("result.previous-character").await;
    h.command("result.activate").await;
    assert_eq!(h.provider.pointer_events().into_iter().filter(|e| e.3 == PointerAction::LeftClick).count(), 1);
}

#[tokio::test(start_paused = true)]
async fn escape_leaves_the_result_and_says_the_focus_and_so_does_a_move_of_the_focus() {
    let h = start(OcrSettings::default());
    h.recognized().await;
    h.heard();
    h.command("result.exit").await;
    assert!(h.heard().iter().any(|s| s.contains("Play sound")), "the focus is said again");
    // Out of it, its keys are no more.
    h.command("result.next-line").await;
    assert!(h.heard().is_empty());
    h.command("ocr.recognize").await;
    h.heard();
    h.focus(BANNER).await;
    h.heard();
    h.command("read.line").await;
    assert!(!h.heard().contains(&"Save file".to_string()), "the focus moved: the result is left");
}

#[tokio::test(start_paused = true)]
async fn what_cannot_be_recognized_is_said() {
    let h = start(OcrSettings::default());
    // An object with no place on the screen.
    h.focus(PICTURE).await;
    h.heard();
    h.command("ocr.recognize").await;
    assert_eq!(h.heard(), ["Content is not visible"]);
    *h.screen.text.lock().unwrap() = Err(RecognitionError::NotInstalled);
    h.recognized().await;
    assert_eq!(h.heard(), ["Recognizing", "OCR not available: Tesseract is not installed"]);
    *h.screen.text.lock().unwrap() = Err(RecognitionError::NoLanguage);
    h.command("ocr.recognize").await;
    assert_eq!(h.heard(), ["Recognizing", "OCR not available: Tesseract has no data for the recognition language"]);
    *h.screen.text.lock().unwrap() = Err(RecognitionError::Failed);
    h.command("ocr.recognize").await;
    assert_eq!(h.heard(), ["Recognizing", "Recognition failed"]);
    // A desktop on which the Screen Curtain is in pictures of the screen too (NVDA's words for such a system).
    *h.screen.text.lock().unwrap() = Err(RecognitionError::Curtain);
    h.command("ocr.recognize").await;
    let behind = "Content recognition is unavailable while Screen Curtain is enabled on this system. Please disable Screen Curtain and try again.";
    assert_eq!(h.heard(), ["Recognizing", behind]);
}

#[tokio::test(start_paused = true)]
async fn the_result_is_refreshed_by_hand_and_with_the_setting_by_itself_new_lines_said() {
    let h = start(OcrSettings::default());
    h.recognized().await;
    h.asked();
    h.command("result.next-line").await;
    *h.screen.text.lock().unwrap() = Ok(lines(&["Save file", "Cancel it", "Done"]));
    h.command("browse.refresh").await;
    assert_eq!(h.asked().len(), 1);
    // Refreshed by hand, nothing is said, and the caret is where it was.
    h.heard();
    h.command("read.line").await;
    assert_eq!(h.heard(), ["Cancel it"]);
    // With the setting, every second and a half: the lines that are new are said.
    h.command("ocr.toggle-auto-refresh").await;
    assert_eq!(h.heard(), ["Automatic refresh enabled"]);
    assert_eq!(h.kept(), [("ocr.auto_refresh", SettingValue::Bool(true))]);
    *h.screen.text.lock().unwrap() = Ok(lines(&["Save file", "Cancel it", "Done", "Saved"]));
    tokio::time::sleep(Duration::from_millis(1600)).await;
    assert_eq!(h.heard(), ["Saved"]);
    h.command("browse.refresh").await;
    assert_eq!(h.heard(), ["The result of content recognition is already automatically updated"]);
}

#[tokio::test(start_paused = true)]
async fn the_languages_of_tesseract_are_cycled_and_kept() {
    let h = start(OcrSettings::default());
    h.focus(PLAY).await;
    h.heard();
    h.command("ocr.cycle-language").await;
    h.command("ocr.cycle-language").await;
    assert_eq!(h.heard(), ["Turkish", "German"]);
    assert_eq!(h.kept(), [("ocr.language", SettingValue::Text("tur".into())), ("ocr.language", SettingValue::Text("deu".into()))]);
    h.command("ocr.recognize").await;
    assert_eq!(h.asked()[0].1, "deu");
}

impl Harness {
    fn kept(&self) -> Vec<(&'static str, SettingValue)> {
        std::mem::take(&mut *self.kept.lock().unwrap())
    }
}

/// A result of `count` lines, "Line 1" to "Line N".
fn many(count: usize) -> Vec<RecognizedLine> {
    (1..=count).map(|n| vec![RecognizedWord { text: format!("Line{n}"), rect: Rect::new(100, 200 + 20 * n as i32, 40, 18) }]).collect()
}

#[tokio::test(start_paused = true)]
async fn say_all_reads_every_line_of_a_long_result_a_few_at_a_time() {
    let h = start(OcrSettings::default());
    *h.screen.text.lock().unwrap() = Ok(many(100));
    h.recognized().await;
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(20)).await;
    let spoken: Vec<String> = h.recording.texts().into_iter().filter(|t| t.starts_with("Line")).collect();
    // Lines without the end of a sentence are joined, ten at most, as NVDA's say all joins them.
    let lines: Vec<&str> = spoken.iter().flat_map(|t| t.split(' ')).collect();
    let all: Vec<String> = (1..=100).map(|n| format!("Line{n}")).collect();
    assert_eq!(lines, all, "every line is said: {spoken:?}");
    assert_eq!(spoken.len(), 10, "{spoken:?}");
    // The caret went with it.
    h.heard();
    h.command("read.line").await;
    assert_eq!(h.heard(), ["Line100"]);
}

#[tokio::test(start_paused = true)]
async fn what_say_all_queued_is_not_said_once_the_result_is_left() {
    let h = start(OcrSettings::default());
    *h.screen.text.lock().unwrap() = Ok(many(100));
    h.recognized().await;
    h.input.send(UserInput::Command { id: "read.say-all".into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(120)).await;
    h.focus(BANNER).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let spoken: Vec<String> = h.recording.texts().into_iter().filter(|t| t.starts_with("Line")).collect();
    assert!(spoken.len() < 6, "the queued lines went with the result: {spoken:?}");
}

#[tokio::test(start_paused = true)]
async fn the_keys_of_the_result_come_before_the_touch_cursors() {
    let h = start(OcrSettings::default());
    h.focus(PLAY).await;
    h.command("touch.start").await;
    // The keys that go back through what was said are always on.
    let on = || h.layers.lock().unwrap().last().map(|on| on & !auri_core::layers::SAID);
    assert_eq!(on(), Some(auri_core::layers::TOUCH));
    h.command("ocr.recognize").await;
    assert_eq!(on(), Some(auri_core::layers::RESULT));
    h.command("result.exit").await;
    assert_eq!(on(), Some(auri_core::layers::TOUCH));
}

#[tokio::test(start_paused = true)]
async fn where_the_window_cannot_be_clicked_through_the_word_is_clicked_on_the_screen() {
    let h = start(OcrSettings::default());
    h.provider.refuse_pointer();
    h.recognized().await;
    h.command("result.next-word").await;
    h.command("result.activate").await;
    // The middle of the word at (150, 200), 40 by 20, in the coordinates of the area.
    assert_eq!(*h.screen.clicked.lock().unwrap(), [(ScreenArea::Screen(Rect::new(100, 200, 120, 24)), 170, 210)]);
}

#[tokio::test(start_paused = true)]
async fn a_word_of_the_whole_screen_is_clicked_where_it_is_on_the_screen_and_not_in_the_window() {
    let h = start(OcrSettings::default());
    let whole = ScreenArea::Screen(Rect::new(0, 0, 1280, 800));
    *h.screen.whole.lock().unwrap() = Some(whole);
    h.recognized().await;
    h.command("result.activate").await;
    assert_eq!(*h.screen.clicked.lock().unwrap(), [(whole, 120, 210)]);
    let in_the_window = || h.provider.pointer_events().into_iter().filter(|e| e.3 == PointerAction::LeftClick).count();
    assert_eq!(in_the_window(), 0, "a place of the screen is none of the window");
    // The window is found again: a refresh recognizes the object, and its words are clicked through the window.
    *h.screen.whole.lock().unwrap() = None;
    h.command("browse.refresh").await;
    h.command("result.activate").await;
    assert_eq!((h.screen.clicked.lock().unwrap().len(), in_the_window()), (1, 1));
}

#[tokio::test(start_paused = true)]
async fn a_failed_refresh_is_said_once_and_refreshing_goes_on() {
    let h = start(OcrSettings { auto_refresh: true, ..Default::default() });
    h.recognized().await;
    h.heard();
    *h.screen.text.lock().unwrap() = Err(RecognitionError::Failed);
    tokio::time::sleep(Duration::from_millis(3200)).await;
    assert_eq!(h.heard(), ["Refresh of recognition result failed"]);
    *h.screen.text.lock().unwrap() = Ok(lines(&["Save file", "Cancel", "Again"]));
    tokio::time::sleep(Duration::from_millis(1600)).await;
    assert_eq!(h.heard(), ["Again"]);
}
