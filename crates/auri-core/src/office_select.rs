//! What is selected in a spreadsheet: said as Orca says it (NVDA says
//! nothing when a selection of a spreadsheet grows), in NVDA's words for
//! cells: what was added to the selection or taken from it, rows and
//! columns selected whole, the entire sheet; or, with the setting on, all
//! of the selection each time. LibreOffice moves no focus while Shift and
//! an arrow select: only the selection changes.

use super::*;
use auri_ax::{cell_address, column_letters, SheetSelection};

/// A rectangle of cells, by its first and last row and column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Area {
    pub(super) top: i32,
    pub(super) left: i32,
    pub(super) bottom: i32,
    pub(super) right: i32,
}

impl Area {
    pub(in crate::core) fn cell(row: i32, column: i32) -> Area {
        Area { top: row, left: column, bottom: row, right: column }
    }

    fn of(first: (i32, i32), last: (i32, i32)) -> Area {
        Area { top: first.0.min(last.0), left: first.1.min(last.1), bottom: first.0.max(last.0), right: first.1.max(last.1) }
    }

    fn contains(&self, other: &Area) -> bool {
        self.top <= other.top && self.left <= other.left && self.bottom >= other.bottom && self.right >= other.right
    }

    fn is_cell(&self) -> bool {
        self.top == self.bottom && self.left == self.right
    }
}

/// What `outer` holds beyond `inner`, which it contains, when that is a
/// rectangle: `inner` reaches across `outer` one way and stops short of
/// one of its edges the other way. `None` otherwise, or when they are one.
pub(super) fn strip(outer: Area, inner: Area) -> Option<Area> {
    if outer == inner || !outer.contains(&inner) {
        return None;
    }
    let across = inner.left == outer.left && inner.right == outer.right;
    let down = inner.top == outer.top && inner.bottom == outer.bottom;
    match (across, down) {
        (true, _) if inner.top == outer.top => Some(Area { top: inner.bottom + 1, ..outer }),
        (true, _) if inner.bottom == outer.bottom => Some(Area { bottom: inner.top - 1, ..outer }),
        (_, true) if inner.left == outer.left => Some(Area { left: inner.right + 1, ..outer }),
        (_, true) if inner.right == outer.right => Some(Area { right: inner.left - 1, ..outer }),
        _ => None,
    }
}

/// Runs of numbers that follow one another: (first, last).
fn runs(numbers: &[i32]) -> Vec<(i32, i32)> {
    let mut sorted = numbers.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out: Vec<(i32, i32)> = Vec::new();
    for n in sorted {
        match out.last_mut() {
            Some((_, last)) if *last + 1 == n => *last = n,
            _ => out.push((n, n)),
        }
    }
    out
}

/// What was known of the selection of a sheet when it last changed, by
/// the sheet (its table object may stand for another sheet later).
#[derive(Default)]
pub(super) struct SelectionState {
    last: Option<(sheet::SheetKey, Known)>,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Known {
    /// The rectangle selected, when more than one cell is.
    area: Option<Area>,
    /// The rows and columns selected whole; `None` when they are too many
    /// to be told one by one.
    rows: Option<Vec<i32>>,
    columns: Option<Vec<i32>>,
    entire: bool,
}

impl Known {
    /// Nothing selected but the cell the user is on.
    fn nothing() -> Known {
        Known { rows: Some(Vec::new()), columns: Some(Vec::new()), ..Known::default() }
    }

    fn is_cell(&self) -> bool {
        self.area.is_none() && !self.entire && self.rows.as_ref().is_some_and(Vec::is_empty) && self.columns.as_ref().is_some_and(Vec::is_empty)
    }
}

impl<P: Provider> Core<P> {
    /// The selection of `table` changed. True when it is the sheet the user
    /// is in, whose selection is said here (and nowhere else).
    pub(in crate::core) async fn sheet_selection_changed(&mut self, table: &NodeId, arrival: Instant) -> bool {
        let in_sheet = self.tracker.presented.as_ref().is_some_and(|p| p.libreoffice && focus::is_cell(p) && p.parent.as_ref() == Some(table));
        if !in_sheet {
            return false;
        }
        // LibreOffice says it twice for one key, and the cell come to in between.
        let newer = self
            .queue
            .any_pending(|k| matches!(k, EventKind::SelectedChildrenChanged(n) | EventKind::ActiveDescendantChanged { node: n, .. } if n == table));
        if newer {
            return true;
        }
        let Some((sheet, row, column)) = self.office.sheet.said.clone() else { return true };
        let here = Some(Area::cell(row, column));
        let before = self.office.selection.last.take().filter(|(k, _)| *k == sheet).map(|(_, k)| k);
        // Most changes are of one cell to another: asked first, alone, for
        // what LibreOffice counts cheaply.
        if before.as_ref().is_none_or(Known::is_cell) && self.provider.selection_count(table).await.is_ok_and(|n| n <= 1) {
            self.office.selection.last = Some((sheet, Known::nothing()));
            return true;
        }
        let Ok(selection) = self.provider.sheet_selection(table).await else { return true };
        let known = known_of(&selection);
        // An arrow without Shift leaves a selection: it goes without a word,
        // as the cell come to is said.
        let collapsed = known.is_cell() && matches!(self.cause(arrival), Some(KeyCause::Move { select: false, .. }));
        let words = if collapsed { Vec::new() } else { self.selection_words(table, &known, before.as_ref(), here).await };
        self.office.selection.last = Some((sheet, known));
        if !words.is_empty() {
            let fragments = words.into_iter().map(auri_rules::Fragment::Message).collect();
            self.say(Presentation { fragments }, Some(table.clone()), Some(arrival), Some(CHANGE_GROUP), Priority::Normal, false);
        }
        true
    }

    async fn selection_words(&self, table: &NodeId, known: &Known, before: Option<&Known>, here: Option<Area>) -> Vec<String> {
        let empty = Known::nothing();
        let before = before.unwrap_or(&empty);
        if known.entire != before.entire {
            return vec![self.office_msg(OfficeMessage::EntireDocument { selected: known.entire })];
        }
        if known.entire {
            return Vec::new();
        }
        // Rows and columns selected whole come first, as Orca says them;
        // what are too many to tell one by one are told as cells.
        let mut words = Vec::new();
        if let (Some(before), Some(now)) = (&before.rows, &known.rows) {
            words.extend(self.lines_words(before, now, true));
        }
        if let (Some(before), Some(now)) = (&before.columns, &known.columns) {
            words.extend(self.lines_words(before, now, false));
        }
        if !words.is_empty() {
            return words;
        }
        let new = known.area;
        if self.cfg.formatting.sheet_range {
            return match new {
                Some(area) => vec![self.msg(Message::Selected { text: &self.area_words(table, area).await })],
                None => Vec::new(),
            };
        }
        // One cell selected is the cell the user is on: nothing more to say of it.
        let old = before.area.or(here);
        match (old, new.or(here)) {
            (Some(old), Some(new)) if new.contains(&old) && new != old => {
                let added = strip(new, old).unwrap_or(new);
                vec![self.msg(Message::Selected { text: &self.area_words(table, added).await })]
            }
            (Some(old), Some(new)) if old.contains(&new) && new != old && before.area.is_some() => match strip(old, new) {
                Some(taken) => vec![self.msg(Message::Unselected { text: &self.area_words(table, taken).await })],
                None => Vec::new(),
            },
            (_, _) if new.is_some_and(|n| !n.is_cell()) && new != before.area => {
                let area = new.unwrap_or(Area::cell(0, 0));
                vec![self.msg(Message::Selected { text: &self.area_words(table, area).await })]
            }
            _ => Vec::new(),
        }
    }

    /// Rows (or columns) that came into the selection whole, and that left it.
    fn lines_words(&self, before: &[i32], now: &[i32], rows: bool) -> Vec<String> {
        let label = |n: i32| if rows { (n + 1).to_string() } else { column_letters(n) };
        let added: Vec<i32> = now.iter().copied().filter(|n| !before.contains(n)).collect();
        let taken: Vec<i32> = before.iter().copied().filter(|n| !now.contains(n)).collect();
        let mut words = Vec::new();
        for (first, last) in runs(&taken) {
            let (first, last) = (label(first), (last != first).then(|| label(last)));
            words.push(self.office_msg(if rows {
                OfficeMessage::RowsUnselected { first, last }
            } else {
                OfficeMessage::ColumnsUnselected { first, last }
            }));
        }
        for (first, last) in runs(&added) {
            let (first, last) = (label(first), (last != first).then(|| label(last)));
            words.push(self.office_msg(if rows {
                OfficeMessage::RowsSelected { first, last }
            } else {
                OfficeMessage::ColumnsSelected { first, last }
            }));
        }
        words
    }

    /// A rectangle of cells as NVDA says a selection of them: the address
    /// and what is in the first, "through", the address and what is in the
    /// last ("A1 Item through B3 42"); one cell, by itself.
    async fn area_words(&self, table: &NodeId, area: Area) -> String {
        let cell = |row: i32, column: i32| async move {
            let shown = self.text_of_cell_at(table, row, column).await;
            let address = cell_address(row, column);
            match shown {
                Some(text) => format!("{address} {text}"),
                None => format!("{address} {}", self.msg(Message::Blank)),
            }
        };
        if area.is_cell() {
            return cell(area.top, area.left).await;
        }
        let (first, last) = tokio::join!(cell(area.top, area.left), cell(area.bottom, area.right));
        self.office_msg(OfficeMessage::Through { first, last })
    }

    /// What is selected in the sheet the user is in, as NVDA+Shift+Up says it
    /// there: the whole selection. `None` when the user is in no sheet.
    pub(in crate::core) async fn read_sheet_selection(&mut self, at: Instant) -> bool {
        let Some(presented) = self.tracker.presented.clone().filter(|p| p.libreoffice && focus::is_cell(p)) else { return false };
        let Some(table) = presented.parent.clone() else { return false };
        let ancestors = self.provider.ancestors_of(&presented).await.unwrap_or_default();
        if !is_sheet_cell(&presented, &ancestors) {
            return false;
        }
        let Ok(selection) = self.provider.sheet_selection(&table).await else { return false };
        let known = known_of(&selection);
        let here = self.office.sheet.said.as_ref().map(|(_, row, column)| Area::cell(*row, *column));
        let text = if known.entire {
            self.office_msg(OfficeMessage::EntireDocument { selected: true })
        } else {
            match known.area.or(here) {
                Some(area) => self.msg(Message::SelectionIs { text: &self.area_words(&table, area).await }),
                None => self.msg(Message::NoSelection),
            }
        };
        self.say_result(&text, Some(at));
        true
    }
}

/// What is to be compared of a sheet's selection.
fn known_of(selection: &SheetSelection) -> Known {
    let entire = selection.table_columns > 0 && selection.columns >= selection.table_columns && selection.rows >= selection.table_rows;
    let area = match (selection.cells > 1, selection.first, selection.last) {
        (true, Some(first), Some(last)) => Some(Area::of(first, last)),
        _ => None,
    };
    // No row is selected whole when none is said to be.
    let lines = |count: i32, which: &Option<Vec<i32>>| if count == 0 { Some(Vec::new()) } else { which.clone() };
    Known { area, rows: lines(selection.rows, &selection.whole_rows), columns: lines(selection.columns, &selection.whole_columns), entire }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(top: i32, left: i32, bottom: i32, right: i32) -> Area {
        Area { top, left, bottom, right }
    }

    #[test]
    fn what_a_selection_grew_by_is_the_strip_beyond_what_it_was() {
        // Shift+Down from A1: A2 is added.
        assert_eq!(strip(area(0, 0, 1, 0), Area::cell(0, 0)), Some(Area::cell(1, 0)));
        // Shift+Right from A1:A2: B1:B2.
        assert_eq!(strip(area(0, 0, 1, 1), area(0, 0, 1, 0)), Some(area(0, 1, 1, 1)));
        // Shift+Up from A3 to A1: what is added is above.
        assert_eq!(strip(area(0, 0, 2, 0), area(2, 0, 2, 0)), Some(area(0, 0, 1, 0)));
        // Grown two ways at once: no one strip.
        assert_eq!(strip(area(0, 0, 2, 2), Area::cell(0, 0)), None);
        assert_eq!(strip(area(0, 0, 1, 1), area(0, 0, 1, 1)), None);
    }

    #[test]
    fn rows_that_follow_one_another_are_one_run() {
        assert_eq!(runs(&[5, 3, 4, 9]), vec![(3, 5), (9, 9)]);
        assert!(runs(&[]).is_empty());
    }
}
