//! The word said after the caret moved by a word, as NVDA says it where it
//! reads a Linux application.
//!
//! NVDA reads the word at the caret. Where Control+Right leaves the caret
//! at the end of the word it moved over (GTK, Firefox, Chromium) that is
//! the word the caret passed, as it is the word the caret came to where
//! the key leaves it at the start of the next word (Qt, and every
//! application under Windows). Control+Left stops at the start of a word
//! everywhere.
//!
//! The word is NVDA's: with the white space after it, and the punctuation
//! written onto it, which is said as the symbol level has it and never
//! passed over. A word of one character is spelled, a mark by its name and
//! a capital told; any other is said as text is.
//!
//! Applications also stop inside what is one word here: at an apostrophe,
//! or after a word and again after the comma written onto it. NVDA would
//! say the whole word at each of these stops. Here only the piece the caret
//! passed or came to is said; and where that piece is nothing but the marks
//! of a word just said, it is said as they are inside the word (a comma is
//! heard at the symbol levels that say commas), not spelled.

use super::*;
use auri_ax::Toolkit;
use auri_text::word_unit_at;

/// A word of the text followed: where it starts in the text, and its characters.
struct Word {
    start: i32,
    text: String,
}

impl Word {
    fn end(&self) -> i32 {
        self.start + self.text.chars().count() as i32
    }
}

impl<P: Provider> Core<P> {
    /// NVDA's word at `offset` of the text followed.
    async fn word_unit(&mut self, offset: i32) -> Option<Word> {
        let line = self.line_at(offset).await?;
        let index = (offset - line.start).max(0) as usize;
        let r = word_unit_at(&line.text, index, true);
        Some(Word { start: line.start + r.start as i32, text: slice(&line.text, r.start, r.end).to_string() })
    }

    /// What to say after the caret moved by a word from `from` to `caret`.
    pub(super) async fn word_moved_to(&mut self, caret: i32, from: i32) -> String {
        let toolkit = self.text.as_ref().map(|t| t.toolkit).unwrap_or_default();
        let forward = caret > from;
        let stops_after_words = matches!(toolkit, Toolkit::Gtk3 | Toolkit::Gtk4 | Toolkit::Gecko | Toolkit::Chromium | Toolkit::WebKitGtk);
        // The word that holds the character before the caret, which a forward
        // movement has passed. Not when that character is a space: the caret
        // came past spaces to the start of a word, and the word at the caret
        // is the one to read.
        let mut passed = None;
        if stops_after_words && forward && caret > 0 {
            let before = match self.line_at(caret - 1).await {
                Some(line) => auri_text::char_at(&line.text, (caret - 1 - line.start).max(0) as usize),
                None => None,
            };
            match before {
                // Onto a new line, where one of these stops before going on
                // to the end of its first word: only the line break was passed.
                Some('\n' | '\r') => {
                    let _ = self.line_at(caret).await;
                    if let Some(t) = self.text.as_mut() {
                        t.said_word = None;
                    }
                    return self.msg(Message::Blank);
                }
                Some(c) if !c.is_whitespace() => passed = self.word_unit(caret - 1).await,
                _ => {}
            }
        }
        let was_passed = passed.is_some();
        let word = match passed {
            Some(word) => Some(word),
            None => self.word_unit(caret).await,
        };
        // The line remembered is the caret's again: what a deletion removes is told from it.
        let _ = self.line_at(caret).await;
        let last = self.text.as_ref().and_then(|t| t.said_word);
        let Some(word) = word else {
            if let Some(t) = self.text.as_mut() {
                t.said_word = None;
            }
            return self.msg(Message::Blank);
        };
        let (start, end) = (word.start, word.end());
        let came_before = self.text.as_ref().is_some_and(|t| t.came_to_word);
        if let Some(t) = self.text.as_mut() {
            t.said_word = Some((start, end));
            t.came_to_word = forward && !was_passed;
        }
        // The word the movement before this one said, the caret still in it.
        let again = last == Some((start, end)) && from != caret && (start..=end).contains(&from);
        // Passed from inside it, over nothing but the marks at its end: the word itself was behind the caret.
        let marks_passed = was_passed
            && !again
            && from > start
            && from < end
            && {
                let passed = slice(&word.text, (from - start) as usize, (caret - start).max(0) as usize).trim();
                !passed.is_empty() && passed.chars().all(auri_text::is_punctuation_run)
            };
        let (a, b) = match (was_passed, again) {
            (true, false) if marks_passed => (from, caret),
            // Passed: the whole word, or what was passed of it since it was said.
            (true, false) => (self.with_marks_before(start, from.max(last.map_or(from, |(_, said)| said))).await, end),
            // The word was said as the caret came to it, and the caret has
            // gone on inside it: an application that stops before words and
            // before the marks after them (LibreOffice, which says it is of a
            // toolkit that stops after words). What the caret is on now.
            (true, true) if came_before => (caret, end),
            (true, true) => (from, caret),
            // Come back into it: from the caret to where the caret was.
            (false, true) if !forward => (caret, from),
            // Come to: the word from the caret on, all of it at its start.
            (false, _) => (caret, end),
        };
        let before = if a < start {
            let line = self.line_at(a).await;
            line.map(|l| slice(&l.text, (a - l.start).max(0) as usize, (start - l.start).max(0) as usize).to_string()).unwrap_or_default()
        } else {
            String::new()
        };
        let _ = self.line_at(caret).await;
        let piece = format!("{before}{}", slice(&word.text, (a - start).max(0) as usize, (b - start).max(0) as usize));
        let piece = piece.as_str();
        // Nothing but the marks written onto a word: said as they are in the word.
        let marks = piece.trim();
        if marks_passed {
            // All that was passed: named, whatever the symbol level.
            return self.word_said(marks);
        }
        if a > start && !marks.is_empty() && marks.chars().all(auri_text::is_punctuation_run) {
            // At the user's symbol level, one mark too.
            return marks.to_string();
        }
        self.word_said(piece)
    }

    /// Where what was passed begins, for a word that starts at `start`: at
    /// the marks written right before it (an opening bracket, the dashes of
    /// an option), as far as the caret came from before them and they were not said
    /// with the word before (`from`). They are no
    /// part of NVDA's word, and a caret that stops only after words would
    /// pass them unsaid.
    async fn with_marks_before(&mut self, start: i32, from: i32) -> i32 {
        let Some(line) = self.line_at(start).await else { return start };
        let chars: Vec<char> = line.text.chars().collect();
        let mut at = start;
        while at > line.start && at > from && chars.get((at - 1 - line.start) as usize).is_some_and(|c| auri_text::is_punctuation_run(*c)) {
            at -= 1;
        }
        at
    }

    /// A word as NVDA says it (`speakTextInfo` by word): one character
    /// spelled, anything else as text, nothing at all "blank". What is
    /// selected or is no more is said so as well (`speakSelectionChange`).
    pub(in crate::core) fn word_said(&self, word: &str) -> String {
        let blank = word.chars().all(char::is_whitespace);
        let word = if blank { word } else { word.trim() };
        let mut chars = word.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if !matches!(c, '\n' | '\r') => self.char_name(c),
            _ if blank => self.msg(Message::Blank),
            _ => word.to_string(),
        }
    }
}
