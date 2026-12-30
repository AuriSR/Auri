//! What is active when Auri starts, or is connected again, is presented
//! though nothing reports it anew. Auri is often started while the user signs
//! in, before the desktop can be read: GNOME opens its overview then, and
//! tells nothing of it. So it is looked for a few times more, until something
//! has the focus. So is what is active after a window was left and nothing
//! says where the user went.

use super::*;

/// How long after a look that found nothing the next one is.
const AGAIN: Duration = Duration::from_millis(500);
/// How many times it is looked for after the first.
const TIMES: u8 = 8;

/// After a window was left and no other was reported: when it is looked for
/// first, and how many times more. A Wayland desktop can give the keyboard
/// back to a window whose toolkit does not say so again.
const AFTER_LEAVING: Duration = Duration::from_millis(250);
const TIMES_AFTER_LEAVING: u8 = 2;

/// When the next look is, and how many there are after it.
pub(super) type Next = Option<(Tick, u8)>;

impl<P: Provider> Core<P> {
    /// The window that is active is presented, or looked for in a moment.
    pub(super) async fn look_at_active_window(&mut self) {
        self.look_for_active_window(TIMES, Duration::ZERO).await;
    }

    /// The window the user was in was left, and none was come to.
    pub(super) fn look_where_the_user_went(&mut self) {
        if self.first_look.is_none() {
            self.first_look = Some((Tick::now() + AFTER_LEAVING, TIMES_AFTER_LEAVING));
        }
    }

    /// The time of another look has come, when it has.
    pub(super) async fn look_once_more(&mut self) {
        let Some((_, left)) = self.first_look.take_if(|next| next.0 <= Tick::now()) else { return };
        if self.tracker.focus.is_none() && self.pending_window.is_none() {
            // What has just come to the front is given time to say where the focus is in it.
            self.look_for_active_window(left, self.cfg.window_grace).await;
        }
    }

    async fn look_for_active_window(&mut self, left: u8, grace: Duration) {
        match self.provider.active_window().await {
            Ok(Some(window)) => self.pending_window = Some((window, Tick::now() + grace)),
            Ok(None) => {}
            Err(e) => tracing::debug!(error = %e, "could not determine the active window"),
        }
        // Also after one was found: what the desktop reported while it started may take it back.
        self.first_look = left.checked_sub(1).map(|left| (Tick::now() + AGAIN, left));
    }
}
