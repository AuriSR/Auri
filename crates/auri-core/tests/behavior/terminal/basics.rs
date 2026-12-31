//! Terminals: what is typed, what a command writes, and where the caret
//! goes. Against the in-memory provider, with paused time.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_core::{Core, CoreConfig, EventQueue, KeyCause, MoveUnit, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const TERMINAL: u32 = 10;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    /// The terminal reports its changes (most do); one that does not is looked at by the clock.
    reports: bool,
}

async fn start(reports: bool) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Terminal", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Terminal", &[]);
    p.add(node(TERMINAL), Some(&w), Role::Terminal, "Terminal", &[State::Focusable, State::MultiLine]);
    p.set_text(&node(TERMINAL), "$ ", 2);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let core =
        Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() }).with_input(keys);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    let h = Harness { provider: p, queue, input, log, reports };
    h.provider.set_focus(&node(TERMINAL));
    h.queue.push(AxEvent::now(EventKind::FocusGained(node(TERMINAL))));
    tokio::time::sleep(Duration::from_millis(400)).await;
    h
}

impl Harness {
    /// The user presses a key of this kind, and the terminal then shows `text` with the caret at `caret`.
    async fn key(&self, cause: KeyCause, text: &str, caret: i32) {
        self.input.send(UserInput::Key { cause, at: Instant::now() }).unwrap();
        self.shows(text, caret).await;
    }
    /// The terminal changes what it shows, by itself or after a key.
    async fn shows(&self, text: &str, caret: i32) {
        self.provider.set_text(&node(TERMINAL), text, caret);
        if self.reports {
            self.queue.push(AxEvent::now(EventKind::TextInserted { node: node(TERMINAL), start: 0, length: 1, inserted: None }));
            self.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(TERMINAL), offset: caret }));
        }
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
}

const ARROW: KeyCause = KeyCause::Move { unit: MoveUnit::Character, select: false };
const UP: KeyCause = KeyCause::Move { unit: MoveUnit::Line, select: false };

/// The same behavior whether the terminal reports its changes or is looked at by the clock.
async fn a_session(reports: bool) {
    let h = start(reports).await;
    // A terminal is said by the line its caret is on.
    assert_eq!(h.said(), ["Terminal, window. $"]);
    // What is typed is echoed, a blank too.
    h.key(KeyCause::Typing, "$ l", 3).await;
    assert_eq!(h.last(), "l");
    h.key(KeyCause::Typing, "$ ls", 4).await;
    assert_eq!(h.last(), "s");
    h.key(KeyCause::Typing, "$ ls ", 5).await;
    assert_eq!(h.last(), "space");
    // Backspace says what it erased.
    h.key(KeyCause::Backspace, "$ ls", 4).await;
    assert_eq!(h.last(), "space");
    // With Control or Alt it may take a word: that is said.
    h.key(KeyCause::Typing, "$ ls notes", 10).await;
    h.key(KeyCause::Backspace, "$ ls", 5).await;
    assert_eq!(h.last(), "notes");
    h.key(KeyCause::Backspace, "$ ls", 4).await;
    // Enter: what the command wrote, and the prompt after it.
    h.key(KeyCause::Enter, "$ ls\nnotes.txt  src\n$ ", 22).await;
    assert_eq!(h.last(), "notes.txt  src $");
    // More output with no key in between is said too, and queued behind the first.
    let before = h.said().len();
    h.shows("$ ls\nnotes.txt  src\n$ \ndone\n$ ", 30).await;
    assert_eq!(h.said()[before..], ["done $"]);
    // The arrow keys say the character the caret comes to; Home and End too.
    h.key(KeyCause::Typing, "$ ls\nnotes.txt  src\n$ \ndone\n$ a", 31).await;
    h.key(KeyCause::Typing, "$ ls\nnotes.txt  src\n$ \ndone\n$ ab", 32).await;
    h.key(ARROW, "$ ls\nnotes.txt  src\n$ \ndone\n$ ab", 31).await;
    assert_eq!(h.last(), "b");
    h.key(ARROW, "$ ls\nnotes.txt  src\n$ \ndone\n$ ab", 32).await;
    assert_eq!(h.last(), "blank");
    // Up recalls a line of the history: what it holds is said, without the
    // prompt before it, also when the recalled line only lost what was typed.
    h.key(UP, "$ ls\nnotes.txt  src\n$ \ndone\n$ ls", 32).await;
    assert_eq!(h.last(), "ls");
    h.key(UP, "$ ls\nnotes.txt  src\n$ \ndone\n$ ls -la", 36).await;
    assert_eq!(h.last(), "ls -la");
    h.key(UP, "$ ls\nnotes.txt  src\n$ \ndone\n$ ls", 32).await;
    assert_eq!(h.last(), "ls");
    // A character typed where the shell already suggested it changes
    // nothing but the caret: it is echoed all the same.
    h.key(ARROW, "$ ls\nnotes.txt  src\n$ \ndone\n$ ls", 31).await;
    h.key(KeyCause::Typing, "$ ls\nnotes.txt  src\n$ \ndone\n$ ls", 32).await;
    assert_eq!(h.last(), "s");
    // A shortcut that clears the line says nothing.
    let before = h.said().len();
    h.key(KeyCause::Shortcut, "$ ls\nnotes.txt  src\n$ \ndone\n$ ", 30).await;
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);
    // A password: nothing appears, nothing is said; the prompt that follows is.
    h.key(KeyCause::Typing, "$ ls\nnotes.txt  src\n$ \ndone\n$ ", 30).await;
    h.key(KeyCause::Typing, "$ ls\nnotes.txt  src\n$ \ndone\n$ ", 30).await;
    assert_eq!(h.said().len(), before);
    // Pasted text is not read back.
    h.key(KeyCause::Paste, "$ ls\nnotes.txt  src\n$ \ndone\n$ make install", 42).await;
    assert_eq!(h.said().len(), before);
    // A number ticking after Enter is not output worth saying; words are.
    h.key(KeyCause::Enter, "$ ls\nnotes.txt  src\n$ \ndone\n$ make install\n10", 45).await;
    assert_eq!(h.said().len(), before);
    h.shows("$ ls\nnotes.txt  src\n$ \ndone\n$ make install\n10\nall done", 54).await;
    assert_eq!(h.last(), "all done");
}

#[tokio::test(start_paused = true)]
async fn a_terminal_that_reports_its_changes() {
    a_session(true).await;
}

#[tokio::test(start_paused = true)]
async fn a_terminal_that_reports_nothing_is_looked_at_by_the_clock() {
    a_session(false).await;
}

#[tokio::test(start_paused = true)]
async fn a_pager_says_the_line_or_the_page_that_scrolls_into_view() {
    let h = start(true).await;
    let page = |from: u32| format!("{}\n:", (from..from + 8).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n"));
    h.key(KeyCause::Enter, &page(1), 58).await;
    assert!(h.last().starts_with("line 1 line 2"), "{}", h.last());
    // Down: the line that came in at the bottom. Up: the one that came back at the top.
    h.key(UP, &page(2), 58).await;
    assert_eq!(h.last(), "line 9");
    h.key(UP, &page(1), 58).await;
    assert_eq!(h.last(), "line 1");
    // Page Down says the page that came into view, and Page Up the one before it, though it was heard already.
    let paged = KeyCause::Move { unit: MoveUnit::Page, select: false };
    h.key(paged, &page(40), 66).await;
    assert!(h.last().starts_with("line 40 line 41") && h.last().contains("line 47"), "{}", h.last());
    h.key(paged, &page(1), 58).await;
    assert!(h.last().starts_with("line 1 line 2") && h.last().contains("line 8"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn a_terminal_that_stops_answering_is_said_once_and_asked_less_often() {
    let h = start(false).await;
    h.provider.set_unresponsive(&node(TERMINAL).app, true);
    tokio::time::sleep(Duration::from_secs(20)).await;
    let notices = h.said().iter().filter(|said| said.contains("not responding")).count();
    assert_eq!(notices, 1, "{:?}", h.said());
    // It answers again: what it shows by then is said after the next key.
    h.provider.set_unresponsive(&node(TERMINAL).app, false);
    tokio::time::sleep(Duration::from_secs(9)).await;
    h.key(KeyCause::Typing, "$ x", 3).await;
    assert_eq!(h.last(), "x");
}

#[tokio::test(start_paused = true)]
async fn lines_that_only_start_with_a_tilde_are_output() {
    let h = start(false).await;
    h.key(KeyCause::Enter, "$ \n~/notes.txt\n~/src\n$ ", 26).await;
    assert_eq!(h.last(), "~/notes.txt ~/src $");
}

/// An editor shows the place of the caret on its last line and changes it
/// with every key: what is said is what the key did where the caret is.
#[tokio::test(start_paused = true)]
async fn an_editor_with_a_ruler_says_what_the_key_did_on_the_line_of_the_caret() {
    let h = start(true).await;
    h.shows("one two\n~\n1,8", 7).await;
    // Left: the character the caret comes to, not the new ruler.
    h.key(ARROW, "one two\n~\n1,7", 6).await;
    assert_eq!(h.last(), "o");
    h.key(ARROW, "one two\n~\n1,8", 7).await;
    assert_eq!(h.last(), "blank");
    // Backspace: what it erased.
    h.key(KeyCause::Backspace, "one tw\n~\n1,7", 6).await;
    assert_eq!(h.last(), "o");
}

const HOME: KeyCause = KeyCause::Move { unit: MoveUnit::LineEdge, select: false };

/// A key that moves the caret where the caret cannot go: what is at the caret
/// is said all the same, as NVDA says it, once the caret had its time to move.
async fn keys_at_the_edges(reports: bool) {
    let h = start(reports).await;
    h.key(KeyCause::Typing, "$ l", 3).await;
    h.key(KeyCause::Typing, "$ ls", 4).await;
    // Right at the end of the line: nothing changes, and nothing is reported.
    h.input.send(UserInput::Key { cause: ARROW, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(h.last(), "blank");
    // Home goes to the start of what is typed; Home again stays there.
    h.key(HOME, "$ ls", 2).await;
    assert_eq!(h.last(), "l");
    let said = h.said().len();
    h.input.send(UserInput::Key { cause: HOME, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(h.said()[said..], ["l"]);
    // A key that does move the caret is said once, not again when the wait is over.
    let said = h.said().len();
    h.key(ARROW, "$ ls", 3).await;
    assert_eq!(h.said()[said..], ["s"]);
}

#[tokio::test(start_paused = true)]
async fn keys_at_the_edges_of_a_terminal_that_reports() {
    keys_at_the_edges(true).await;
}

#[tokio::test(start_paused = true)]
async fn keys_at_the_edges_of_a_terminal_looked_at_by_the_clock() {
    keys_at_the_edges(false).await;
}

#[tokio::test(start_paused = true)]
async fn a_line_of_the_history_is_said_without_a_long_prompt() {
    let h = start(true).await;
    let prompt = "ana@sunshine:~$ ";
    let at = |s: &str| s.chars().count() as i32;
    h.key(KeyCause::Enter, &format!("$ \n{prompt}"), at(&format!("$ \n{prompt}"))).await;
    let typed = format!("$ \n{prompt}echo two");
    h.key(UP, &typed, at(&typed)).await;
    assert_eq!(h.last(), "echo two");
    let typed = format!("$ \n{prompt}echo one");
    h.key(UP, &typed, at(&typed)).await;
    assert_eq!(h.last(), "echo one");
    // Down to where nothing was typed.
    let empty = format!("$ \n{prompt}");
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false }, &empty, at(&empty)).await;
    assert_eq!(h.last(), "blank");
}

const SHORTCUT: KeyCause = KeyCause::Shortcut;

impl Harness {
    /// The focus goes to the window and comes back to the terminal.
    async fn away_and_back(&self) {
        self.provider.set_focus(&node(2));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(2))));
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.provider.set_focus(&node(TERMINAL));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(TERMINAL))));
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
}

fn at(s: &str) -> i32 {
    s.chars().count() as i32
}

#[tokio::test(start_paused = true)]
async fn the_prompt_is_kept_when_the_focus_comes_back_with_something_typed() {
    let h = start(true).await;
    let prompt = "$ \nana@sunshine:~$ ";
    h.key(KeyCause::Enter, prompt, at(prompt)).await;
    let typed = format!("{prompt}git sta");
    h.key(KeyCause::Typing, &typed, at(&typed)).await;
    // Away and back: what is before the caret now is no prompt.
    h.away_and_back().await;
    // A shell that searches the history by what was typed.
    let found = format!("{prompt}git stash pop");
    h.key(UP, &found, at(&found)).await;
    assert_eq!(h.last(), "git stash pop");
}

#[tokio::test(start_paused = true)]
async fn clearing_the_screen_with_something_typed_keeps_the_prompt() {
    let h = start(true).await;
    let prompt = "$ \nana@sunshine:~$ ";
    h.key(KeyCause::Enter, prompt, at(prompt)).await;
    // Control+L draws the line again at the top, with what was typed.
    let cleared = "ana@sunshine:~$ git st";
    h.key(SHORTCUT, cleared, at(cleared)).await;
    let found = "ana@sunshine:~$ git status";
    h.key(UP, found, at(found)).await;
    assert_eq!(h.last(), "git status");
}

#[tokio::test(start_paused = true)]
async fn control_c_on_the_last_row_of_a_full_screen_gives_the_new_prompt() {
    let h = start(true).await;
    let full: String = (1..=5).map(|n| format!("line {n}\n")).collect();
    let before = format!("{full}>>> sleep");
    h.key(KeyCause::Enter, &before, at(&before)).await;
    // Control+C: the screen scrolls, and the shell's prompt comes on the last row.
    let after = format!("{}>>> sleep^C\n$ ", (2..=5).map(|n| format!("line {n}\n")).collect::<String>());
    h.key(SHORTCUT, &after, at(&after)).await;
    let recalled = format!("{}>>> sleep^C\n$ echo hi", (2..=5).map(|n| format!("line {n}\n")).collect::<String>());
    h.key(UP, &recalled, at(&recalled)).await;
    assert_eq!(h.last(), "echo hi");
}

#[tokio::test(start_paused = true)]
async fn a_line_of_an_editor_that_begins_as_the_prompt_is_said_whole() {
    let h = start(true).await;
    h.key(KeyCause::Enter, "$ \n$ ", 5).await;
    // An editor shows a file whose first line begins with "$ "; the caret is on it.
    h.key(UP, "$ cargo test\nsecond line\n~\n", 0).await;
    assert_eq!(h.last(), "$ cargo test");
}

#[tokio::test(start_paused = true)]
async fn the_title_a_shell_gives_the_window_is_not_said_in_a_terminal() {
    // The command as it starts, the folder as it ends: Ghostty's and Kitty's shell integration write both there.
    let h = start(true).await;
    let retitled = |title: &str| {
        h.provider.update(&node(2), |s| s.name = title.into());
        h.queue.push(AxEvent::now(EventKind::Changed(node(2))));
    };
    h.key(KeyCause::Paste, "$ sleep 1; echo done", 20).await;
    let before = h.said().len();
    retitled("sleep 1; echo done");
    h.key(KeyCause::Enter, "$ sleep 1; echo done\n", 21).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    retitled("~/work");
    h.shows("$ sleep 1; echo done\ndone\n$ ", 28).await;
    assert_eq!(h.said()[before..], ["done $"]);
    // VTE's terminals are described by that title too.
    h.provider.update(&node(TERMINAL), |s| s.description = "ls".into());
    h.queue.push(AxEvent::now(EventKind::Changed(node(TERMINAL))));
    h.shows("$ sleep 1; echo done\ndone\n$ ", 28).await;
    assert_eq!(h.said().len(), before + 1, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_command_the_shell_draws_anew_as_it_starts_is_not_read_with_what_it_writes() {
    let h = start(true).await;
    h.key(KeyCause::Enter, "$ \n[me@home w]$ ", 16).await;
    let found = "$ \n(reverse-i-search)`ec': echo hi";
    h.key(KeyCause::Shortcut, found, 30).await;
    let before = h.said().len();
    h.key(KeyCause::Enter, "$ \n[me@home w]$ echo hi\nhi\n[me@home w]$ ", 40).await;
    assert_eq!(h.said()[before..], ["hi [me@home w]$"]);
    // The line first, what the command writes a moment later.
    h.key(KeyCause::Shortcut, "[me@home w]$ echo hi\nhi\n(reverse-i-search)`ec': echo hi", 51).await;
    let before = h.said().len();
    h.key(KeyCause::Enter, "[me@home w]$ echo hi\nhi\n[me@home w]$ echo hi\n", 45).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    h.shows("[me@home w]$ echo hi\nhi\n[me@home w]$ echo hi\nhi\n[me@home w]$ ", 61).await;
    assert_eq!(h.said()[before..], ["hi [me@home w]$"]);
}

#[tokio::test(start_paused = true)]
async fn a_shell_that_makes_its_prompt_shorter_or_drops_what_it_suggested_says_no_command() {
    let h = start(true).await;
    h.key(KeyCause::Enter, "$ \n~/work ❯ ", 12).await;
    h.key(KeyCause::Paste, "$ \n~/work ❯ make all", 20).await;
    let before = h.said().len();
    h.key(KeyCause::Enter, "$ \n❯ make all\nbuilt\n~/work ❯ ", 29).await;
    assert_eq!(h.said()[before..], ["built ~/work ❯"]);
    // "make all" is suggested after what was typed, and goes as Enter is pressed.
    h.key(KeyCause::Paste, "$ \n❯ make all\nbuilt\n~/work ❯ make all", 33).await;
    let before = h.said().len();
    h.key(KeyCause::Enter, "$ \n❯ make all\nbuilt\n~/work ❯ make\nbuilt\n~/work ❯ ", 49).await;
    assert_eq!(h.said()[before..], ["built ~/work ❯"]);
}

#[tokio::test(start_paused = true)]
async fn a_command_only_put_at_the_prompt_is_said() {
    // A search of the history that hands the command over, to be gone on with: the caret stays on its line.
    let h = start(true).await;
    h.key(KeyCause::Enter, "$ \n$ ", 5).await;
    h.key(KeyCause::Shortcut, "$ \n> ec\n  echo hi\n", 7).await;
    h.key(KeyCause::Enter, "$ \n$ echo hi", 12).await;
    assert!(h.last().contains("echo hi"), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn figures_a_command_writes_are_said() {
    let h = start(true).await;
    h.key(KeyCause::Paste, "$ count", 7).await;
    let before = h.said().len();
    h.key(KeyCause::Enter, "$ count\n42\n", 11).await;
    assert_eq!(h.said()[before..], ["42"]);
    // More than the terminal shows at once: the rows before it are gone, and are not written over.
    let rows = |from: u32, to: u32| (from..=to).map(|n| format!("{n}\n")).collect::<String>();
    let (first, second) = (rows(1, 10), rows(31, 40));
    h.shows(&first, first.len() as i32).await;
    let before = h.said().len();
    h.shows(&second, second.len() as i32).await;
    assert_eq!(h.said()[before..], [(31..=40).map(|n| n.to_string()).collect::<Vec<_>>().join(" ")]);
}

#[tokio::test(start_paused = true)]
async fn a_command_from_the_history_that_changes_the_prompt_is_not_said() {
    let h = start(true).await;
    h.key(KeyCause::Enter, "$ \n[me@home ~]$ ", 16).await;
    h.key(KeyCause::Shortcut, "$ \n(reverse-i-search)`cd': cd w", 27).await;
    let before = h.said().len();
    h.key(KeyCause::Enter, "$ \n[me@home ~]$ cd w\n[me@home w]$ ", 34).await;
    assert_eq!(h.said()[before..], ["[me@home w]$"]);
}

#[tokio::test(start_paused = true)]
async fn what_a_command_writes_is_said_also_where_it_begins_as_the_prompt() {
    let h = start(true).await;
    h.key(KeyCause::Paste, "$ cat f", 7).await;
    let before = h.said().len();
    h.key(KeyCause::Enter, "$ cat f\n$ ma", 12).await;
    h.shows("$ cat f\n$ make all\nbuilt\n", 25).await;
    assert_eq!(h.said()[before..], ["$ ma", "ke all built"]);
}

#[tokio::test(start_paused = true)]
async fn a_prompt_that_was_not_told_after_the_screen_was_cleared_is_not_said_with_what_is_typed() {
    let h = start(true).await;
    h.key(KeyCause::Enter, "$ ls\nnotes\n[me ~]$ ", 18).await;
    // `clear`: the terminal tells of empty rows, though the prompt is there.
    h.key(KeyCause::Enter, "\n\n\n\n", 0).await;
    let before = h.said().len();
    h.key(KeyCause::Typing, "[me ~]$ e\n\n\n\n", 9).await;
    assert_eq!(h.said()[before..], ["e"]);
    // Output that has another beginning is no prompt.
    h.key(KeyCause::Enter, "\n\n\n\n", 0).await;
    h.key(KeyCause::Typing, "Password for me:\n\n\n\n", 16).await;
    assert_eq!(h.last(), "Password for me:");
}

#[tokio::test(start_paused = true)]
async fn output_that_repeats_what_is_above_it_is_read_whole_when_a_long_line_scrolls_in_part() {
    // `head FILE` twice: the file has a line of two rows, which the terminal gives as one line.
    let line = format!("# {}", ["to stay awake"; 8].join(" "));
    let file = format!("#!/bin/bash\n{line}\nset x 1\nif y; then");
    let h = start(true).await;
    let shown = format!("$ head f\n{file}\n$ head f");
    h.key(KeyCause::Enter, &format!("{shown}\n\n\n"), shown.chars().count() as i32).await;
    let before = h.said().len();
    // The first row of the long line scrolls out of sight.
    let now = format!("{}\nset x 1\nif y; then\n$ head f\n{file}\n$ ", &line[80..]);
    h.key(KeyCause::Enter, &now, now.chars().count() as i32).await;
    assert_eq!(h.said()[before..], [format!("#!/bin/bash {line} set x 1 if y; then $")]);
}
