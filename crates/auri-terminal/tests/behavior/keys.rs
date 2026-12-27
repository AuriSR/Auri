//! What the tracker makes of keys: characters typed faster than the screen
//! is looked at, and a bar that went from one row of a list to another.

use auri_ax::Role;
use auri_terminal::{Emulator, Event, Frame, Key, Rows, Tracker, Unit};
use std::time::Duration;

/// A program that has the screen to itself, `columns` wide.
struct Program {
    emulator: Emulator,
    tracker: Tracker,
    now: Duration,
}

impl Program {
    fn start(columns: usize, draws: &str) -> Program {
        let mut program = Program { emulator: Emulator::new(columns, 8), tracker: Tracker::new(), now: Duration::ZERO };
        program.draws("$ program");
        program.tracker.key(Key::Enter, program.now);
        program.draws(&format!("\x1b[?1049h\x1b[H{draws}"));
        // Drawn once more, as nothing asked for it: what it showed first was said.
        program.now += Duration::from_secs(3);
        program
    }

    /// The keys go to the program, one right after another, and it draws.
    fn keys(&mut self, keys: &[Key], draws: &str) -> Vec<Event> {
        for key in keys {
            self.now += Duration::from_millis(5);
            self.tracker.key(*key, self.now);
        }
        self.draws(draws)
    }

    fn draws(&mut self, bytes: &str) -> Vec<Event> {
        self.emulator.write(bytes.as_bytes());
        self.now += Duration::from_millis(40);
        self.tracker.frame(Frame::of(self.emulator.screen()), self.now).events
    }
}

const T: Key = Key::Typing(None);

fn typed(text: &str) -> Vec<Event> {
    text.chars().map(Event::Typed).collect()
}

#[test]
fn keys_pressed_at_once_are_typed_characters() {
    // An editor: a title, the text, and the program's own line below.
    let mut editor = Program::start(20, "\x1b[7mfile\x1b[m\r\n\r\none \x1b[8;1Hhelp\x1b[3;5H");
    assert_eq!(editor.keys(&[T, T, T], "two"), typed("two"));
    // The first of them made the title say that the text changed.
    assert_eq!(editor.keys(&[T, T], "\x1b7\x1b[1;1H\x1b[7mfile *\x1b[m\x1b8 a"), typed(" a"));
    // A blank at the end of the row changes nothing that is written there.
    assert_eq!(editor.keys(&[T], " "), typed(" "));
    // A key held down is told once.
    assert_eq!(editor.keys(&[T], "aaa"), typed("aaa"));
    // Or, where the program is looked at more often than the keyboard repeats it, one by one.
    assert_eq!(editor.keys(&[T], "\x1b[4;1Hb"), typed("b"));
    assert_eq!(editor.draws("b"), typed("b"));
    assert_eq!(editor.draws("b"), typed("b"));
    // More than the key typed is what the program wrote.
    assert!(!editor.keys(&[T], "nd so on").iter().any(|e| matches!(e, Event::Typed(_))));
}

#[test]
fn what_is_typed_past_the_edge_goes_on_in_the_next_row() {
    let mut editor = Program::start(12, "file\r\n\r\none two thr\x1b[8;1Hhelp\x1b[3;12H");
    // The word that does not fit goes down with what was typed.
    assert_eq!(editor.keys(&[T, T], "\x1b[3;1Hone two    \x1b[4;1Hthree"), typed("ee"));
    // The blank after it is typed as well, and one that the row above ends with.
    let mut editor = Program::start(12, "file\r\n\r\none two thr\x1b[8;1Hhelp\x1b[3;12H");
    assert_eq!(editor.keys(&[T, T, T], "\x1b[3;1Hone two    \x1b[4;1Hthree "), typed("ee "));
    let mut editor = Program::start(12, "file\r\n\r\none two and\x1b[8;1Hhelp\x1b[3;12H");
    assert_eq!(editor.keys(&[T, T], "\x1b[4;1Hx"), typed(" x"));
    let mut editor = Program::start(12, "file\r\n\r\none two an\x1b[8;1Hhelp\x1b[3;11H");
    assert_eq!(editor.keys(&[T], " "), typed(" "));
    assert_eq!(editor.keys(&[T], "\x1b[4;1Hx"), typed("x"));
    // A command that opens an indented row below types no blanks.
    let mut editor = Program::start(12, "file\r\n\r\n    one\r\ntwo\x1b[8;1Hhelp\x1b[3;8H");
    assert!(!editor.keys(&[T], "\x1b[4;1H\x1b[K\x1b[5;1Htwo\x1b[4;5H").iter().any(|e| matches!(e, Event::Typed(_))));
    // A command of one letter that goes down a row types nothing.
    let mut pager = Program::start(12, "file\r\n\r\none two\r\nfour\x1b[8;1Hhelp\x1b[3;1H");
    assert!(matches!(&pager.keys(&[T], "\x1b[4;1H")[..], [Event::Caret { text, .. }] if text == "four"));
}

#[test]
fn what_is_typed_into_the_last_column_is_typed_too() {
    // The cursor stays on the last character of a full row, and goes on in the next one from there.
    let mut editor = Program::start(12, "file\r\n\r\none two an\x1b[8;1Hhelp\x1b[3;11H");
    assert_eq!(editor.keys(&[T, T], "ds\x1b[3;12H"), typed("ds"));
    assert_eq!(editor.keys(&[T, T], "\x1b[4;1Ht "), typed("t "));
    let mut editor = Program::start(12, "file\r\n\r\none two and\x1b[8;1Hhelp\x1b[3;12H");
    assert_eq!(editor.keys(&[T], "s\x1b[3;12H"), typed("s"));
    // A blank comes first in the next row.
    assert_eq!(editor.keys(&[T], "\x1b[4;1H "), typed(" "));
    assert_eq!(editor.keys(&[T], "x"), typed("x"));
}

#[test]
fn a_program_that_draws_its_own_cursor_shows_what_was_typed() {
    let mut chat = Program::start(20, "\x1b[?25lhello\r\n\r\n> \x1b[2mAsk\x1b[m\x1b[8;1Hhelp");
    // What the empty field said goes as the first characters come.
    assert_eq!(chat.keys(&[T], "\x1b[3;3Hw  "), typed("w"));
    assert_eq!(chat.keys(&[T, T, T], "\x1b[3;4Hhat"), typed("hat"));
    assert_eq!(chat.keys(&[T, T], "\x1b[3;7H i"), typed("i"));
}

#[test]
fn a_bar_in_the_row_the_user_goes_to_is_no_progress() {
    // A list whose rows hold bars of their own, in a dialog.
    let row = |lit: bool, text: &str| format!("│{}{text}\x1b[m│", if lit { "\x1b[7m" } else { "" });
    let list = |lit: usize| {
        let rows = ["Music ███████░░░", "Films ███░░░░░░░", "Games █████░░░░░"];
        let rows: Vec<String> = rows.iter().enumerate().map(|(n, text)| row(n == lit, text)).collect();
        format!("\x1b[?25l\x1b[H\x1b[44m{:60}\x1b[m\x1b[2;1H┌────────────────┐\r\n{}\r\n└────────────────┘", "", rows.join("\r\n"))
    };
    let mut disk = Program::start(60, &list(0));
    for lit in [1, 2, 1] {
        let events = disk.keys(&[Key::Move], &list(lit));
        assert!(matches!(&events[..], [Event::Focus(path)] if path.last().is_some_and(|e| e.role == Role::ProgressBar)), "{events:?}");
    }
}

/// The rows of a terminal as its text gives them, before anything else of it is asked for.
fn rows(program: &Program) -> Rows {
    let frame = Frame::of(program.emulator.screen());
    Rows::of(&frame.text(), frame.caret(), Some(usize::from(frame.columns)))
}

fn went(text: &str) -> Vec<Event> {
    vec![Event::Caret { unit: Unit::Character, text: text.into() }]
}

#[test]
fn what_was_erased_is_said_ahead_of_the_position_an_editor_shows_below() {
    let mut editor = Program::start(20, "one two\r\n~\r\n~\x1b[8;14H1,7\x1b[1;7H");
    editor.tracker.key(Key::Erase, editor.now);
    // The text first, the position a moment later.
    editor.emulator.write(b"\x1b[1;6Ho\x1b[K\x1b[1;6H");
    let seen = rows(&editor);
    assert_eq!(editor.tracker.erased_ahead(&seen, editor.now), Some(went("w").remove(0)));
    assert_eq!(editor.tracker.erased_ahead(&seen, editor.now), None, "once");
    assert_eq!(editor.draws("\x1b[8;14H1,6\x1b[1;6H"), []);
    // Both at once.
    assert_eq!(editor.keys(&[Key::Erase], "\x1b[1;5Ho\x1b[K\x1b[8;14H1,5\x1b[1;5H"), went("t"));
    // Delete at the start of the row, and its position after it.
    editor.keys(&[Key::Move], "\x1b[8;14H1,1\x1b[1;1H");
    assert_eq!(editor.keys(&[Key::Delete], "\x1b[1;1Hne o\x1b[K\x1b[1;1H"), went("n"));
    assert_eq!(editor.draws("\x1b[8;14H1,1 \x1b[1;1H"), []);
    assert_eq!(editor.draws("\x1b[8;14H1,9\x1b[1;1H"), []);
}

#[test]
fn backspace_that_only_goes_back_a_row_reads_that_row() {
    let mut editor = Program::start(20, "one two\r\nthree\r\n~\x1b[8;14H2,1\x1b[2;1H");
    let read = vec![Event::Caret { unit: Unit::Line, text: "one two".into() }];
    assert_eq!(editor.keys(&[Key::Erase], "\x1b[8;14H1,7\x1b[1;7H"), read);
    // An editor that shows no position, in the mode of commands.
    let mut editor = Program::start(20, "one two\r\nthree\r\n~\x1b[2;1H");
    assert_eq!(editor.keys(&[Key::Erase], "\x1b[1;7H"), read);
}

#[test]
fn what_a_program_shows_of_its_work_is_not_read_while_the_user_writes() {
    let mut chat = Program::start(30, "\x1b[?25lhello\r\n\r\n* Thinking (1s)\r\n> ab\x1b[7m \x1b[m\r\n\r\n? help");
    let line = |text: &str| format!("\x1b[4;1H> {text}\x1b[7m \x1b[m\x1b[K");
    assert_eq!(chat.keys(&[T], &line("abc")), typed("c"));
    assert_eq!(chat.draws("\x1b[3;1H+ Thinking (2s)"), []);
    assert_eq!(chat.keys(&[Key::Erase], &line("ab")), went("c"));
    assert_eq!(chat.draws("\x1b[3;1H* Thinking (3s)"), []);
    assert_eq!(chat.draws("\x1b[3;1H+ Thinking (4s)\x1b[6;1H? help, 2 left"), []);
    assert_eq!(chat.keys(&[Key::Erase], &format!("\x1b[3;1H* Thinking (5s){}", line("a"))), went("b"));
}
