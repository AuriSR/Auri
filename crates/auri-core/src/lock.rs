//! A lock screen, read as NVDA reads the one of Windows (its
//! `utils.security`): while one is up, only what draws it is read, and only
//! the commands NVDA's `getSafeScripts` lists run. What is below it is not
//! read whatever asks: the provider fails every question about it, and its
//! events are dropped here (NVDA's `isBelowLockScreen`). Nothing is said
//! as it comes or goes; what the Auri Cursor, the Touch Cursor and the
//! braille display were on is forgotten, and where the focus is is looked
//! at again, a moment later, as NVDA looks.

use super::*;

/// The commands that run while a lock screen is up: NVDA's safe scripts,
/// as Auri's commands are named. Every command of the Touch Cursor is one
/// (NVDA's touch exploration).
const SAFE: [&str; 34] = [
    "speech.stop",
    "read.focus",
    "read.window-title",
    "read.time",
    "read.battery",
    "review.left-click",
    "review.right-click",
    "review.route-pointer",
    "review.to-pointer",
    "review.current-object",
    "review.location",
    "review.focus-here",
    "review.to-focus",
    "object.parent",
    "object.next",
    "object.previous",
    "object.first-child",
    "object.next-in-flow",
    "object.previous-in-flow",
    "object.activate",
    "review.home",
    "review.end",
    "review.previous-line",
    "review.current-line",
    "review.next-line",
    "review.previous-word",
    "review.current-word",
    "review.next-word",
    "review.previous-character",
    "review.current-character",
    "review.next-character",
    "review.start-of-line",
    "review.end-of-line",
    "review.say-all",
];

/// Whether command `id` runs while a lock screen is up.
pub(super) fn safe_while_locked(id: &str) -> bool {
    SAFE.contains(&id) || id.starts_with("touch.")
}

/// How long after a lock screen came or went the focus is looked at (NVDA's `REFOCUS_DELAY_MS`).
const LOOK_AGAIN: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(super) struct Lock {
    /// A lock screen is up.
    pub(super) up: bool,
    /// What the window system told last of the active window while it was,
    /// for when it is gone.
    plain: Option<Option<PlainWindow>>,
}

impl<P: Provider> Core<P> {
    /// A lock screen came up, or went.
    pub(super) async fn on_lock(&mut self, up: bool) {
        if self.lock.up == up {
            return;
        }
        self.lock.up = up;
        tracing::info!(up, "lock screen");
        self.addons_locked(up);
        // NVDA's speech viewer clears what it shows, and its check box cannot be changed.
        let newest = self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).last_seq();
        self.speech_viewer.set_locked(up, newest);
        self.stop_reading();
        self.stop_say_all();
        self.stop_review_say_all();
        self.leave_resources();
        if self.browse.modal.take().is_some() {
            self.apply_layers();
        }
        // Keys are typed into the lock screen, not described, and not given to an add-on.
        self.addon_release_keys();
        if self.helping {
            self.helping = false;
            if let Some(switch) = self.input_help.as_ref() {
                let _ = switch(false);
            }
        }
        // What the cursors knew is of the other side.
        self.review_forget();
        self.touch = None;
        self.braille_forget();
        let plain = self.lock.plain.take();
        // A focus the lock screen took before word of it came stays.
        let focus = self.tracker.focus.clone();
        let stays = match &focus {
            Some(f) if up => !self.provider.withheld(f).await,
            _ => false,
        };
        if stays {
            return;
        }
        self.forget_everything();
        self.plain_window = None;
        self.reported_focus = None;
        self.pending_alert = None;
        if let Some(Some(window)) = plain.filter(|_| !up) {
            return self.on_plain_window(Some(PlainWindow { since: Instant::now(), ..window })).await;
        }
        if let Ok(Some(window)) = self.provider.active_window().await {
            self.pending_window = Some((window, Tick::now() + LOOK_AGAIN));
        }
    }

    /// Whether the event `kind` is of what is below a lock screen that is
    /// up: it is not read. That something went away is always taken in.
    pub(super) async fn withheld_event(&mut self, kind: &EventKind) -> bool {
        if !self.lock.up || matches!(kind, EventKind::Defunct(_) | EventKind::ApplicationGone(_)) {
            return false;
        }
        let Some(node) = control::event_node(kind) else { return false };
        if !self.provider.withheld(&node).await {
            return false;
        }
        self.skip("below the lock screen", Some(node));
        true
    }

    /// The window system told of the active window while a lock screen is
    /// up: kept for when it is gone, and not read.
    pub(super) fn plain_window_while_locked(&mut self, window: Option<PlainWindow>) -> bool {
        if !self.lock.up {
            return false;
        }
        self.lock.plain = Some(window);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_safe_commands_are_commands() {
        for id in SAFE {
            assert!(crate::lookup_command(id).is_some(), "{id} is no command");
        }
        assert!(safe_while_locked("touch.next") && safe_while_locked("review.next-line"));
        for unsafe_one in
            ["menu.open", "read.clipboard", "read.line", "read.foreground", "speech.repeat-last", "help.input", "auri.quit", "auri.restart", "app.sleep"]
        {
            assert!(!safe_while_locked(unsafe_one), "{unsafe_one}");
        }
    }
}
