//! NVDA's speech viewer as the state owner and the control server share
//! it: whether its window is to be shown, from where in the output log it
//! shows what was said, and whether a lock screen is up. The state owner
//! turns it on and off by its command and tells of the lock screen; the
//! window waits on it through the control socket, and turns it off when it
//! is closed.

use std::sync::Arc;
use tokio::sync::watch;

/// What the speech viewer is now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewerState {
    /// It is on: its window is shown.
    pub shown: bool,
    /// The newest sequence number of the output log when it was turned on:
    /// its window shows what was said after it.
    pub from: u64,
    /// A lock screen is up.
    pub locked: bool,
    /// The newest sequence number of the output log when a lock screen
    /// came last: what was said before is not shown again.
    pub cleared: u64,
    /// How many times it was turned on.
    pub generation: u64,
}

/// The speech viewer, shared. Cheap to clone.
#[derive(Clone)]
pub struct SpeechViewer(Arc<watch::Sender<ViewerState>>);

impl Default for SpeechViewer {
    fn default() -> Self {
        SpeechViewer(Arc::new(watch::channel(ViewerState::default()).0))
    }
}

impl std::fmt::Debug for SpeechViewer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.state().fmt(f)
    }
}

impl SpeechViewer {
    pub fn state(&self) -> ViewerState {
        *self.0.borrow()
    }

    /// Turn it on, to show what is said after sequence number `from`.
    /// False when it was on already: what it shows is left as it is.
    pub fn show(&self, from: u64) -> bool {
        self.0.send_if_modified(|s| {
            let was = std::mem::replace(&mut s.shown, true);
            if !was {
                s.from = from;
                s.generation += 1;
            }
            !was
        })
    }

    /// Turn it off. False when it was off already.
    pub fn hide(&self) -> bool {
        self.0.send_if_modified(|s| std::mem::replace(&mut s.shown, false))
    }

    /// A lock screen came up, or went. `newest`: the newest sequence number
    /// of the output log as it came: what was said until then is not shown again.
    pub fn set_locked(&self, locked: bool, newest: u64) {
        self.0.send_if_modified(|s| {
            let changed = std::mem::replace(&mut s.locked, locked) != locked;
            if changed && locked {
                s.cleared = newest;
            }
            changed
        });
    }

    /// Changes whenever it is turned on or off, or a lock screen comes or goes.
    pub fn watch(&self) -> watch::Receiver<ViewerState> {
        self.0.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_off_and_the_lock_screen_are_told_once_each() {
        let viewer = SpeechViewer::default();
        let mut news = viewer.watch();
        assert!(viewer.show(7));
        assert!(!viewer.show(9), "on already: it shows from where it did");
        assert_eq!(viewer.state(), ViewerState { shown: true, from: 7, locked: false, cleared: 0, generation: 1 });
        assert!(news.has_changed().unwrap());
        news.borrow_and_update();
        viewer.set_locked(false, 8);
        assert!(!news.has_changed().unwrap(), "nothing changed");
        viewer.set_locked(true, 8);
        viewer.set_locked(true, 9);
        assert!(news.has_changed().unwrap());
        assert!(viewer.hide());
        assert!(!viewer.hide());
        assert_eq!(viewer.state(), ViewerState { shown: false, from: 7, locked: true, cleared: 8, generation: 1 });
        viewer.set_locked(false, 10);
        assert!(viewer.show(11));
        assert_eq!(viewer.state(), ViewerState { shown: true, from: 11, locked: false, cleared: 8, generation: 2 });
    }
}
