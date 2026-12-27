//! NVDA's line indentation reporting in browse mode: the lines of a
//! document said by the line keys and read again, the document keeping
//! what was said last (document review too), and what moves by something
//! else than a line saying nothing of it. Against the in-memory provider,
//! with paused time.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::{FormattingSettings, LineIndentation};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const DOCUMENT: u32 = 20;
const CODE: u32 = 21;
const PRE: u32 = 22;
const NEXT: u32 = 23;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
}

/// A page: a heading, preformatted text that keeps its white space, a
/// link, and a last paragraph.
fn start(formatting: FormattingSettings) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Browser", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Code - Browser", &[]);
    let doc = p.add(node(DOCUMENT), Some(&w), Role::Document, "Code", &[State::Focusable]);
    p.add(node(CODE), Some(&doc), Role::Heading, "Code", &[]);
    p.update(&node(CODE), |s| s.level = Some(2));
    let pre = p.add(node(PRE), Some(&doc), Role::Paragraph, "", &[]);
    p.set_content(&pre, "def foo\n\thello\n\n\tworld");
    p.add(node(NEXT), Some(&doc), Role::Link, "Next", &[State::Focusable]);
    p.add(node(24), Some(&doc), Role::Paragraph, "The end.", &[]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let cfg = CoreConfig { announce_lifecycle: false, read_on_load: false, formatting, ..Default::default() };
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg).with_input(input_rx).with_layers(|_| {}).with_sounds(|_| true);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log }
}

fn reporting(mode: LineIndentation) -> FormattingSettings {
    FormattingSettings { line_indentation: mode, ..Default::default() }
}

impl Harness {
    /// Into the page, on its link.
    async fn on_link(&self) {
        self.provider.set_focus(&node(NEXT));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(NEXT))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn command(&self, id: &str) -> String {
        let before = self.said().len();
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.said()[before..].join(" | ")
    }
    async fn commands(&self, id: &str, times: usize) -> Vec<String> {
        let mut said = Vec::new();
        for _ in 0..times {
            said.push(self.command(id).await);
        }
        said
    }
    fn transcript(&self) -> Vec<String> {
        self.log.lock().unwrap().transcript().lines().map(str::to_string).collect()
    }
    fn said(&self) -> Vec<String> {
        self.transcript().iter().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn beeps(&self) -> Vec<String> {
        self.transcript().iter().filter_map(|l| l.strip_prefix("cue  ")).filter(|c| c.starts_with("beep")).map(str::to_string).collect()
    }
}

#[tokio::test(start_paused = true)]
async fn the_line_keys_say_the_indentation_where_it_changes_in_the_document() {
    let h = start(reporting(LineIndentation::Speech));
    h.on_link().await;
    assert_eq!(
        h.commands("browse.previous", 5).await,
        ["tab  world", "no indent  blank", "tab  hello", "no indent  def foo", "heading level 2, Code"]
    );
    assert_eq!(h.commands("browse.next", 2).await, ["def foo", "tab  hello"]);
    assert_eq!(h.command("read.line").await, "hello", "the line read again: not said again");
    // The bottom and the top of the document are lines too.
    assert_eq!(h.command("browse.bottom").await, "no indent  The end.");
    assert_eq!(h.command("browse.top").await, "heading level 2, Code");
}

#[tokio::test(start_paused = true)]
async fn with_blank_lines_ignored_the_blank_line_keeps_what_was_said_last() {
    let h = start(FormattingSettings { ignore_blank_lines: true, ..reporting(LineIndentation::Speech) });
    h.on_link().await;
    assert_eq!(h.commands("browse.previous", 3).await, ["tab  world", "blank", "hello"]);
}

#[tokio::test(start_paused = true)]
async fn by_tones_the_document_beeps_before_each_change() {
    let h = start(reporting(LineIndentation::Tones));
    h.on_link().await;
    assert_eq!(h.commands("browse.previous", 4).await, ["world", "blank", "hello", "def foo"]);
    assert_eq!(h.beeps(), ["beep 246.94Hz 40ms", "beep 220.00Hz 40ms", "beep 246.94Hz 40ms", "beep 220.00Hz 40ms"]);
}

#[tokio::test(start_paused = true)]
async fn document_review_shares_what_browse_mode_said() {
    let h = start(reporting(LineIndentation::Speech));
    h.on_link().await;
    h.commands("browse.previous", 3).await;
    assert_eq!(h.command("review.current-line").await, "hello");
    assert_eq!(h.command("review.next-line").await, "no indent  blank");
    // The reading, still on its line, finds the document's as review left it.
    assert_eq!(h.command("read.line").await, "tab  hello");
    // And review finds what the reading said: a tab, as its next line has.
    assert_eq!(h.command("review.next-line").await, "world");
}

#[tokio::test(start_paused = true)]
async fn paragraphs_quick_navigation_and_say_all_say_nothing_of_it() {
    let h = start(reporting(LineIndentation::SpeechAndTones));
    h.on_link().await;
    let moved = [h.command("browse.previous-paragraph").await, h.command("nav.heading.previous").await, h.command("browse.next-paragraph").await];
    assert!(moved.iter().all(|s| !s.contains("tab") && !s.contains("indent")), "{moved:?}");
    h.command("browse.top").await;
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let said = h.said();
    assert!(said.iter().any(|s| s.contains("world")), "{said:?}");
    assert!(!said.iter().any(|s| s.contains("tab") || s.contains("indent")), "{said:?}");
    assert!(h.beeps().is_empty(), "{:?}", h.beeps());
}
