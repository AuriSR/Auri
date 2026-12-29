//! The cursor a program draws itself: many hide the terminal's, and light up
//! the place in their line where it would stand. For what reads the screen
//! it is the cursor; taken for a bar that goes from place to place, the
//! whole line would be read with every key. A place lit alone may be other
//! things as well (the mark of a box to tick, a letter in a title): it is
//! the cursor once it went with what was typed or erased.

use crate::cell::{Cell, Ground, Style};
use crate::erased::without;
use crate::frame::{Frame, Line};
use crate::tracker::{Key, Tracker};

/// The places of `line` that stand alone on a ground of their own, what is
/// beside them on both sides having the same: the first column and how many.
fn lone(line: &Line) -> Vec<(usize, usize)> {
    let ground = |column: usize| if column < line.width() { line.style(column).ground() } else { Style::default().ground() };
    let mut parts: Vec<(usize, usize, Ground)> = Vec::new();
    for column in 0..=line.width() {
        let ground = ground(column);
        match parts.last_mut() {
            Some((_, end, last)) if *last == ground => *end = column + 1,
            _ => parts.push((column, column + 1, ground)),
        }
    }
    let one = |(from, to): (usize, usize)| to == from + 1 || (to == from + 2 && line.at(from + 1) == Cell::TAIL);
    (0..parts.len().saturating_sub(1))
        .filter(|at| one((parts[*at].0, parts[*at].1)))
        // At the start of the row there is one side alone: what is not lit there is no cursor before a bar.
        .filter(|at| at.checked_sub(1).map_or(parts[*at].2 != Style::default().ground(), |before| parts[before].2 == parts[at + 1].2))
        .map(|at| (parts[at].0, parts[at].1))
        .collect()
}

impl Frame {
    /// True when the terminal's cursor does not show.
    pub(crate) fn hides_cursor(&self) -> bool {
        !self.cursor_visible || self.own_cursor
    }

    /// Takes the one place of the screen that is lit alone for the cursor,
    /// where the terminal's does not show; of several, the one in the row it
    /// was in `last`. One that blinks is where it was while nothing else of
    /// the screen changes.
    pub(crate) fn with_own_cursor(mut self, last: Option<&Frame>) -> Frame {
        if self.cursor_visible || !self.styled {
            return self;
        }
        let lit = |row: usize| lone(&self.lines[row]).into_iter().map(move |(from, to)| (row, from, to));
        let mut found: Vec<(usize, usize, usize)> = (0..self.lines.len()).flat_map(lit).collect();
        let last = last.filter(|last| last.own_cursor);
        if let Some(last) = last.filter(|_| found.len() > 1) {
            found.retain(|(row, ..)| *row == last.cursor.0 as usize);
        }
        if let [(row, from, to)] = found[..] {
            let beside = if from > 0 { self.lines[row].style(from - 1) } else { self.lines[row].style(to) };
            self.lines[row].plain_at(from, to, beside);
            self.cursor = (row as u16, from as u16);
        } else if let Some(last) = last.filter(|last| last.same_text(&self)) {
            self.cursor = last.cursor;
        } else {
            return self;
        }
        self.cursor_visible = true;
        self.own_cursor = true;
        self
    }

    /// The same characters at the same places.
    pub(crate) fn same_text(&self, other: &Frame) -> bool {
        self.lines.len() == other.lines.len() && self.lines.iter().zip(&other.lines).all(|(a, b)| a.same_text(b))
    }
}

/// True when the cursor of the program went from `old` to `new` as a cursor
/// does that `keys` keys typed at, or one that takes characters away.
fn went_with_the_text(old: &Frame, new: &Frame, key: Key, keys: usize) -> bool {
    let ((row, was), (now, is)) = ((old.cursor.0 as usize, old.cursor.1 as usize), (new.cursor.0 as usize, new.cursor.1 as usize));
    let (Some(before), Some(after)) = (old.line(row), new.line(row)) else { return false };
    let up_to = |column: usize| (0..column).all(|c| before.at(c) == after.at(c));
    old.own_cursor
        && new.own_cursor
        && row == now
        && match key {
            Key::Typing(_) => is > was && is - was <= 2 * keys && up_to(was),
            Key::Erase => is < was && up_to(is),
            Key::Delete => is == was && without(before, after, is, 1),
            _ => false,
        }
}

impl Tracker {
    /// The frames as they are with the cursor the program draws, once it is
    /// known to draw one; `last` is the one before, `new` the one seen now.
    pub(crate) fn cursor_found(&mut self, last: &mut Option<Frame>, new: Frame) -> Frame {
        // That the cursor does not show, where that is only guessed, was as true a moment ago.
        if new.cursor_guessed && !new.cursor_visible {
            for old in last.iter_mut().chain(self.base.as_mut()).filter(|old| old.cursor_guessed && !old.own_cursor) {
                old.cursor_visible = false;
            }
        }
        if !self.draws_cursor && !new.cursor_visible {
            let writes = self.key.filter(|(key, _)| matches!(key, Key::Typing(_) | Key::Erase | Key::Delete));
            if let (Some((key, _)), Some(old)) = (writes, last.as_ref()) {
                let (old, new) = (old.clone().with_own_cursor(None), new.clone().with_own_cursor(None));
                if went_with_the_text(&old, &new, key, self.keys) {
                    self.draws_cursor = true;
                    *last = Some(old);
                    self.base = self.base.take().map(|base| base.with_own_cursor(None));
                }
            }
        }
        if self.draws_cursor {
            new.with_own_cursor(last.as_ref())
        } else {
            new
        }
    }
}

impl Line {
    /// The same characters at the same places, whatever blanks either ends in.
    pub(crate) fn same_text(&self, other: &Line) -> bool {
        (0..self.width().max(other.width())).all(|column| self.at(column) == other.at(column))
    }

    /// The places `from..to` stand on what is beside them: what lit them up is the cursor.
    fn plain_at(&mut self, from: usize, to: usize, beside: Style) {
        let styles: Vec<Style> = (0..self.width())
            .map(|column| match self.style(column) {
                _ if !(from..to).contains(&column) => self.style(column),
                _ if self.at(column) == ' ' => beside.of_a_blank(),
                style => {
                    Style { bg: beside.bg, flags: style.flags & !Style::INVERSE, fg: if style.has(Style::INVERSE) { style.fg } else { beside.fg } }
                }
            })
            .collect();
        self.set_styles(&styles);
    }

    /// Give the row these styles, a style for each column; the blanks it ends in that show nothing are left out.
    pub(crate) fn set_styles(&mut self, styles: &[Style]) {
        let keep = (0..self.width()).rev().find(|c| self.at(*c) != ' ' || styles[*c] != Style::default()).map_or(0, |last| last + 1);
        self.cells.truncate(keep);
        self.runs.clear();
        for (column, style) in styles[..keep].iter().enumerate() {
            if self.runs.last().map_or(*style != Style::default(), |(_, last)| last != style) {
                self.runs.push((column as u16, *style));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Emulator;

    fn frame(bytes: &str) -> Frame {
        let mut emulator = Emulator::new(30, 4);
        emulator.write(b"\x1b[?25l");
        emulator.write(bytes.as_bytes());
        Frame::of(emulator.screen())
    }

    #[test]
    fn the_place_lit_alone_is_the_cursor() {
        let plain = frame("│ > hello   │\r\n  ? help");
        for (drawn, at) in [
            ("│ > hello\x1b[7m \x1b[m  │\r\n  ? help", 9),
            ("│ > h\x1b[7me\x1b[mllo   │\r\n  ? help", 5),
            ("│ > \x1b[7mh\x1b[mello   │\r\n  ? help", 4),
        ] {
            let found = frame(drawn).with_own_cursor(None);
            assert!(found.cursor_visible && found.own_cursor, "{drawn:?}");
            assert_eq!(found.cursor, (0, at), "{drawn:?}");
            // Nothing is lit any more: the row is as it would be with the terminal's cursor.
            assert_eq!(found.lines, plain.lines, "{drawn:?}");
        }
        // A character two columns wide, and one that ends its row.
        assert_eq!(frame("> \x1b[7m漢\x1b[m字").with_own_cursor(None).cursor, (0, 2));
        assert_eq!(frame("> ab\x1b[7m \x1b[m").with_own_cursor(None).cursor, (0, 4));
        // On a ground of the program's own.
        let grey = frame("\x1b[48;5;236m > ab\x1b[7m \x1b[27m    \x1b[m").with_own_cursor(None);
        assert_eq!((grey.cursor, grey.lines[0].runs.len()), ((0, 5), 1));
    }

    #[test]
    fn a_bar_is_no_cursor_and_neither_is_one_of_many() {
        for drawn in ["\x1b[7mone\x1b[m two", "\x1b[7ma\x1b[m b \x1b[7mc\x1b[m", "plain", " \x1b[41ma\x1b[7m \x1b[m b"] {
            let frame = frame(drawn);
            assert_eq!(frame.clone().with_own_cursor(None), frame, "{drawn:?}");
        }
        // The terminal's own shows.
        let shown = frame("ab\x1b[7m \x1b[m\x1b[?25h");
        assert!(!shown.with_own_cursor(None).own_cursor);
    }

    #[test]
    fn one_that_blinks_is_where_it_was() {
        let lit = frame("> ab\x1b[7m \x1b[m").with_own_cursor(None);
        assert_eq!(frame("> ab").with_own_cursor(Some(&lit)), lit);
        assert!(!frame("> abc").with_own_cursor(Some(&lit)).own_cursor);
    }
}
