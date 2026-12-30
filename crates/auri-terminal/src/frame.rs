//! A terminal's screen at one moment, as what reads it takes it: rows of
//! characters by column, how each is drawn, and where the cursor is.
//!
//! A frame is made from a [`Screen`] that Auri keeps itself, or from the
//! text a terminal emulator gives of its own, which says nothing of colours.

use crate::cell::{Cell, Style};
#[cfg(feature = "emulator")]
use crate::screen::Screen;

/// A row of a frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// The character of each column, without the unstyled blanks the row
    /// ends in; the second column of a wide character holds [`Cell::TAIL`].
    pub cells: Vec<char>,
    /// From which column on which style holds, in order. Empty: no style at all.
    pub runs: Vec<(u16, Style)>,
    /// The row goes on in the next one.
    pub wrapped: bool,
    /// Marks joined to the character of a column.
    pub joined: Vec<(u16, char)>,
}

impl Line {
    pub fn plain(text: &str) -> Line {
        Line { cells: text.chars().collect(), ..Line::default() }
    }

    /// The character of a column: a blank beyond what the row holds.
    pub fn at(&self, column: usize) -> char {
        self.cells.get(column).copied().unwrap_or(' ')
    }

    pub fn style(&self, column: usize) -> Style {
        let after = self.runs.partition_point(|(start, _)| *start as usize <= column);
        after.checked_sub(1).map_or(Style::default(), |i| self.runs[i].1)
    }

    /// How many columns the row holds anything in.
    pub fn width(&self) -> usize {
        self.cells.len()
    }

    pub fn is_blank(&self) -> bool {
        self.cells.iter().all(|c| *c == ' ' || *c == Cell::TAIL)
    }

    /// The text of the columns `from..to`, as it is read.
    pub fn text(&self, from: usize, to: usize) -> String {
        let mut out = String::new();
        let mut marks: Vec<(u16, char)> = self.joined.iter().copied().filter(|(at, _)| (from..to).contains(&(*at as usize))).collect();
        marks.sort_by_key(|(at, _)| *at);
        let mut next = 0;
        for (column, &c) in self.cells.iter().enumerate().take(to).skip(from) {
            while marks.get(next).is_some_and(|(at, _)| (*at as usize) < column) {
                next += 1;
            }
            if c == Cell::TAIL {
                continue;
            }
            out.push(c);
            while let Some((_, mark)) = marks.get(next).filter(|(at, _)| *at as usize == column) {
                out.push(*mark);
                next += 1;
            }
        }
        out
    }

    /// All of it, without the blanks it ends in.
    pub fn whole(&self) -> String {
        let mut text = self.text(0, self.cells.len());
        text.truncate(text.trim_end_matches(' ').len());
        text
    }

    /// The column of the `offset`-th character of [`Line::whole`].
    pub fn column_of(&self, offset: usize) -> usize {
        let mut seen = 0;
        for (column, c) in self.cells.iter().enumerate() {
            if *c == Cell::TAIL {
                continue;
            }
            if seen >= offset {
                return column;
            }
            seen += 1 + self.joined.iter().filter(|(at, _)| *at as usize == column).count();
        }
        self.cells.len() + offset.saturating_sub(seen)
    }

    /// How many characters of [`Line::whole`] lie before a column.
    pub fn offset_of(&self, column: usize) -> usize {
        let within = column.min(self.cells.len());
        let before = self.cells[..within].iter().filter(|c| **c != Cell::TAIL).count();
        before + self.joined.iter().filter(|(at, _)| (*at as usize) < within).count() + (column - within)
    }
}

/// A terminal's screen at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub columns: u16,
    pub lines: Vec<Line>,
    /// The row and the column of the cursor.
    pub cursor: (u16, u16),
    pub cursor_visible: bool,
    /// Whether the cursor shows is not known, and `cursor_visible` a guess.
    pub cursor_guessed: bool,
    /// The cursor is one the program draws: the terminal's own does not show.
    pub own_cursor: bool,
    /// A program has the screen to itself. `None` from a source that cannot tell.
    pub alternate: Option<bool>,
    /// A program that takes single keys is in front, and no shell: it may
    /// draw below the cursor what is not written line by line.
    pub drawn: bool,
    /// The frame says how characters are drawn. One made from text does not.
    pub styled: bool,
    /// Which line of all the terminal ever showed the first row is.
    pub first: u64,
}

impl Frame {
    /// What a screen shows now.
    #[cfg(feature = "emulator")]
    pub fn of(screen: &Screen) -> Frame {
        let lines = (0..screen.rows())
            .map(|r| {
                let row = screen.row(r);
                let mut runs: Vec<(u16, Style)> = Vec::new();
                let mut keep = 0;
                for (column, cell) in row.cells.iter().enumerate() {
                    // A blank shows its ground and nothing else of its style.
                    let style = if cell.ch == ' ' { cell.style.of_a_blank() } else { cell.style };
                    if runs.last().map_or(style != Style::default(), |(_, last)| *last != style) {
                        runs.push((column as u16, style));
                    }
                    if cell.ch != ' ' || style != Style::default() {
                        keep = column + 1;
                    }
                }
                while runs.last().is_some_and(|(start, _)| *start as usize >= keep) {
                    runs.pop();
                }
                Line {
                    cells: row.cells[..keep].iter().map(|c| c.ch).collect(),
                    runs,
                    wrapped: row.wrapped,
                    joined: row.joined.iter().copied().filter(|(at, _)| (*at as usize) < keep).collect(),
                }
            })
            .collect();
        let (row, column) = screen.cursor();
        Frame {
            columns: screen.columns() as u16,
            lines,
            cursor: (row as u16, column as u16),
            cursor_visible: screen.modes().cursor_visible,
            cursor_guessed: false,
            own_cursor: false,
            alternate: Some(screen.is_alternate()),
            drawn: false,
            styled: true,
            first: if screen.is_alternate() { 0 } else { screen.scrolled() },
        }
    }

    /// A frame of the text a terminal emulator gives, with its caret as a
    /// count of characters from the start.
    pub fn of_text(text: &str, caret: usize) -> Frame {
        let mut lines = Vec::new();
        let mut cursor = (0u16, 0u16);
        let mut seen = 0usize;
        for (row, line) in text.split('\n').enumerate() {
            let length = line.chars().count();
            if (seen..=seen + length).contains(&caret) {
                cursor = (row as u16, (caret - seen) as u16);
            }
            seen += length + 1;
            let mut line = Line::plain(line);
            while line.cells.last() == Some(&' ') {
                line.cells.pop();
            }
            lines.push(line);
        }
        let columns = lines.iter().map(Line::width).max().unwrap_or(0).max(cursor.1 as usize + 1) as u16;
        Frame { columns, lines, cursor, cursor_visible: true, ..Frame::default() }
    }

    pub fn line(&self, row: usize) -> Option<&Line> {
        self.lines.get(row)
    }

    /// The character at a row and a column: a blank where there is none.
    pub fn at(&self, row: usize, column: usize) -> char {
        self.lines.get(row).map_or(' ', |l| l.at(column))
    }

    pub fn style(&self, row: usize, column: usize) -> Style {
        self.lines.get(row).map_or(Style::default(), |l| l.style(column))
    }

    /// The text of a row as it is read: without the blanks it ends in, but
    /// for those before the cursor (the blank after a prompt is typed after).
    pub fn row_text(&self, row: usize) -> String {
        let Some(line) = self.lines.get(row) else { return String::new() };
        let mut text = line.whole();
        if row == self.cursor.0 as usize {
            let reach = line.offset_of(self.cursor.1 as usize);
            let have = text.chars().count();
            text.extend(std::iter::repeat_n(' ', reach.saturating_sub(have)));
        }
        text
    }

    /// The whole screen as text, a line break after each row but the last.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for row in 0..self.lines.len() {
            if row > 0 {
                out.push('\n');
            }
            out.push_str(&self.row_text(row));
        }
        out
    }

    /// How many characters of [`Frame::text`] lie before the cursor.
    pub fn caret(&self) -> usize {
        let (row, column) = (self.cursor.0 as usize, self.cursor.1 as usize);
        let before: usize = (0..row.min(self.lines.len())).map(|r| self.row_text(r).chars().count() + 1).sum();
        match self.lines.get(row) {
            Some(line) => before + line.offset_of(column),
            None => before.saturating_sub(1),
        }
    }
}
