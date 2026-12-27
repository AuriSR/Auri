//! Whatever a program writes, the emulator keeps a screen and the tracker
//! says something of it without failing: bytes and escape sequences made
//! from a seed, with the terminal resized in between, and every frame
//! shown to a tracker that is told of keys.


use auri_terminal::{Emulator, Frame, Key, Tracker};
use std::time::Duration;

/// Numbers that look random and are the same on every run.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, most: u64) -> u64 {
        self.next() % most
    }
}

/// A piece of what a program may write: text, a control, or a sequence with numbers of any size.
fn piece(seeded: &mut Seeded, out: &mut Vec<u8>) {
    const TEXT: &[&str] = &[
        "a", "Z", " ", "[x] ", "( ) ", "< OK >", "é", "e\u{301}", "你", "好", "👍", "│", "─", "┌", "┐", "└", "┘", "█", "░", "50%", "\t", "\r", "\n",
        "\u{8}", "\u{7}",
    ];
    const FINAL: &[u8] = b"ABCDEFGHIJKLMPSTXZ@`abcdefghlmnrsu";
    const NUMBERS: &[u32] = &[0, 1, 2, 3, 5, 7, 24, 80, 132, 999, 1000, 65535, 4_000_000_000];
    match seeded.below(10) {
        0..=3 => out.extend_from_slice(TEXT[seeded.below(TEXT.len() as u64) as usize].as_bytes()),
        4..=6 => {
            out.extend_from_slice(b"\x1b[");
            if seeded.below(5) == 0 {
                out.push(b'?');
            }
            for index in 0..seeded.below(4) {
                if index > 0 {
                    out.push(if seeded.below(6) == 0 { b':' } else { b';' });
                }
                out.extend_from_slice(NUMBERS[seeded.below(NUMBERS.len() as u64) as usize].to_string().as_bytes());
            }
            out.push(FINAL[seeded.below(FINAL.len() as u64) as usize]);
        }
        7 => {
            let modes = [1049u32, 1047, 47, 25, 6, 7, 4, 2026, 1004];
            let mode = modes[seeded.below(modes.len() as u64) as usize];
            out.extend_from_slice(format!("\x1b[?{mode}{}", if seeded.below(2) == 0 { 'h' } else { 'l' }).as_bytes());
        }
        8 => {
            let escapes: [&[u8]; 10] =
                [b"\x1b7", b"\x1b8", b"\x1bD", b"\x1bE", b"\x1bM", b"\x1bH", b"\x1bc", b"\x1b(0", b"\x1b(B", b"\x1b]0;a;b\x07"];
            out.extend_from_slice(escapes[seeded.below(10) as usize]);
        }
        _ => out.push(seeded.below(256) as u8),
    }
}

#[test]
fn nothing_a_program_writes_makes_the_screen_or_the_tracker_fail() {
    assert!(!crate::support::all().is_empty(), "the recordings are there");
    for seed in 1..=40u64 {
        let mut seeded = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let sizes = [(80, 24), (1, 1), (2, 2), (200, 60), (5, 3), (40, 1), (1, 30)];
        let (columns, rows) = sizes[seed as usize % sizes.len()];
        let mut emulator = Emulator::new(columns, rows);
        let mut tracker = Tracker::new();
        let mut now = Duration::ZERO;
        for _ in 0..300 {
            let mut bytes = Vec::new();
            for _ in 0..seeded.below(40) {
                piece(&mut seeded, &mut bytes);
            }
            emulator.write(&bytes);
            if seeded.below(25) == 0 {
                let (columns, rows) = sizes[seeded.below(sizes.len() as u64) as usize];
                emulator.resize(columns, rows);
            }
            let frame = Frame::of(emulator.screen());
            let _ = (frame.text(), frame.caret());
            now += Duration::from_millis(seeded.below(900));
            if seeded.below(3) == 0 {
                let keys = [Key::Typing(None), Key::Typing(Some('a')), Key::Enter, Key::Tab, Key::Move, Key::Erase, Key::Delete, Key::Paste, Key::Other];
                tracker.key(keys[seeded.below(keys.len() as u64) as usize], now);
            }
            if seeded.below(20) == 0 {
                tracker.program(if seeded.below(2) == 0 { "bash" } else { "vim" });
            }
            let _ = tracker.frame(frame, now);
        }
    }
}

fn screen(columns: usize, rows: usize, bytes: &str) -> Emulator {
    let mut emulator = Emulator::new(columns, rows);
    emulator.write(bytes.as_bytes());
    emulator
}

#[test]
fn a_wide_character_beside_what_is_erased_stays_whole() {
    let erased = screen(20, 2, "ab你好\r\x1b[2X");
    assert_eq!(Frame::of(erased.screen()).row_text(0), "  你好");
    let deleted = screen(20, 2, "ab你好\r\x1b[2P");
    assert_eq!(Frame::of(deleted.screen()).row_text(0), "你好");
    // One that is cut through goes blank in both its places.
    let cut = screen(20, 2, "你好\r\x1b[1X");
    assert_eq!(Frame::of(cut.screen()).row_text(0), "  好");
}

#[test]
fn a_screen_of_nothing_but_corners_is_soon_looked_through() {
    let mut drawn = String::new();
    for row in 0..300 {
        drawn.push_str(&match row % 3 {
            0 => "+-".repeat(500),
            1 => "| ".repeat(500),
            _ => "+ ".repeat(500),
        });
    }
    let emulator = screen(1000, 300, &drawn);
    let started = std::time::Instant::now();
    let found = auri_terminal::boxes(&Frame::of(emulator.screen()));
    assert!(found.len() <= 256);
    assert!(started.elapsed() < Duration::from_secs(20), "took {:?}", started.elapsed());
}

#[test]
fn the_cursor_over_a_wide_character_reads_that_character() {
    let mut emulator = screen(20, 5, "\x1b[?1049h\x1b[H日本語 text\x1b[H");
    let mut tracker = Tracker::new();
    let _ = tracker.frame(Frame::of(emulator.screen()), Duration::from_secs(1));
    tracker.key(Key::Move, Duration::from_secs(5));
    emulator.write(b"\x1b[1;3H");
    let verdict = tracker.frame(Frame::of(emulator.screen()), Duration::from_millis(5100));
    assert_eq!(verdict.events, [auri_terminal::Event::Caret { unit: auri_terminal::Unit::Character, text: "本".into() }]);
    // To the end of a word and back to its start: the word, whole.
    tracker.key(Key::Move, Duration::from_secs(9));
    emulator.write(b"\x1b[1;8H");
    let verdict = tracker.frame(Frame::of(emulator.screen()), Duration::from_millis(9100));
    assert_eq!(verdict.events, [auri_terminal::Event::Caret { unit: auri_terminal::Unit::Word, text: "text".into() }]);
}

#[test]
fn a_bar_among_the_lines_a_command_wrote_is_read_with_them() {
    let mut emulator = screen(40, 6, "$ copy\r\nCopying ████░░░░ 50%");
    let mut tracker = Tracker::new();
    let _ = tracker.frame(Frame::of(emulator.screen()), Duration::from_secs(1));
    emulator.write("\rCopying ████████ 100%\r\nDone\r\n$ ".as_bytes());
    let verdict = tracker.frame(Frame::of(emulator.screen()), Duration::from_secs(9));
    assert!(verdict.lines && verdict.events.is_empty(), "{verdict:?}");
    // Alone, it is told as how far a task is.
    let mut emulator = screen(40, 6, "$ copy\r\nCopying ████░░░░ 50%");
    let mut tracker = Tracker::new();
    let _ = tracker.frame(Frame::of(emulator.screen()), Duration::from_secs(1));
    emulator.write("\rCopying ██████░░ 75%".as_bytes());
    let verdict = tracker.frame(Frame::of(emulator.screen()), Duration::from_secs(9));
    assert!(matches!(verdict.events[..], [auri_terminal::Event::Progress { percent, .. }] if percent == 75.0), "{verdict:?}");
}
