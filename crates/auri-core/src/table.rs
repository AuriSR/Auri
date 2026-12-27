//! Tables in documents: moving by cell, and reading a row or a column.
//!
//! The keys and what is said follow NVDA. A move says what changed, then the
//! cell: the header and number of the row when the row changed, the header
//! and number of the column when the column changed, how far a cell that
//! covers several reaches, and the content. Moving down a column through a
//! cell that covers several columns keeps the column the user was in. At an
//! edge "Edge of table" is said and the cell read again.

use super::*;
use auri_ax::Cell;
use auri_rules::Fragment;
use futures_util::future::join_all;

#[path = "table_content.rs"]
mod content;
#[path = "table_parts.rs"]
mod parts;
#[path = "table_reading.rs"]
mod reading;
use content::Content;
pub(super) use parts::one_table;
pub(super) use reading::TableReading;

/// What was said last of a cell: its table, row, row span, column, column span.
pub(super) type SaidCell = (NodeId, i32, i32, i32, i32);

/// Positions tried beyond one that holds no cell.
const MISSING_CELL_TRIES: i32 = 3;
/// Cells read by the commands that read a whole row or column.
const MAX_CELLS_READ: i32 = 100;
/// Places of a row or a column that are asked for at once. Not all of
/// them: an application is not asked more than it answers within the time
/// one call is given.
const PLACES_AT_ONCE: usize = 16;
/// Cells whose text is read at once. Fewer than places: reading the text
/// of one cell is several calls.
const CELLS_AT_ONCE: usize = 8;

#[derive(Default)]
pub(super) struct TableState {
    /// The cell said last.
    said: Option<SaidCell>,
    /// The cell the last move landed on, whether that move was along a
    /// column (up or down), and the column (or row) the user is keeping to.
    kept: Option<(NodeId, bool, i32)>,
    /// A row or a column being read from a cell on, the reading moving along.
    pub(super) reading: Option<TableReading>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Move {
    Row(i32),
    Column(i32),
    FirstRow,
    LastRow,
    FirstColumn,
    LastColumn,
}

impl<P: Provider> Core<P> {
    pub(super) async fn table_command(&mut self, id: &str, at: Instant) -> bool {
        let movement = match id {
            "table.next-row" => Move::Row(1),
            "table.previous-row" => Move::Row(-1),
            "table.next-column" => Move::Column(1),
            "table.previous-column" => Move::Column(-1),
            "table.first-row" => Move::FirstRow,
            "table.last-row" => Move::LastRow,
            "table.first-column" => Move::FirstColumn,
            "table.last-column" => Move::LastColumn,
            "table.read-row" => return self.read_cells(true, at).await,
            "table.read-column" => return self.read_cells(false, at).await,
            "table.read-row-from-here" => return self.read_along(true, at).await,
            "table.read-column-from-here" => return self.read_along(false, at).await,
            "table.layout-tables" => {
                self.toggle_layout_tables(at);
                return true;
            }
            _ => return false,
        };
        self.move_in_table(movement, at).await;
        true
    }

    /// The cell the reading is in. `Err` when a message was said instead.
    async fn current_cell(&mut self, at: Instant) -> Result<Cell, ()> {
        // In a text of LibreOffice, worked in with its own keys: where the
        // focus is (a sheet has keys of its own, and a million cells).
        let in_text = |p: &Snapshot| p.libreoffice && matches!(p.role(), Role::Paragraph | Role::Heading);
        let office = || self.tracker.focus.clone().filter(|_| self.tracker.presented.as_ref().is_some_and(in_text));
        let Some(cursor) = self.browse.cursor.clone().filter(|_| self.browse.document.is_some()).or_else(office) else {
            self.say_result(&self.msg(Message::NotInTableCell), Some(at));
            return Err(());
        };
        match self.provider.cell_of(&cursor, self.cfg.browse.layout_tables).await {
            Ok(Some(cell)) => Ok(cell),
            Ok(None) => {
                // On the table itself (where the key for tables lands): its first cell.
                let first = match self.provider.snapshot(&cursor).await {
                    Ok(s) if s.role() == Role::Table => self.provider.cell_at(&cursor, 0, 0).await.ok().flatten(),
                    _ => None,
                };
                if let Some(first) = first {
                    if let Some((cell, holds)) = self.cell_and_content(&first).await {
                        self.browse.table = TableState::default();
                        self.land(cell, holds, None, at).await;
                        return Err(());
                    }
                }
                self.say_result(&self.msg(Message::NotInTableCell), Some(at));
                Err(())
            }
            Err(AxError::Unresponsive) => {
                self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at));
                Err(())
            }
            Err(_) => {
                self.say_result(&self.msg(Message::NotInTableCell), Some(at));
                Err(())
            }
        }
    }

    async fn move_in_table(&mut self, movement: Move, at: Instant) {
        let Ok(here) = self.current_cell(at).await else { return };
        let along_column = matches!(movement, Move::Row(_) | Move::FirstRow | Move::LastRow);
        // The column (moving up and down) or row (moving left and right) the user keeps to:
        // the one they were in before a cell that covers several took them elsewhere.
        let kept = self.browse.table.kept.as_ref().filter(|(cell, along, _)| *cell == here.node && *along == along_column).map(|(_, _, kept)| *kept);
        let (row, column) = if along_column { (here.row, kept.unwrap_or(here.column)) } else { (kept.unwrap_or(here.row), here.column) };
        // Where to look first, and which way to go on from a place that holds no cell.
        let start = |rows: i32, columns: i32| match movement {
            Move::Row(d) if d > 0 => (here.row + here.row_span, column, (1, 0)),
            Move::Row(_) => (here.row - 1, column, (-1, 0)),
            Move::Column(d) if d > 0 => (row, here.column + here.column_span, (0, 1)),
            Move::Column(_) => (row, here.column - 1, (0, -1)),
            Move::FirstRow => (0, column, (1, 0)),
            Move::LastRow => (rows - 1, column, (-1, 0)),
            Move::FirstColumn => (row, 0, (0, 1)),
            Move::LastColumn => (row, columns - 1, (0, -1)),
        };
        // Where the keys up, left, and to the first row and column look first
        // is inside the table whatever its size: the cell there is asked for
        // along with the size, and the user waits for one answer, not for
        // two. Down and right may go past the last row or column, and no
        // application is asked for a cell that is not in its table.
        let (first_row, first_column, _) = start(0, 0);
        let inside = matches!(movement, Move::Row(d) | Move::Column(d) if d < 0) || matches!(movement, Move::FirstRow | Move::FirstColumn);
        let size_first = !inside || first_row < 0 || first_column < 0;
        let (size, mut asked) = if size_first {
            (self.provider.table_size(&here.table).await, None)
        } else {
            let (size, cell) = tokio::join!(self.provider.table_size(&here.table), self.provider.cell_at(&here.table, first_row, first_column));
            (size, Some(cell))
        };
        let (rows, columns) = size.unwrap_or((0, 0));
        let (mut r, mut c, step) = start(rows, columns);
        let mut found = None;
        for _ in 0..MISSING_CELL_TRIES {
            // Beyond the table nothing is looked at: not an answer that was
            // asked for before its size was known either.
            if r < 0 || c < 0 || r >= rows || c >= columns {
                break;
            }
            // The keys for the ends stay on a cell that is the end already.
            let to_an_end = matches!(movement, Move::FirstRow | Move::LastRow | Move::FirstColumn | Move::LastColumn);
            let answer = match asked.take() {
                Some(answer) => answer,
                None => self.provider.cell_at(&here.table, r, c).await,
            };
            match answer {
                Ok(Some(cell)) if cell != here.node || to_an_end => {
                    found = Some(cell);
                    break;
                }
                Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
                _ => {}
            }
            r += step.0;
            c += step.1;
        }
        if self.in_office_table() {
            return self.move_office_caret(movement, &here, found, column, at).await;
        }
        let target = match found {
            Some(cell) => self.cell_and_content(&cell).await,
            None => None,
        };
        match target {
            Some((cell, holds)) => {
                let keep = if along_column { column } else { row };
                self.land(cell, holds, Some((along_column, keep)), at).await;
            }
            None => {
                // The edge: said, and then the cell the user is still on.
                self.say_result(&self.msg(Message::EdgeOfTable), Some(at));
                let fragments = self.table_cell_said(&here.node).await;
                self.say(Presentation { fragments }, Some(here.node), None, None, Priority::Normal, false);
            }
        }
    }

    /// Layout tables on and off: whether tables that only lay the page out
    /// are tables to T, the table keys and what is said (NVDA's
    /// `includeLayoutTables`). The configuration file keeps it, as NVDA's
    /// configuration does.
    fn toggle_layout_tables(&mut self, at: Instant) {
        let on = !self.cfg.browse.layout_tables;
        self.cfg.browse.layout_tables = on;
        self.browse.table.said = None;
        self.browse.table.kept = None;
        // What the containers around the reading are is found again: a
        // table that lays the page out is one now, or no longer.
        self.browse.containers = None;
        self.say_result(&self.msg(Message::LayoutTables { on }), Some(at));
        self.keep_setting("browse.layout_tables", auri_control::SettingValue::Bool(on));
    }

    /// What changed of the place of `cell` since the cell said before
    /// (`said`): the headers and number of its row when the row changed, of
    /// its column when the column changed, and how far it reaches. A header
    /// that only repeats `own`, what the cell holds, is not said. The
    /// headers are said as NVDA's Document Formatting setting "Headers"
    /// says, the numbers and how far the cell reaches only with "Cell
    /// coordinates" on (`getPropertiesSpeech`, `includeTableCellCoords`).
    pub(super) fn cell_place(&self, cell: &Cell, own: &str, said: Option<&SaidCell>) -> Vec<String> {
        let mut parts: Vec<String> = Vec::new();
        let formatting = &self.cfg.formatting;
        let coordinates = formatting.cell_coordinates;
        let same_table = said.is_some_and(|s| s.0 == cell.table);
        let row_changed = !same_table || said.is_some_and(|s| (s.1, s.2) != (cell.row, cell.row_span));
        let column_changed = !same_table || said.is_some_and(|s| (s.3, s.4) != (cell.column, cell.column_span));
        let headers = |h: &[String]| h.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && *t != own.trim()).collect::<Vec<_>>();
        // The numbers the page gives, where it gives them, as NVDA says them.
        let (row, column) = (cell.shown_row.unwrap_or(cell.row + 1), cell.shown_column.unwrap_or(cell.column + 1));
        if row_changed {
            if formatting.table_headers.rows() {
                parts.extend(headers(&cell.row_headers));
            }
            if coordinates {
                parts.push(self.msg(Message::Row { number: row }));
                if cell.row_span > 1 && cell.column_span <= 1 {
                    parts.push(self.msg(Message::ThroughRow { last: row + cell.row_span - 1 }));
                }
            }
        }
        if column_changed {
            if formatting.table_headers.columns() {
                parts.extend(headers(&cell.column_headers));
            }
            if coordinates {
                parts.push(self.msg(Message::Column { number: column }));
                if cell.column_span > 1 && cell.row_span <= 1 {
                    parts.push(self.msg(Message::ThroughColumn { last: column + cell.column_span - 1 }));
                }
            }
        }
        if coordinates && cell.row_span > 1 && cell.column_span > 1 {
            parts.push(self.msg(Message::ThroughRowColumn { row: row + cell.row_span - 1, column: column + cell.column_span - 1 }));
        }
        // A header says how it sorts after its place, before what it holds, as NVDA says it.
        if let Some(sort) = cell.sort {
            parts.push(self.lexicon.state(auri_rules::StateWord::of_sort(sort)).to_string());
        }
        parts
    }

    /// The number of rows and of columns a table is said to have: what the
    /// page says, where it says it (a table it shows only part of), else
    /// what is counted in it, as NVDA says it. `None` for an empty one.
    pub(in crate::core) async fn said_table_size(&self, table: &NodeId) -> Option<(i32, i32)> {
        let (counted, shown) = tokio::join!(self.provider.table_size(table), self.provider.shown_table_size(table));
        let (rows, columns) = counted.ok()?;
        let (shown_rows, shown_columns) = shown.unwrap_or((None, None));
        let (rows, columns) = (shown_rows.unwrap_or(rows), shown_columns.unwrap_or(columns));
        (rows > 0 && columns > 0).then_some((rows, columns))
    }

    /// The reading came to `cell` moving through the document (or was sent
    /// into it): what changed of its place, which is said before what the
    /// cell holds (`own`), and it is the cell said last now. The table keys
    /// and moving through the document keep one cell said last, as NVDA's
    /// speech keeps one for both.
    pub(super) fn cell_come_to(&mut self, cell: &Cell, own: &str) -> Vec<String> {
        let said = self.browse.table.said.replace(said_cell(cell));
        self.cell_place(cell, own, said.as_ref())
    }

    /// A table was entered and said with its size: its first cell says both
    /// its row and its column (NVDA forgets the table said last then).
    pub(super) fn table_entered(&mut self) {
        self.browse.table.said = None;
    }

    /// The cell said last.
    pub(super) fn cell_said(&self) -> Option<SaidCell> {
        self.browse.table.said.clone()
    }

    /// Make `said` the cell said last, and give back the one that was. A
    /// reading of the document keeps its own for the lines it hands to
    /// speech ahead of the one being spoken.
    pub(super) fn replace_cell_said(&mut self, said: Option<SaidCell>) -> Option<SaidCell> {
        std::mem::replace(&mut self.browse.table.said, said)
    }

    /// The reading is in `cell` now, and it is what was said last: what was
    /// kept of where the reading was before (a place in a piece, a selection) goes.
    fn enter_cell(&mut self, cell: &Cell, kept: Option<(bool, i32)>) {
        self.browse.table.said = Some(said_cell(cell));
        self.browse.table.kept = kept.map(|(along, keep)| (cell.node.clone(), along, keep));
        self.browse.cursor = Some(cell.node.clone());
        self.browse.at = None;
        self.browse.last_piece = None;
        self.browse.selection = None;
        self.reading_moved();
    }

    /// Move the reading to `cell` and say it: what changed of its place,
    /// then what it holds.
    async fn land(&mut self, cell: Cell, holds: Content, kept: Option<(bool, i32)>, at: Instant) {
        let said = self.browse.table.said.take();
        let fragments = self.cell_words(&cell, holds, said.as_ref());
        self.enter_cell(&cell, kept);
        self.say(Presentation { fragments }, Some(cell.node.clone()), Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
        // After it is said: speech does not wait for the application to
        // bring the cell into view.
        let _ = self.provider.scroll_into_view(&cell.node).await;
    }

    /// Read the whole row or column of the cell the reading is in, without
    /// moving (NVDA's speak row and speak column). NVDA reads it cell by
    /// cell from the first, as it reads a row along from a cell: so do the
    /// two here, up to the same number of cells.
    async fn read_cells(&mut self, row: bool, at: Instant) -> bool {
        let Ok(here) = self.current_cell(at).await else { return true };
        let (rows, columns) = self.provider.table_size(&here.table).await.unwrap_or((0, 0));
        // No more places are asked for than reading the row along asks for
        // at most: cells that cover many places can leave fewer cells.
        let mut end = (if row { columns } else { rows }).min(MAX_CELLS_READ * MISSING_CELL_TRIES);
        let place = |i: i32| if row { (here.row, i) } else { (i, here.column) };
        // A column of a table over several pages is read from its first one on.
        let over_pages = !row && self.in_office_table();
        let mut table = here.table.clone();
        if let Some(first) = if over_pages { self.end_of_the_parts(&here.table, here.column, false).await } else { None } {
            if let Some((cell, rows)) = self.cell_in_its_part(&first).await {
                (table, end) = (cell.table, rows);
            }
        }
        // One call after the other, a long column would be hundreds of
        // waits before a word is said: the places are asked for a few at a
        // time, and then the texts of the cells that were found.
        let mut cells: Vec<NodeId> = Vec::new();
        let mut next = 0;
        while cells.len() < MAX_CELLS_READ as usize {
            if next >= end {
                match if over_pages { self.goes_on_after(cells.last(), here.column).await } else { None } {
                    Some((cell, rows)) => (table, next, end) = (cell.table, cell.row, rows),
                    None => break,
                }
            }
            let batch: Vec<(i32, i32)> = (next..end.min(next + PLACES_AT_ONCE as i32)).map(place).collect();
            next += batch.len() as i32;
            let found = join_all(batch.iter().map(|(r, c)| self.provider.cell_at(&table, *r, *c))).await;
            for cell in found.into_iter().flatten().flatten() {
                // A cell that covers several places is read once.
                if cells.last() != Some(&cell) && cells.len() < MAX_CELLS_READ as usize {
                    cells.push(cell);
                }
            }
        }
        let mut fragments = Vec::new();
        for batch in cells.chunks(CELLS_AT_ONCE) {
            fragments.extend(join_all(batch.iter().map(|cell| self.table_cell_said(cell))).await.into_iter().flatten());
        }
        if fragments.is_empty() {
            fragments.push(Fragment::Message(self.msg(Message::Blank)));
        }
        let presentation = Presentation { fragments };
        self.braille_result(&auri_rules::render_spoken(&presentation, &self.lexicon).text);
        self.say_presented_result(presentation, Some(at));
        true
    }
}

/// What is kept of a cell that was said.
pub(super) fn said_cell(cell: &Cell) -> SaidCell {
    (cell.table.clone(), cell.row, cell.row_span, cell.column, cell.column_span)
}

/// `text` up to the last word that ends within `most` characters, and
/// whether there was more.
pub(super) fn cut_at_a_word(text: String, most: usize) -> (String, bool) {
    let Some((end, _)) = text.char_indices().nth(most) else { return (text, false) };
    let end = if text[end..].starts_with(char::is_whitespace) { end } else { text[..end].rfind(char::is_whitespace).unwrap_or(end) };
    (text[..end].trim_end().to_string(), true)
}
