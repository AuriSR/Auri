//! What a program erases, inserts, deletes and scrolls on a terminal's screen.

use crate::cell::{Cell, Row};
use crate::screen::Screen;

impl Screen {
    /// Rows `top..bottom` go up by `by`: what leaves the top of the main
    /// screen is counted.
    pub(crate) fn scroll_up(&mut self, top: usize, bottom: usize, by: usize) {
        let by = by.clamp(1, bottom - top);
        let blank = self.erased();
        for _ in 0..by {
            self.grid.remove(top);
            if top == 0 && !self.alternate {
                self.scrolled += 1;
            }
            let mut row = Row::new(self.columns);
            row.clear(blank.style);
            self.grid.insert(bottom - 1, row);
        }
    }

    pub(crate) fn scroll_down(&mut self, top: usize, bottom: usize, by: usize) {
        let by = by.clamp(1, bottom - top);
        let blank = self.erased();
        for _ in 0..by {
            self.grid.remove(bottom - 1);
            let mut row = Row::new(self.columns);
            row.clear(blank.style);
            self.grid.insert(top, row);
        }
    }

    /// Room for `count` columns at the cursor: what is there moves right.
    pub(crate) fn insert_blank(&mut self, count: usize) {
        let (row, column) = (self.cursor.row, self.cursor.column);
        let count = count.clamp(1, self.columns - column);
        self.split_before(row, column);
        let blank = self.erased();
        let line = &mut self.grid[row];
        line.unjoin(column, self.columns);
        line.cells.truncate(self.columns - count);
        for _ in 0..count {
            line.cells.insert(column, blank);
        }
        // A wide character cut in two at the end of the row.
        let last = self.columns - 1;
        if unicode_width::UnicodeWidthChar::width(line.cells[last].ch) == Some(2) {
            line.cells[last].ch = ' ';
        }
        self.cursor.pending = false;
    }

    pub(crate) fn delete_chars(&mut self, count: usize) {
        let (row, column) = (self.cursor.row, self.cursor.column);
        let count = count.clamp(1, self.columns - column);
        self.split_wide(row, column);
        self.split_before(row, column + count);
        let blank = self.erased();
        let line = &mut self.grid[row];
        line.unjoin(column, self.columns);
        line.cells.drain(column..column + count);
        line.cells.resize(self.columns, blank);
        line.wrapped = false;
        self.cursor.pending = false;
    }

    pub(crate) fn erase_chars(&mut self, count: usize) {
        let (row, column) = (self.cursor.row, self.cursor.column);
        let end = (column + count.max(1)).min(self.columns);
        self.erase_cells(row, column, end);
        self.cursor.pending = false;
    }

    fn erase_cells(&mut self, row: usize, from: usize, to: usize) {
        if from >= to {
            return;
        }
        self.split_wide(row, from);
        self.split_before(row, to);
        let blank = self.erased();
        let line = &mut self.grid[row];
        line.unjoin(from, to);
        line.cells[from..to].fill(blank);
        if to == self.columns {
            line.wrapped = false;
        }
    }

    /// Erase in the row of the cursor: from it on (0), up to it (1), all of it (2).
    pub(crate) fn erase_in_line(&mut self, mode: u16) {
        let (row, column) = (self.cursor.row, self.cursor.column);
        match mode {
            0 => self.erase_cells(row, column, self.columns),
            1 => self.erase_cells(row, 0, (column + 1).min(self.columns)),
            2 => self.erase_cells(row, 0, self.columns),
            _ => {}
        }
        self.cursor.pending = false;
    }

    /// Erase on the screen: from the cursor on (0), up to it (1), all of it (2).
    pub(crate) fn erase_in_display(&mut self, mode: u16) {
        let row = self.cursor.row;
        match mode {
            0 => {
                self.erase_in_line(0);
                for below in row + 1..self.rows {
                    self.erase_cells(below, 0, self.columns);
                }
            }
            1 => {
                self.erase_in_line(1);
                for above in 0..row {
                    self.erase_cells(above, 0, self.columns);
                }
            }
            2 => {
                for all in 0..self.rows {
                    self.erase_cells(all, 0, self.columns);
                }
            }
            _ => {}
        }
        self.cursor.pending = false;
    }

    pub(crate) fn insert_lines(&mut self, count: usize) {
        if (self.top..self.bottom).contains(&self.cursor.row) {
            self.scroll_down(self.cursor.row, self.bottom, count);
            self.cursor.pending = false;
        }
    }

    pub(crate) fn delete_lines(&mut self, count: usize) {
        if (self.top..self.bottom).contains(&self.cursor.row) {
            // What is deleted in the middle of the screen did not leave it at the top.
            let (row, bottom) = (self.cursor.row, self.bottom);
            let by = count.clamp(1, bottom - row);
            let blank = self.erased();
            for _ in 0..by {
                self.grid.remove(row);
                let mut new = Row::new(self.columns);
                new.clear(blank.style);
                self.grid.insert(bottom - 1, new);
            }
            self.cursor.pending = false;
        }
    }

    /// The character written last, again.
    pub(crate) fn repeat(&mut self, count: usize) {
        if let Some(c) = self.last {
            // While characters are inserted each one moves the rest of its row: a row of them is all that can show.
            let most = if self.modes.insert { self.columns } else { self.columns * self.rows };
            for _ in 0..count.clamp(1, most) {
                self.print(c);
            }
        }
    }

    pub(crate) fn set_tab(&mut self) {
        let column = self.cursor.column;
        self.tabs[column] = true;
    }

    pub(crate) fn clear_tabs(&mut self, mode: u16) {
        match mode {
            0 => {
                let column = self.cursor.column;
                self.tabs[column] = false;
            }
            3 => self.tabs.fill(false),
            _ => {}
        }
    }

    /// The screen full of the letter E: a test of a terminal's that programs run.
    pub(crate) fn fill_with_e(&mut self) {
        for row in &mut self.grid {
            row.clear(Default::default());
            row.cells.fill(Cell { ch: 'E', style: Default::default() });
        }
    }

    /// The terminal was given another size. Rows keep what fits: programs
    /// that fill the screen draw it anew when they are told.
    pub fn resize(&mut self, columns: usize, rows: usize) {
        let (columns, rows) = (columns.clamp(1, 1000), rows.clamp(1, 1000));
        if columns == self.columns && rows == self.rows {
            return;
        }
        // The main screen, whichever is shown.
        if self.alternate {
            std::mem::swap(&mut self.grid, &mut self.other);
        }
        let mut cursor_row = if self.alternate { self.saved[0].map_or(0, |c| c.row) } else { self.cursor.row };
        // Fewer rows: the empty ones below the cursor go first, then the top ones.
        while self.grid.len() > rows {
            let last = self.grid.len() - 1;
            if last > cursor_row && self.grid[last].cells.iter().all(|c| c.ch == ' ') {
                self.grid.pop();
            } else {
                self.grid.remove(0);
                self.scrolled += 1;
                cursor_row = cursor_row.saturating_sub(1);
            }
        }
        if self.alternate {
            if let Some(saved) = self.saved[0].as_mut() {
                saved.row = cursor_row;
            }
            std::mem::swap(&mut self.grid, &mut self.other);
        } else {
            self.cursor.row = cursor_row;
        }
        for grid in [&mut self.grid, &mut self.other] {
            grid.truncate(rows);
            for row in grid.iter_mut() {
                row.cells.resize(columns, Cell::default());
                row.joined.retain(|(at, _)| (*at as usize) < columns);
            }
            while grid.len() < rows {
                grid.push(Row::new(columns));
            }
        }
        self.columns = columns;
        self.rows = rows;
        self.top = 0;
        self.bottom = rows;
        self.tabs = (0..columns).map(|c| c % 8 == 0).collect();
        self.cursor.row = self.cursor.row.min(rows - 1);
        self.cursor.column = self.cursor.column.min(columns - 1);
        self.cursor.pending = false;
    }
}
