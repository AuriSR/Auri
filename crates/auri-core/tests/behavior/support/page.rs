//! A page and a running Auri for the tests of the reading position.
#![allow(dead_code, unused_imports)]
pub use auri_ax::{AxEvent, EventKind, NodeId, Role, State};
pub use auri_core::{layers, Core, CoreConfig, EventQueue, SharedLog, UserInput};
pub use auri_speech::recording::RecordingBackend;
pub use auri_testkit::{node, MockProvider};
pub use std::sync::{Arc, Mutex};
pub use std::time::{Duration, Instant};
pub use tokio::sync::mpsc;

pub const DOCUMENT: u32 = 20;
pub const WELCOME: u32 = 21;
pub const INTRO: u32 = 22;
pub const MANUAL: u32 = 30;
pub const DOCS: u32 = 23;
pub const INSTALL: u32 = 24;
pub const SEARCH: u32 = 25;
pub const AGREE: u32 = 26;
pub const LIST: u32 = 40;
pub const LONG: u32 = 50;
pub const END: u32 = 51;

pub struct Harness {
    pub provider: MockProvider,
    pub queue: Arc<EventQueue>,
    pub input: mpsc::UnboundedSender<UserInput>,
    pub log: SharedLog,
    pub layer: Arc<Mutex<Vec<u32>>>,
    pub clipboard: Arc<Mutex<Option<String>>>,
    /// The way of the control server to the state owner, when it has one.
    pub link: Option<auri_control::CoreLink>,
    /// The windows asked of the interface, when there is one.
    pub opened: Arc<Mutex<Vec<String>>>,
    /// The settings commands changed, to be kept, oldest first.
    pub saved: Arc<Mutex<Vec<(&'static str, auri_control::SettingValue)>>>,
    /// What the speech backend was given, part by part.
    pub recording: auri_speech::recording::Recording,
    /// What Auri told of reading on by itself, oldest first.
    pub reading_on: Arc<Mutex<Vec<bool>>>,
    /// Whether the key layer was asked for the characters keys type, oldest first.
    pub typed_asked: Arc<Mutex<Vec<bool>>>,
    /// The way of a braille display to Auri (none is there until one is told
    /// of), and what was written to it, which nobody reads: what it shows is in the log.
    pub display: Option<(mpsc::UnboundedSender<auri_braille::DisplayNews>, mpsc::UnboundedReceiver<auri_braille::Out>)>,
}

pub fn start() -> Harness {
    start_with(false)
}

pub fn start_with(read_on_load: bool) -> Harness {
    start_as(CoreConfig { announce_lifecycle: false, read_on_load, ..Default::default() })
}

/// A page: a heading, a paragraph with a link in it, a link, a heading, a
/// field, a check box, a list of three, a long paragraph and a short one.
pub fn start_as(cfg: CoreConfig) -> Harness {
    build(cfg, None, None)
}

/// The same page, with NVDA's configuration profiles kept by `profiles`.
pub fn start_profiled(cfg: CoreConfig, profiles: Arc<dyn auri_control::Profiles>) -> Harness {
    build(cfg, None, Some(profiles))
}

/// The same page, with a control socket and an interface that shows the
/// windows asked of it when `shown`, or cannot show any.
pub fn start_windowed(cfg: CoreConfig, shown: bool) -> Harness {
    build(cfg, Some(shown), None)
}

fn build(cfg: CoreConfig, interface: Option<bool>, profiles: Option<Arc<dyn auri_control::Profiles>>) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Browser", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Example - Browser", &[]);
    let doc = p.add(node(DOCUMENT), Some(&w), Role::Document, "Example", &[State::Focusable]);
    p.add(node(WELCOME), Some(&doc), Role::Heading, "Welcome", &[]);
    p.update(&node(WELCOME), |s| s.level = Some(1));
    let intro = p.add(node(INTRO), Some(&doc), Role::Paragraph, "", &[]);
    p.set_content(&intro, "Auri reads the screen. See the manual for more.");
    let manual = p.add(node(MANUAL), Some(&intro), Role::Link, "the manual", &[State::Focusable]);
    p.set_inline(&intro, 27, 37, &manual);
    p.add(node(DOCS), Some(&doc), Role::Link, "Docs", &[State::Focusable]);
    p.add(node(INSTALL), Some(&doc), Role::Heading, "Install", &[]);
    p.update(&node(INSTALL), |s| s.level = Some(2));
    p.add(node(SEARCH), Some(&doc), Role::Entry, "Search", &[State::Focusable, State::Editable]);
    p.add(node(AGREE), Some(&doc), Role::CheckBox, "Agree", &[State::Focusable]);
    let list = p.add(node(LIST), Some(&doc), Role::List, "", &[]);
    for (i, name) in ["one", "two", "three"].iter().enumerate() {
        p.add(node(LIST + 1 + i as u32), Some(&list), Role::ListItem, name, &[]);
    }
    p.update(&list, |s| s.child_count = 3);
    let long = p.add(node(LONG), Some(&doc), Role::Paragraph, "", &[]);
    p.set_content(&long, &"The quick brown fox jumps over the lazy dog. ".repeat(5));
    p.add(node(END), Some(&doc), Role::Paragraph, "The end.", &[]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let layer = Arc::new(Mutex::new(Vec::new()));
    let switches = layer.clone();
    let clipboard = Arc::new(Mutex::new(None));
    let taken = clipboard.clone();
    let saved = Arc::new(Mutex::new(Vec::new()));
    let kept = saved.clone();
    let (to_display, written) = mpsc::unbounded_channel();
    let (display, news) = mpsc::unbounded_channel();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg)
        .with_input(input_rx)
        .with_braille(to_display, news)
        .with_layers(move |on| switches.lock().unwrap().push(on))
        .with_clipboard(move |text| {
            *taken.lock().unwrap() = Some(text.to_string());
            true
        })
        .with_saving(move |key, value| kept.lock().unwrap().push((key, value)))
        .with_math_reader(Arc::new(FakeMath));
    let reading_on = Arc::new(Mutex::new(Vec::new()));
    let told = reading_on.clone();
    let core = core.with_reading_on(move |on| told.lock().unwrap().push(on));
    let typed_asked = Arc::new(Mutex::new(Vec::new()));
    let asked = typed_asked.clone();
    let core = core.with_typed_characters(move |on| asked.lock().unwrap().push(on));
    let core = match profiles {
        Some(profiles) => core.with_profiles(profiles),
        None => core,
    };
    let opened = Arc::new(Mutex::new(Vec::new()));
    let (core, link) = match interface {
        Some(shown) => {
            let (link, requests) = auri_control::link(8);
            let asked = opened.clone();
            let core = core.with_control(requests).with_interface(move |what| {
                asked.lock().unwrap().push(what.to_string());
                shown
            });
            (core, Some(link))
        }
        None => (core, None),
    };
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, layer, clipboard, link, opened, saved, recording, reading_on, typed_asked, display: Some((display, written)) }
}

/// Reads one formula, a over b, in the language it is asked for; the parts
/// of it are said by the command that went there.
pub const HALF: &str = "<math><mfrac><mi>a</mi><mi>b</mi></mfrac></math>";

pub struct FakeMath;

impl auri_core::MathReader for FakeMath {
    fn read(&self, mathml: Arc<str>, settings: auri_control::MathSettings) -> futures_util::future::BoxFuture<'static, Option<auri_core::MathWords>> {
        let language = if settings.language == "de" { "de" } else { "en" };
        let known = &*mathml == HALF;
        let words = auri_core::MathWords { speech: "a over b".into(), language: language.into(), braille: "⠹⠁⠌⠃⠼".into() };
        Box::pin(async move { known.then_some(words) })
    }
    fn open(&self, mathml: Arc<str>, settings: auri_control::MathSettings) -> futures_util::future::BoxFuture<'static, Option<auri_core::MathWords>> {
        self.read(mathml, settings)
    }
    fn navigate(
        &self,
        command: &'static str,
        _: auri_control::MathSettings,
    ) -> futures_util::future::BoxFuture<'static, Option<auri_core::MathWords>> {
        let words = auri_core::MathWords { speech: command.into(), language: "en".into(), braille: "⠹⠁⠌⣃⠼".into() };
        Box::pin(async move { (command != "MoveEnd").then_some(words) })
    }
    fn copied(&self, settings: auri_control::MathSettings) -> futures_util::future::BoxFuture<'static, Option<String>> {
        Box::pin(async move { Some(settings.copy_as) })
    }
}

impl Harness {
    pub async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    pub async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    pub async fn commands(&self, id: &str, times: usize) {
        for _ in 0..times {
            self.command(id).await;
        }
    }
    pub async fn type_text(&self, text: &str) {
        for character in text.chars() {
            self.input.send(UserInput::Typed { character, at: Instant::now() }).unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    pub fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    pub fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    /// A braille display of so many cells is there from now on.
    pub async fn connect_display(&self, columns: u16) {
        let display = auri_braille::brlapi::Display { driver: "Stand-in".into(), columns, rows: 1 };
        self.display_tells(auri_braille::DisplayNews::Connected(display)).await;
    }
    pub async fn display_key(&self, key: auri_braille::Key) {
        self.display_tells(auri_braille::DisplayNews::Key(key)).await;
    }
    async fn display_tells(&self, news: auri_braille::DisplayNews) {
        self.display.as_ref().expect("a way to a display").0.send(news).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    /// The cells the display was given last.
    pub fn written(&mut self) -> auri_braille::Frame {
        let written = &mut self.display.as_mut().expect("a way to a display").1;
        let frames = std::iter::from_fn(|| written.try_recv().ok());
        frames.filter_map(|out| if let auri_braille::Out::Show(frame) = out { Some(frame) } else { None }).last().expect("cells")
    }
    /// The text the display shows now.
    pub fn braille(&self) -> String {
        let t = self.log.lock().unwrap().transcript();
        let last = t.lines().rev().find_map(|l| l.strip_prefix("brl  \""));
        last.map(|l| l.rsplit_once("\" ").map_or(l, |(text, _)| text).to_string()).unwrap_or_default()
    }
    pub fn layers(&self) -> u32 {
        // The keypad of flat review is Auri's whatever has focus: these are the groups of browse mode.
        self.layer.lock().unwrap().last().copied().unwrap_or(0) & !(auri_core::layers::REVIEW | auri_core::layers::SAID)
    }
    pub fn copied(&self) -> Option<String> {
        self.clipboard.lock().unwrap().clone()
    }
    /// Ask the state owner what the control server would ask it.
    pub async fn ask<T>(&self, make: impl FnOnce(tokio::sync::oneshot::Sender<T>) -> auri_control::CoreRequest) -> T {
        let (tx, rx) = tokio::sync::oneshot::channel();
        assert!(self.link.as_ref().expect("a control socket").try_send(make(tx)), "the state owner has room for the request");
        rx.await.expect("the state owner answers")
    }
    pub fn opened(&self) -> Vec<String> {
        self.opened.lock().unwrap().clone()
    }
    /// Into the page, with the reading on the paragraph that holds a link.
    pub async fn on_intro(&self) {
        self.focus(DOCS).await;
        self.command("browse.previous").await;
    }
}
