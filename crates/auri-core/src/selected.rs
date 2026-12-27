//! An item of a list, a tree or a table that the user selects or unselects
//! while staying on it: Control+Space, or Space in a list that selects by it.
//!
//! Moving through a list selects too, and says nothing of it: the item come
//! to is what is said. So this is said only for a key that is no movement.

use super::*;
use crate::KeyCause;
use auri_rules::{Fragment, StateWord};

/// A letter typed in a list goes to the item it begins, and the one that is
/// left is unselected a moment before the focus moves (6 ms measured in Qt).
const FOCUS_FOLLOWS: Duration = Duration::from_millis(30);

fn is_item(subject: &Snapshot) -> bool {
    matches!(subject.role(), Role::Cell | Role::ListItem | Role::TreeItem)
}

impl<P: Provider> Core<P> {
    /// "selected" or "not selected" when that is what changed of the item
    /// the user is on, and the key pressed last did it.
    pub(super) async fn selection_word(&self, previous: &Snapshot, current: &Snapshot, arrival: Instant) -> Option<Fragment> {
        let selected = current.states.contains(auri_ax::State::Selected);
        if !is_item(current) || selected == previous.states.contains(auri_ax::State::Selected) {
            return None;
        }
        if !matches!(self.cause(arrival), Some(KeyCause::Shortcut | KeyCause::Format(_) | KeyCause::Typing)) {
            return None;
        }
        // A shortcut may go to another item too.
        tokio::time::sleep(FOCUS_FOLLOWS).await;
        if self.queue.has_pending_focus() || self.queue.any_pending(|k| matches!(k, EventKind::ActiveDescendantChanged { .. })) {
            return None;
        }
        Some(Fragment::State(if selected { StateWord::Selected } else { StateWord::NotSelected }))
    }

    /// A list that tells only that its selection changed, not which item is
    /// selected now (GTK 3's list box): the item the user is on is read again.
    /// True when that is all there is to it.
    pub(super) async fn item_toggled(&mut self, source: &NodeId, arrival: Instant) -> bool {
        if !matches!(self.cause(arrival), Some(KeyCause::Shortcut | KeyCause::Format(_) | KeyCause::Typing)) {
            return false;
        }
        let on_it = self.tracker.presented.as_ref().is_some_and(|s| is_item(s) && s.parent.as_ref() == Some(source));
        let Some(item) = self.tracker.focus.clone().filter(|_| on_it) else { return false };
        // A list that keeps the focus itself says by its selection alone where the user went.
        if self.tracker.on_item
            && !self.tracker.item_by_descendant
            && self.provider.selected_child(source).await.is_ok_and(|now| now.is_some_and(|now| now != item))
        {
            return false;
        }
        self.on_changed(item, arrival).await;
        true
    }
}
