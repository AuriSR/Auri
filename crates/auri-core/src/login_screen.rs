//! A login screen that no key reaches Auri in (GDM's, a session of
//! Wayland): `CoreConfig::keyless`. What a key does elsewhere is done by
//! what the login screen reports: a focus that moves cuts off what is being
//! said, and so does what is typed, which is said as the character for what
//! is hidden though no key explains it.
//!
//! Such a session may go on behind another one: the user signed in, or
//! somebody switched to another session. Nothing of it is said or read then
//! (`HostNews::InFront`), and where the focus is is looked at again once it
//! is back.

use super::*;

/// How long after an announcement (that the password was wrong) a focus
/// waits for its end: the login screen gives the field the focus again a
/// moment after it, and nobody else tells the user why.
const HEARD_OUT: Duration = Duration::from_secs(5);

pub(super) struct LoginScreen {
    /// Another session is in front.
    pub(super) away: bool,
    /// A focus was said: what is said as Auri starts is not cut off by the first one.
    focus_said: bool,
}

impl LoginScreen {
    pub(super) fn new(away: bool) -> Self {
        LoginScreen { away, focus_said: false }
    }
}

impl<P: Provider> Core<P> {
    /// This session came to the front, or another one did.
    pub(super) async fn on_front(&mut self, front: bool) {
        if self.login.away != front {
            return;
        }
        self.login.away = !front;
        tracing::info!(front, "the session of this login screen");
        self.stop_say_all();
        self.stop_reading();
        self.stop_review_say_all();
        // Also what a key press would not silence.
        self.speech.cancel_all();
        self.speech.cancel(self.speech_in_flight.unfinished());
        // Whoever comes back to it may find something else there.
        self.review_forget();
        self.touch = None;
        self.braille_forget();
        self.forget_everything();
        self.plain_window = None;
        self.reported_focus = None;
        self.pending_alert = None;
        self.focus_untold = None;
        self.awaited = None;
        self.first_look = None;
        if front {
            self.look_at_active_window().await;
        }
    }

    /// Whether the event `kind` comes while another session is in front: it
    /// is not read. That something went away is always taken in.
    pub(super) fn event_while_away(&mut self, kind: &EventKind) -> bool {
        if !self.login.away || matches!(kind, EventKind::Defunct(_) | EventKind::ApplicationGone(_)) {
            return false;
        }
        self.skip("an event while another session is in front", control::event_node(kind));
        true
    }

    /// Something of `group` is about to be said. Without keys, a new focus
    /// and what is typed cut off what is being said, as the key would have.
    pub(super) fn cut_in_without_keys(&mut self, group: Option<Group>) {
        if !self.cfg.keyless {
            return;
        }
        let lately = |at: Option<Tick>| at.is_some_and(|at| at.elapsed() < HEARD_OUT);
        let cuts = match group {
            Some(TEXT_GROUP) => true,
            Some(FOCUS_GROUP) => {
                let announced = lately(self.last_announcement.as_ref().map(|a| a.2)) || lately(self.last_alert.as_ref().map(|a| a.2));
                std::mem::replace(&mut self.login.focus_said, true) && !announced
            }
            _ => false,
        };
        if cuts {
            self.speech.cancel_all();
        }
    }
}
