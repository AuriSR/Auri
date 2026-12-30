//! Focus that went to something else without a word of where. GTK 4 says that
//! an object lost the focus, but not what has it now when that was only just
//! made: the terminal in a new tab of GNOME Console, say. Nor does it say so
//! when what had the focus is gone and something else was put in its place:
//! GNOME Text Editor does that as it opens the documents of the last time.
//! What the user types goes there, so it is looked for in the window a moment
//! later.

use super::*;
use auri_ax::Toolkit;

/// How long after the report the window is asked. When GTK 4 tells where the
/// focus went, it does so right after it.
const ASKED_AFTER: Duration = Duration::from_millis(100);

/// What was last known of an object that is gone.
pub(super) struct Was {
    presented: Snapshot,
    /// Where the caret was in its text, and the line it was on.
    text: Option<(i32, Option<String>)>,
}

/// An object that lost the focus.
pub(super) struct Untold {
    node: NodeId,
    /// When that was reported.
    arrival: Instant,
    /// When to look for what has the focus now.
    pub(super) look: Tick,
    /// The object is gone: what it was.
    was: Option<Was>,
}

impl<P: Provider> Core<P> {
    pub(super) fn on_focus_lost(&mut self, node: NodeId, arrival: Instant) {
        if self.presented_by_gtk4() && self.tracker.reported.as_ref() == Some(&node) {
            self.focus_untold = Some(Untold { node, arrival, look: Tick::now() + ASKED_AFTER, was: None });
        }
    }

    fn presented_by_gtk4(&self) -> bool {
        self.tracker.presented.as_ref().is_some_and(|s| s.toolkit == Toolkit::Gtk4)
    }

    /// What `node`, which has the focus and is about to be forgotten because
    /// it is gone, was; `None` when its toolkit says where the focus goes.
    pub(super) fn what_it_was(&self, node: &NodeId) -> Option<Was> {
        let presented = self.tracker.presented.clone().filter(|_| self.presented_by_gtk4())?;
        let text = self.text.as_ref().filter(|t| &t.node == node).map(|t| (t.caret, t.line.as_ref().map(|line| line.text.clone())));
        Some(Was { presented, text })
    }

    /// It is gone, and nothing was found that has the focus in its place.
    pub(super) fn focus_gone_untold(&mut self, node: &NodeId, was: Was) {
        self.focus_untold = Some(Untold { node: node.clone(), arrival: Instant::now(), look: Tick::now() + ASKED_AFTER, was: Some(was) });
    }

    /// The time to look has come, when it has.
    pub(super) async fn look_for_untold_focus(&mut self) {
        let Some(Untold { node: lost, arrival, was, .. }) = self.focus_untold.take_if(|untold| untold.look <= Tick::now()) else { return };
        let nowhere = self.tracker.focus.is_none() && self.tracker.reported.is_none() && !self.tracker.chain.is_empty();
        let as_it_was = if was.is_some() { nowhere } else { self.tracker.reported.as_ref() == Some(&lost) };
        // The window was left, another comes, or the focus went where its report says.
        let elsewhere = self.tracker.window_left
            || self.pending_window.is_some()
            || !as_it_was
            || self.queue.any_pending(|kind| matches!(kind, EventKind::FocusGained(_)));
        let Some((window, _)) = self.window_title.clone().filter(|_| !elsewhere) else { return };
        let Ok(Some(focused)) = self.provider.focused_within(&window).await else { return };
        if focused == lost || focused == window {
            return;
        }
        // The same field made anew, with the same in it, was said already.
        if let Some(was) = was {
            if self.stands_for(&focused, &was).await {
                self.browse.said_before_focus = Some((focused.clone(), Tick::now()));
            }
        }
        self.on_focus(focused, arrival, false).await;
    }

    /// Whether `node` is what `was` was, for the user: nothing of it would be said otherwise.
    async fn stands_for(&self, node: &NodeId, was: &Was) -> bool {
        let Ok(now) = self.provider.snapshot(node).await else { return false };
        let same = |a: &Snapshot, b: &Snapshot| a.role() == b.role() && a.name == b.name && a.description == b.description && a.states == b.states;
        if !same(&now, &was.presented) {
            return false;
        }
        let text = read_focus_text(&*self.provider, &now).await;
        text.map(|t| (t.state.caret, t.line.map(|line| line.text))) == was.text
    }
}
