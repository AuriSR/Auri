//! The message list of Evolution (a list of its own making, not GTK's).
//!
//! It never says it has the focus: the canvas around it does, and the list
//! only names the cell its cursor came to. Its cells know nothing of their
//! rows, and its cursor is always on a whole message. So a cell of it is read
//! as the message it is in: an item of a list, with the words of its row.

use super::*;
use crate::provider::document::{raw, IFACE_TABLE};

/// Columns of a message read at most, and rows and columns a list may say it has.
const MAX_COLUMNS: i32 = 16;
/// Characters of one column that are read.
const MAX_CELL_CHARS: usize = 300;
/// What the status of a message that was read has for its number.
const SEEN: f64 = 1.0;

/// One column of a message: its heading, its words, and the number a column
/// that shows a picture has for it.
struct Column {
    heading: String,
    words: String,
    number: Option<f64>,
}

/// What is said of a message. A column that shows a picture is said only when
/// it has something to say: that a message was not read, that it has an
/// attachment; that it was read, or has none, is what the user expects.
fn message_words(columns: &[Column]) -> String {
    let said = columns.iter().filter(|c| match c.number {
        // Named as its heading is: there, or not there.
        Some(number) if c.words == c.heading => number != 0.0,
        Some(number) => number != SEEN,
        None => true,
    });
    said.map(|c| c.words.as_str()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ")
}

impl AtspiProvider {
    fn is_evolution(&self, bus: &str) -> bool {
        let apps = self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        apps.get(bus).is_some_and(|a| a.name.eq_ignore_ascii_case("org.gnome.Evolution") || a.name.eq_ignore_ascii_case("evolution"))
    }

    /// True for a list of Evolution's own making: a table that names no
    /// toolkit, which every table of GTK does.
    pub(in crate::provider) async fn is_mail_list(&self, node: &NodeId) -> bool {
        if !self.is_evolution(&node.app) || !matches!(self.raw_role(node).await, Ok(raw::TABLE | raw::TREE_TABLE)) {
            return false;
        }
        let attributes: AxResult<HashMap<String, String>> = self.caller.call(&node.app, &node.path, IFACE_ACCESSIBLE, "GetAttributes", &()).await;
        attributes.is_ok_and(|a| !a.contains_key("toolkit"))
    }

    async fn table_size(&self, table: &NodeId, property: &str) -> Option<i32> {
        let value = self.caller.property(&table.app, &table.path, IFACE_TABLE, property).await.ok()?;
        i32::try_from(value).ok().filter(|n| *n > 0)
    }

    async fn list_cell(&self, list: &NodeId, row: i32, column: i32) -> Option<NodeId> {
        let cell: ObjRef = self.caller.call(&list.app, &list.path, IFACE_TABLE, "GetAccessibleAt", &(row, column)).await.ok()?;
        self.node_of(&cell)
    }

    async fn mail_column(&self, list: &NodeId, row: i32, column: i32) -> Option<Column> {
        let cell = self.list_cell(list, row, column).await?;
        let words = async { self.caller.property(&cell.app, &cell.path, IFACE_ACCESSIBLE, "Name").await.ok().and_then(|v| String::try_from(v).ok()) };
        let heading: AxResult<String> = self.caller.call(&list.app, &list.path, IFACE_TABLE, "GetColumnDescription", &(column,)).await;
        let number =
            async { self.caller.property(&cell.app, &cell.path, IFACE_VALUE, "CurrentValue").await.ok().and_then(|v| f64::try_from(v).ok()) };
        let (words, number) = tokio::join!(words, number);
        let words: String = words.unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_CELL_CHARS).collect();
        Some(Column { heading: heading.unwrap_or_default().trim().to_string(), words, number })
    }

    /// Make of `s`, a cell of a table, the message it is in, when its table
    /// is a list of Evolution's. Any other cell is left as it is.
    pub(in crate::provider) async fn mail_item(&self, node: &NodeId, s: &mut Snapshot) {
        let Some(list) = s.parent.clone().filter(|_| self.is_evolution(&node.app)) else { return };
        if !self.is_mail_list(&list).await {
            return;
        }
        let index: AxResult<i32> = self.caller.call(&node.app, &node.path, IFACE_ACCESSIBLE, "GetIndexInParent", &()).await;
        let (rows, columns) = tokio::join!(self.table_size(&list, "NRows"), self.table_size(&list, "NColumns"));
        let (Ok(index), Some(rows), Some(columns)) = (index, rows, columns) else { return };
        // The headings are its first children, before the cells of its rows.
        let row = index / columns - 1;
        if !(0..rows).contains(&row) {
            return;
        }
        let read = join_all((0..columns.min(MAX_COLUMNS)).map(|column| self.mail_column(&list, row, column))).await;
        let words = message_words(&read.into_iter().flatten().collect::<Vec<_>>());
        if words.is_empty() {
            return;
        }
        (s.name, s.name_source) = (words, NameSource::Content);
        s.role = Some(Role::ListItem);
        s.position = u32::try_from(row + 1).ok().zip(u32::try_from(rows).ok());
        // No row of it ever says it is selected; the list knows.
        let selected: Vec<i32> = self.caller.call(&list.app, &list.path, IFACE_TABLE, "GetSelectedRows", &()).await.unwrap_or_default();
        if selected.contains(&row) {
            s.states = s.states.with(State::Selected);
        }
    }

    /// The message chosen in the list that `canvas` has the focus for.
    /// `None` when it is not the canvas of such a list, or none is chosen.
    pub(in crate::provider) async fn chosen_message(&self, canvas: &NodeId) -> Option<NodeId> {
        if !self.is_evolution(&canvas.app) || !matches!(self.raw_role(canvas).await, Ok(raw::LAYERED_PANE | raw::PANEL)) {
            return None;
        }
        // The list is beside the canvas, in what is around both.
        let around = self.parent_of(canvas).await.ok()??;
        for list in self.children(&around).await.ok()?.into_iter().take(4) {
            if self.is_mail_list(&list).await {
                let selected: Vec<i32> = self.caller.call(&list.app, &list.path, IFACE_TABLE, "GetSelectedRows", &()).await.ok()?;
                return self.list_cell(&list, *selected.first()?, 0).await;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{message_words, Column};

    fn column(heading: &str, words: &str, number: Option<f64>) -> Column {
        Column { heading: heading.into(), words: words.into(), number }
    }

    fn message(status: (&str, f64), attachment: f64) -> String {
        message_words(&[
            column("Status", status.0, Some(status.1)),
            column("Attachment", "Attachment", Some(attachment)),
            column("From", "Ada", None),
            column("Subject", "", None),
            column("Date", "Tue 10:00", None),
        ])
    }

    #[test]
    fn a_message_says_what_is_new_about_it_and_not_what_is_usual() {
        assert_eq!(message(("Unseen", 0.0), 0.0), "Unseen, Ada, Tue 10:00");
        assert_eq!(message(("Seen", 1.0), 0.0), "Ada, Tue 10:00");
        assert_eq!(message(("Answered", 2.0), 1.0), "Answered, Attachment, Ada, Tue 10:00");
    }
}
