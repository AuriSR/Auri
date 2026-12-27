//! The screen of a terminal as the program that draws on it left it: the
//! rows it shows, where its cursor is.
//!
//! What a program may ask of a terminal is what xterm does: programs are
//! written against it, and every terminal a user runs follows it.

use crate::cell::{Cell, Row, Style};
use unicode_width::UnicodeWidthChar;

/// Which characters the bytes of a program stand for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Charset {
    #[default]
    Ascii,
    /// The line-drawing characters of the VT100, which curses programs
    /// draw their frames with where they do not trust the locale.
    Graphics,
}

impl Charset {
    fn translate(self, c: char) -> char {
        const GRAPHICS: [char; 32] = [
            ' ', '◆', '▒', '␉', '␌', '␍', '␊', '°', '±', '␤', '␋', '┘', '┐', '┌', '└', '┼', '⎺', '⎻', '─', '⎼', '⎽', '├', '┤', '┴', '┬', '│', '≤',
            '≥', 'π', '≠', '£', '·',
        ];
        match (self, c) {
            (Charset::Graphics, '\u{5f}'..='\u{7e}') => GRAPHICS[c as usize - 0x5f],
            _ => c,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cursor {
    pub row: usize,
    pub column: usize,
    pub style: Style,
    /// A character was written in the last column: the next one goes to
    /// the next row, and not before it comes.
    pub pending: bool,
    /// Rows are counted from the top of the region that scrolls.
    pub origin: bool,
    pub charsets: [Charset; 2],
    pub shifted: bool,
}

/// What a program has switched on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    pub autowrap: bool,
    pub insert: bool,
    pub cursor_visible: bool,
    pub linefeed_returns: bool,
}

impl Default for Modes {
    fn default() -> Self {
        Modes { autowrap: true, insert: false, cursor_visible: true, linefeed_returns: false }
    }
}

pub struct Screen {
    pub(crate) columns: usize,
    pub(crate) rows: usize,
    pub(crate) grid: Vec<Row>,
    /// The screen that is not shown: the main one while a program has the other.
    pub(crate) other: Vec<Row>,
    pub(crate) alternate: bool,
    pub(crate) cursor: Cursor,
    pub(crate) saved: [Option<Cursor>; 2],
    /// The region that scrolls: its first row, and the row after its last.
    pub(crate) top: usize,
    pub(crate) bottom: usize,
    pub(crate) modes: Modes,
    pub(crate) tabs: Vec<bool>,
    /// Rows that ever left the top of the main screen.
    pub(crate) scrolled: u64,
    pub(crate) last: Option<char>,
}

impl Screen {
    pub fn new(columns: usize, rows: usize) -> Screen {
        let (columns, rows) = (columns.clamp(1, 1000), rows.clamp(1, 1000));
        Screen {
            columns,
            rows,
            grid: (0..rows).map(|_| Row::new(columns)).collect(),
            other: (0..rows).map(|_| Row::new(columns)).collect(),
            alternate: false,
            cursor: Cursor::default(),
            saved: [None, None],
            top: 0,
            bottom: rows,
            modes: Modes::default(),
            tabs: (0..columns).map(|c| c % 8 == 0).collect(),
            scrolled: 0,
            last: None,
        }
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn row(&self, row: usize) -> &Row {
        &self.grid[row]
    }

    /// Where the cursor is: its row and its column.
    pub fn cursor(&self) -> (usize, usize) {
        (self.cursor.row, self.cursor.column)
    }

    pub fn modes(&self) -> &Modes {
        &self.modes
    }

    /// A program has the screen to itself: the other screen, which has no history.
    pub fn is_alternate(&self) -> bool {
        self.alternate
    }

    /// How many rows ever left the top of the main screen.
    pub fn scrolled(&self) -> u64 {
        self.scrolled
    }

    /// The style of what is erased: the ground asked for last, and nothing else.
    pub(crate) fn erased(&self) -> Cell {
        Cell::blank(Style { bg: self.cursor.style.bg, ..Style::default() })
    }

    /// A wide character is not left half overwritten: its other half goes blank.
    pub(crate) fn split_wide(&mut self, row: usize, column: usize) {
        let cells = &mut self.grid[row].cells;
        if column >= cells.len() {
            return;
        }
        if cells[column].is_tail() && column > 0 {
            cells[column - 1].ch = ' ';
            cells[column].ch = ' ';
        } else if cells.get(column + 1).is_some_and(Cell::is_tail) {
            cells[column + 1].ch = ' ';
        }
    }

    /// Before cells from `column` on are moved or cleared and the one before
    /// it stays: a wide character that straddles that place goes blank, one
    /// that begins there is whole and stays.
    pub(crate) fn split_before(&mut self, row: usize, column: usize) {
        let cells = &mut self.grid[row].cells;
        if column > 0 && cells.get(column).is_some_and(Cell::is_tail) {
            cells[column - 1].ch = ' ';
            cells[column].ch = ' ';
        }
    }

    /// A character of the program's text.
    pub(crate) fn print(&mut self, c: char) {
        let charset = self.cursor.charsets[usize::from(self.cursor.shifted)];
        let c = charset.translate(c);
        let width = c.width().unwrap_or(0);
        if width == 0 {
            return self.join(c);
        }
        if self.cursor.pending && self.modes.autowrap {
            self.wrap();
        }
        if width == 2 && self.cursor.column + 1 >= self.columns {
            if self.columns < 2 {
                return;
            }
            if self.modes.autowrap {
                // No room for it at the end of the row: it goes to the next.
                let (row, column) = (self.cursor.row, self.cursor.column);
                self.split_wide(row, column);
                self.grid[row].cells[column] = self.erased();
                self.wrap();
            } else {
                self.cursor.column = self.columns - 2;
            }
        }
        let (row, column) = (self.cursor.row, self.cursor.column);
        if self.modes.insert {
            self.insert_blank(width);
        }
        self.split_wide(row, column);
        if width == 2 {
            self.split_wide(row, column + 1);
        }
        let line = &mut self.grid[row];
        line.unjoin(column, column + width);
        line.cells[column] = Cell { ch: c, style: self.cursor.style };
        if width == 2 {
            line.cells[column + 1] = Cell { ch: Cell::TAIL, style: self.cursor.style };
        }
        self.last = Some(c);
        if column + width >= self.columns {
            self.cursor.column = self.columns - 1;
            self.cursor.pending = true;
        } else {
            self.cursor.column = column + width;
        }
    }

    /// A mark that joins the character written last.
    fn join(&mut self, mark: char) {
        if mark.is_control() {
            return;
        }
        let (row, mut column) = (self.cursor.row, self.cursor.column);
        if !self.cursor.pending {
            if column == 0 {
                return;
            }
            column -= 1;
        }
        let line = &mut self.grid[row];
        if line.cells[column].is_tail() && column > 0 {
            column -= 1;
        }
        // A program that writes marks without end does not fill memory.
        if line.joined.len() < 4 * self.columns {
            line.joined.push((column as u16, mark));
        }
    }

    fn wrap(&mut self) {
        self.grid[self.cursor.row].wrapped = true;
        self.cursor.column = 0;
        self.index();
    }

    /// Down a row; at the bottom of the region that scrolls, the region goes up.
    pub(crate) fn index(&mut self) {
        self.cursor.pending = false;
        if self.cursor.row + 1 == self.bottom {
            self.scroll_up(self.top, self.bottom, 1);
        } else if self.cursor.row + 1 < self.rows {
            self.cursor.row += 1;
        }
    }

    pub(crate) fn reverse_index(&mut self) {
        self.cursor.pending = false;
        if self.cursor.row == self.top {
            self.scroll_down(self.top, self.bottom, 1);
        } else if self.cursor.row > 0 {
            self.cursor.row -= 1;
        }
    }

    pub(crate) fn carriage_return(&mut self) {
        self.cursor.column = 0;
        self.cursor.pending = false;
    }

    pub(crate) fn backspace(&mut self) {
        self.cursor.column = self.cursor.column.saturating_sub(1);
        self.cursor.pending = false;
    }

    pub(crate) fn tab(&mut self, times: usize) {
        for _ in 0..times.clamp(1, self.columns) {
            let next = (self.cursor.column + 1..self.columns).find(|c| self.tabs[*c]).unwrap_or(self.columns - 1);
            self.cursor.column = next;
        }
        self.cursor.pending = false;
    }

    pub(crate) fn back_tab(&mut self, times: usize) {
        for _ in 0..times.clamp(1, self.columns) {
            self.cursor.column = (0..self.cursor.column).rev().find(|c| self.tabs[*c]).unwrap_or(0);
        }
        self.cursor.pending = false;
    }

    /// The cursor to a row and a column, counted from zero.
    pub(crate) fn go_to(&mut self, row: usize, column: usize) {
        let (first, after) = if self.cursor.origin { (self.top, self.bottom) } else { (0, self.rows) };
        self.cursor.row = (first + row).min(after - 1);
        self.cursor.column = column.min(self.columns - 1);
        self.cursor.pending = false;
    }

    pub(crate) fn go_to_row(&mut self, row: usize) {
        let column = self.cursor.column;
        self.go_to(row, column);
    }

    pub(crate) fn go_to_column(&mut self, column: usize) {
        self.cursor.column = column.min(self.columns - 1);
        self.cursor.pending = false;
    }

    pub(crate) fn up(&mut self, by: usize) {
        let first = if self.cursor.row >= self.top { self.top } else { 0 };
        self.cursor.row = self.cursor.row.saturating_sub(by.max(1)).max(first);
        self.cursor.pending = false;
    }

    pub(crate) fn down(&mut self, by: usize) {
        let last = if self.cursor.row < self.bottom { self.bottom - 1 } else { self.rows - 1 };
        self.cursor.row = (self.cursor.row + by.max(1)).min(last);
        self.cursor.pending = false;
    }

    pub(crate) fn forward(&mut self, by: usize) {
        self.cursor.column = (self.cursor.column + by.max(1)).min(self.columns - 1);
        self.cursor.pending = false;
    }

    pub(crate) fn back(&mut self, by: usize) {
        self.cursor.column = self.cursor.column.saturating_sub(by.max(1));
        self.cursor.pending = false;
    }

    pub(crate) fn save_cursor(&mut self) {
        self.saved[usize::from(self.alternate)] = Some(self.cursor);
    }

    pub(crate) fn restore_cursor(&mut self) {
        let saved = self.saved[usize::from(self.alternate)].unwrap_or_default();
        self.cursor = Cursor { row: saved.row.min(self.rows - 1), column: saved.column.min(self.columns - 1), ..saved };
    }

    /// The region that scrolls, as rows counted from zero; the cursor goes home.
    pub(crate) fn set_region(&mut self, top: usize, bottom: usize) {
        let bottom = bottom.min(self.rows);
        if top + 1 < bottom {
            self.top = top;
            self.bottom = bottom;
        } else {
            self.top = 0;
            self.bottom = self.rows;
        }
        self.go_to(0, 0);
    }

    /// To the other screen, or back from it.
    pub(crate) fn show_alternate(&mut self, alternate: bool, clear: bool) {
        if self.alternate != alternate {
            std::mem::swap(&mut self.grid, &mut self.other);
            self.alternate = alternate;
            self.top = 0;
            self.bottom = self.rows;
        }
        if alternate && clear {
            let blank = self.erased();
            for row in &mut self.grid {
                row.clear(blank.style);
            }
        }
        self.cursor.pending = false;
    }

    /// Everything as it was when the terminal started.
    pub(crate) fn reset(&mut self) {
        *self = Screen { scrolled: self.scrolled, ..Screen::new(self.columns, self.rows) };
    }
}
