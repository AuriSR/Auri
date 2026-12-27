//! Characters, words, and paragraphs inside a piece of text.

/// A half-open range of character offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub start: usize,
    pub end: usize,
}

impl Range {
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Number of characters.
pub fn char_len(text: &str) -> usize {
    text.chars().count()
}

/// The character at a character offset.
pub fn char_at(text: &str, offset: usize) -> Option<char> {
    text.chars().nth(offset)
}

/// The characters in `start..end` (character offsets, clamped).
pub fn slice(text: &str, start: usize, end: usize) -> &str {
    let mut bounds = text.char_indices().map(|(b, _)| b).chain(std::iter::once(text.len()));
    let from = bounds.by_ref().nth(start).unwrap_or(text.len());
    if end <= start {
        return &text[from..from];
    }
    let to = bounds.nth(end - start - 1).unwrap_or(text.len());
    &text[from..to]
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Word,
    Space,
    Other,
}

fn class(c: char) -> Class {
    if c.is_alphanumeric() || c == '_' || c == '\'' || c == '\u{2019}' {
        Class::Word
    } else if c.is_whitespace() {
        Class::Space
    } else {
        Class::Other
    }
}

/// The word at `offset`: a run of word characters, or a run of punctuation.
/// On white space, the word that follows it (what a caret landing there is
/// about to enter); at the end, an empty range.
pub fn word_at(text: &str, offset: usize) -> Range {
    let chars: Vec<char> = text.chars().collect();
    let mut start = offset.min(chars.len());
    while start < chars.len() && class(chars[start]) == Class::Space {
        start += 1;
    }
    if start >= chars.len() {
        return Range { start: chars.len(), end: chars.len() };
    }
    let kind = class(chars[start]);
    let mut begin = start;
    while begin > 0 && class(chars[begin - 1]) == kind {
        begin -= 1;
    }
    let mut end = start;
    while end < chars.len() && class(chars[end]) == kind {
        end += 1;
    }
    Range { start: begin, end }
}

/// A letter, a digit, a mark or the punctuation that joins words (the
/// underscore): what a word is written with.
fn is_word_character(c: char) -> bool {
    c.is_alphanumeric() || is_mark(c) || matches!(c, '_' | '\u{203f}' | '\u{2040}' | '\u{2054}' | '\u{fe33}' | '\u{fe34}' | '\u{fe4d}'..='\u{fe4f}' | '\u{ff3f}')
}

/// A mark that goes with the character before it (accents, the selector of an emoji's form, a keycap).
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{483}'..='\u{489}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe00}'..='\u{fe0f}' | '\u{fe20}'..='\u{fe2f}')
}

/// Punctuation, and the symbols a path, an option or an address is written
/// with (mathematical, currency and modifier symbols): never the
/// punctuation that joins words.
fn is_path_punctuation(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_punctuation() && c != '_';
    }
    matches!(c,
        '\u{a1}'..='\u{a5}' | '\u{a7}' | '\u{a8}' | '\u{ab}' | '\u{ac}' | '\u{af}' | '\u{b1}' | '\u{b4}' | '\u{b6}'..='\u{b8}' | '\u{bb}' | '\u{bf}' | '\u{d7}' | '\u{f7}'
        | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{203e}' | '\u{2041}'..='\u{2053}' | '\u{2055}'..='\u{205e}'
        | '\u{20a0}'..='\u{20c0}' | '\u{2190}'..='\u{2194}' | '\u{2200}'..='\u{22ff}'
        | '\u{3001}'..='\u{3003}' | '\u{3008}'..='\u{3011}' | '\u{3014}'..='\u{301f}'
        | '\u{ff01}'..='\u{ff0f}' | '\u{ff1a}'..='\u{ff20}' | '\u{ff3b}'..='\u{ff3e}' | '\u{ff40}' | '\u{ff5b}'..='\u{ff65}')
}

/// Path punctuation, or a mark or format character, which stay with the
/// character before them. A zero-width space is none: a word ends there.
pub fn is_punctuation_run(c: char) -> bool {
    is_path_punctuation(c) || is_mark(c) || matches!(c, '\u{ad}' | '\u{200c}'..='\u{200f}' | '\u{2060}'..='\u{2064}' | '\u{feff}')
}

/// The words of a line as NVDA has them, by character offsets.
struct Words {
    chars: Vec<char>,
    /// Where each segment of the Unicode word rules starts, and the end of the line.
    bounds: Vec<usize>,
}

impl Words {
    fn new(line: &str) -> Words {
        use unicode_segmentation::UnicodeSegmentation;
        // NVDA's words take a NUL and a no-break space for a space.
        let text: String = line.chars().map(|c| if matches!(c, '\0' | '\u{a0}') { ' ' } else { c }).collect();
        let mut bounds = vec![0];
        for segment in text.split_word_bounds() {
            bounds.push(bounds[bounds.len() - 1] + segment.chars().count());
        }
        Words { chars: text.chars().collect(), bounds }
    }

    fn blank(&self, from: usize, to: usize) -> bool {
        from < to && self.chars[from..to].iter().all(|c| c.is_whitespace())
    }

    /// NVDA's `calculateWordOffsets`: the segment of the Unicode word rules
    /// that holds `offset`, with the white space after it; on white space,
    /// the word before it with that space.
    fn plain(&self, offset: usize) -> Range {
        let b = &self.bounds;
        let at = b.partition_point(|start| *start <= offset) - 1;
        let (mut start, mut prefix_end, mut end) = (at, at + 1, at + 1);
        while b[start] > 0 && self.blank(b[start], b[prefix_end]) {
            prefix_end = start;
            start -= 1;
        }
        while end + 1 < b.len() && self.blank(b[end], b[end + 1]) {
            end += 1;
        }
        Range { start: b[start], end: b[end] }
    }

    /// Where the punctuation at `index` ends, with the spaces after it, as a word keeps its own.
    fn punctuation_end(&self, mut index: usize) -> usize {
        while index < self.chars.len() && is_punctuation_run(self.chars[index]) {
            index += 1;
        }
        while index < self.chars.len() && self.chars[index].is_whitespace() {
            index += 1;
        }
        index
    }
}

/// The word at `offset` of `line` as NVDA has it where it reads a Linux
/// application: the word of the Unicode rules with the white space after it
/// (NVDA's `calculateWordOffsets`), and the punctuation written onto a word
/// with that word, as the spaces after a word are (word movement stops at
/// the end of a word, on the comma or slash after it, which the Unicode
/// rules make a word of its own). Empty at the end of the line and past it.
///
/// `joins_marks` false leaves the punctuation out: the word of the Unicode
/// rules alone.
pub fn word_unit_at(line: &str, offset: usize, joins_marks: bool) -> Range {
    let words = Words::new(line);
    let chars = &words.chars;
    if offset >= chars.len() {
        return Range { start: offset, end: offset };
    }
    let plain = words.plain(offset);
    if !joins_marks {
        return plain;
    }
    let (first, last) = (plain.start, plain.end);
    let mut word = plain;
    if is_path_punctuation(chars[first]) {
        let mut word_end = first;
        while word_end > 0 && is_punctuation_run(chars[word_end - 1]) {
            word_end -= 1;
        }
        if word_end > 0 && is_word_character(chars[word_end - 1]) {
            word = Range { start: words.plain(word_end - 1).start, end: words.punctuation_end(word_end) };
        }
    } else if is_word_character(chars[last - 1]) && last < chars.len() && is_path_punctuation(chars[last]) {
        word = Range { start: first, end: words.punctuation_end(last) };
    }
    // A word that leaves out its own offset: text split in a way not foreseen here.
    if word.start <= offset && offset < word.end {
        word
    } else {
        plain
    }
}

/// The paragraph (text between line breaks) containing `offset`, without its line break.
pub fn paragraph_at(text: &str, offset: usize) -> Range {
    let chars: Vec<char> = text.chars().collect();
    let at = offset.min(chars.len());
    let start = chars[..at].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    let end = chars[at..].iter().position(|c| *c == '\n').map_or(chars.len(), |i| at + i);
    Range { start, end }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_are_characters_not_bytes() {
        let t = "çay İçer misin";
        assert_eq!(char_len(t), 14);
        assert_eq!(char_at(t, 0), Some('ç'));
        assert_eq!(char_at(t, 4), Some('İ'));
        assert_eq!(slice(t, 4, 8), "İçer");
        assert_eq!(slice(t, 9, 99), "misin");
        assert_eq!(slice(t, 99, 120), "");
        assert_eq!(slice(t, 5, 5), "");
        assert_eq!(slice(t, 5, 2), "");
    }

    #[test]
    fn words() {
        let t = "Hi there, world_1!  ok";
        let w = |o| {
            let r = word_at(t, o);
            slice(t, r.start, r.end).to_string()
        };
        assert_eq!(w(0), "Hi");
        assert_eq!(w(1), "Hi");
        assert_eq!(w(2), "there", "on a space: the next word");
        assert_eq!(w(5), "there");
        assert_eq!(w(8), ",");
        assert_eq!(w(10), "world_1");
        assert_eq!(w(17), "!");
        assert_eq!(w(18), "ok");
        assert!(word_at(t, 22).is_empty());
        assert!(word_at(t, 99).is_empty());
        assert!(word_at("", 0).is_empty());
        assert_eq!(word_at("don't", 2), Range { start: 0, end: 5 });
    }

    const WORDS: &str = "foo bar, baz (qux) a.b end.";

    fn unit(text: &str, offset: usize, joins: bool) -> String {
        let r = word_unit_at(text, offset, joins);
        slice(text, r.start, r.end).to_string()
    }

    #[test]
    fn nvdas_word_is_the_word_with_the_spaces_after_it() {
        // Without joining (Qt): the words of the Unicode rules, a mark a word of its own.
        let w = |o| unit(WORDS, o, false);
        assert_eq!(w(0), "foo ");
        assert_eq!(w(3), "foo ", "on the space after a word: that word");
        assert_eq!(w(4), "bar");
        assert_eq!(w(7), ", ");
        assert_eq!(w(8), ", ");
        assert_eq!(w(9), "baz ");
        assert_eq!(w(13), "(");
        assert_eq!(w(14), "qux");
        assert_eq!(w(17), ") ");
        assert_eq!(w(19), "a.b ", "a full stop between letters ends no word");
        assert_eq!(w(23), "end");
        assert_eq!(w(26), ".");
        assert!(word_unit_at(WORDS, 27, false).is_empty());
        assert!(word_unit_at(WORDS, 99, false).is_empty());
        assert!(word_unit_at("", 0, true).is_empty());
        assert_eq!(unit(" foo", 0, true), " ", "white space nothing is before");
        assert_eq!(unit("a   b", 2, true), "a   ");
        assert_eq!(unit("don't know", 3, true), "don't ");
        assert_eq!(unit("a\u{a0}b", 0, true), "a\u{a0}", "a no-break space is a space");
        assert_eq!(word_unit_at("çay İçer", 5, true), Range { start: 4, end: 8 }, "offsets in characters");
    }

    #[test]
    fn punctuation_written_onto_a_word_goes_with_that_word() {
        let w = |o| unit(WORDS, o, true);
        assert_eq!(w(4), "bar, ");
        assert_eq!(w(7), "bar, ", "on the comma");
        assert_eq!(w(8), "bar, ", "on the space after it");
        assert_eq!(w(13), "(", "a mark before a word is a word of its own");
        assert_eq!(w(14), "qux) ");
        assert_eq!(w(17), "qux) ");
        assert_eq!(w(23), "end.");
        assert_eq!(w(26), "end.");
        // A path, read by word: each name with the slash after it.
        let path = "/usr/bin/bash --help";
        assert_eq!(unit(path, 0, true), "/");
        assert_eq!(unit(path, 1, true), "usr/");
        assert_eq!(unit(path, 4, true), "usr/");
        assert_eq!(unit(path, 5, true), "bin/");
        assert_eq!(unit(path, 9, true), "bash ");
        assert_eq!(unit(path, 14, true), "-", "marks no word is before: each by itself");
        assert_eq!(unit(path, 15, true), "-");
        assert_eq!(unit(path, 16, true), "help");
        // Several marks after a word.
        assert_eq!(unit("so?!  no", 2, true), "so?!  ");
        assert_eq!(unit("so?!  no", 3, true), "so?!  ");
    }

    #[test]
    fn paragraphs() {
        let t = "one\ntwo words\n\nfour";
        let p = |o| {
            let r = paragraph_at(t, o);
            slice(t, r.start, r.end).to_string()
        };
        assert_eq!(p(0), "one");
        assert_eq!(p(3), "one", "on the line break: the paragraph it ends");
        assert_eq!(p(4), "two words");
        assert_eq!(p(14), "");
        assert_eq!(p(15), "four");
        assert_eq!(p(99), "four");
    }
}
