//! Tests of what is found between two looks at a terminal.
use super::*;
use auri_text::Range;

fn changed(old: &str, new: &str) -> Option<(usize, String, String)> {
    difference(&old.chars().collect::<Vec<_>>(), &new.chars().collect::<Vec<_>>())
}

#[test]
fn what_a_screen_gained_is_found_by_comparing_two_looks() {
    // A typed character; the rows below it are empty.
    assert_eq!(changed("$ \n\n\n", "$ e\n\n\n"), Some((2, String::new(), "e".into())));
    // A command ran: its output and the next prompt.
    assert_eq!(changed("$ echo hi\n\n\n", "$ echo hi\nhi\n$ \n"), Some((10, String::new(), "hi\n$ ".into())));
    // The screen was full and scrolled: only what is new at the bottom.
    assert_eq!(changed("a\nb\n$ ls", "b\n$ ls\none\n$ "), Some((7, String::new(), "one\n$ ".into())));
    // Erased.
    assert_eq!(changed("$ echo\n\n", "$ ech\n\n"), Some((5, "o".into(), String::new())));
    // A line of the history recalled over the one that was typed.
    assert_eq!(changed("$ ls\n", "$ pwd\n"), Some((2, "ls".into(), "pwd".into())));
    assert_eq!(changed("$ \n", "$ \n"), None);
    // Everything that was there scrolled away: what is there now, in whole lines, prompt included.
    assert_eq!(changed("$ seq 9\n\n\n", "7\n8\n9\n$ ").map(|(at, _, came)| (at, came)), Some((0, "7\n8\n9\n$ ".into())));
    // A pager scrolled one line forward, then one back: the line that came into view.
    let page = |from: u32| format!("{}\n:", (from..from + 8).map(|n| n.to_string()).collect::<Vec<_>>().join("\n"));
    assert_eq!(changed(&page(1), &page(2)).map(|(_, _, came)| came), Some("9".into()));
    assert_eq!(changed(&page(2), &page(1)).map(|(at, _, came)| (at, came)), Some((0, "1".into())));
    // The screen was cleared: the line that was drawn again.
    assert_eq!(changed("a\nb\n$ ls\n", "$ \n\n\n").map(|(at, _, came)| (at, came)), Some((0, "$ ".into())));
}

#[test]
fn a_screen_that_scrolled_away_whole() {
    let old = format!("$ seq 200{}", "\n".repeat(43));
    let new = format!("{}\n$ ", (157..=200).map(|n| n.to_string()).collect::<Vec<_>>().join("\n"));
    let (at, _, came) = changed(&old, &new).unwrap();
    assert_eq!((at, came.chars().count()), (0, new.chars().count()));
}

#[test]
fn the_line_around_a_place() {
    let text: Vec<char> = "one\ntwo\n".chars().collect();
    assert_eq!(line_around(&text, 5), Range { start: 4, end: 7 });
    assert_eq!(line_around(&text, 0), Range { start: 0, end: 3 });
    assert_eq!(line_around(&text, 8), Range { start: 8, end: 8 });
}

#[test]
fn codes_shown_as_text_are_noise() {
    assert!(is_noise("\u{1b}[A"));
    assert!(is_noise(" ^[OA "));
    assert!(is_noise("^[[A"));
    assert!(!is_noise("hello"));
}

#[test]
fn a_screen_of_many_alike_lines_is_compared_in_bounded_time() {
    // Forty thousand empty lines with a different end: every guess at how
    // far it scrolled agrees until the last line.
    let blank = "\n".repeat(40_000);
    let (old, new) = (format!("{blank}o\no"), format!("{blank}n\nn"));
    let started = std::time::Instant::now();
    let (at, went, came) = changed(&old, &new).unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(1), "took {:?}", started.elapsed());
    // Taken as redrawn: what is there now, in whole lines.
    assert_eq!((at, went.as_str(), came.as_str()), (40_000, "o\no", "n\nn"));
}

#[test]
fn a_long_screen_that_scrolled_is_still_found() {
    // Four hundred lines of a hundred characters, as a terminal window of 40,000 shows them.
    let line = |n: usize| format!("{n:03} {}", "x".repeat(95));
    let screen = |from: usize| (from..from + 400).map(line).collect::<Vec<_>>().join("\n");
    assert_eq!(changed(&screen(0), &screen(1)).map(|(_, _, came)| came), Some(line(400)));
}
