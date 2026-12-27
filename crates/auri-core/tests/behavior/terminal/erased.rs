//! Backspace and Delete in a program that draws the line the user writes in
//! itself, as the assistants for the command line do: what went, or came to
//! the cursor, is said, not the whole line, and as soon as the terminal
//! shows it.
use crate::support::terminal;
use terminal::*;
use crate::support::casts as support;
use support::Step;

/// The box with `text` in it and the cursor before its `at`-th character:
/// the program's own, or the terminal's.
fn drawn(text: &str, at: usize, own: bool) -> String {
    let (before, rest) = text.split_at(at);
    let under = rest.chars().next().unwrap_or(' ');
    let after: String = rest.chars().skip(1).collect();
    let pad = " ".repeat(30 - text.len());
    let line = if own { format!("{before}\x1b[7m{under}\x1b[27m{after}") } else { format!("{before}{under}{after}") };
    let cursor = if own { "\x1b[?25l".to_string() } else { format!("\x1b[?25h\x1b[3;{}H", 5 + at) };
    format!("\x1b[2;1H\x1b[J╭{0}╮\r\n│ > {line}{pad}│\r\n╰{0}╯\r\n  ? for help{cursor}", "─".repeat(34))
}

/// A terminal with such a program in front, `text` in its box and written with a key.
async fn writing(text: &str, own: bool) -> Harness {
    let mut h = start_with(40, 12, CoreConfig { announce_lifecycle: false, echo_characters: false, ..Default::default() }).await;
    h.key(KeyCause::Enter);
    let most = text.len() - 1;
    h.draws(drawn(&text[..most], most, own).as_bytes(), program("assistant")).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.key(KeyCause::Typing);
    h.draws(drawn(text, text.len(), own).as_bytes(), program("assistant")).await;
    h
}

impl Harness {
    /// What was said since `before`, `ms` milliseconds after the program drew `bytes`.
    async fn after(&mut self, before: usize, bytes: &str, ms: u64) -> Vec<String> {
        self.shows_now(bytes.as_bytes());
        tokio::time::sleep(Duration::from_millis(ms)).await;
        self.said()[before..].to_vec()
    }
}

#[tokio::test(start_paused = true)]
async fn what_is_typed_and_erased_in_a_box_is_not_read_as_a_line() {
    for name in ["ask", "ask_cursor"] {
        let cast = support::load(name);
        let mut h = start_with(cast.columns, cast.rows, CoreConfig { announce_lifecycle: false, echo_characters: false, ..Default::default() }).await;
        h.key(KeyCause::Enter);
        let mut said = Vec::new();
        for step in &cast.steps {
            let before = h.said().len();
            match step {
                Step::Key(key) => {
                    h.key(match key.as_str() {
                        "BackSpace" | "alt+BackSpace" => KeyCause::Backspace,
                        "Delete" => KeyCause::Delete,
                        "Home" | "End" => KeyCause::Move { unit: MoveUnit::LineEdge, select: false },
                        "Left" => KeyCause::Move { unit: MoveUnit::Character, select: false },
                        _ => KeyCause::Typing,
                    });
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                Step::Out(bytes) => h.draws(bytes, program("assistant")).await,
            }
            said.extend(h.said()[before..].to_vec());
        }
        let erased = ["d", "space", "d", "l", "r", "o", "l", "hallo", "a", "blank", "wld", "w", "o", "r", "space"];
        let at = said.iter().position(|s| s == "d").expect(name);
        assert_eq!(said[at..], [&erased[..], &["allo big a word that goes on to", "l"]].concat(), "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn what_a_key_took_is_said_before_the_program_is_done_drawing_and_once() {
    for own in [true, false] {
        let mut h = writing("hello there", own).await;
        let before = h.said().len();
        let asked = h.shown.lock().unwrap().asked.len();
        h.key(KeyCause::Backspace);
        tokio::time::sleep(Duration::from_millis(2)).await;
        assert_eq!(h.after(before, &drawn("hello ther", 10, own), 5).await, ["e"], "{own}");
        assert_eq!(h.shown.lock().unwrap().asked.len(), asked, "the colours were not waited for");
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(h.said()[before..], ["e"], "{own}: once");
        // In the middle of the text, then Delete there.
        h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
        h.draws(drawn("hello ther", 9, own).as_bytes(), program("assistant")).await;
        let before = h.said().len();
        h.key(KeyCause::Backspace);
        tokio::time::sleep(Duration::from_millis(2)).await;
        assert_eq!(h.after(before, &drawn("hello thr", 8, own), 5).await, ["e"], "{own}");
        tokio::time::sleep(Duration::from_secs(1)).await;
        h.key(KeyCause::Move { unit: MoveUnit::LineEdge, select: false });
        h.draws(drawn("hello thr", 0, own).as_bytes(), program("assistant")).await;
        let before = h.said().len();
        h.key(KeyCause::Delete);
        tokio::time::sleep(Duration::from_millis(2)).await;
        assert_eq!(h.after(before, &drawn("ello thr", 0, own), 5).await, ["e"], "{own}");
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(h.said()[before..], ["e"], "{own}: once");
    }
}

#[tokio::test(start_paused = true)]
async fn a_key_held_down_names_every_character() {
    for own in [true, false] {
        let text = "abcdefghijkl";
        let mut h = writing(text, own).await;
        let before = h.said().len();
        for left in (2..text.len()).rev() {
            h.key(KeyCause::Backspace);
            tokio::time::sleep(Duration::from_millis(10)).await;
            h.after(before, &drawn(&text[..left], left, own), 20).await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(h.said()[before..], ["l", "k", "j", "i", "h", "g", "f", "e", "d", "c"], "{own}");
    }
}

#[tokio::test(start_paused = true)]
async fn two_characters_gone_at_once_are_said_together() {
    let mut h = writing("hello", true).await;
    let before = h.said().len();
    h.key(KeyCause::Backspace);
    h.key(KeyCause::Backspace);
    tokio::time::sleep(Duration::from_millis(2)).await;
    h.after(before, &drawn("hel", 3, true), 1000).await;
    assert_eq!(h.said()[before..], ["lo"]);
}

#[tokio::test(start_paused = true)]
async fn a_row_the_program_is_still_drawing_is_not_taken_for_erased() {
    for half in ["\x1b[3;1H\x1b[K", "\x1b[3;1H\x1b[K│ > hel", "\x1b[3;1H\x1b[K│ > "] {
        let mut h = writing("hello there", true).await;
        let before = h.said().len();
        h.key(KeyCause::Backspace);
        tokio::time::sleep(Duration::from_millis(2)).await;
        assert!(h.after(before, half, 10).await.is_empty(), "{half:?}");
        h.after(before, &drawn("hello ther", 10, true), 1000).await;
        assert_eq!(h.said()[before..], ["e"], "{half:?}");
    }
}
