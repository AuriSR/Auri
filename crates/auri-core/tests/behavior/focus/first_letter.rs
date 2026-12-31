//! A letter typed in a list whose application does not look for items goes to the next one it begins.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_core::{layers, Core, CoreConfig, EventQueue, KeyPass, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const LIST: u32 = 10;
/// The first item; the others follow it.
const FIRST: u32 = 20;
const NAMES: [&str; 7] = ["Desktop", "Documents", "Downloads", "İstanbul.txt", "Music", "drafts", "Pictures"];
const FIELD: u32 = 90;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    layer: Arc<Mutex<Vec<u32>>>,
    passed: Arc<Mutex<Vec<KeyPass>>>,
    /// When the last letter was typed.
    clock: std::cell::Cell<Instant>,
}

fn start(names: &[&str], cfg: CoreConfig) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Files", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Home", &[]);
    let list = p.add(node(LIST), Some(&w), Role::List, "", &[State::Focusable]);
    for (i, name) in names.iter().enumerate() {
        let item = p.add(node(FIRST + i as u32), Some(&list), Role::ListItem, name, &[State::Focusable]);
        p.update(&item, |s| s.searched_by_letter = true);
    }
    p.add(node(FIELD), Some(&w), Role::Entry, "Search", &[State::Focusable, State::Editable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (layer, passed) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (switches, asked) = (layer.clone(), passed.clone());
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..cfg })
        .with_input(input_rx)
        .with_layers(move |on| switches.lock().unwrap().push(on))
        .with_key_passing(move |pass| asked.lock().unwrap().push(pass));
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, layer, passed, clock: std::cell::Cell::new(Instant::now()) }
}

impl Harness {
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    /// The application puts the focus on `n`, and says so.
    async fn focus(&self, n: u32) {
        self.provider.keyboard_goes_to(&node(n));
        self.told(n).await;
    }

    /// The application says that `n` has the focus.
    async fn told(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }

    /// Type a letter this long after the last one. The item the keyboard is on afterwards.
    async fn letter(&self, character: char, after: u64) -> Option<String> {
        let at = self.clock.get() + Duration::from_millis(after);
        self.clock.set(at);
        self.input.send(UserInput::Typed { character, at }).unwrap();
        self.settle().await;
        self.on().map(|n| self.name(n))
    }

    /// The same, and the application says where the focus is now.
    async fn typed(&self, character: char, after: u64) -> Option<String> {
        let before = self.on();
        let name = self.letter(character, after).await;
        if let Some(n) = self.on().filter(|n| Some(*n) != before) {
            self.told(n).await;
        }
        name
    }

    fn on(&self) -> Option<u32> {
        let on = self.provider.keyboard_item()?;
        (0..1000).find(|n| node(*n) == on)
    }

    fn name(&self, n: u32) -> String {
        let mut name = String::new();
        self.provider.update(&node(n), |s| name.clone_from(&s.name));
        name
    }

    fn last(&self) -> String {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).next_back().unwrap_or_default().trim_matches('"').to_string()
    }

    fn letters_are_auris(&self) -> bool {
        self.layer.lock().unwrap().last().copied().unwrap_or(0) & layers::FIRST_LETTER != 0
    }

    /// How many keys were passed on to the application since the last call.
    fn passed(&self) -> usize {
        std::mem::take(&mut *self.passed.lock().unwrap()).len()
    }
}

fn some(name: &str) -> Option<String> {
    Some(name.to_string())
}

#[tokio::test(start_paused = true)]
async fn a_letter_goes_to_the_next_item_it_begins_and_around() {
    let h = start(&NAMES, CoreConfig::default());
    h.focus(FIRST).await;
    assert!(h.letters_are_auris());
    assert_eq!(h.typed('m', 5000).await, some("Music"));
    assert_eq!(h.last(), "Music", "what the application says of its focus is said");
    // Past the end to the start; small letters and capitals are one.
    assert_eq!(h.typed('d', 5000).await, some("drafts"));
    assert_eq!(h.typed('D', 5000).await, some("Desktop"));
    assert_eq!(h.typed('p', 5000).await, some("Pictures"));
    assert_eq!(h.typed('i', 5000).await, some("İstanbul.txt"));
    assert_eq!(h.typed('ı', 5000).await, some("İstanbul.txt"), "the only one: it stays");
    assert_eq!(h.passed(), 0);
}

#[tokio::test(start_paused = true)]
async fn the_same_letter_typed_quickly_goes_on_and_other_letters_are_one_name() {
    let h = start(&NAMES, CoreConfig::default());
    h.focus(FIRST + 6).await;
    for name in ["Desktop", "Documents", "Downloads", "drafts", "Desktop"] {
        assert_eq!(h.typed('d', 200).await, some(name));
    }
    // d, o, w: the item stays while it begins with what was typed.
    assert_eq!(h.typed('d', 5000).await, some("Documents"));
    assert_eq!(h.typed('o', 200).await, some("Documents"));
    assert_eq!(h.typed('w', 200).await, some("Downloads"));
    // Nothing begins so: nothing happens, and the next letter begins a name.
    assert_eq!(h.typed('x', 200).await, some("Downloads"));
    assert_eq!(h.typed('m', 200).await, some("Music"));
}

#[tokio::test(start_paused = true)]
async fn letters_typed_before_the_focus_is_told_go_on_from_where_the_keyboard_is() {
    let h = start(&NAMES, CoreConfig::default());
    h.focus(FIRST + 6).await;
    // The application moved its focus each time, and is slow to say so.
    assert_eq!(h.letter('d', 5000).await, some("Desktop"));
    assert_eq!(h.letter('d', 100).await, some("Documents"));
    assert_eq!(h.letter('d', 100).await, some("Downloads"));
    h.told(FIRST).await;
    assert_eq!(h.letter('d', 100).await, some("drafts"), "news of an item that was passed");
    // An arrow key moved it somewhere else: from there.
    h.focus(FIRST + 3).await;
    assert_eq!(h.letter('d', 100).await, some("drafts"));
}

#[tokio::test(start_paused = true)]
async fn a_letter_after_the_keyboard_left_the_list_is_for_what_has_it_now() {
    let h = start(&NAMES, CoreConfig::default());
    h.focus(FIRST).await;
    // Tab was pressed; its focus is not told yet.
    h.provider.keyboard_goes_to(&node(FIELD));
    h.letter('m', 5000).await;
    assert_eq!((h.passed(), h.on()), (1, Some(FIELD)));
    // Once it is told, the letters are no more Auri's.
    h.told(FIELD).await;
    assert!(!h.letters_are_auris());
}

#[tokio::test(start_paused = true)]
async fn a_list_that_takes_no_focus_from_auri_keeps_its_letters() {
    let h = start(&NAMES, CoreConfig::default());
    h.focus(FIRST).await;
    h.provider.refuse_focus();
    h.letter('m', 5000).await;
    assert_eq!(h.passed(), 1);
    assert!(!h.letters_are_auris(), "the letters after it are the application's");
    let off = start(&NAMES, CoreConfig { first_letter: false, ..CoreConfig::default() });
    off.focus(FIRST).await;
    assert!(!off.letters_are_auris());
}

#[tokio::test(start_paused = true)]
async fn an_item_that_is_filtered_out_is_passed_over() {
    let h = start(&NAMES, CoreConfig::default());
    h.focus(FIRST).await;
    h.provider.hide_item(&node(FIRST + 1));
    assert_eq!(h.typed('d', 5000).await, some("Downloads"));
}

#[tokio::test(start_paused = true)]
async fn an_item_that_does_not_answer_is_not_passed_over() {
    let h = start(&NAMES, CoreConfig::default());
    h.focus(FIRST).await;
    h.provider.silence_item(&node(FIRST + 2));
    assert_eq!(h.typed('p', 5000).await, some("Desktop"));
    assert_eq!(h.typed('d', 5000).await, some("Documents"), "one that comes before it is found");
}

#[tokio::test(start_paused = true)]
async fn names_are_read_anew_after_a_while_however_steadily_letters_are_typed() {
    let h = start(&NAMES, CoreConfig::default());
    h.focus(FIRST).await;
    assert_eq!(h.typed('m', 5000).await, some("Music"));
    h.provider.update(&node(FIRST + 5), |s| s.name = "zebra".into());
    h.provider.update(&node(FIRST), |s| s.name = "drafts".into());
    for _ in 0..4 {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        h.typed('m', 1500).await;
    }
    assert_eq!(h.typed('z', 1500).await, some("zebra"));
}

#[tokio::test(start_paused = true)]
async fn no_more_of_a_long_list_is_read_than_the_search_needs_and_once_only() {
    let names: Vec<String> = (0..900).map(|n| if n == 700 { "zebra".into() } else { format!("file {n}") }).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let h = start(&names, CoreConfig::default());
    h.focus(FIRST).await;
    h.typed('f', 5000).await;
    assert_eq!(h.provider.items_asked(), 16);
    h.input.send(UserInput::Typed { character: 'z', at: h.clock.get() + Duration::from_secs(3) }).unwrap();
    h.settle().await;
    assert_eq!(h.provider.keyboard_item(), Some(node(FIRST + 700)));
    let asked = h.provider.items_asked();
    assert!((680..=900).contains(&asked), "{asked}");
}

#[tokio::test(start_paused = true)]
async fn an_item_is_said_where_the_application_does_not_say_that_it_has_the_focus() {
    let h = start(&NAMES, CoreConfig::default());
    h.focus(FIRST).await;
    h.provider.say_nothing_of_items();
    assert_eq!(h.letter('m', 5000).await, some("Music"));
    assert!(h.last().starts_with("Music"), "{}", h.last());
    assert_eq!(h.letter('d', 5000).await, some("drafts"), "the next search starts at it");
    assert!(h.last().starts_with("drafts"), "{}", h.last());
}
