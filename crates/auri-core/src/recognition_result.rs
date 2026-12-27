//! The text of a recognition result, as NVDA lays it out (its
//! `LinesWordsResult`): the words of a line joined by a space, each line
//! ended by a line feed; where each word is on the screen is kept, so that
//! the word at the caret can be clicked.

use auri_ax::Rect;

/// A word as it was recognized: its text and where it is on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognizedWord {
    pub text: String,
    pub rect: Rect,
}

/// A line of recognized words, left to right.
pub type RecognizedLine = Vec<RecognizedWord>;

/// A recognition result laid out as text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ResultText {
    chars: Vec<char>,
    /// Where each line starts, and where its line feed is.
    lines: Vec<(usize, usize)>,
    /// Where each word starts and ends in the text, and where it is on the screen.
    words: Vec<(usize, usize, Rect)>,
}

impl ResultText {
    pub(super) fn new(lines: &[RecognizedLine]) -> ResultText {
        let mut text = ResultText::default();
        for line in lines {
            let start = text.chars.len();
            for (i, word) in line.iter().enumerate() {
                if i > 0 {
                    text.chars.push(' ');
                }
                let at = text.chars.len();
                text.chars.extend(word.text.chars());
                text.words.push((at, text.chars.len(), word.rect));
            }
            text.lines.push((start, text.chars.len()));
            text.chars.push('\n');
        }
        text
    }

    /// The last offset the caret can be at: the line feed of the last line.
    pub(super) fn last(&self) -> usize {
        self.chars.len().saturating_sub(1)
    }

    /// The line `offset` is in.
    pub(super) fn line_of(&self, offset: usize) -> usize {
        self.lines.iter().rposition(|(start, _)| *start <= offset).unwrap_or(0)
    }

    pub(super) fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Where line `line` starts and where its line feed is.
    pub(super) fn line_bounds(&self, line: usize) -> Option<(usize, usize)> {
        self.lines.get(line).copied()
    }

    /// The text of line `line`, without its line feed.
    pub(super) fn line_text(&self, line: usize) -> String {
        self.lines.get(line).map(|(start, end)| self.chars[*start..*end].iter().collect()).unwrap_or_default()
    }

    /// Every line's text.
    pub(super) fn line_texts(&self) -> Vec<String> {
        (0..self.lines.len()).map(|line| self.line_text(line)).collect()
    }

    pub(super) fn character(&self, offset: usize) -> Option<char> {
        self.chars.get(offset).copied()
    }

    /// The word `offset` is in; `None` between words.
    fn word_index(&self, offset: usize) -> Option<usize> {
        self.words.iter().position(|(start, end, _)| *start <= offset && offset < *end)
    }

    /// The text of the word at `offset`, or of the space or line end there.
    pub(super) fn word_text(&self, offset: usize) -> String {
        match self.word_index(offset) {
            Some(i) => self.chars[self.words[i].0..self.words[i].1].iter().collect(),
            None => self.character(offset).map(String::from).unwrap_or_default(),
        }
    }

    /// Where the next word starts after `offset`; `None` after the last.
    pub(super) fn next_word(&self, offset: usize) -> Option<usize> {
        self.words.iter().map(|(start, _, _)| *start).find(|start| *start > offset)
    }

    /// Where the word the caret is in starts, or, at its start, the word
    /// before; `None` before the first.
    pub(super) fn previous_word(&self, offset: usize) -> Option<usize> {
        self.words.iter().map(|(start, _, _)| *start).rfind(|start| *start < offset)
    }

    /// Where the word at `offset` is on the screen; `None` between words.
    pub(super) fn word_rect(&self, offset: usize) -> Option<Rect> {
        self.word_index(offset).map(|i| self.words[i].2)
    }

    /// The offset in this text of the place `offset` was at in `before`: the
    /// same line and column, as far as there are (NVDA keeps its bookmark).
    pub(super) fn same_place(&self, before: &ResultText, offset: usize) -> usize {
        let line = before.line_of(offset);
        let column = offset - before.lines.get(line).map_or(0, |(start, _)| *start);
        match self.lines.get(line.min(self.lines.len().saturating_sub(1))) {
            Some((start, end)) => (start + column).min(*end),
            None => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, x: i32) -> RecognizedWord {
        RecognizedWord { text: text.into(), rect: Rect::new(x, 0, 10, 10) }
    }

    fn sample() -> ResultText {
        ResultText::new(&[vec![word("Save", 0), word("file", 50)], vec![word("Cancel", 0)]])
    }

    #[test]
    fn lines_of_words_are_text_as_nvda_lays_them_out() {
        let t = sample();
        assert_eq!(t.line_texts(), ["Save file", "Cancel"]);
        assert_eq!((t.line_count(), t.last()), (2, 16));
        assert_eq!((t.line_of(9), t.line_of(10), t.character(9)), (0, 1, Some('\n')));
        assert_eq!((t.word_text(6), t.word_text(4)), ("file".to_string(), " ".to_string()));
        assert_eq!(t.word_rect(5), Some(Rect::new(50, 0, 10, 10)));
        assert_eq!(t.word_rect(4), None);
        assert_eq!(ResultText::new(&[]).line_texts(), Vec::<String>::new());
    }

    #[test]
    fn words_are_gone_through_across_lines() {
        let t = sample();
        assert_eq!((t.next_word(0), t.next_word(5), t.next_word(10)), (Some(5), Some(10), None));
        assert_eq!((t.previous_word(10), t.previous_word(5), t.previous_word(0)), (Some(5), Some(0), None));
        // Inside a word: to its start.
        assert_eq!(t.previous_word(6), Some(5));
        // From the line end, back to the start of the word before it.
        assert_eq!(t.previous_word(9), Some(5));
    }

    #[test]
    fn a_new_result_keeps_the_place() {
        let (before, after) = (sample(), ResultText::new(&[vec![word("Save", 0)], vec![word("Cancelled", 0)]]));
        assert_eq!(after.same_place(&before, 12), 7);
        assert_eq!(after.same_place(&before, 7), 4, "past the end of the shorter line: at its end");
    }
}
