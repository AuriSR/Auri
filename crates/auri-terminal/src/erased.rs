//! What Backspace and Delete took out of the text a program draws.

use crate::cell::Cell;
use crate::changes::own;
use crate::frame::{Frame, Line};
use crate::outside::Rows;
use crate::tracker::{Event, Key, Tracker, Unit, EXPLAINS};
use std::time::Duration;

fn blank(c: char) -> bool {
    c.is_whitespace() || c == Cell::TAIL
}

/// What the frame around a text is drawn with.
pub(crate) fn of_a_frame(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{257f}')
}

pub(crate) fn letter(c: char) -> bool {
    !blank(c) && !of_a_frame(c)
}

/// The columns `from..to`, with the blanks the row leaves out at its end.
fn stretch(line: &Line, from: usize, to: usize) -> String {
    line.text(from, to) + &" ".repeat(to.saturating_sub(from.max(line.width())))
}

/// The letters from the row `first` on, each with its place.
fn letters(frame: &Frame, first: usize) -> Vec<(char, usize, usize)> {
    let of =
        |(row, line): (usize, &Line)| line.cells.iter().enumerate().filter(|(_, c)| letter(**c)).map(|(at, c)| (*c, row, at)).collect::<Vec<_>>();
    frame.lines.iter().enumerate().skip(first).flat_map(of).collect()
}

/// What `more` holds from the row `first` on that `less` does not, when that
/// is all there is between them: a text parted into rows goes from row to
/// row as it gets shorter and longer. Empty where they differ in blanks alone.
pub(crate) fn beyond(more: &Frame, less: &Frame, first: usize) -> Option<String> {
    let (more_letters, less_letters) = (letters(more, first), letters(less, first));
    let count = more_letters.len().checked_sub(less_letters.len())?;
    let at = more_letters.iter().zip(&less_letters).take_while(|(a, b)| a.0 == b.0).count();
    if !more_letters[at + count..].iter().map(|l| l.0).eq(less_letters[at..].iter().map(|l| l.0)) {
        return None;
    }
    let Some((last, rest)) = more_letters[at..at + count].split_last() else { return Some(String::new()) };
    let begin = rest.first().unwrap_or(last);
    let rows = (begin.1..=last.1).map(|row| {
        let line = &more.lines[row];
        let from = if row == begin.1 { begin.2 } else { 0 };
        let to = if row == last.1 { last.2 + 1 } else { line.width() };
        line.text(from, to).trim_matches(|c| blank(c) || of_a_frame(c)).to_string()
    });
    Some(rows.collect::<Vec<_>>().join(" "))
}

fn caret(text: String) -> Event {
    let unit = if text.chars().count() <= 1 { Unit::Character } else { Unit::Word };
    Event::Caret { unit, text }
}

/// What Backspace took away, or, for Delete, what came to the cursor: where
/// there is a cursor, and the text before it is what it was.
pub(crate) fn erased(old: &Frame, new: &Frame, key: Option<Key>) -> Option<Event> {
    if !old.cursor_visible || !new.cursor_visible {
        return None;
    }
    let ((row, was), (now, is)) = ((old.cursor.0 as usize, old.cursor.1 as usize), (new.cursor.0 as usize, new.cursor.1 as usize));
    let (before, after) = (old.line(row)?, new.line(now)?);
    let same = row == now && (0..is).all(|column| before.at(column) == after.at(column));
    match key? {
        Key::Erase if same && is < was => Some(caret(stretch(before, is, was))),
        // The text is parted into rows: what went is told from all of it.
        Key::Erase if now <= row && old.cursor != new.cursor => {
            // Blanks alone: in a box the one between two rows. In an editor it may be a line
            // break that went, or nothing at all, and what is there now is read.
            let gone = beyond(old, new, now).filter(|gone| !gone.is_empty() || (new.own_cursor && !old.same_text(new)))?;
            Some(caret(if gone.is_empty() { " ".to_string() } else { gone }))
        }
        Key::Delete if same && is == was && !before.same_text(after) => {
            // At the end of the text there is nothing but what the program draws around it.
            let ends = !after.cells.iter().skip(is).any(|c| letter(*c));
            Some(caret(if ends { String::new() } else { after.text(is, is + 1) }))
        }
        _ => None,
    }
}

/// `after` is `before` without the columns `at..at + count`.
pub(crate) fn without(before: &Line, after: &Line, at: usize, count: usize) -> bool {
    let Some(last) = (0..before.width().max(after.width())).rev().find(|column| before.at(*column) != after.at(*column)) else { return false };
    let went = |column: usize| if column + count <= last { before.at(column + count) } else { ' ' };
    last + 1 >= at + count
        && (0..at).all(|column| before.at(column) == after.at(column))
        && (at..=last).all(|column| after.at(column) == went(column))
}

impl Tracker {
    /// The text of the terminal is `rows` now, right after a key that takes
    /// characters away; how they are drawn is not looked at yet. What the
    /// key took, when the text alone tells it: it is said at once, and the
    /// frame that comes later is compared with what is known then.
    pub fn erased_ahead(&mut self, rows: &Rows, now: Duration) -> Option<Event> {
        let (key, _) = self.key.filter(|(key, at)| matches!(key, Key::Erase | Key::Delete) && now.saturating_sub(*at) <= EXPLAINS)?;
        let last = self.last.as_ref().filter(|last| last.cursor_visible && own(last) && last.lines.len() == rows.lines.len())?;
        let (row, was) = (last.cursor.0 as usize, last.cursor.1 as usize);
        // What a program keeps in its last two rows (a ruler) goes with the text; the frame will tell of it.
        let others = |other: &usize| *other != row && *other + 2 < rows.lines.len();
        if (0..rows.lines.len()).filter(others).any(|other| !last.lines[other].same_text(&rows.lines[other])) {
            return None;
        }
        let (before, after) = (last.line(row)?, rows.lines.get(row)?);
        // No more than the keys took: a row the program is still drawing may lack any part of it.
        let taken =
            |from: usize, to: usize| before.cells.get(from..to).is_some_and(|c| c.iter().filter(|c| **c != Cell::TAIL).count() <= self.erases);
        let is = if key == Key::Delete {
            (1..=2 * self.erases).find(|count| taken(was, was + count) && without(before, after, was, *count)).map(|_| was)?
        } else {
            (1..=was.min(2 * self.erases))
                .find(|count| taken(was - count, was) && without(before, after, was - count, *count))
                .map(|count| was - count)?
        };
        if !last.own_cursor && rows.cursor != (row as u16, is as u16) {
            return None;
        }
        let mut next = last.clone();
        let styles = (0..after.width()).map(|column| before.style(column)).collect::<Vec<_>>();
        next.lines[row] = Line { runs: Vec::new(), wrapped: before.wrapped, ..after.clone() };
        next.lines[row].set_styles(&styles);
        next.cursor.1 = is as u16;
        let event = erased(last, &next, Some(key))?;
        self.last = Some(next);
        self.took();
        Some(event)
    }
}
