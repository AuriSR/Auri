//! A typed character said from the keyboard: only in an editor of a web
//! page in focus mode that is not hidden, and only when the application
//! does not report the insertion itself.
use crate::support::page as support;
use auri_core::KeyCause;
use support::*;

const SECRET: u32 = 60;

impl Harness {
    /// A key that types `c` for the application; `reported` when the
    /// application says after `after` that the character was inserted.
    async fn types(&self, c: char, reported: Option<Duration>) {
        let at = Instant::now();
        self.input.send(UserInput::Key { cause: KeyCause::Typing, at }).unwrap();
        self.input.send(UserInput::TypedThrough { character: c, at }).unwrap();
        if let Some(after) = reported {
            tokio::time::sleep(after).await;
            self.provider.set_text(&node(SEARCH), &c.to_string(), 1);
            self.queue.push(AxEvent::now(EventKind::TextInserted { node: node(SEARCH), start: 0, length: 1, inserted: None }));
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
        self.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    fn asked(&self) -> bool {
        self.typed_asked.lock().unwrap().last().copied().unwrap_or(false)
    }
    fn count(&self, what: &str) -> usize {
        self.said().iter().filter(|s| s.as_str() == what).count()
    }
}

fn words() -> Harness {
    start_as(CoreConfig { announce_lifecycle: false, echo_characters: true, echo_words: true, ..Default::default() })
}

#[tokio::test(start_paused = true)]
async fn a_character_the_application_reports_nothing_of_is_said_from_the_keyboard() {
    let h = words();
    h.provider.set_text(&node(SEARCH), "", 0);
    h.focus(SEARCH).await;
    assert!(h.asked(), "an editor of a page, in focus mode");
    h.types('h', None).await;
    assert_eq!(h.last(), "h");
    h.types('i', None).await;
    assert_eq!(h.last(), "i");
    // The word, as it ends, from what was typed.
    h.types(' ', None).await;
    assert_eq!(h.last(), "hi, space");
    assert_eq!((h.count("h"), h.count("i")), (1, 1));
    // A key that types nothing begins the word again.
    h.types('a', None).await;
    h.input.send(UserInput::Key { cause: KeyCause::Backspace, at: Instant::now() }).unwrap();
    h.types('b', None).await;
    h.types('.', None).await;
    assert_eq!(h.last(), "b, dot");
}

#[tokio::test(start_paused = true)]
async fn a_character_the_application_reports_is_said_once() {
    let h = words();
    h.provider.set_text(&node(SEARCH), "", 0);
    h.focus(SEARCH).await;
    // The report comes in time: it is what is said.
    h.types('q', Some(Duration::from_millis(20))).await;
    assert_eq!(h.count("q"), 1, "{:?}", h.said());
    // It comes late, after the character was said from the keyboard: not again.
    h.types('w', Some(Duration::from_millis(200))).await;
    assert_eq!(h.count("w"), 1, "{:?}", h.said());
    // The object reports after all: the next character waits for its report again.
    h.types('e', Some(Duration::from_millis(20))).await;
    assert_eq!(h.count("e"), 1, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn nothing_is_asked_of_the_keyboard_in_browse_mode_or_a_hidden_field() {
    let h = words();
    let doc = node(DOCUMENT);
    h.provider.add(node(SECRET), Some(&doc), Role::PasswordEntry, "Password", &[State::Focusable, State::Editable]);
    h.provider.set_text(&node(SEARCH), "", 0);
    // As the provider marks every password field.
    h.provider.update(&node(SECRET), |s| s.protection = auri_ax::Protection::Protected);
    h.provider.set_text(&node(SECRET), "", 0);
    h.focus(DOCS).await;
    assert!(!h.asked(), "browse mode");
    h.focus(SEARCH).await;
    assert!(h.asked());
    h.focus(SECRET).await;
    assert!(!h.asked(), "a hidden field");
    // And a character that comes all the same is not said.
    let before = h.said().len();
    h.types('s', None).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // Browse mode again: not asked.
    h.focus(SEARCH).await;
    assert!(h.asked());
    h.command("mode.browse").await;
    assert!(!h.asked());
}

#[tokio::test(start_paused = true)]
async fn nothing_is_taken_from_the_keyboard_while_the_focus_may_be_moving_or_with_echo_off() {
    let h = words();
    h.provider.set_text(&node(SEARCH), "", 0);
    h.focus(SEARCH).await;
    let before = h.said().len();
    // Tab, and a key right after it: where the focus lands is not known yet.
    h.input.send(UserInput::Key { cause: KeyCause::Focus, at: Instant::now() }).unwrap();
    h.types('x', None).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // A while later (the clock of the keys does not stand still as the test's does).
    let later = Instant::now() + Duration::from_secs(1);
    h.input.send(UserInput::Key { cause: KeyCause::Typing, at: later }).unwrap();
    h.input.send(UserInput::TypedThrough { character: 'y', at: later }).unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(h.last(), "y");
    // Neither characters nor words are echoed: the keyboard is not asked.
    let quiet = start_as(CoreConfig { announce_lifecycle: false, echo_characters: false, echo_words: false, ..Default::default() });
    quiet.focus(SEARCH).await;
    assert!(!quiet.asked());
}

/// Another application's password field, which really has the keyboard while
/// the page says its own editor has the focus.
const VICTIM: &str = ":1.50";

fn victim_field(h: &Harness) -> NodeId {
    let p = &h.provider;
    let app = p.add(NodeId::new(VICTIM, "/v/1", 0), None, Role::Application, "Authentication agent", &[]);
    let dialog = p.add(NodeId::new(VICTIM, "/v/2", 0), Some(&app), Role::Dialog, "Authentication Required", &[State::Active]);
    let field = p.add(NodeId::new(VICTIM, "/v/3", 0), Some(&dialog), Role::PasswordEntry, "Password", &[State::Focusable, State::Editable]);
    p.update(&field, |s| s.protection = auri_ax::Protection::Protected);
    p.set_text(&field, "", 0);
    field
}

impl Harness {
    /// The user types `c` into the victim's field: the key layer tells it, and the field reports a change, which
    /// the platform passes on as a change of an object that is not the one followed.
    async fn types_elsewhere(&self, c: char, field: &NodeId) {
        let at = Instant::now();
        self.input.send(UserInput::Key { cause: KeyCause::Typing, at }).unwrap();
        self.input.send(UserInput::TypedThrough { character: c, at }).unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        self.queue.push(AxEvent::now(EventKind::TextElsewhere(field.clone())));
        tokio::time::sleep(Duration::from_millis(400)).await;
        self.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_taken_from_the_keyboard_while_the_window_system_names_another_application() {
    let h = words();
    h.provider.set_text(&node(SEARCH), "", 0);
    // The X server says the window in front is another application's: the page's word for its focus is not enough.
    h.provider.set_keyboard_holder(&node(SEARCH).app, Some(false));
    h.focus(SEARCH).await;
    assert!(!h.asked(), "another application has the keyboard");
    let before = h.said().len();
    for c in "hunter2".chars() {
        h.types(c, None).await;
    }
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // Its window comes to the front: asked again as the focus is reported.
    h.provider.set_keyboard_holder(&node(SEARCH).app, Some(true));
    h.focus(SEARCH).await;
    assert!(h.asked());
    h.types('h', None).await;
    assert_eq!(h.last(), "h");
}

#[tokio::test(start_paused = true)]
async fn keys_that_another_editable_object_takes_are_not_said_until_the_editor_takes_one_again() {
    let h = words();
    let field = victim_field(&h);
    h.provider.set_text(&node(SEARCH), "", 0);
    // Where the window system says nothing (Wayland): the page's word is taken, until the keys are seen elsewhere.
    h.focus(SEARCH).await;
    assert!(h.asked());
    let before = h.said().len();
    for c in "hunter2".chars() {
        h.types_elsewhere(c, &field).await;
    }
    assert_eq!(h.said().len(), before, "nothing of what went to the password field is said: {:?}", h.said());
    assert!(!h.asked(), "the keyboard is not asked any more");
    // The editor itself reports a key typed: the keys are its again.
    let at = Instant::now();
    h.input.send(UserInput::Key { cause: KeyCause::Typing, at }).unwrap();
    h.provider.set_text(&node(SEARCH), "a", 1);
    h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(SEARCH), start: 0, length: 1, inserted: None }));
    tokio::time::sleep(Duration::from_millis(400)).await;
    h.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(h.asked());
    h.types('b', None).await;
    assert_eq!(h.last(), "b");
}

#[tokio::test(start_paused = true)]
async fn an_editor_a_bridge_says_has_the_focus_takes_nothing_from_the_keyboard_unless_the_window_system_agrees() {
    let h = words();
    let p = &h.provider;
    let at = |n: u32| NodeId::new("java:1", format!("/java/{n}"), 0);
    let app = p.add(at(1), None, Role::Application, "Sketch", &[]);
    let window = p.add(at(3), Some(&app), Role::Window, "Sketch", &[State::Active]);
    let document = p.add(at(6), Some(&window), Role::Document, "Sketch", &[State::Focusable]);
    let entry = p.add(at(11), Some(&document), Role::Entry, "Search", &[State::Focusable, State::Editable]);
    p.set_text(&entry, "", 0);
    p.set_active_window(Some(&window));
    p.set_focus(&entry);
    h.queue.push(AxEvent::now(EventKind::WindowActivated(window.clone())));
    h.queue.push(AxEvent::now(EventKind::FocusGained(entry.clone())));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!h.asked(), "only the bridge says so");
    // What is typed meanwhile (into another application's password field, maybe) is not said.
    let before = h.said().len();
    for c in "s3cr3t".chars() {
        let at = Instant::now();
        h.input.send(UserInput::Key { cause: KeyCause::Typing, at }).unwrap();
        h.input.send(UserInput::TypedThrough { character: c, at }).unwrap();
        tokio::time::sleep(Duration::from_millis(400)).await;
        h.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // The X server says the program's window is in front.
    p.set_keyboard_holder("java:1", Some(true));
    h.queue.push(AxEvent::now(EventKind::FocusGained(entry.clone())));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(h.asked());
}
