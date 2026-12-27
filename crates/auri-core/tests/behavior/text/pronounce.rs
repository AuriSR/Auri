//! What reaches the synthesizer: NVDA's symbols at the symbol level in
//! force (NVDA+P goes through them), and the dictionaries, an application's
//! only while it has the focus. Against the in-memory provider, with
//! paused time; what the speech backend was given is recorded.
use auri_ax::{AxEvent, EventKind, NodeId, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, KeyCause, MoveUnit, UserInput};
use auri_pronounce::{Dictionary, Entry, EntryKind, Pronouncer, SymbolLevel, Which};
use auri_speech::recording::{Recording, RecordingBackend};
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const OTHER_APP: &str = ":1.9";

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    recording: Recording,
    saved: Arc<Mutex<Vec<(&'static str, auri_control::SettingValue)>>>,
}

fn word(pattern: &str, replacement: &str) -> Dictionary {
    Dictionary::new(vec![Entry { pattern: pattern.into(), replacement: replacement.into(), comment: String::new(), case_sensitive: true, kind: EntryKind::WholeWord }])
}

/// Two applications: an editor with a field "Price # 5", and a browser with a button "Save page".
fn start(pronouncer: Pronouncer) -> Harness {
    let p = MockProvider::new();
    let editor = p.add(node(1), None, Role::Application, "Editor", &[]);
    let w = p.add(node(2), Some(&editor), Role::Window, "Editor", &[]);
    p.add(node(3), Some(&w), Role::Button, "Price # 5", &[State::Focusable]);
    let browser = p.add(NodeId::new(OTHER_APP, "/app", 0), None, Role::Application, "Firefox", &[]);
    let bw = p.add(NodeId::new(OTHER_APP, "/w", 0), Some(&browser), Role::Window, "Firefox", &[]);
    p.add(NodeId::new(OTHER_APP, "/b", 0), Some(&bw), Role::Button, "Save page", &[State::Focusable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx).with_pronouncer(Arc::new(RwLock::new(pronouncer)));
    let (input, keys) = mpsc::unbounded_channel();
    let saved = Arc::new(Mutex::new(Vec::new()));
    let kept = saved.clone();
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(keys)
        .with_saving(move |key, value| kept.lock().unwrap().push((key, value)));
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, recording, saved }
}

impl Harness {
    async fn focus(&self, n: NodeId) {
        self.provider.set_focus(&n);
        self.queue.push(AxEvent::now(EventKind::FocusGained(n)));
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    fn last_spoken(&self) -> String {
        self.recording.texts().last().cloned().unwrap_or_default()
    }
}

#[tokio::test(start_paused = true)]
async fn symbols_reach_the_synthesizer_at_the_level_in_force_and_nvda_p_goes_through_the_levels() {
    let h = start(Pronouncer::new(SymbolLevel::None, "en"));
    h.focus(node(3)).await;
    assert!(!h.last_spoken().contains("number"), "{}", h.last_spoken());
    // NVDA+P: some, said at the new level, and kept.
    h.command("speech.symbol-level").await;
    assert_eq!(h.last_spoken(), "Symbol level some");
    assert_eq!(h.saved.lock().unwrap().last().cloned(), Some(("speech.symbol_level", auri_control::SettingValue::Text("some".into()))));
    h.focus(node(2)).await;
    h.focus(node(3)).await;
    assert!(h.last_spoken().contains("number"), "{}", h.last_spoken());
    for level in ["most", "all", "none"] {
        h.command("speech.symbol-level").await;
        assert_eq!(h.last_spoken(), format!("Symbol level {level}"));
    }
}

#[tokio::test(start_paused = true)]
async fn an_application_s_dictionary_is_applied_only_while_it_has_the_focus() {
    let mut p = Pronouncer::new(SymbolLevel::None, "en");
    p.set_dictionary(Which::Application("Firefox".into()), word("page", "web page"));
    p.set_dictionary(Which::Default, word("Save", "Keep"));
    let h = start(p);
    h.focus(NodeId::new(OTHER_APP, "/b", 0)).await;
    assert!(h.last_spoken().contains("Keep web page"), "{}", h.last_spoken());
    h.focus(node(3)).await;
    h.provider.update(&node(3), |s| s.name = "Save page".into());
    h.focus(node(2)).await;
    h.focus(node(3)).await;
    assert!(h.last_spoken().contains("Keep page") && !h.last_spoken().contains("web"), "{}", h.last_spoken());
}

#[tokio::test(start_paused = true)]
async fn emoji_are_said_by_their_unicode_names_and_nvda_s_command_turns_that_off_and_on() {
    let h = start(Pronouncer::new(SymbolLevel::None, "en"));
    h.provider.update(&node(3), |s| s.name = "Done 👍".into());
    h.focus(node(3)).await;
    assert!(h.last_spoken().contains("thumbs up"), "{}", h.last_spoken());
    h.command("speech.toggle-cldr").await;
    assert_eq!(h.last_spoken(), "report CLDR characters off");
    assert_eq!(h.saved.lock().unwrap().last().cloned(), Some(("speech.symbol_dictionaries", auri_control::SettingValue::List(Vec::new()))));
    h.focus(node(2)).await;
    h.focus(node(3)).await;
    assert!(!h.last_spoken().contains("thumbs up"), "{}", h.last_spoken());
    h.command("speech.toggle-cldr").await;
    assert_eq!(h.last_spoken(), "report CLDR characters on");
    assert_eq!(h.saved.lock().unwrap().last().cloned(), Some(("speech.symbol_dictionaries", auri_control::SettingValue::List(vec!["cldr".into()]))));
}

/// A box to find text in holds a star and nothing else, which looks like a
/// hidden character: either way it is a star, by its name in the voice's
/// language (NVDA spells its "*" for a protected character).
#[tokio::test(start_paused = true)]
async fn a_star_typed_alone_or_into_a_password_is_named_in_the_language_of_the_voice() {
    let h = start(Pronouncer::new(SymbolLevel::None, "tr"));
    let window = node(2);
    for (n, role, name) in [(4, Role::Entry, "Search for"), (5, Role::PasswordEntry, "Password")] {
        h.provider.add(node(n), Some(&window), role, name, &[State::Focusable, State::Editable]);
        h.provider.set_text(&node(n), "", 0);
        h.focus(node(n)).await;
        h.input.send(UserInput::Key { cause: KeyCause::Typing, at: Instant::now() }).unwrap();
        h.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
        h.provider.set_text(&node(n), "*", 1);
        h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(n), start: 0, length: 1, inserted: None }));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(h.last_spoken(), "yıldız", "{name}");
        // Moving back over it says the same.
        h.input.send(UserInput::Key { cause: KeyCause::Move { unit: MoveUnit::Character, select: false }, at: Instant::now() }).unwrap();
        h.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
        h.provider.set_text(&node(n), "*", 0);
        h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(n), offset: 0 }));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(h.recording.texts().iter().rev().take_while(|t| *t == "yıldız").count(), 2, "{name}: {:?}", h.recording.texts());
    }
}
