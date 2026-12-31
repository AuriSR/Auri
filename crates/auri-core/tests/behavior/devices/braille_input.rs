//! Typing on a display's braille keyboard, as NVDA's braille input does it,
//! against the in-memory provider and a keyboard that records what it types.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_braille::brlapi::Display;
use auri_braille::keys::Held;
use auri_braille::{DisplayNews, Key};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, Typing, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const FIELD: u32 = 20;
const BUTTON: u32 = 21;

// The cells of en-ueb: h, i, a, the number sign.
const H: u8 = 0x13;
const I: u8 = 0x0A;
const A: u8 = 0x01;
const NUMBER: u8 = 0x3C;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    news: mpsc::UnboundedSender<DisplayNews>,
    typed: Arc<Mutex<Vec<Typing>>>,
    /// The groups of keys that are on.
    layers: Arc<Mutex<u32>>,
    _out: mpsc::UnboundedReceiver<auri_braille::Out>,
}

/// A window with a field and a button, a display of 40 cells, and a
/// keyboard that types (`types`) or types no character (`false`).
fn start(cfg: CoreConfig, types: bool) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Form", &[]);
    let field = p.add(node(FIELD), Some(&w), Role::Entry, "Name", &[State::Focusable, State::Editable]);
    p.set_text(&field, "", 0);
    p.add(node(BUTTON), Some(&w), Role::Button, "Save", &[State::Focusable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (out_tx, out) = mpsc::unbounded_channel();
    let (news, news_rx) = mpsc::unbounded_channel();
    let typed = Arc::new(Mutex::new(Vec::new()));
    let record = typed.clone();
    let layers = Arc::new(Mutex::new(0));
    let switched = layers.clone();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..cfg })
        .with_input(input_rx)
        .with_braille(out_tx, news_rx)
        .with_input_help(|_| true)
        .with_layers(move |mask| *switched.lock().unwrap() = mask)
        .with_typing(move |t| {
            let text = matches!(t, Typing::Text(_));
            record.lock().unwrap().push(t);
            types || !text
        });
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    news.send(DisplayNews::Connected(Display { driver: "Stand-in".into(), columns: 40, rows: 1 })).unwrap();
    Harness { provider: p, queue, input, log, news, typed, layers, _out: out }
}

/// The input table the tests type with (uncontracted, the default).
fn installed() -> bool {
    std::path::Path::new("/usr/share/liblouis/tables/en-ueb-g1.ctb").exists()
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
    async fn dots(&self, dots: u8) {
        self.news.send(DisplayNews::Key(Key::Dots { dots, space: dots == 0, held: Held::default() })).unwrap();
        self.settle().await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        self.settle().await;
    }
    fn typed(&self) -> Vec<Typing> {
        std::mem::take(&mut *self.typed.lock().unwrap())
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn shown(&self) -> String {
        let t = self.log.lock().unwrap().transcript();
        t.lines()
            .rev()
            .filter_map(|l| l.strip_prefix("brl  \""))
            .map(|l| l.rsplit_once("\" ").map_or(l, |(text, _)| text).to_string())
            .next()
            .unwrap_or_default()
    }
}

fn text(t: &str) -> Typing {
    Typing::Text(t.into())
}

fn key(k: &str, modifiers: &[&'static str]) -> Typing {
    Typing::Key { key: k.into(), modifiers: modifiers.to_vec() }
}

#[tokio::test(start_paused = true)]
async fn cells_typed_in_a_field_are_typed_as_characters_and_a_sign_alone_is_said_and_shown() {
    if !installed() {
        return;
    }
    let h = start(CoreConfig::default(), true);
    h.focus(FIELD).await;
    h.dots(H).await;
    h.dots(I).await;
    assert_eq!(h.typed(), [text("h"), text("i")]);
    let before = h.said().len();
    h.dots(NUMBER).await;
    assert_eq!(h.said()[before..], ["dot 3 4 5 6"]);
    assert!(h.typed().is_empty());
    // The number sign is shown where the caret is.
    assert!(h.shown().contains('⠼'), "{}", h.shown());
    // Between the marks of what is typed and not translated yet, where a routing key puts the cursor.
    assert!(h.shown().ends_with("⣏⠼ ⣹"), "{}", h.shown());
    h.dots(A).await;
    assert_eq!(h.typed(), [text("1")]);
    // Dot 8: Enter.
    h.dots(0x80).await;
    assert_eq!(h.typed(), [key("enter", &[])]);
}

#[tokio::test(start_paused = true)]
async fn where_no_key_types_a_character_it_is_put_into_the_field() {
    if !installed() {
        return;
    }
    let h = start(CoreConfig::default(), false);
    h.focus(FIELD).await;
    h.dots(H).await;
    assert_eq!(h.typed(), [text("h")]);
    assert_eq!(h.provider.text(&node(FIELD)).as_deref(), Some("h"));
}

#[tokio::test(start_paused = true)]
async fn on_a_control_a_character_is_a_key_and_modifiers_held_make_a_shortcut() {
    if !installed() {
        return;
    }
    let h = start(CoreConfig::default(), true);
    h.focus(BUTTON).await;
    h.dots(H).await;
    assert_eq!(h.typed(), [key("h", &[])]);
    let before = h.said().len();
    h.command("braille.toggle-control").await;
    assert_eq!(h.said()[before..], ["Control"]);
    h.focus(FIELD).await;
    // The focus moved: what was held is let go, as NVDA lets it go.
    h.command("braille.toggle-alt").await;
    h.dots(A).await;
    assert_eq!(h.typed(), [key("a", &["alt"])]);
    h.command("braille.toggle-control").await;
    let before = h.said().len();
    h.command("braille.toggle-control").await;
    assert_eq!(h.said()[before..], ["Control released"]);
    // Several at once.
    h.command("braille.toggle-control-alt-shift").await;
    h.dots(A).await;
    assert_eq!(h.typed(), [key("a", &["shift", "control", "alt"])]);
}

#[tokio::test(start_paused = true)]
async fn in_input_help_a_key_of_the_braille_keyboard_says_what_it_does_and_types_nothing() {
    let h = start(CoreConfig::default(), true);
    h.focus(FIELD).await;
    h.command("help.input").await;
    let before = h.said().len();
    h.dots(H).await;
    h.dots(0x40).await;
    h.dots(0).await;
    assert_eq!(
        h.said()[before..],
        [
            "dot 1 2 5. Inputs braille dots via the braille keyboard",
            "dot 7. Erases the last entered braille cell or character",
            "space. Inputs braille dots via the braille keyboard"
        ]
    );
    assert!(h.typed().is_empty());
    assert_eq!(h.provider.text(&node(FIELD)).as_deref(), Some(""));
}

#[tokio::test(start_paused = true)]
async fn a_contracted_word_typed_key_by_key_is_said_as_the_word_not_its_letters() {
    if !std::path::Path::new("/usr/share/liblouis/tables/en-ueb-g2.ctb").exists() {
        return;
    }
    let braille = auri_control::BrailleSettings { input_table: Some("en-ueb-g2.ctb".into()), ..Default::default() };
    let h = start(CoreConfig { braille, echo_characters: true, echo_words: true, ..Default::default() }, true);
    h.focus(FIELD).await;
    // "tgr" and the space bar: "together ", which the keyboard types a key at a time.
    for cell in [0x1E, 0x1B, 0x17] {
        h.dots(cell).await;
    }
    let before = h.said().len();
    h.dots(0).await;
    assert_eq!(h.typed(), [text("together ")]);
    for at in 0.."together ".len() {
        h.provider.set_text(&node(FIELD), &"together "[..=at], at as i32 + 1);
        h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(FIELD), start: at as i32, length: 1, inserted: None }));
    }
    h.settle().await;
    assert_eq!(h.said()[before..], ["together"]);
}

#[tokio::test(start_paused = true)]
async fn what_is_typed_in_braille_is_no_key_of_the_resource_monitor() {
    if !installed() {
        return;
    }
    let h = start(CoreConfig::default(), true);
    h.focus(FIELD).await;
    let on = || *h.layers.lock().unwrap() & auri_core::layers::RESOURCES != 0;
    h.command("resources.layer").await;
    assert!(on());
    h.dots(A).await;
    assert_eq!((h.typed(), on()), (vec![text("a")], false));
    h.command("resources.layer").await;
    h.command("braille.enter").await;
    assert_eq!((h.typed(), on()), (vec![key("enter", &[])], false));
}
