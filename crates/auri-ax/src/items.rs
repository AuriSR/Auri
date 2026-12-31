//! The items of a list whose application has no first-letter navigation, and the buttons no key reaches.

use crate::NodeId;

/// A list as a search among its items sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemList {
    /// The list, the table or the view of icons.
    pub list: NodeId,
    /// How many items it has.
    pub count: i32,
    /// The place of the item asked about, counted from zero. `None` when it
    /// was the list itself, with no item in it that has the focus.
    pub at: Option<i32>,
    /// Of a table, whose items are its rows: the column the user is in, and
    /// how many there are.
    pub column: Option<(i32, i32)>,
}

/// What came of moving the focus to an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Went {
    /// No item is there for the user: it is filtered out, or gone.
    Nowhere,
    /// The application says itself that the item has the focus.
    There,
    /// This item has the focus, and the application says nothing of it.
    Untold(NodeId),
}

/// What came of pressing a button that no key reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Done,
    /// It has the focus now, and Enter presses it.
    WithEnter,
}
