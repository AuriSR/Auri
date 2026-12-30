//! The row the user is on goes away while the view it was in goes on having
//! the focus: another folder is shown in the same list.

use super::*;

/// How many levels above an object that is gone the view it was in is looked for: a row of a tree
/// may be under other rows.
const MAX_ROWS_ABOVE: usize = 8;

impl<P: Provider> Core<P> {
    /// The object the user was on, `gone`, is gone. The view it was in may go on
    /// having the focus: a file chooser or a file manager shows another
    /// folder in the same list, whose rows are all others from then on.
    /// Toolkits say nothing of the focus then, which did not move; the row
    /// the list names next, or selects, is what the user is on. Nothing is
    /// said of the view, and what it reports meanwhile is not missed.
    pub(super) async fn focused_object_gone(&mut self, gone: &NodeId) {
        let above: Vec<NodeId> = self.tracker.chain.iter().skip_while(|n| *n != gone).skip(1).take(MAX_ROWS_ABOVE).cloned().collect();
        // The list said itself which of its items the user was on.
        let by_descendant = self.tracker.item_by_descendant && self.tracker.reported.as_ref() != Some(gone);
        let a_row = |s: &Snapshot| matches!(s.role(), Role::TreeItem | Role::ListItem | Role::Cell | Role::RowHeader);
        let was_row = self.tracker.presented.as_ref().is_some_and(a_row);
        let was = self.what_it_was(gone);
        self.lose_focused_object(above.first());
        let mut kept = None;
        for holder in above {
            if self.queue.has_pending_focus() {
                break;
            }
            let read = self.provider.snapshot(&holder).await;
            tracing::debug!(?holder, role = ?read.as_ref().map(Snapshot::role), states = ?read.as_ref().map(|s| s.states).ok(), was_row, "what the user was on is gone from what holds it");
            match read {
                // A row under another row: that one is no view, and gone too as a rule.
                Ok(s) if a_row(&s) => {}
                Err(AxError::Gone) => {}
                Ok(view) if !view.is_unreadable() => {
                    // A list of GTK 3 is of no known role while it has no rows.
                    let holds = matches!(view.role(), Role::Panel | Role::Table | Role::Tree | Role::List | Role::Unknown(_));
                    kept = (holds && view.states.contains(auri_ax::State::Focused)).then_some((holder, Some(view)));
                    break;
                }
                // Busy with the very change (a folder of thousands of files): what a row with the focus was in has it.
                Ok(_) | Err(AxError::Unresponsive) => {
                    kept = was_row.then_some((holder, None));
                    break;
                }
                Err(_) => break,
            }
        }
        let Some((holder, view)) = kept.filter(|_| !self.queue.has_pending_focus()) else {
            if let Some(was) = was {
                self.focus_gone_untold(gone, was);
            }
            return self.provider.watch_changes(None);
        };
        self.provider.watch_changes(Some(&holder));
        self.tracker.focus = Some(holder.clone());
        self.tracker.reported = Some(holder);
        self.tracker.item_by_descendant = by_descendant;
        self.tracker.presented = view;
        // The row at the same place is another one now.
        self.last_cell = None;
    }
}
