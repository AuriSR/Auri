//! Focus that went to something else without a word of where. GTK 4 says that
//! an object lost the focus, but not what has it now when that was only just
//! made: the terminal in a new tab of GNOME Console, say. What the user types
//! goes there, so it is looked for in the window a moment later.

use super::*;
use auri_ax::Toolkit;

/// How long after the report the window is asked. When GTK 4 tells where the
/// focus went, it does so right after it.
const ASKED_AFTER: Duration = Duration::from_millis(100);

/// What lost the focus, when that was reported, and when to look.
pub(super) type Untold = Option<(NodeId, Instant, Tick)>;

impl<P: Provider> Core<P> {
    pub(super) fn on_focus_lost(&mut self, node: NodeId, arrival: Instant) {
        let gtk4 = self.tracker.presented.as_ref().is_some_and(|s| s.toolkit == Toolkit::Gtk4);
        if gtk4 && self.tracker.reported.as_ref() == Some(&node) {
            self.focus_untold = Some((node, arrival, Tick::now() + ASKED_AFTER));
        }
    }

    /// The time to look has come, when it has.
    pub(super) async fn look_for_untold_focus(&mut self) {
        let Some((lost, arrival, _)) = self.focus_untold.take_if(|untold| untold.2 <= Tick::now()) else { return };
        // The window was left, another comes, or the focus went where its report says.
        let elsewhere = self.tracker.window_left
            || self.pending_window.is_some()
            || self.tracker.reported.as_ref() != Some(&lost)
            || self.queue.any_pending(|kind| matches!(kind, EventKind::FocusGained(_)));
        let Some((window, _)) = self.window_title.clone().filter(|_| !elsewhere) else { return };
        if let Ok(Some(focused)) = self.provider.focused_within(&window).await {
            if focused != lost && focused != window {
                self.on_focus(focused, arrival, false).await;
            }
        }
    }
}
