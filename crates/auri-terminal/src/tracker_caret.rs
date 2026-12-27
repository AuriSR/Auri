//! What is read where the cursor went in the text of a program.

use super::{Event, Tracker, Unit};
use crate::cell::Cell;
use crate::elements::pane;
use crate::erased::of_a_frame;
use crate::frame::Frame;
use crate::layout::Boxed;
use crate::widgets::classify;

/// True when the two places `from..to` of a row hold one wide character.
fn wide(frame: &Frame, row: usize, from: usize, to: usize) -> bool {
    to == from + 2 && frame.at(row, from + 1) == Cell::TAIL
}

impl Tracker {
    /// The line, when the cursor went to another row; a character when one
    /// place aside, else a word.
    pub(super) fn came_to(&self, prev: &Frame, new: &Frame, found: &[Boxed], changed: &[usize]) -> Event {
        let (was, is) = (prev.cursor, new.cursor);
        let (row, column) = (is.0 as usize, is.1 as usize);
        let (left, right) = pane(new, found, row, column);
        let unit = if was.0 != is.0 || changed.len() > 1 {
            Unit::Line
        } else if was.1.abs_diff(is.1) == 1 || wide(new, row, was.1.min(is.1) as usize, was.1.max(is.1) as usize) {
            Unit::Character
        } else {
            Unit::Word
        };
        let text = new.line(row).map_or(String::new(), |line| match unit {
            Unit::Line => {
                let text = line.text(left, right);
                // A row of a box to write in: its words, without the frame and the mark before them.
                if text.trim_start().starts_with(of_a_frame) {
                    classify(text.trim_matches(|c: char| c == ' ' || of_a_frame(c))).name
                } else {
                    text.trim_end().to_string()
                }
            }
            // A character with the marks joined to it, the two places of a wide one as one.
            Unit::Character => Some(line.text(column, column + 1)).filter(|c| !c.is_empty()).unwrap_or_else(|| " ".to_string()),
            Unit::Word => {
                let (left, right) = (left.min(column), right.max(column + 1));
                let blank = |c: usize| line.at(c).is_whitespace();
                let start = (left..=column).rev().take_while(|c| !blank(*c)).last().unwrap_or(column);
                let end = (start..right).find(|c| blank(*c)).unwrap_or(right);
                line.text(start, end)
            }
        });
        Event::Caret { unit, text }
    }
}
