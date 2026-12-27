//! Lines and words of a piece of a document.
//!
//! A document read through Auri's own position has no lines of its own: a
//! block of text is laid out here, as the established Windows screen reader
//! does it. A line ends where the text breaks, and otherwise at the last
//! place before a fixed width where a word or an object in the text starts.
//! Words are runs of letters and digits, or runs of punctuation; the blanks
//! after a word belong to it.
//!
//! Everything here counts characters and works on a slice of them.

use crate::Range;

/// The lines of `text`: one after the other, covering all of it, as the
/// established Windows screen reader lays them out. A line break ends its
/// line and belongs to it. A line longer than `width` ends at the last place
/// in it where it may: where a word starts after a blank, or at one of
/// `joints`, where an object in the text starts or ends; with none, at the
/// width. The blank before that place is the last of its line and counts.
/// Always at least one line, empty for an empty text.
pub fn lines(text: &[char], width: usize, joints: &[usize]) -> Vec<Range> {
    lines_broken_at(text, width, joints, &[])
}

/// The lines of `text` as [`lines`] lays them out, with a line starting also
/// at each of `breaks`: where a link, a control or any other object in the
/// text starts, when each is to start a line of its own (the established
/// Windows screen reader with its screen layout off). What comes after the
/// object, up to the next one, is still on its line. Blanks alone before the
/// first break are no line of their own.
pub fn lines_broken_at(text: &[char], width: usize, joints: &[usize], breaks: &[usize]) -> Vec<Range> {
    let width = width.max(1);
    let mut out: Vec<Range> = Vec::new();
    let mut start = 0;
    while start < text.len() {
        // Where the text itself breaks, or an object starts, at the latest.
        let hard = text[start..].iter().position(|c| *c == '\n').map_or(text.len(), |i| start + i + 1);
        let worded = |b: &usize| text[start..*b].iter().any(|c| !c.is_whitespace());
        let mut end = breaks.iter().copied().filter(|b| *b > start && *b < hard).filter(worded).min().unwrap_or(hard);
        if end - start > width {
            let limit = start + width;
            let word = (start + 1..=limit).rev().find(|i| text[i - 1].is_whitespace() && !text[*i].is_whitespace());
            let joint = joints.iter().copied().filter(|j| *j > start && *j <= limit).max();
            end = word.max(joint).unwrap_or(limit);
        }
        out.push(Range { start, end });
        start = end;
    }
    if out.is_empty() {
        out.push(Range { start: 0, end: 0 });
    }
    out
}

/// The sentences of `text`, one after the other, covering all of it, as
/// Unicode tells sentences apart (its annex 29, which the established
/// Windows screen reader asks of its platform): a sentence keeps the blanks
/// after it, and a line break ends one. Always at least one, empty for an
/// empty text.
pub fn sentences(text: &[char]) -> Vec<Range> {
    use unicode_segmentation::UnicodeSegmentation;
    let joined: String = text.iter().collect();
    let mut out = Vec::new();
    let mut start = 0;
    for sentence in joined.split_sentence_bounds() {
        let end = start + sentence.chars().count();
        out.push(Range { start, end });
        start = end;
    }
    if out.is_empty() {
        out.push(Range { start: 0, end: 0 });
    }
    out
}

/// The index of the line `offset` is on. The end of the text is on the last line.
pub fn line_of(lines: &[Range], offset: usize) -> usize {
    lines.iter().position(|l| offset < l.end).unwrap_or(lines.len().saturating_sub(1))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Blank,
    Word,
    Mark,
}

fn kind(c: char) -> Kind {
    if c.is_whitespace() {
        Kind::Blank
    } else if c.is_alphanumeric() || c == '_' || c == '\'' || c == '\u{2019}' {
        Kind::Word
    } else {
        Kind::Mark
    }
}

/// True when a word starts at `offset`.
pub fn word_starts_at(text: &[char], offset: usize) -> bool {
    match text.get(offset).map(|c| kind(*c)) {
        None | Some(Kind::Blank) => false,
        Some(k) => offset == 0 || kind(text[offset - 1]) != k,
    }
}

/// The start of the first word after `offset`.
pub fn next_word(text: &[char], offset: usize) -> Option<usize> {
    (offset + 1..text.len()).find(|i| word_starts_at(text, *i))
}

/// The start of the last word before `offset`.
pub fn previous_word(text: &[char], offset: usize) -> Option<usize> {
    (0..offset.min(text.len())).rev().find(|i| word_starts_at(text, *i))
}

/// The word `offset` is in or on: from its start to the start of the next
/// one, the blanks between included. In the blanks before the first word:
/// those blanks.
pub fn word_around(text: &[char], offset: usize) -> Range {
    let offset = offset.min(text.len());
    let start = if word_starts_at(text, offset) { offset } else { previous_word(text, offset).unwrap_or(0) };
    Range { start, end: next_word(text, start.max(offset)).unwrap_or(text.len()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    fn laid(s: &str, width: usize) -> Vec<String> {
        let c = chars(s);
        lines(&c, width, &[]).iter().map(|r| c[r.start..r.end].iter().collect()).collect()
    }

    #[test]
    fn lines_end_at_breaks_and_where_the_last_word_before_the_width_starts() {
        assert_eq!(laid("one two three four", 9), ["one two ", "three ", "four"]);
        assert_eq!(laid("one\ntwo", 80), ["one\n", "two"]);
        assert_eq!(laid("", 80), [""]);
        assert_eq!(laid("short", 80), ["short"]);
        // A word longer than a line is cut; nothing is lost.
        assert_eq!(laid("abcdefghij kl", 4), ["abcd", "efgh", "ij ", "kl"]);
        // The blank or the break that ends a line is a character of it, and counts.
        assert_eq!(laid("ab cd\nef", 6), ["ab cd\n", "ef"]);
        assert_eq!(laid("ab cd\nef", 5), ["ab ", "cd\n", "ef"]);
        assert_eq!(laid("ab cd ef", 5), ["ab ", "cd ef"]);
        // After a word as wide as the line, a blank before one more such
        // word is a line: what the established screen reader's own code
        // gives (a word of 100 characters, a blank, another of 100).
        assert_eq!(laid("abcd efgh", 4), ["abcd", " ", "efgh"]);
        assert_eq!(laid("abcd ef", 4), ["abcd", " ef"]);
        // A line with nothing in it is a line.
        assert_eq!(laid("one\n\ntwo", 80), ["one\n", "\n", "two"]);
        let text = "The quick brown fox jumps over the lazy dog. ".repeat(8);
        let c = chars(&text);
        let l = lines(&c, 100, &[]);
        assert!(l.iter().all(|r| r.len() <= 100 && !r.is_empty()));
        assert_eq!(l.first().unwrap().start, 0);
        assert_eq!(l.last().unwrap().end, c.len());
        assert!(l.windows(2).all(|w| w[0].end == w[1].start), "every character is on exactly one line");
    }

    #[test]
    fn a_long_line_may_end_where_an_object_in_it_starts_or_ends() {
        let c = chars("one two(three) four");
        let laid = |joints: &[usize]| -> Vec<String> { lines(&c, 10, joints).iter().map(|r| c[r.start..r.end].iter().collect()).collect() };
        assert_eq!(laid(&[]), ["one ", "two(three)", " four"]);
        assert_eq!(laid(&[8, 13]), ["one two(", "three) ", "four"]);
        // One past the width, or at the start of the line, ends nothing.
        assert_eq!(laid(&[0, 15]), ["one ", "two(three)", " four"]);
    }

    #[test]
    fn an_offset_is_on_one_line_and_the_end_is_on_the_last() {
        let c = chars("one two three four");
        let l = lines(&c, 9, &[]);
        assert_eq!(line_of(&l, 0), 0);
        assert_eq!(line_of(&l, 7), 0);
        assert_eq!(line_of(&l, 8), 1);
        assert_eq!(line_of(&l, c.len()), 2);
        assert_eq!(line_of(&lines(&[], 9, &[]), 0), 0);
    }

    #[test]
    fn words_are_runs_of_letters_or_of_marks() {
        let c = chars("foo bar, baz (qux) don't");
        let starts: Vec<usize> = (0..c.len()).filter(|i| word_starts_at(&c, *i)).collect();
        assert_eq!(starts, [0, 4, 7, 9, 13, 14, 17, 19]);
        assert_eq!(next_word(&c, 0), Some(4));
        assert_eq!(next_word(&c, 4), Some(7));
        assert_eq!(next_word(&c, 19), None);
        assert_eq!(previous_word(&c, 4), Some(0));
        assert_eq!(previous_word(&c, 5), Some(4));
        assert_eq!(previous_word(&c, 0), None);
        let word = |o: usize| -> String {
            let r = word_around(&c, o);
            c[r.start..r.end].iter().collect()
        };
        assert_eq!(word(0), "foo ");
        assert_eq!(word(5), "bar");
        assert_eq!(word(7), ", ");
        assert_eq!(word(3), "foo ");
        assert_eq!(word(20), "don't");
    }

    #[test]
    fn each_object_can_start_a_line_and_what_comes_after_it_is_on_that_line() {
        let c = chars("Read the manual, then go on.");
        let laid = |breaks: &[usize]| -> Vec<String> {
            lines_broken_at(&c, 100, &[], breaks).iter().map(|r| c[r.start..r.end].iter().collect()).collect()
        };
        assert_eq!(laid(&[9]), ["Read the ", "manual, then go on."]);
        assert_eq!(laid(&[9, 17]), ["Read the ", "manual, ", "then go on."]);
        assert_eq!(laid(&[]), ["Read the manual, then go on."]);
        // Breaks at the ends of the text, or twice, change nothing.
        assert_eq!(laid(&[0, 9, 9, 28]), ["Read the ", "manual, then go on."]);
        // Blanks between two links end the line of the first; before the first they are no line.
        let c = chars("Home Docs");
        assert_eq!(lines_broken_at(&c, 100, &[], &[0, 5]), [Range { start: 0, end: 5 }, Range { start: 5, end: 9 }]);
        let c = chars(" Home Docs");
        assert_eq!(lines_broken_at(&c, 100, &[], &[1, 6]), [Range { start: 0, end: 6 }, Range { start: 6, end: 10 }]);
        // A part longer than a line is laid out in lines as before.
        let c = chars("one two three four");
        assert_eq!(lines_broken_at(&c, 9, &[], &[8]).iter().map(|r| (r.start, r.end)).collect::<Vec<_>>(), [(0, 8), (8, 14), (14, 18)]);
        assert_eq!(lines_broken_at(&[], 9, &[], &[3]), [Range { start: 0, end: 0 }]);
    }

    #[test]
    fn sentences_cover_the_text_and_keep_their_blanks() {
        let c = chars("Browse mode is for reading. Focus mode is for typing! Is it? Yes");
        let s: Vec<String> = sentences(&c).iter().map(|r| c[r.start..r.end].iter().collect()).collect();
        assert_eq!(s, ["Browse mode is for reading. ", "Focus mode is for typing! ", "Is it? ", "Yes"]);
        // A dot inside a number or a name ends nothing.
        let c = chars("Version 2.5 is out. See example.com now.");
        assert_eq!(sentences(&c).len(), 2);
        assert_eq!(sentences(&[]), [Range { start: 0, end: 0 }]);
        // A line break ends a sentence.
        assert_eq!(sentences(&chars("one\ntwo")).len(), 2);
    }
}
