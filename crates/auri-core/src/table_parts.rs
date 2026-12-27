//! Tables of the text documents of LibreOffice, moved through by its own
//! caret: where in a cell the caret is put, and a table that goes over
//! several pages. LibreOffice makes a table of its own of the part on each
//! page, named after the whole one and the page ("Prices-4", "Prices-5"),
//! and a heading row that every page repeats is a row of each of them. To
//! the user it is one table: the keys go on from part to part, and past
//! the rows that are only repeated.

use super::*;

/// Tables inside one another that are looked into for the text of a cell.
const MAX_TABLES_INSIDE: usize = 4;
/// Objects of a cell looked at for one that is text.
const MAX_OBJECTS_IN_A_CELL: usize = 32;
/// Rows at the edge of a part that may be repeated from the first one.
const MAX_REPEATED_ROWS: i32 = 8;
/// Parts gone through to the first or the last row of a table.
const MAX_PARTS: usize = 200;

/// The number of the row of `cell` in the whole table, counted from one.
fn number(cell: &Cell) -> i32 {
    cell.shown_row.unwrap_or(cell.row + 1)
}

/// The name of the whole table and the page, from the name of a part of it.
fn part(name: &str) -> Option<(&str, i32)> {
    let (whole, page) = name.rsplit_once('-')?;
    Some((whole, page.parse().ok()?))
}

/// Whether the tables named so are parts of one table, `after` on the page after that of `before`.
fn goes_on(before: &str, after: &str) -> bool {
    part(before).zip(part(after)).is_some_and(|((a, page), (b, next))| a == b && next == page + 1)
}

/// Whether the tables named so are one table, or parts of it on two pages.
pub(in crate::core) fn one_table(a: &str, b: &str) -> bool {
    part(a).zip(part(b)).is_some_and(|((a, _), (b, _))| a == b)
}

impl<P: Provider> Core<P> {
    /// The first paragraph in `cell` (or the `last`), whatever kind of one
    /// it is and on screen or not: those of the cell itself before those of
    /// a table inside it.
    pub(in crate::core) async fn paragraph_in(&self, cell: &NodeId, last: bool) -> Option<NodeId> {
        let mut within = cell.clone();
        // Of a table inside, its cell and then what that holds.
        for _ in 0..=MAX_TABLES_INSIDE * 2 {
            let count = self.provider.child_count(&within).await.ok()?;
            let looked_at = count.min(MAX_OBJECTS_IN_A_CELL);
            let mut first = None;
            for n in 0..looked_at {
                let index = if last { count - 1 - n } else { n };
                let Some(child) = self.provider.child_at(&within, index).await.ok().flatten() else { continue };
                if self.provider.text_state(&child).await.is_ok() {
                    return Some(child);
                }
                first.get_or_insert(child);
            }
            within = first?;
        }
        None
    }

    /// Whether the table keys are used in a text of LibreOffice, by its own
    /// caret (its browse mode too), and not in a page.
    pub(super) fn in_office_table(&self) -> bool {
        !self.in_browse_mode() && self.tracker.presented.as_ref().is_some_and(|p| p.libreoffice)
    }

    /// The cell `node` is, and how many rows its part of the table has.
    pub(super) async fn cell_in_its_part(&self, node: &NodeId) -> Option<(Cell, i32)> {
        let cell = self.provider.cell_of(node, true).await.ok()??;
        let (rows, _) = self.provider.table_size(&cell.table).await.ok()?;
        Some((cell, rows))
    }

    /// Where the table goes on at the next page after `last`, the last cell
    /// of `column` on its own: the cell, and the rows of the part it is in.
    pub(super) async fn goes_on_after(&self, last: Option<&NodeId>, column: i32) -> Option<(Cell, i32)> {
        let last = self.provider.cell_of(last?, true).await.ok()??;
        let next = self.beyond_the_page(&last, None, column, true).await?;
        self.cell_in_its_part(&next).await
    }

    /// The table that `table`, a part of one over several pages, goes on in
    /// on the next page (or the one before).
    async fn next_part(&self, table: &NodeId, forward: bool) -> Option<NodeId> {
        let (rows, columns) = self.provider.table_size(table).await.ok()?;
        let (row, column) = if forward { (rows - 1, columns - 1) } else { (0, 0) };
        let corner = self.provider.cell_at(table, row, column).await.ok()??;
        let edge = self.paragraph_in(&corner, forward).await?;
        // The text flows from the last cell of a part into the first of the next.
        let beyond = self.provider.paragraphs_from(&edge, forward, 1).await.ok()?.pop()?;
        let other = self.provider.cell_of(&beyond, true).await.ok()??.table;
        let (here, there) = tokio::join!(self.provider.snapshot(table), self.provider.snapshot(&other));
        let (here, there) = (here.ok()?.name, there.ok()?.name);
        let same = if forward { goes_on(&here, &there) } else { goes_on(&there, &here) };
        same.then_some(other)
    }

    /// The cell of `column` in the row after `here` (or before it) where the
    /// table goes on at another page. `found`: what stands before `here` on
    /// its own page, which may be a heading row repeated there.
    async fn beyond_the_page(&self, here: &Cell, found: Option<&NodeId>, column: i32, forward: bool) -> Option<NodeId> {
        let mut after = 0;
        if let Some(found) = found {
            let found = self.provider.cell_of(found, true).await.ok()??;
            after = number(&found) + found.row_span - 1;
            // The row right before it, or one that is numbered as it is.
            if after + 1 >= number(here) {
                return None;
            }
        }
        let other = self.next_part(&here.table, forward).await?;
        let (rows, _) = self.provider.table_size(&other).await.ok()?;
        for n in 0..rows.min(MAX_REPEATED_ROWS) {
            let row = if forward { n } else { rows - 1 - n };
            let Some(node) = self.provider.cell_at(&other, row, column).await.ok().flatten() else { continue };
            let Some(cell) = self.provider.cell_of(&node, true).await.ok().flatten() else { continue };
            let further = if forward { number(&cell) >= number(here) + here.row_span } else { number(&cell) < number(here) && number(&cell) > after };
            if further {
                return Some(cell.node);
            }
        }
        None
    }

    /// The cell of `column` in the first or the last row of the whole table.
    pub(super) async fn end_of_the_parts(&self, table: &NodeId, column: i32, forward: bool) -> Option<NodeId> {
        let mut last = None;
        for _ in 0..MAX_PARTS {
            match self.next_part(last.as_ref().unwrap_or(table), forward).await {
                Some(other) => last = Some(other),
                None => break,
            }
        }
        let last = last?;
        let (rows, _) = self.provider.table_size(&last).await.ok()?;
        self.provider.cell_at(&last, if forward { rows - 1 } else { 0 }, column).await.ok()?
    }

    /// A table key in a text of LibreOffice, whose caret goes to the cell:
    /// `found` on the page itself, or where the table goes on at another.
    /// What the caret comes to is said when the focus is there.
    pub(super) async fn move_office_caret(&mut self, movement: Move, here: &Cell, found: Option<NodeId>, column: i32, at: Instant) {
        let beyond = match movement {
            Move::Row(d) if d > 0 && found.is_some() => None,
            Move::Row(d) => self.beyond_the_page(here, found.as_ref(), column, d > 0).await,
            Move::FirstRow => self.end_of_the_parts(&here.table, column, false).await,
            Move::LastRow => self.end_of_the_parts(&here.table, column, true).await,
            _ => None,
        };
        let Some(cell) = beyond.or(found) else { return self.say_result(&self.msg(Message::EdgeOfTable), Some(at)) };
        // A cell that cannot be gone to is not the edge, and there is nothing to say of it.
        if !self.caret_to_cell(&cell).await {
            tracing::debug!("the caret could not be put in the cell");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_goes_on_in_the_one_of_its_name_on_the_next_page() {
        assert!(goes_on("Table1-1", "Table1-2"));
        assert!(goes_on("Prices-2024-9", "Prices-2024-10"));
        assert!(!goes_on("Table1-1", "Table1-1"));
        assert!(!goes_on("Table1-1", "Table2-2"));
        assert!(!goes_on("Table1-2", "Table1-1"));
        assert!(!goes_on("Table1-1", "Table1-3"));
        assert!(!goes_on("Table", "Table"));
        assert!(!goes_on("", ""));
        assert!(one_table("Table1-3", "Table1-1"));
        assert!(!one_table("Table1-1", "Table2-1"));
        assert!(!one_table("", ""));
    }
}
