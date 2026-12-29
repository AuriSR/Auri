//! A program that draws the terminal's screen itself: what the core says of
//! it. A recording of a real program is replayed in a terminal that is seen
//! as a real one is: its text and caret through the platform, the colours of
//! its cells and the program in front through the host; with paused time.
use crate::support::terminal;
use terminal::*;
use crate::support::casts as support;
use support::Step;

/// The kind of key the input layer would name for a key of a recording.
fn cause(key: &str) -> KeyCause {
    match key {
        "Up" | "Down" => KeyCause::Move { unit: MoveUnit::Line, select: false },
        "Left" | "Right" => KeyCause::Move { unit: MoveUnit::Character, select: false },
        "Tab" => KeyCause::Focus,
        "Return" => KeyCause::Enter,
        "BackSpace" => KeyCause::Backspace,
        "Escape" => KeyCause::Other,
        _ => KeyCause::Typing,
    }
}

/// Replays a recording after the prompt, `ends`: up to where the shell is in
/// front again. The terminal, and what was said from then on.
async fn replay(name: &str, front: &str) -> (Harness, Vec<String>) {
    replay_with(name, front, CoreConfig { announce_lifecycle: false, ..Default::default() }).await
}

async fn replay_with(name: &str, front: &str, cfg: CoreConfig) -> (Harness, Vec<String>) {
    let cast = support::load(name);
    let mut h = start_with(cast.columns, cast.rows, cfg).await;
    let before = h.said().len();
    // The user starts the program: Enter, then what it draws.
    h.key(KeyCause::Enter);
    for step in &cast.steps {
        match step {
            Step::Key(key) => {
                h.key(cause(key));
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            Step::Out(bytes) => h.draws(bytes, program(front)).await,
        }
    }
    let said = h.said()[before..].to_vec();
    (h, said)
}

#[tokio::test(start_paused = true)]
async fn a_dialog_of_boxes_to_tick_is_read_as_a_dialog() {
    let (h, said) = replay("whiptail_checklist", "whiptail").await;
    assert_eq!(
        said[..7],
        [
            "Confirm, dialog. Pick fruit, a Apple, check box, checked",
            "b Banana, check box, not checked",
            "checked",
            "c Cherry, check box, not checked",
            "Ok, button",
            "Cancel, button",
            "c Cherry, check box, not checked",
        ]
    );
    // The cells were looked for where the terminal has them on the screen.
    let asked = h.shown.lock().unwrap().asked.last().copied().expect("the colours were asked for");
    assert_eq!(asked.area, ScreenArea::Screen(Rect::new(100, 50, CELL.0 * i32::from(asked.columns), CELL.1 * i32::from(asked.rows))));
}

#[tokio::test(start_paused = true)]
async fn a_field_in_a_dialog_echoes_what_is_typed_and_erased() {
    let (_, said) = replay("dialog_form", "dialog").await;
    assert_eq!(said[..7], ["Account, dialog. Your name, edit", "A", "d", "a", "x", "x", "OK, button"]);
}

#[tokio::test(start_paused = true)]
async fn a_bar_in_a_dialog_is_reported_as_a_progress_bar() {
    let (_, said) = replay("dialog_gauge", "dialog").await;
    assert_eq!(said.first().map(String::as_str), Some("Copying, dialog, Copying files"));
    assert!(said.iter().any(|s| s.ends_with("percent")), "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_comes_by_itself_is_read_and_a_turning_mark_is_not() {
    let (_, said) = replay("stream", "python3").await;
    let said = said.join(" ");
    assert!(said.contains("The first line of the answer comes word by word. Then a second line."), "{said}");
    assert!(!said.contains("Working (3)"), "{said}");
}

/// A terminal with a dialog in it.
async fn in_a_dialog() -> Harness {
    let cast = support::load("whiptail_checklist");
    let mut h = start(cast.columns, cast.rows).await;
    h.key(KeyCause::Enter);
    let Some(Step::Out(first)) = cast.steps.first() else { panic!("the recording begins with a key") };
    h.draws(first, program("whiptail")).await;
    h
}

#[tokio::test(start_paused = true)]
async fn a_terminal_come_back_to_says_the_dialog_that_was_left_in_it() {
    let mut h = in_a_dialog().await;
    h.focus(20).await;
    let before = h.said().len();
    h.focus(TERMINAL).await;
    let said = h.said()[before..].join(" ");
    assert!(said.contains("Confirm, dialog. Pick fruit, a Apple, check box, checked"), "{said}");
    assert!(!said.contains('│') && !said.contains('┤'), "{said}");
    // The dialog went while the user was elsewhere: the line of the shell is said.
    h.focus(20).await;
    h.draws(b"\x1b[2J\x1b[Hdone\r\n$ next", shell()).await;
    let before = h.said().len();
    h.focus(TERMINAL).await;
    assert_eq!(h.said()[before..].last().map(String::as_str), Some("$ next"));
}

#[tokio::test(start_paused = true)]
async fn a_program_started_again_says_its_dialog_again() {
    let mut h = in_a_dialog().await;
    h.key(KeyCause::Other);
    h.draws(b"\x1b[2J\x1b[H$ ", shell()).await;
    let before = h.said().len();
    h.key(KeyCause::Enter);
    let cast = support::load("whiptail_checklist");
    let Some(Step::Out(first)) = cast.steps.first() else { panic!("the recording begins with a key") };
    h.draws(first, program("whiptail")).await;
    assert_eq!(h.said()[before..], ["Confirm, dialog. Pick fruit, a Apple, check box, checked"]);
}

#[tokio::test(start_paused = true)]
async fn a_bar_painted_after_the_words_of_its_dialog_is_said_and_the_dialog_not_twice() {
    let cast = support::load("newt_networks");
    let mut h = start(cast.columns, cast.rows).await;
    let before = h.said().len();
    h.key(KeyCause::Enter);
    let Some(Step::Out(first)) = cast.steps.first() else { panic!("the recording begins with a key") };
    h.shown.lock().unwrap().front.front = program("nmtui");
    h.shows_now(first);
    // The text is there, and the terminal has painted nothing of it yet.
    let painted = {
        let cells = &mut h.shown.lock().unwrap().cells;
        let bare = vec![cells.grounds[0]; cells.grounds.len()];
        std::mem::replace(&mut cells.grounds, bare)
    };
    tokio::time::sleep(Duration::from_millis(150)).await;
    h.shown.lock().unwrap().cells.grounds = painted;
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(h.said()[before..], ["dialog", "Wired connection 1"]);
}

#[tokio::test(start_paused = true)]
async fn lines_a_command_writes_are_read_as_before_and_no_colours_are_asked_for() {
    let mut h = start(80, 24).await;
    h.key(KeyCause::Enter);
    let asked = h.shown.lock().unwrap().asked.len();
    let before = h.said().len();
    h.draws(b"ls\r\nnew-file\r\n$ ", shell()).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    let said = h.said()[before..].join(" ");
    assert!(said.contains("new-file"), "{said}");
    assert_eq!(h.shown.lock().unwrap().asked.len(), asked);
}

#[tokio::test(start_paused = true)]
async fn with_the_setting_off_a_dialog_is_lines_like_any() {
    let p = MockProvider::new();
    let shown = Arc::new(Mutex::new(Shown::default()));
    let app = p.add(node(1), None, Role::Application, "Terminal", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Terminal", &[]);
    p.add(node(TERMINAL), Some(&w), Role::Terminal, "Terminal", &[State::Focusable, State::MultiLine]);
    p.set_text(&node(TERMINAL), "$ ", 2);
    p.set_focus(&node(TERMINAL));
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (_news, told) = mpsc::unbounded_channel();
    let cfg = CoreConfig { announce_lifecycle: false, terminal_programs: false, ..Default::default() };
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg).with_host(Arc::new(Computer(shown.clone())), told);
    tokio::spawn(core.run(std::future::pending()));
    queue.push(AxEvent::now(EventKind::FocusGained(node(TERMINAL))));
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(shown.lock().unwrap().asked.is_empty());
}

#[tokio::test(start_paused = true)]
async fn places_no_screen_has_are_not_reckoned_with() {
    for sides in [(CELL.1, CELL.0), (i32::MAX / 30, i32::MAX / 100)] {
        let cast = support::load("whiptail_checklist");
        let mut h = start(cast.columns, cast.rows).await;
        h.provider.lay_out_text(&node(TERMINAL), sides.0, sides.1);
        h.key(KeyCause::Enter);
        let Some(Step::Out(first)) = cast.steps.first() else { panic!("the recording begins with a key") };
        h.draws(first, program("whiptail")).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(h.said().join(" ").contains("Confirm, dialog"), "{sides:?} {:?}", h.said());
    }
}

#[tokio::test(start_paused = true)]
async fn with_dynamic_content_off_what_a_program_writes_by_itself_is_not_said() {
    let (_, on) = replay("stream", "python3").await;
    let off = CoreConfig { announce_lifecycle: false, dynamic_content: false, ..Default::default() };
    let (_, off) = replay_with("stream", "python3", off).await;
    let (on, off) = (on.join(" "), off.join(" "));
    assert!(on.contains("The first line of the answer") && !off.contains("answer"), "{on} | {off}");
    // What the keys of the user move to is said all the same.
    assert!(off.contains("Always"), "{off}");
}
