//! Cells of a spreadsheet: what is said when one is come to, as NVDA's
//! soffice module says it (its value, "selected" when more than one cell
//! is, "has formula", its coordinates last), with Orca's additions (the
//! visible row on request, "characters too long"); and the headers the
//! user gives a sheet, as NVDA's Excel module takes them (NVDA+Shift+C,
//! NVDA+Shift+R), because LibreOffice is not asked for its own.

use super::*;
use auri_ax::{cell_address, Cell};
use futures_util::future::join_all;
use std::collections::HashMap;

/// A sheet, by its application, its document and its name: LibreOffice
/// makes a new object of a sheet each time it is gone back to.
pub(super) type SheetKey = (Arc<str>, String, String);

/// Characters of a cell that are said where it is come to.
const MAX_CELL_CHARS: usize = 5000;
/// Characters of a cell read beside another: as its header, in its row.
const MAX_CELL_BESIDE: usize = 1000;
/// Columns on each side of a cell looked at for the row that is on screen.
const ROW_REACH: i32 = 24;
/// Characters of a cell measured for whether it fits.
const MAX_MEASURED: i32 = 2000;

/// What was read of a cell of a spreadsheet that is about to be presented.
pub(in crate::core) struct SheetReading {
    pub(super) node: NodeId,
    cell: Cell,
    key: SheetKey,
    content: String,
    /// The cell holds more than `content`.
    cut: bool,
    several_selected: bool,
    row_header: Option<String>,
    column_header: Option<String>,
    /// The cells of its row that are on screen, read in its place.
    row: Option<String>,
    too_long: Option<i32>,
}

/// The start of the headers the user gave a sheet: a cell, by row and column.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Headers {
    /// Each column is headed, below this row, by the cell of the row.
    pub(super) columns: Option<(i32, i32)>,
    /// Each row is headed, right of this column, by the cell of the column.
    pub(super) rows: Option<(i32, i32)>,
}

#[derive(Default)]
pub(super) struct SheetState {
    /// The cell said last: its sheet, row and column.
    pub(super) said: Option<(SheetKey, i32, i32)>,
    pub(super) headers: HashMap<SheetKey, Headers>,
    /// The next cell come to says its row and its column anew: what heads
    /// them, or how a row is said, was changed.
    pub(super) anew: bool,
}

/// The sheet a cell is in, from the objects above it.
pub(super) fn sheet_key(cell: &Cell, ancestors: &[Snapshot]) -> SheetKey {
    let name = |s: Option<&Snapshot>| s.map(|s| s.name.trim().to_string()).unwrap_or_default();
    let table = ancestors.iter().find(|a| a.node.as_ref() == Some(&cell.table));
    let document = ancestors.iter().find(|a| a.office_kind.is_some());
    (cell.table.app.clone(), name(document), name(table))
}

impl<P: Provider> Core<P> {
    pub(in crate::core) async fn read_sheet_cell(&self, subject: &Snapshot, ancestors: &[Snapshot]) -> Option<SheetReading> {
        let cell = self.provider.cell_of(subject.id(), false).await.ok().flatten()?;
        let key = sheet_key(&cell, ancestors);
        let said = self.office.sheet.said.as_ref().filter(|_| !self.office.sheet.anew);
        let row_changed = said.is_none_or(|s| s.0 != key || s.1 != cell.row);
        let column_changed = said.is_none_or(|s| s.0 != key || s.2 != cell.column);
        let headers = self.office.sheet.headers.get(&key).copied().unwrap_or_default();
        let wanted = self.cfg.formatting.table_headers;
        let row_header = async {
            match headers.rows {
                Some((top, column)) if row_changed && wanted.rows() && cell.column > column && cell.row >= top => {
                    self.text_of_cell_at(&cell.table, cell.row, column).await
                }
                _ => None,
            }
        };
        let column_header = async {
            match headers.columns {
                Some((row, left)) if column_changed && wanted.columns() && cell.row > row && cell.column >= left => {
                    self.text_of_cell_at(&cell.table, row, cell.column).await
                }
                _ => None,
            }
        };
        let row = async {
            if self.cfg.formatting.sheet_row && row_changed {
                self.visible_row(&cell).await
            } else {
                None
            }
        };
        let (content, selected, row_header, column_header, row) =
            tokio::join!(self.whole_content(subject.id()), self.provider.selection_count(&cell.table), row_header, column_header, row);
        let (content, cut) = table::cut_at_a_word(content, MAX_CELL_CHARS);
        let too_long = if content.is_empty() { None } else { self.overflow(subject.id(), &content).await };
        Some(SheetReading {
            node: subject.id().clone(),
            cell,
            key,
            content,
            cut,
            several_selected: selected.unwrap_or(0) > 1,
            row_header,
            column_header,
            row,
            too_long,
        })
    }

    /// What a cell shows, as it is read beside another one.
    pub(in crate::core) async fn cell_content(&self, cell: &NodeId) -> String {
        self.whole_content(cell).await.chars().take(MAX_CELL_BESIDE).collect()
    }

    /// What a cell shows: its text, which is what it displays (a number as
    /// it is formatted). Never its name, which is its address.
    async fn whole_content(&self, cell: &NodeId) -> String {
        let Ok(state) = self.provider.text_state(cell).await else { return String::new() };
        if state.length <= 0 {
            return String::new();
        }
        let text = self.provider.text_range(cell, 0, state.length).await.unwrap_or_default();
        // A cell is no place for a password; a text of mask characters only is still not read.
        match auri_text::classify(&text, false) {
            auri_text::Content::Text(t) => t.trim().to_string(),
            _ => String::new(),
        }
    }

    /// What the cell at a row and column of a sheet shows.
    pub(in crate::core) async fn text_of_cell_at(&self, table: &NodeId, row: i32, column: i32) -> Option<String> {
        let cell = self.provider.cell_at(table, row, column).await.ok().flatten()?;
        let text = self.cell_content(&cell).await;
        (!text.is_empty()).then_some(text)
    }

    /// The cells of the row of `cell` that are on screen, as Orca reads a
    /// row of a spreadsheet: those whose place is inside the sheet's.
    async fn visible_row(&self, cell: &Cell) -> Option<String> {
        self.visible_line(cell, true).await
    }

    /// The same for its row (`row`) or its column.
    async fn visible_line(&self, cell: &Cell, row: bool) -> Option<String> {
        let (sheet, size) = tokio::join!(self.provider.location(&cell.table), self.provider.table_size(&cell.table));
        let sheet = sheet.ok().flatten()?;
        let (rows, columns) = size.ok()?;
        let (here, count) = if row { (cell.column, columns) } else { (cell.row, rows) };
        let first = (here - ROW_REACH).max(0);
        let last = (here + ROW_REACH).min(count - 1);
        let place = |i: i32| if row { (cell.row, i) } else { (i, cell.column) };
        let found = join_all((first..=last).map(|i| {
            let (r, c) = place(i);
            self.provider.cell_at(&cell.table, r, c)
        }))
        .await;
        let mut cells: Vec<NodeId> = Vec::new();
        for node in found.into_iter().flatten().flatten() {
            // A cell that covers several columns is read once.
            if cells.last() != Some(&node) {
                cells.push(node);
            }
        }
        let places = join_all(cells.iter().map(|c| self.provider.location(c))).await;
        let shown: Vec<NodeId> = cells
            .into_iter()
            .zip(places)
            .filter(|(_, place)| match place {
                Ok(Some(r)) if row => r.x + r.width > sheet.x && r.x < sheet.x + sheet.width,
                Ok(Some(r)) => r.y + r.height > sheet.y && r.y < sheet.y + sheet.height,
                _ => false,
            })
            .map(|(c, _)| c)
            .collect();
        let texts = join_all(shown.iter().map(|c| self.cell_content(c))).await;
        let said: Vec<String> = texts.into_iter().filter(|t| !t.is_empty()).collect();
        (!said.is_empty()).then(|| said.join(", "))
    }

    /// How many characters of what `cell` shows do not fit in it, as Orca
    /// says it ("3 characters too long"). Where the text ends is asked
    /// once; only text that does not fit is measured further, by halves.
    async fn overflow(&self, cell: &NodeId, content: &str) -> Option<i32> {
        let length = (content.chars().count() as i32).min(MAX_MEASURED);
        let (place, text) = tokio::join!(self.provider.location(cell), self.provider.range_extents(cell, 0, length));
        let (place, text) = (place.ok().flatten()?, text.ok()?);
        let right = place.x + place.width;
        if !text.has_area() || text.x + text.width <= right + 1 {
            return None;
        }
        let (mut low, mut high) = (0, length);
        while low < high {
            let middle = (low + high) / 2;
            let at = self.provider.character_extents(cell, middle).await.ok()?;
            if at.x + at.width <= right + 1 {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        (low < length).then_some(length - low)
    }

    /// Say a cell of a spreadsheet in NVDA's order: the headers that
    /// changed, what it shows (or "blank"), "selected" when more than one
    /// cell is, "has formula", "has comment", its description, its
    /// coordinates, and Orca's "characters too long".
    pub(in crate::core) fn present_sheet_cell(&mut self, subject: &Snapshot, r: SheetReading, presentation: &mut Presentation) {
        use auri_rules::{Fragment, StateWord};
        presentation.fragments.retain(|f| matches!(f, Fragment::Context { .. } | Fragment::Statement(_)));
        let formatting = self.cfg.formatting.clone();
        let mut add = |f: Fragment| presentation.fragments.push(f);
        if let Some(header) = r.row_header {
            add(Fragment::Message(header));
        }
        if let Some(header) = r.column_header {
            add(Fragment::Message(header));
        }
        match (&r.row, r.content.is_empty()) {
            (Some(row), _) => add(Fragment::Name(row.clone())),
            (None, false) => add(Fragment::Name(r.content.clone())),
            (None, true) => add(Fragment::Message(self.msg(Message::Blank))),
        }
        if r.cut && r.row.is_none() {
            add(Fragment::Message(self.msg(Message::TextCutOff)));
        }
        if r.several_selected {
            add(self.cell_state(StateWord::Selected));
        }
        if subject.formula.is_some() {
            add(self.cell_state(StateWord::HasFormula));
        }
        if subject.note.is_some() && formatting.comments {
            add(self.cell_state(StateWord::HasComment));
        }
        if self.cfg.settings.description && !subject.description.trim().is_empty() && subject.description.trim() != subject.name.trim() {
            add(Fragment::Description(subject.description.trim().to_string()));
        }
        if formatting.cell_coordinates {
            let first = subject.coordinates.clone().unwrap_or_else(|| cell_address(r.cell.row, r.cell.column));
            let merged = r.cell.row_span > 1 || r.cell.column_span > 1;
            let place = if merged {
                let last = cell_address(r.cell.row + r.cell.row_span - 1, r.cell.column + r.cell.column_span - 1);
                self.office_msg(OfficeMessage::Through { first, last })
            } else {
                first
            };
            add(Fragment::Message(place));
        }
        if let Some(count) = r.too_long {
            add(Fragment::Message(self.office_msg(OfficeMessage::TooLong(count))));
        }
        self.office.sheet.said = Some((r.key, r.cell.row, r.cell.column));
        self.office.sheet.anew = false;
    }

    /// The cell of a spreadsheet the user is on, with its sheet. `Err` when
    /// a message was said instead.
    pub(in crate::core) async fn sheet_cell_here(&mut self, at: Instant) -> Result<(Snapshot, Cell, SheetKey), ()> {
        let focus = self.tracker.focus.clone();
        let read = match focus {
            Some(focus) => match self.provider.snapshot(&focus).await {
                Ok(subject) => Some(subject),
                Err(AxError::Unresponsive) => {
                    self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at));
                    return Err(());
                }
                Err(_) => None,
            },
            None => None,
        };
        let Some(subject) = read.filter(|s| s.libreoffice && focus::is_cell(s)) else {
            self.say_result(&self.msg(Message::NotInTableCell), Some(at));
            return Err(());
        };
        let ancestors = self.provider.ancestors_of(&subject).await.unwrap_or_default();
        let cell = self.provider.cell_of(subject.id(), false).await.ok().flatten();
        match cell {
            Some(cell) if is_sheet_cell(&subject, &ancestors) => {
                let key = sheet_key(&cell, &ancestors);
                Ok((subject, cell, key))
            }
            _ => {
                self.say_result(&self.msg(Message::NotInTableCell), Some(at));
                Err(())
            }
        }
    }

    /// NVDA's set column headers (and row headers, `columns` false), as its
    /// Excel module has them: once, the cell the user is on starts the
    /// headers of the columns (rows) from here on; twice, it no longer does.
    pub(in crate::core) async fn set_sheet_headers(&mut self, columns: bool, repeat: u8, at: Instant) {
        // A third press does nothing more, as in NVDA.
        if repeat > 2 {
            return;
        }
        let Ok((subject, cell, key)) = self.sheet_cell_here(at).await else { return };
        let address = subject.coordinates.clone().unwrap_or_else(|| cell_address(cell.row, cell.column));
        let here = (cell.row, cell.column);
        let headers = self.office.sheet.headers.entry(key).or_default();
        let slot = if columns { &mut headers.columns } else { &mut headers.rows };
        let message = match (repeat, *slot == Some(here)) {
            (0 | 1, true) if columns => OfficeMessage::ColumnHeadersAlready(address),
            (0 | 1, true) => OfficeMessage::RowHeadersAlready(address),
            (0 | 1, false) => {
                *slot = Some(here);
                if columns {
                    OfficeMessage::ColumnHeadersSet(address)
                } else {
                    OfficeMessage::RowHeadersSet(address)
                }
            }
            (_, true) => {
                *slot = None;
                if columns {
                    OfficeMessage::ColumnHeadersRemoved(address)
                } else {
                    OfficeMessage::RowHeadersRemoved(address)
                }
            }
            (_, false) if columns => OfficeMessage::ColumnHeadersNotFound(address),
            (_, false) => OfficeMessage::RowHeadersNotFound(address),
        };
        // The headers count from the next cell come to.
        self.office.sheet.anew = true;
        self.say_result(&self.office_msg(message), Some(at));
    }

    /// The formula of the cell the user is on, as Orca presents it
    /// (Orca+Equal): written in full where the window writes it, else as the
    /// cell says it; for a cell without one, what it shows.
    pub(in crate::core) async fn read_formula(&mut self, at: Instant) {
        let Ok((subject, _, _)) = self.sheet_cell_here(at).await else { return };
        let Some(formula) = subject.formula.clone() else {
            let shown = self.cell_content(subject.id()).await;
            let text = if shown.is_empty() { self.msg(Message::Blank) } else { shown };
            return self.say_result(&text, Some(at));
        };
        // The cell's own word for it is cut where the formula has a colon:
        // the line of the window writes it whole, once it has caught up
        // with the cell (it may be a moment behind).
        let window = self.tracker.chain.last().cloned();
        let line = match window {
            Some(window) => self.provider.input_line(&window).await.ok().flatten(),
            None => None,
        };
        let formula = formula.trim();
        let whole = line.filter(|l| {
            // The line is of this cell (its Name Box names it, where it can be
            // told), and holds this formula: the same, or what it was cut from.
            let same_cell = match (l.address.as_deref(), subject.coordinates.as_deref()) {
                (Some(address), Some(cell)) => address.split(':').next().is_some_and(|a| a.trim().replace('$', "") == cell),
                _ => true,
            };
            let rest = l.text.strip_prefix('=');
            same_cell && rest.is_some_and(|rest| rest == formula || rest.starts_with(&format!("{formula}:")))
        });
        let text = whole.map(|l| l.text).unwrap_or_else(|| format!("={formula}"));
        self.say_result(&text, Some(at));
    }

    /// NVDA's speak row and speak column, in a sheet: the cells of the row
    /// (column) of the current cell that are on screen, as Orca reads a row
    /// of a spreadsheet; a sheet's rows are sixteen thousand cells long.
    pub(in crate::core) async fn read_sheet_line(&mut self, row: bool, at: Instant) {
        let Ok((_, cell, _)) = self.sheet_cell_here(at).await else { return };
        let text = self.visible_line(&cell, row).await.unwrap_or_else(|| self.msg(Message::Blank));
        self.say_result(&text, Some(at));
    }

    /// True when the user is on a cell of a spreadsheet of LibreOffice.
    pub(in crate::core) fn in_sheet(&self) -> bool {
        self.tracker.presented.as_ref().is_some_and(|p| p.libreoffice && focus::is_cell(p)) && self.office.sheet.said.is_some()
    }

    /// Orca's "speak row" and "speak cell" (Orca+F11) for spreadsheets.
    pub(in crate::core) fn toggle_sheet_row(&mut self, at: Instant) {
        let on = !self.cfg.formatting.sheet_row;
        self.cfg.formatting.sheet_row = on;
        self.office.sheet.anew = true;
        self.say_result(&self.office_msg(OfficeMessage::SpeakRow(on)), Some(at));
        self.keep_setting("tables.spreadsheet_row", auri_control::SettingValue::Bool(on));
    }
}
