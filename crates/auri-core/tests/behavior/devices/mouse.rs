//! NVDA's mouse tracking: as the pointer moves, the text under it is said
//! once, as much of it as the text unit says; an object without text by
//! its name; a button going down stops speech. NVDA+M turns it off and on,
//! and the text unit goes round, each said in NVDA's words and kept. The
//! buttons locked and the wheel turned where the pointer is; the pointer's
//! new shape said; what Auri does with the pointer itself not taken for a
//! program's. Against the in-memory provider, with paused time.
use auri_ax::{PointedAt, PointerAction, PointerButton, PointerInWindow, Rect, Role, ScreenWindow, State, Toolkit, Value};
use auri_control::{MouseSettings, SettingValue};
use auri_core::{Core, CoreConfig, EventQueue, MouseButton, PointerNews, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const WINDOW: u32 = 77;
const NOTES: u32 = 10;
const SAVE: u32 = 11;
/// Where the window lies on the screen.
const LEFT: i32 = 100;
const TOP: i32 = 50;

struct Harness {
    provider: MockProvider,
    input: mpsc::UnboundedSender<UserInput>,
    pointer: mpsc::UnboundedSender<PointerNews>,
    log: SharedLog,
    saved: Arc<Mutex<Vec<(&'static str, SettingValue)>>>,
}

async fn start(config: CoreConfig, taking: Duration) -> Harness {
    start_where(config, taking, true).await
}

/// `told`: whether the session tells of the pointer.
async fn start_where(config: CoreConfig, taking: Duration, told: bool) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Notes", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Notes", &[State::Active]);
    p.set_rect(&w, 0, 0, 500, 300);
    let notes = p.add(node(NOTES), Some(&w), Role::Paragraph, "", &[]);
    p.set_text(&notes, "First line here.\nSecond line, a longer one.", 0);
    p.set_rect(&notes, 10, 10, 400, 100);
    p.lay_out_text(&notes, 20, 10);
    let save = p.add(node(SAVE), Some(&w), Role::Button, "Save", &[State::Focusable]);
    p.set_rect(&save, 10, 150, 80, 30);
    p.set_window(WINDOW, &w);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(taking);
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let (pointer, moves) = mpsc::unbounded_channel();
    let saved = Arc::new(Mutex::new(Vec::new()));
    let kept = saved.clone();
    let core = Core::new(Arc::new(p.clone()), queue, speech, rx, CoreConfig { announce_lifecycle: false, ..config })
        .with_input(keys)
        .with_saving(move |key, value| kept.lock().unwrap().push((key, value)));
    let core = if told { core.with_pointer(moves) } else { core };
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    tokio::time::sleep(Duration::from_millis(300)).await;
    Harness { provider: p, input, pointer, log, saved }
}

fn window() -> ScreenWindow {
    ScreenWindow { id: WINDOW, pid: Some(4242), title: "Notes".into(), area: Rect::new(LEFT, TOP, 500, 300), of: None }
}

impl Harness {
    /// The pointer goes to `x`, `y` of the window, moved by a mouse, or by a program when `injected`.
    async fn move_to(&self, x: i32, y: i32, injected: bool) {
        let moved = PointerNews::Moved { x: LEFT + x, y: TOP + y, window: Some(window()), injected, at: Instant::now() };
        self.pointer.send(moved).unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    async fn command(&self, id: &str) -> String {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.said().last().cloned().unwrap_or_default()
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    /// What was said since `before` things were.
    fn said_since(&self, before: usize) -> Vec<String> {
        self.said().split_off(before)
    }
    fn kept(&self) -> Option<(&'static str, SettingValue)> {
        self.saved.lock().unwrap().last().cloned()
    }
    fn fate(&self, text: &str) -> Option<auri_speech::Fate> {
        let log = self.log.lock().unwrap();
        log.entries().filter(|e| matches!(&e.kind, auri_core::EntryKind::Say(t) if t == text)).last().and_then(|e| e.fate)
    }
}

fn quick() -> Duration {
    Duration::from_millis(10)
}

#[tokio::test(start_paused = true)]
async fn what_is_under_the_pointer_is_said_once_as_it_moves() {
    let h = start(CoreConfig::default(), quick()).await;
    h.move_to(15, 15, false).await;
    assert_eq!(h.said(), ["First line here."], "the paragraph, NVDA's text unit");
    h.move_to(95, 18, false).await;
    assert_eq!(h.said().len(), 1, "the same paragraph is not said again: {:?}", h.said());
    h.move_to(15, 35, false).await;
    assert_eq!(h.said_since(1), ["Second line, a longer one."]);
    // An object without text: its name.
    h.move_to(20, 160, false).await;
    assert_eq!(h.said_since(2), ["Save"]);
    // Back on the text: said again, as it is new again.
    h.move_to(15, 15, false).await;
    assert_eq!(h.said_since(3), ["First line here."]);
    // Over the window, on nothing in it: the window, by its name (NVDA's text of an object without text).
    h.move_to(450, 250, false).await;
    assert_eq!(h.said_since(4), ["Notes"]);
    // In the text's object, below its text: nothing.
    h.move_to(15, 95, false).await;
    assert_eq!(h.said().len(), 5, "{:?}", h.said());
    assert_eq!(h.provider.windows_asked(), 1, "the window is found once while the pointer stays in it");
}

#[tokio::test(start_paused = true)]
async fn an_object_that_answers_about_its_text_as_if_it_were_gone_is_said_by_its_name() {
    let h = start(CoreConfig::default(), quick()).await;
    h.provider.deny_text(&node(SAVE));
    h.move_to(20, 160, false).await;
    assert_eq!(h.said(), ["Save"]);
}

#[tokio::test(start_paused = true)]
async fn a_value_under_the_pointer_is_said_as_it_is_when_it_has_the_focus() {
    let h = start(CoreConfig::default(), quick()).await;
    let value = Value { current: 0.399993896484375, minimum: 0.0, maximum: 1.0, text: None };
    h.provider.update(&node(SAVE), |s| (s.name, s.value) = ("Volume".into(), Some(value)));
    h.move_to(20, 160, false).await;
    assert_eq!(h.said(), ["Volume 0.4"]);
}

#[tokio::test(start_paused = true)]
async fn a_label_of_qt_that_never_tells_where_its_text_is_is_said_by_its_name() {
    for (toolkit, said) in [(Toolkit::Qt, vec!["4:22 PM"]), (Toolkit::Gtk3, vec![])] {
        let h = start(CoreConfig::default(), quick()).await;
        let clock = h.provider.add(node(12), Some(&node(2)), Role::Label, "4:22 PM", &[]);
        h.provider.set_toolkit(&clock, toolkit);
        h.provider.set_text(&clock, "4:22 PM", 0);
        h.provider.set_rect(&clock, 200, 200, 100, 60);
        h.provider.lay_out_text(&clock, 20, 10);
        h.move_to(210, 250, false).await;
        assert_eq!(h.said(), said);
    }
}

#[tokio::test(start_paused = true)]
async fn a_window_that_shows_itself_late_is_read_once_it_does() {
    let h = start(CoreConfig::default(), quick()).await;
    // A window the bus shows nothing of yet: an application still starting.
    let starting = ScreenWindow { id: 78, ..window() };
    let move_over = |x: i32| {
        let moved = PointerNews::Moved { x: LEFT + x, y: TOP + 15, window: Some(starting.clone()), injected: false, at: Instant::now() };
        h.pointer.send(moved).unwrap();
    };
    move_over(15);
    tokio::time::sleep(Duration::from_millis(100)).await;
    h.provider.set_window(78, &node(2));
    move_over(16);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(h.said().is_empty(), "{:?}", h.said());
    assert_eq!(h.provider.windows_asked(), 1, "not asked again at once");
    tokio::time::sleep(Duration::from_secs(2)).await;
    move_over(17);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.said(), ["First line here."]);
}

#[tokio::test(start_paused = true)]
async fn objects_inside_a_text_are_no_text_of_its_own() {
    let h = start(CoreConfig::default(), quick()).await;
    // A section of a page between its paragraphs: its line is the objects in it.
    let section = h.provider.add(node(12), Some(&node(2)), Role::Section, "", &[]);
    h.provider.set_text(&section, "\u{fffc}\u{fffc}\nRead \u{fffc} first.", 0);
    h.provider.set_rect(&section, 10, 200, 400, 40);
    h.provider.lay_out_text(&section, 20, 10);
    h.move_to(15, 205, false).await;
    assert!(h.said().is_empty(), "{:?}", h.said());
    h.move_to(15, 225, false).await;
    assert_eq!(h.said(), ["Read  first."]);
}

#[tokio::test(start_paused = true)]
async fn a_button_going_down_stops_speech() {
    let h = start(CoreConfig::default(), Duration::from_secs(5)).await;
    h.move_to(15, 15, false).await;
    h.pointer.send(PointerNews::Pressed { button: MouseButton::Left, injected: false }).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.fate("First line here."), Some(auri_speech::Fate::Cancelled));
}

#[tokio::test(start_paused = true)]
async fn a_button_is_locked_down_and_let_go_where_the_pointer_is_in_nvda_s_words() {
    let h = start(CoreConfig::default(), Duration::from_secs(5)).await;
    assert_eq!(h.command("mouse.left-lock").await, "Left mouse button lock");
    // The press comes back through the device programs press with: it is Auri's, and stops nothing.
    h.pointer.send(PointerNews::Pressed { button: MouseButton::Left, injected: true }).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_ne!(h.fate("Left mouse button lock"), Some(auri_speech::Fate::Cancelled));
    assert_eq!(h.command("mouse.left-lock").await, "Left mouse button unlock");
    // The right button is down: the lock lets it go up.
    h.pointer.send(PointerNews::Pressed { button: MouseButton::Right, injected: false }).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.command("mouse.right-lock").await, "Right mouse button unlocked");
    assert_eq!(h.command("mouse.right-lock").await, "Right mouse button locked");
    h.pointer.send(PointerNews::Released { button: MouseButton::Right }).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.command("mouse.right-lock").await, "Right mouse button locked", "let go by the mouse: locked again");
    let pressed = [PointerButton::LeftDown, PointerButton::LeftUp, PointerButton::RightUp, PointerButton::RightDown, PointerButton::RightDown];
    assert_eq!(h.provider.pointer_buttons(), pressed);
}

#[tokio::test(start_paused = true)]
async fn the_wheel_turns_where_the_pointer_is_and_nothing_is_said() {
    let h = start(CoreConfig::default(), quick()).await;
    for id in ["mouse.scroll-down", "mouse.scroll-up", "mouse.scroll-left", "mouse.scroll-right"] {
        h.command(id).await;
    }
    let turned = [PointerButton::WheelDown, PointerButton::WheelUp, PointerButton::WheelLeft, PointerButton::WheelRight];
    assert_eq!(h.provider.pointer_buttons(), turned);
    assert!(h.said().is_empty(), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn without_a_pointer_to_use_the_buttons_say_so() {
    let h = start_where(CoreConfig { wayland: true, ..Default::default() }, quick(), false).await;
    h.provider.without_pointer();
    assert_eq!(h.command("mouse.left-lock").await, "Not available in a Wayland session");
    assert_eq!(h.command("mouse.scroll-down").await, "Not available in a Wayland session");
    // Nothing is followed there: neither switch may say that it is.
    assert_eq!(h.command("mouse.tracking").await, "Not available in a Wayland session");
    assert_eq!(h.command("mouse.text-unit").await, "Not available in a Wayland session");
    assert_eq!(h.kept(), None);
    assert!(h.provider.pointer_buttons().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_wayland_session_whose_key_helper_has_a_pointer_has_its_buttons_and_no_tracking() {
    let h = start_where(CoreConfig { wayland: true, ..Default::default() }, quick(), false).await;
    assert_eq!(h.command("mouse.left-lock").await, "Left mouse button lock");
    assert_eq!(h.provider.pointer_buttons(), [PointerButton::LeftDown]);
    // Where the pointer is, no program is told there.
    assert_eq!(h.command("mouse.tracking").await, "Not available in a Wayland session");
}

/// The pointer at `x`, `y` of the window, as GNOME tells it on Wayland.
fn in_window(x: i32, y: i32) -> PointerNews {
    let window = PointedAt::Object { bus: ":1.0".into(), path: node(2).path.to_string() };
    PointerNews::MovedIn { pointer: PointerInWindow { window, x, y, x11_apart: false }, at: Instant::now() }
}

#[tokio::test(start_paused = true)]
async fn a_desktop_that_tells_only_where_in_a_window_the_pointer_is_has_mouse_tracking() {
    let h = start(CoreConfig { wayland: true, ..Default::default() }, quick()).await;
    h.provider.set_corner(Some((LEFT, TOP)));
    let tell = async |news| {
        h.pointer.send(news).unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    // Where the pointer is before it moved is no move, and the Auri Cursor can go there.
    tell(PointerNews::Rests(Box::new(in_window(20, 160)))).await;
    assert!(h.said().is_empty(), "{:?}", h.said());
    h.provider.set_screen_offset(LEFT, TOP);
    h.provider.set_active_window(Some(&node(2)));
    assert_eq!(h.command("review.to-pointer").await, "Move navigator object to mouse. Save, button");
    tokio::time::sleep(Duration::from_secs(2)).await;
    let before = h.said().len();
    tell(in_window(15, 15)).await;
    tell(in_window(15, 35)).await;
    assert_eq!(h.said_since(before), ["First line here.", "Second line, a longer one."]);
    // Where that is cannot be told for a moment: nothing is said, and nothing said again after it.
    h.provider.set_corner(None);
    tell(in_window(15, 15)).await;
    h.provider.set_corner(Some((LEFT, TOP)));
    tell(in_window(16, 35)).await;
    assert_eq!(h.said_since(before).len(), 2, "{:?}", h.said());
    assert_eq!(h.command("mouse.tracking").await, "Mouse tracking off");
    tell(in_window(15, 15)).await;
    assert_eq!(h.said_since(before).len(), 3, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn on_wayland_a_move_soon_after_auri_moved_the_pointer_is_auri_s_own() {
    let config = CoreConfig { wayland: true, review_follow_mouse: true, ..Default::default() };
    let h = start(config, quick()).await;
    h.move_to(15, 15, false).await;
    assert_eq!(h.command("review.left-click").await, "Left click");
    // No desktop says there that a program moved it.
    h.move_to(15, 35, false).await;
    assert_eq!(h.said(), ["First line here.", "Left click"]);
    tokio::time::sleep(Duration::from_secs(3)).await;
    h.move_to(20, 160, false).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Save"));
}

#[tokio::test(start_paused = true)]
async fn a_click_of_the_auri_cursor_comes_back_as_auri_s_own() {
    // Speech that lasts: still being said as the press comes back, which must not stop it.
    let h = start(CoreConfig { review_follow_mouse: true, ..Default::default() }, Duration::from_secs(5)).await;
    h.move_to(15, 15, false).await;
    // A click Auri made: its move and its press come back as a program's, read as neither.
    assert_eq!(h.command("review.left-click").await, "Left click");
    assert!(matches!(h.provider.pointer_events().last(), Some((_, _, _, PointerAction::LeftClick))));
    h.move_to(15, 35, true).await;
    h.pointer.send(PointerNews::Pressed { button: MouseButton::Left, injected: true }).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.said(), ["First line here.", "Left click"]);
    assert_ne!(h.fate("Left click"), Some(auri_speech::Fate::Cancelled));
    // A while later a program's move is a program's again.
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.move_to(15, 35, true).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Second line, a longer one."));
}

#[tokio::test(start_paused = true)]
async fn where_auri_puts_the_pointer_is_read_whatever_the_settings_say() {
    let mouse = MouseSettings { ignore_injected: true, ..Default::default() };
    let h = start(CoreConfig { mouse, review_follow_mouse: true, ..Default::default() }, quick()).await;
    h.move_to(20, 160, false).await;
    assert_eq!(h.command("mouse.tracking").await, "Mouse tracking off");
    h.command("review.route-pointer").await;
    assert!(matches!(h.provider.pointer_events().last(), Some((_, _, _, PointerAction::Move))));
    h.move_to(15, 15, true).await;
    assert_eq!(h.said().last().map(String::as_str), Some("First line here."), "NVDA reads where it put the mouse");
}

#[tokio::test(start_paused = true)]
async fn the_pointer_s_new_shape_is_said_when_the_setting_says() {
    let h = start(CoreConfig { mouse: MouseSettings { report_shape: true, ..Default::default() }, ..Default::default() }, quick()).await;
    let shape = |name: &str| h.pointer.send(PointerNews::Shape(name.into())).unwrap();
    shape("text");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said(), ["edit cursor"]);
    // Another name of the same shape is no new shape; one passed over on the way is not said.
    shape("xterm");
    shape("pointer");
    shape("wait");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said(), ["edit cursor", "busy cursor"]);
    // A cursor without a name says nothing, and what comes after it is new; one not known says nothing.
    shape("");
    tokio::time::sleep(Duration::from_millis(300)).await;
    shape("wait");
    tokio::time::sleep(Duration::from_millis(300)).await;
    shape("pirate");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said(), ["edit cursor", "busy cursor", "busy cursor"]);
}

#[tokio::test(start_paused = true)]
async fn the_shape_is_not_said_by_default() {
    let h = start(CoreConfig::default(), quick()).await;
    h.pointer.send(PointerNews::Shape("text".into())).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(h.said().is_empty(), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn mouse_tracking_goes_off_and_on_in_nvda_s_words_and_is_kept() {
    let h = start(CoreConfig::default(), quick()).await;
    assert_eq!(h.command("mouse.tracking").await, "Mouse tracking off");
    assert_eq!(h.kept(), Some(("mouse.tracking", SettingValue::Bool(false))));
    h.move_to(15, 15, false).await;
    assert_eq!(h.said(), ["Mouse tracking off"], "nothing is followed");
    assert_eq!(h.command("mouse.tracking").await, "Mouse tracking on");
    assert_eq!(h.kept(), Some(("mouse.tracking", SettingValue::Bool(true))));
    h.move_to(15, 15, false).await;
    assert_eq!(h.said().last().map(String::as_str), Some("First line here."));
}

#[tokio::test(start_paused = true)]
async fn the_text_unit_goes_round_and_that_much_is_said() {
    let h = start(CoreConfig::default(), quick()).await;
    assert_eq!(h.command("mouse.text-unit").await, "Mouse text unit resolution character");
    assert_eq!(h.kept(), Some(("mouse.text_unit", SettingValue::Text("character".into()))));
    h.move_to(35, 15, false).await;
    assert_eq!(h.said().last().map(String::as_str), Some("r"), "the third character of First");
    assert_eq!(h.command("mouse.text-unit").await, "Mouse text unit resolution word");
    // The word, the blank after it its own.
    h.move_to(65, 15, false).await;
    assert_eq!(h.said().last().map(String::as_str), Some("First"));
    h.move_to(75, 15, false).await;
    assert_eq!(h.said().last().map(String::as_str), Some("line"));
    assert_eq!(h.command("mouse.text-unit").await, "Mouse text unit resolution line");
    h.move_to(75, 15, false).await;
    assert_eq!(h.said().last().map(String::as_str), Some("First line here."));
    assert_eq!(h.command("mouse.text-unit").await, "Mouse text unit resolution paragraph");
}

#[tokio::test(start_paused = true)]
async fn what_programs_send_is_left_alone_when_the_setting_says() {
    let config = CoreConfig { mouse: MouseSettings { ignore_injected: true, ..Default::default() }, ..Default::default() };
    let h = start(config, quick()).await;
    h.move_to(15, 15, true).await;
    assert!(h.said().is_empty(), "{:?}", h.said());
    h.move_to(15, 15, false).await;
    assert_eq!(h.said(), ["First line here."]);
}

#[tokio::test(start_paused = true)]
async fn the_object_the_pointer_comes_onto_is_said_first_when_the_setting_says() {
    let config = CoreConfig { mouse: MouseSettings { report_object: true, ..Default::default() }, ..Default::default() };
    let h = start(config, quick()).await;
    h.move_to(20, 160, false).await;
    assert_eq!(h.said(), ["Save, button", "Save"]);
    h.move_to(25, 165, false).await;
    assert_eq!(h.said().len(), 2, "the same object is not entered again: {:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn the_auri_cursor_follows_the_mouse_when_the_setting_says() {
    let h = start(CoreConfig { review_follow_mouse: true, ..Default::default() }, quick()).await;
    h.move_to(20, 160, false).await;
    assert_eq!(h.command("review.current-object").await, "Save, button");
}
