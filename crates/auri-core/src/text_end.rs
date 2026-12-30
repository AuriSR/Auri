//! Reports of an edit or of the caret "at the end", with no place. GNOME
//! Shell's own fields (the search of the overview, Alt+F2, the password on
//! the lock screen) say -1 for the place of what is typed at the end of
//! their text, and for the caret when it goes there. Where the end was is
//! counted from the edits as they are reported: the text itself may already
//! hold the characters typed next.

use super::*;
use auri_ax::AxResult;

/// The place such a report gives.
pub(super) const AT_THE_END: i32 = -1;

impl<P: Provider> Core<P> {
    /// Where `length` characters were put in that a report says are at the
    /// end of `node`. Counted on by the reports after it; asked of the
    /// application for the first one, less what is still waiting to be handled.
    pub(super) async fn put_in_at_the_end(&mut self, node: &NodeId, length: i32) -> Option<i32> {
        let before = match self.text.as_ref().filter(|t| t.node == *node)?.counted {
            Some(counted) => counted,
            None => {
                let now = self.provider.text_state(node).await.ok()?.length;
                let waiting = self.queue.sum_pending(|kind| match kind {
                    EventKind::TextInserted { node: n, length, .. } if n == node => i64::from(*length),
                    EventKind::TextDeleted { node: n, length, .. } if n == node => -i64::from(*length),
                    _ => 0,
                });
                i32::try_from(i64::from(now) - waiting - i64::from(length)).ok().filter(|before| *before >= 0)?
            }
        };
        if let Some(t) = self.text.as_mut() {
            t.counted = Some(before);
        }
        Some(before)
    }

    /// Characters came into the text followed (`by` above zero) or went from it.
    pub(super) fn text_counted(&mut self, by: i32) {
        if let Some(t) = self.text.as_mut() {
            t.counted = t.counted.and_then(|c| c.checked_add(by)).filter(|c| *c >= 0);
        }
    }

    /// Where the caret is that a report puts at the end.
    pub(super) async fn caret_at_the_end(&self, node: &NodeId) -> AxResult<i32> {
        self.provider.text_state(node).await.map(|state| state.caret)
    }
}
