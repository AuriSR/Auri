//! Going to an item of a list by its first letters, where GTK 3 does not do
//! it: what the state owner needs for it (`first_letter.rs` there).
//!
//! In a tree view of GTK 3 a letter opens a small field to search with, in
//! which the letters after it are typed; in its icon view and its list box
//! nothing happens at all. The lists of Qt, of Java and of LibreOffice go to
//! the item themselves. GTK 4 gives no item the focus that is asked for it.

use super::*;
use crate::provider::document::{raw, IFACE_COMPONENT};
use auri_ax::ItemList;

/// Columns of a table looked into for a row whose own column says nothing (one of check boxes).
const MAX_COLUMNS: i32 = 8;
/// How often, and how long apart, something is looked at that GTK is about to change: a row that comes on screen with
/// the focus, and the focus itself, which GTK takes for gone for a moment as Auri takes a key from it under X11.
const LOOKS: u32 = 6;
const LOOK_AGAIN: Duration = Duration::from_millis(25);

/// Whether an object with the focus is such a list, or an item of one.
pub(super) fn searched_by_letter(raw_role: u32, toolkit: Toolkit, states: StateSet) -> bool {
    let of_a_list = matches!(raw_role, raw::TABLE | raw::TREE_TABLE | raw::TABLE_CELL | raw::LAYERED_PANE | raw::ICON | raw::LIST_ITEM);
    toolkit == Toolkit::Gtk3 && of_a_list && states.contains(State::Focusable)
}

impl AtspiProvider {
    /// The list `item` is in, or is. `None` for what is no such list.
    pub(super) async fn list_of_item(&self, item: &NodeId) -> AxResult<Option<ItemList>> {
        let role = self.raw_role(item).await?;
        let (list, at) = match role {
            raw::TABLE | raw::TREE_TABLE | raw::LAYERED_PANE => (item.clone(), None),
            raw::TABLE_CELL => {
                let Some(cell) = self.cell_around(item, true).await? else { return Ok(None) };
                (cell.table, Some((cell.row, cell.column)))
            }
            raw::ICON | raw::LIST_ITEM => {
                let Some(parent) = self.parent_of(item).await? else { return Ok(None) };
                (parent, Some((self.index_in_parent(item).await?, 0)))
            }
            _ => return Ok(None),
        };
        let of_rows = match (role, self.raw_role(&list).await?) {
            (raw::ICON | raw::LAYERED_PANE, raw::LAYERED_PANE) | (raw::LIST_ITEM, raw::LIST_BOX) => false,
            (raw::TABLE_CELL | raw::TABLE | raw::TREE_TABLE, raw::TABLE | raw::TREE_TABLE) => true,
            _ => return Ok(None),
        };
        // Evolution's own list of messages looks for them itself.
        if of_rows && self.is_mail_list(&list).await {
            return Ok(None);
        }
        let (count, column) = if of_rows {
            let (rows, columns) = self.size_of_table(&list).await?;
            let column = match at {
                Some((row, column)) => self.column_with_keyboard(&list, row, columns).await.unwrap_or(column),
                None => 0,
            };
            (rows, Some((column, columns)))
        } else {
            (i32::try_from(self.child_count_of(&list).await?).unwrap_or(i32::MAX), None)
        };
        Ok(Some(ItemList { list, count, at: at.map(|(place, _)| place), column }))
    }

    /// The column of the cell in `row` that has the focus: the row is known to Auri by its first cell.
    async fn column_with_keyboard(&self, table: &NodeId, row: i32, columns: i32) -> Option<i32> {
        let columns = 0..columns.min(MAX_COLUMNS);
        let focused = join_all(columns.clone().map(|column| async move {
            let cell = self.cell_in(table, row, column).await.ok()??;
            self.live_states(&cell).await.ok().filter(|states| states.contains(State::Focused))
        }));
        columns.zip(focused.await).find(|(_, focused)| focused.is_some()).map(|(column, _)| column)
    }

    async fn item_at(&self, list: &ItemList, place: i32, column: i32) -> AxResult<Option<NodeId>> {
        match list.column {
            Some(_) => self.cell_in(&list.list, place, column).await,
            None => self.child_at(&list.list, place).await,
        }
    }

    /// What one item says: its name, its text (GTK's icons), or the names inside it. `None` when it does not answer.
    async fn text_of_item(&self, list: &ItemList, place: i32, column: i32) -> Option<String> {
        let item = match self.item_at(list, place, column).await {
            Ok(Some(item)) => item,
            // An object that is gone, or of no name: no item to go to.
            Ok(None) | Err(AxError::Gone) => return Some(String::new()),
            Err(_) => return None,
        };
        // Caja leaves the field a file was renamed in among its icons.
        if list.column.is_none() && !matches!(self.raw_role(&item).await.ok()?, raw::ICON | raw::LIST_ITEM) {
            return Some(String::new());
        }
        let name = self.name(&item).await.ok()?;
        if !name.trim().is_empty() {
            return Some(name.trim().to_string());
        }
        if let Some(caption) = self.icon_caption(&item).await {
            return Some(caption);
        }
        Some(self.name_from_content(&item, CONTENT_DEPTH, "").await.unwrap_or_default())
    }

    /// What the items at `places` say, asked of all of them at once.
    pub(super) async fn texts_of_items(&self, list: &ItemList, places: &[i32]) -> Vec<Option<String>> {
        let own = list.column.map_or(0, |(column, _)| column);
        let mut texts = join_all(places.iter().map(|place| self.text_of_item(list, *place, own))).await;
        let columns = list.column.map_or(0, |(_, columns)| columns).min(MAX_COLUMNS);
        for column in (0..columns).filter(|column| *column != own) {
            let silent: Vec<usize> = texts.iter().enumerate().filter(|(_, t)| t.as_deref() == Some("")).map(|(i, _)| i).collect();
            if silent.is_empty() {
                break;
            }
            let found = join_all(silent.iter().map(|i| self.text_of_item(list, places[*i], column))).await;
            for (i, text) in silent.into_iter().zip(found) {
                texts[i] = text;
            }
        }
        texts
    }

    /// Whether the keyboard is on the item at `place`, or in the list at all for `None` and for a table.
    pub(super) async fn keyboard_on_item(&self, list: &ItemList, place: Option<i32>) -> AxResult<bool> {
        for _ in 1..LOOKS {
            if self.keyboard_seen_on_item(list, place).await? {
                return Ok(true);
            }
            tokio::time::sleep(LOOK_AGAIN).await;
        }
        self.keyboard_seen_on_item(list, place).await
    }

    async fn keyboard_seen_on_item(&self, list: &ItemList, place: Option<i32>) -> AxResult<bool> {
        // A tree view says itself that it has the focus, whichever of its cells has it too.
        let Some(place) = place.filter(|_| list.column.is_none()) else {
            return Ok(self.live_states(&list.list).await?.contains(State::Focused));
        };
        let Some(item) = self.item_at(list, place, 0).await? else { return Ok(false) };
        let states = self.live_states(&item).await?;
        if !states.contains(State::Focused) {
            return Ok(false);
        }
        // Caja's view goes on calling its icon focused after Tab left it; the view itself says when it has the focus.
        if self.raw_role(&item).await? == raw::ICON && !states.contains(State::Selectable) {
            return Ok(self.live_states(&list.list).await?.contains(State::Focused));
        }
        Ok(true)
    }

    /// The keyboard goes to the item at `place`, which is selected alone, as with the arrows. False when nothing is
    /// there for the user.
    pub(super) async fn move_to_item(&self, list: &ItemList, place: i32) -> AxResult<bool> {
        let column = list.column.map_or(0, |(column, _)| column);
        let Some(item) = self.item_at(list, place, column).await? else { return Ok(false) };
        if list.column.is_some() {
            // GTK selects the row, and brings it on screen.
            return self.item_takes_focus(&item).await;
        }
        let shown = self.live_states(&item).await?.contains(State::Showing);
        let row = self.raw_role(&item).await? == raw::LIST_ITEM;
        // A row its list box filters out was given no size. One only scrolled away is not "showing" either.
        if row && !shown && self.size_of(&item).await?.is_some_and(|(width, height)| width <= 1 && height <= 1) {
            return Ok(false);
        }
        self.item_takes_focus(&item).await?;
        if row && !shown && !self.comes_on_screen(&item).await {
            // It was filtered out after it had been shown: nothing is there for the user.
            if let Some(before) = list.at {
                if let Some(before) = self.item_at(list, before, 0).await? {
                    let _ = self.take_focus(&before).await;
                }
            }
            return Ok(false);
        }
        // Enter works on what is selected: it would open the item the user came from.
        let view = &list.list;
        let _ = self.caller.call::<_, bool>(&view.app, &view.path, IFACE_SELECTION, "ClearSelection", &()).await;
        let _ = self.caller.call::<_, bool>(&view.app, &view.path, IFACE_SELECTION, "SelectChild", &(place,)).await;
        Ok(true)
    }

    async fn item_takes_focus(&self, item: &NodeId) -> AxResult<bool> {
        if self.take_focus(item).await? {
            Ok(true)
        } else {
            Err(AxError::NotSupported)
        }
    }

    async fn size_of(&self, item: &NodeId) -> AxResult<Option<(i32, i32)>> {
        self.caller.call(&item.app, &item.path, IFACE_COMPONENT, "GetSize", &()).await.map(Some)
    }

    async fn comes_on_screen(&self, item: &NodeId) -> bool {
        for look in 0..LOOKS {
            if look > 0 {
                tokio::time::sleep(LOOK_AGAIN).await;
            }
            if self.live_states(item).await.is_ok_and(|states| states.contains(State::Showing)) {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lists_of_gtk_3_are_gone_through_by_letter() {
        let focusable = StateSet::of(&[State::Focusable]);
        for role in [raw::TABLE_CELL, raw::ICON, raw::LIST_ITEM, raw::TREE_TABLE] {
            assert!(searched_by_letter(role, Toolkit::Gtk3, focusable));
            assert!(!searched_by_letter(role, Toolkit::Gtk4, focusable));
            assert!(!searched_by_letter(role, Toolkit::Qt, focusable));
            assert!(!searched_by_letter(role, Toolkit::Gtk3, StateSet::default()), "a cell nobody can come to");
        }
        assert!(!searched_by_letter(raw::PUSH_BUTTON, Toolkit::Gtk3, focusable));
    }
}
