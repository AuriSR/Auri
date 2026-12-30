//! Rows of tables and what dialogs say, for applications built with the
//! desktop toolkits: read before the focus that arrives there is presented.

use super::*;

/// The cell of a table of an application that was presented last. A row is
/// read whole when it is come to; along a row, the heading of the column
/// and the cell.
pub(in crate::core) struct LastCell {
    /// Its table, row and column.
    pub(super) place: (NodeId, i32, i32),
    /// What it was called.
    pub(super) name: String,
    pub(super) at: Tick,
}

/// A second report of the cell that was presented counts as the same one this long.
const SAME_CELL_AGAIN: Duration = Duration::from_millis(500);

/// What `read_row` found for the cell that is about to be presented.
pub(in crate::core) struct RowReading {
    /// The cell it was read for.
    pub(super) node: NodeId,
    /// Its table, row and column.
    pub(super) place: (NodeId, i32, i32),
    /// The user stayed in the row, whose place in the list was said.
    pub(super) along_the_row: bool,
    /// What is said in place of the name of the cell: its whole row, or the
    /// heading of its column and the cell.
    pub(super) said: Option<String>,
}

/// A cell of a table, or a heading that is one.
pub(in crate::core) fn is_cell(subject: &Snapshot) -> bool {
    matches!(subject.role(), Role::Cell | Role::RowHeader | Role::ColumnHeader)
}

/// Cells of one row that are read when the row is come to.
const MAX_ROW_CELLS: i32 = 12;
/// Characters of one cell that are read with its row.
const MAX_ROW_CELL_CHARS: usize = 200;

impl<P: Provider> Core<P> {
    /// A cell of a table of an application is about to be presented. Coming
    /// to another row, all of the row is read, as Orca reads it; along a
    /// row, the heading of the column and then the cell. Tables in
    /// documents have their own keys and are left alone.
    ///
    /// `None` when the cell is the one presented just now, reported again
    /// (a toolkit names the cell of a row once as what is active and once
    /// as what is selected, by two objects): there is nothing new to say.
    /// The same place a while later, or with other words in it, is another
    /// row that took the place of the one that was there (a file deleted, a
    /// list filled anew), and is read.
    ///
    /// Nothing is changed here: what was read is kept by `commit_focus`, so
    /// that a cell that is read and then not presented (focus moved on
    /// meanwhile) is not remembered as the one the user is on.
    pub(in crate::core) async fn read_row(&self, subject: &Snapshot, ancestors: &[Snapshot]) -> Option<Option<RowReading>> {
        if !(is_cell(subject) || subject.role() == Role::TreeItem) || ancestors.iter().any(|a| a.role() == Role::Document) {
            return Some(None);
        }
        let Ok(Some(cell)) = self.provider.cell_of(subject.id(), self.cfg.browse.layout_tables).await else { return Some(None) };
        let name = subject.name.trim();
        let place = (cell.table.clone(), cell.row, cell.column);
        let last = self.last_cell.as_ref();
        if last.is_some_and(|l| l.place == place && l.name == name && l.at.elapsed() < SAME_CELL_AGAIN) {
            return None;
        }
        let along_the_row = last.is_some_and(|l| l.place.0 == cell.table && l.place.1 == cell.row && l.place.2 != cell.column);
        let said = if along_the_row {
            // What heads the column, then the cell; the heading only as the
            // Document Formatting setting "Headers" says, as NVDA says it.
            let heading = cell.column_headers.first().filter(|_| self.cfg.formatting.table_headers.columns());
            // A cell without words of its own (a check box) is said by its heading and what it is.
            heading.map(|h| h.trim()).filter(|h| !h.is_empty() && *h != name).map(|h| if name.is_empty() { h.to_string() } else { format!("{h}, {name}") })
        } else {
            self.whole_row(&cell, name).await
        };
        Some(Some(RowReading { node: subject.id().clone(), place, along_the_row, said }))
    }

    /// The cells of the row of `cell`, in order, as one name. None when the
    /// row has nothing more to say than the cell itself. Of a row with more
    /// cells than are read at once, those up to the one the user is on.
    async fn whole_row(&self, cell: &auri_ax::Cell, name: &str) -> Option<String> {
        let (_, columns) = self.provider.table_size(&cell.table).await.ok()?;
        let first = (cell.column + 1 - MAX_ROW_CELLS).max(0);
        let found = join_all((first..columns.min(first + MAX_ROW_CELLS)).map(|column| self.provider.cell_at(&cell.table, cell.row, column))).await;
        let mut cells: Vec<NodeId> = Vec::new();
        for node in found.into_iter().flatten().flatten() {
            // A cell that covers several columns is read once.
            if cells.last() != Some(&node) {
                cells.push(node);
            }
        }
        let texts = join_all(cells.iter().map(|node| async move {
            if *node == cell.node && !name.is_empty() {
                return name.to_string();
            }
            let mut text = self.provider.reading_text(node).await.unwrap_or_default().trim().to_string();
            if text.is_empty() {
                // GTK 3 puts what a column shows in cells inside the column's
                // cell (a file chooser's date and time of change), as NVDA reads it.
                text = self.provider.content_text(node).await.unwrap_or_default().trim().to_string();
            }
            text.chars().take(MAX_ROW_CELL_CHARS).collect()
        }))
        .await;
        let said: Vec<String> = texts.into_iter().filter(|text| !text.is_empty()).collect();
        (said.len() > 1).then(|| said.join(", "))
    }

    /// Focus is about to be presented in a dialog (or an alert that is a
    /// window) that it was not in before: what the dialog says. Not again
    /// for the dialog that said it last, while focus has not left it for
    /// anything but its own lists and menus.
    pub(in crate::core) async fn read_new_dialog(&self, subject: &Snapshot, ancestors: &[Snapshot]) -> Option<DialogText> {
        let dialog = std::iter::once(subject)
            .chain(ancestors)
            .filter(|s| matches!(s.role(), Role::Dialog | Role::Alert))
            .filter_map(|s| s.node.clone())
            .find(|node| !self.tracker.chain.contains(node))?;
        if self.dialog_said.as_ref() == Some(&dialog) {
            return None;
        }
        // A spelling checker's window of LibreOffice says its error, as Orca
        // says it; it is looked for while the dialog's text is read.
        let spelling = async {
            match subject.libreoffice {
                true => self.provider.spelling_error(&dialog).await.ok().flatten(),
                false => None,
            }
        };
        let (spelling, said) = tokio::join!(spelling, self.provider.dialog_text(&dialog));
        if let Some(error) = spelling {
            return Some(DialogText { said: self.spelling_words(&error), dialog, spelling: Some(error) });
        }
        let said = said.ok()?.trim().to_string();
        // What only repeats the name of what has focus adds nothing.
        (!said.is_empty() && said != subject.name.trim()).then_some(DialogText { dialog, said, spelling: None })
    }
}

/// What a dialog focus is entering says, read before the focus is
/// presented and kept only when it is: the dialog, what it says, and the
/// error it shows when it is a spelling checker's window.
pub(in crate::core) struct DialogText {
    pub(in crate::core) dialog: NodeId,
    pub(in crate::core) said: String,
    pub(in crate::core) spelling: Option<auri_ax::SpellingError>,
}
