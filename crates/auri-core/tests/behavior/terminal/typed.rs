//! Typing in a terminal faster than it is looked at: what was typed is
//! echoed as the setting says, or not at all, and is never read as what a
//! command wrote.
use crate::support::terminal;
use terminal::*;

async fn typing(echo: bool, columns: usize, rows: usize) -> Harness {
    start_with(columns, rows, CoreConfig { announce_lifecycle: false, echo_characters: echo, ..Default::default() }).await
}

impl Harness {
    /// Keys that type, `count` of them one right after another.
    fn types(&self, count: usize) {
        (0..count).for_each(|_| self.key(KeyCause::Typing));
    }

    /// The shell shows `bytes`: what is said of it, once the terminal had its time.
    async fn shows(&mut self, bytes: &str) -> Vec<String> {
        let before = self.said().len();
        self.draws(bytes.as_bytes(), shell()).await;
        tokio::time::sleep(Duration::from_millis(600)).await;
        self.said()[before..].to_vec()
    }
}

const NOTHING: [&str; 0] = [];

#[tokio::test(start_paused = true)]
async fn with_echo_off_keys_pressed_at_once_say_nothing() {
    let mut h = typing(false, 40, 10).await;
    h.types(2);
    assert_eq!(h.shows("th").await, NOTHING);
    // A blank after a letter, a blank before one.
    h.types(2);
    assert_eq!(h.shows("e ").await, NOTHING);
    h.types(3);
    assert_eq!(h.shows(" qu").await, NOTHING);
    // One too many, erased before the terminal was looked at.
    h.types(3);
    h.key(KeyCause::Backspace);
    assert_eq!(h.shows("ic").await, NOTHING);
    // A key held down: the keyboard repeating it is not told.
    h.types(1);
    assert_eq!(h.shows("oooo").await, NOTHING);
    assert_eq!(h.shows("ooo").await, NOTHING);
}

#[tokio::test(start_paused = true)]
async fn each_of_the_keys_pressed_at_once_is_echoed() {
    let mut h = typing(true, 40, 10).await;
    h.types(3);
    assert_eq!(h.shows("ls ").await, ["l, s, space"]);
}

#[tokio::test(start_paused = true)]
async fn the_end_of_a_command_typed_right_before_enter_is_not_read_with_what_it_writes() {
    let mut h = typing(false, 40, 10).await;
    h.types(1);
    assert_eq!(h.shows("l").await, NOTHING);
    h.types(1);
    h.key(KeyCause::Enter);
    assert_eq!(h.shows("s\r\nnotes.txt\r\n$ ").await, ["notes.txt $"]);
    // The terminal shows what was typed first, and what the command writes a moment later.
    h.types(2);
    h.key(KeyCause::Enter);
    assert_eq!(h.shows("ls").await, NOTHING);
    assert_eq!(h.shows("\r\nmusic\r\n$ ").await, ["music $"]);
    // Written over and over: the rows of a bar.
    h.types(2);
    h.key(KeyCause::Enter);
    let said = h.shows("cp\r\nCopying [####      ] 40%").await;
    assert!(!said.iter().any(|s| s.contains("cp")), "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn the_end_of_a_command_is_told_from_its_output_on_a_screen_that_scrolled() {
    let mut h = typing(false, 40, 5).await;
    h.key(KeyCause::Enter);
    h.shows("\r\none\r\ntwo\r\n$ ").await;
    h.types(2);
    h.key(KeyCause::Enter);
    assert_eq!(h.shows("ls\r\nthree\r\n$ ").await, ["three $"]);
}

#[tokio::test(start_paused = true)]
async fn what_is_typed_while_a_command_writes_is_not_read_with_its_output() {
    let mut h = typing(false, 40, 10).await;
    h.key(KeyCause::Enter);
    h.shows("\r\n$ ").await;
    h.types(2);
    h.key(KeyCause::Enter);
    h.types(2);
    assert_eq!(h.shows("ls\r\nnotes.txt\r\n$ cd").await, ["notes.txt $"]);
}

#[tokio::test(start_paused = true)]
async fn what_is_typed_past_the_edge_of_the_terminal_is_typed_too() {
    let mut h = typing(false, 10, 6).await;
    h.types(7);
    assert_eq!(h.shows("abcdefg").await, NOTHING);
    for keys in ["h", "i", "jk", "l"] {
        h.types(keys.len());
        assert_eq!(h.shows(keys).await, NOTHING, "{keys}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_blank_at_the_edge_of_the_terminal_is_typed_too() {
    // The text of a terminal leaves out the blanks its rows end in: a row that is full looks shorter.
    for rows in [6, 3] {
        for bursts in [["abcdefg", " ", "hi", "j"], ["abcdef", "g h", "i", "j"], ["abcde", "f ", " ", "ij"], ["abcdefg ", "h", " ", "i"]] {
            let mut h = typing(false, 10, rows).await;
            for keys in bursts {
                h.types(keys.len());
                assert_eq!(h.shows(keys).await, NOTHING, "{keys:?} of {bursts:?} in {rows} rows");
            }
        }
    }
    let mut h = typing(true, 10, 6).await;
    // A program that takes the key and goes to the next row wrote no blanks up to the edge.
    h.types(1);
    assert_eq!(h.shows("\r\n").await, NOTHING);
    h.shows("$ ").await;
    h.types(6);
    h.shows("abcdef").await;
    h.types(3);
    assert_eq!(h.shows("g h").await, ["g, space, h"]);
}

#[tokio::test(start_paused = true)]
async fn what_was_not_typed_is_still_said() {
    let mut h = typing(false, 40, 10).await;
    // More than the key typed: a completion.
    h.types(1);
    assert_eq!(h.shows("git status").await, ["git status"]);
    // Tab completes.
    h.key(KeyCause::Focus);
    assert_eq!(h.shows(" --short").await, [" --short"]);
    // A password shows nothing; what comes after it is said whole.
    h.types(3);
    assert_eq!(h.shows("").await, NOTHING);
    h.key(KeyCause::Enter);
    assert_eq!(h.shows("\r\nok\r\n$ ").await, ["ok $"]);
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    assert_eq!(h.shows("ab").await, ["ab"], "a line of the history is no typing");
}

#[tokio::test(start_paused = true)]
async fn what_comes_after_a_password_is_no_typing() {
    let mut h = typing(true, 40, 10).await;
    h.key(KeyCause::Enter);
    h.shows("\r\nsecret: ").await;
    // The terminal shows nothing of it, not even that the line ended: what comes, comes right
    // there, and may be as short as what was typed.
    for answer in ["$ ", "no\r\n$ "] {
        for ago in [2000, 1600, 1200, 800, 400] {
            let at = Instant::now().checked_sub(Duration::from_millis(ago)).expect("the machine is up for longer");
            h.input.send(UserInput::Key { cause: KeyCause::Typing, at }).unwrap();
        }
        h.key(KeyCause::Enter);
        assert_eq!(h.shows(answer).await, [if answer == "$ " { "$" } else { "no $" }]);
        h.key(KeyCause::Enter);
        h.shows("\r\nsecret: ").await;
    }
}

#[tokio::test(start_paused = true)]
async fn what_answers_a_password_typed_fast_is_said() {
    let asks = || Front { name: "sudo".into(), shell: false, raw: false, echo: false };
    for echo in [true, false] {
        let mut h = typing(echo, 40, 10).await;
        for (answer, said) in [("$ ", "$"), ("no\r\n$ ", "no $")] {
            h.key(KeyCause::Enter);
            h.draws(b"\r\nsecret: ", asks()).await;
            tokio::time::sleep(Duration::from_millis(600)).await;
            // All of it within a moment, and the program does not even show that the line ended.
            h.types(5);
            h.key(KeyCause::Enter);
            assert_eq!(h.shows(answer).await, [said]);
        }
        // The shell shows what is typed again.
        h.types(2);
        assert_eq!(h.shows("ls").await, if echo { vec!["l, s"] } else { vec![] });
    }
}

impl Harness {
    /// The terminal says that its text is `text` and its caret at `caret`; what is said of it.
    async fn tells(&self, text: &str, caret: i32) -> Vec<String> {
        let before = self.said().len();
        self.provider.set_text(&node(TERMINAL), text, caret);
        self.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(TERMINAL), offset: caret }));
        tokio::time::sleep(Duration::from_millis(250)).await;
        self.said()[before..].to_vec()
    }
}

#[tokio::test(start_paused = true)]
async fn a_caret_that_is_told_ahead_of_the_text_does_not_make_typing_output() {
    let h = typing(false, 40, 10).await;
    let rows = "\n".repeat(8);
    let first = h.tells(&format!("files\n$ {rows}"), 8).await;
    assert_eq!(first, NOTHING);
    // The text was read, more was typed, then the caret was read: it points into the empty rows below.
    h.types(5);
    assert_eq!(h.tells(&format!("files\n$ ab{rows}"), 13).await, NOTHING);
    assert_eq!(h.tells(&format!("files\n$ abcde{rows}"), 13).await, NOTHING);
    // The same twice in a row, as far ahead both times.
    h.types(3);
    assert_eq!(h.tells(&format!("files\n$ abcdef{rows}"), 16).await, NOTHING);
    h.types(3);
    assert_eq!(h.tells(&format!("files\n$ abcdefghi{rows}"), 19).await, NOTHING);
    assert_eq!(h.tells(&format!("files\n$ abcde{rows}"), 13).await, NOTHING);
    // A blank at the end that the text leaves out.
    h.types(1);
    assert_eq!(h.tells(&format!("files\n$ abcde{rows}"), 14).await, NOTHING);
    h.types(2);
    assert_eq!(h.tells(&format!("files\n$ abcde fg{rows}"), 16).await, NOTHING);
}

#[tokio::test(start_paused = true)]
async fn a_caret_told_ahead_of_the_text_does_not_make_typing_past_the_edge_output() {
    let h = typing(false, 10, 10).await;
    let rows = "\n".repeat(8);
    assert_eq!(h.tells(&format!("files\n$ {rows}"), 8).await, NOTHING);
    h.types(8);
    assert_eq!(h.tells(&format!("files\n$ abcdef{rows}"), 16).await, NOTHING);
    h.types(6);
    assert_eq!(h.tells(&format!("files\n$ abcdefgh\nijkl{rows}"), 23).await, NOTHING);
    assert_eq!(h.tells(&format!("files\n$ abcdefgh\nijklmn{rows}"), 23).await, NOTHING);
}

#[tokio::test(start_paused = true)]
async fn whatever_is_typed_however_fast_nothing_is_said_with_echo_off() {
    // Always the same numbers, as if by chance.
    let mut seed = 104_729_u64;
    let mut any = |below: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % below
    };
    for _ in 0..40 {
        let (columns, rows) = (12 + any(40), 3 + any(8));
        let mut h = typing(false, columns, rows).await;
        let before = h.said().len();
        let (mut typed, mut shown) = (String::new(), 0);
        for _ in 0..25 {
            for _ in 0..any(5) {
                typed.push(['a', 'b', 'c', ' ', 'e', 'ş', '1', '-', ',', '.'][any(10)]);
                h.types(1);
                tokio::time::sleep(Duration::from_millis(any(3) as u64 * 40)).await;
            }
            // The shell shows all of it, or not yet.
            let all = typed.chars().count();
            let now = if any(4) == 0 { shown + any(all - shown + 1) } else { all };
            let bytes: String = typed.chars().skip(shown).take(now - shown).collect();
            shown = now;
            h.draws(bytes.as_bytes(), shell()).await;
            tokio::time::sleep(Duration::from_millis(any(250) as u64)).await;
            assert_eq!(h.said()[before..], NOTHING, "{columns} columns, {rows} rows, {:?}", typed.chars().take(shown).collect::<String>());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_long_command_drawn_anew_is_passed_over_in_all_its_rows() {
    let mut h = typing(false, 20, 10).await;
    h.key(KeyCause::Shortcut);
    h.shows("\r\x1b[K(search)`ec': echo a long one").await;
    h.key(KeyCause::Enter);
    assert_eq!(h.shows("\x1b[A\r\x1b[J$ echo a long one here\r\na long one here\r\n$ ").await, ["a long one here $"]);
}

#[tokio::test(start_paused = true)]
async fn the_auri_cursor_goes_to_the_last_line_with_text_of_a_terminal() {
    let mut h = typing(false, 40, 10).await;
    // Rows are empty below the prompt.
    assert_eq!(h.command("review.end", 1).await, "$");
    h.command("review.home", 1).await;
    h.shows("\x1b[H\x1b[2Jlast words\r\n\r\n").await;
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(h.command("review.end", 1).await, "last words");
}
