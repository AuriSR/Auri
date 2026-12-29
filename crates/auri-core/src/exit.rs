//! Leaving Auri, and starting it again (NVDA's `onExitCommand` and `restart`).
//!
//! The key that quits Auri opens a window that asks what is to be done. That
//! window must never be what keeps a user from quitting: where none can come,
//! Auri ends at once. A program that asks for the same is not asked back.

use super::*;
use auri_control::RunOutcome;

impl<P: Provider> Core<P> {
    /// Give the command that restarts Auri a way to do it. The function does
    /// not wait: a new Auri ends this one, and when none comes the state
    /// owner is told ([`CoreRequest::NotRestarted`]).
    pub fn with_restart(mut self, restart: impl Fn() + Send + Sync + 'static) -> Self {
        self.restart = Some(Box::new(restart));
        self
    }

    /// The user quits Auri: whether a window asks what is to be done, and
    /// Auri goes on. In secure mode there is nothing to choose.
    pub(super) fn exit_window_asks(&self) -> bool {
        self.cfg.exit_options && !self.secure && self.windows && self.interface.as_ref().is_some_and(|open| open("exit"))
    }

    /// Start Auri again. It reads on until the new one takes its place.
    pub(super) fn restart_auri(&mut self) {
        match &self.restart {
            Some(restart) => restart(),
            None => self.not_restarted(),
        }
    }

    pub(super) fn not_restarted(&mut self) {
        self.say_message(&self.msg(Message::NotRestarted), Priority::Interrupt, true);
    }

    /// A program asks to quit or to restart Auri: done whatever has the
    /// focus, as a signal would. `None` when `id` is neither; false: Auri ends.
    pub(super) fn ended_by_a_program(&mut self, id: &str) -> Option<(RunOutcome, bool)> {
        match id {
            "auri.quit" => {
                self.commands_run += 1;
                Some((RunOutcome::Done(None), false))
            }
            // The program is told, too: nothing else would tell it from a restart.
            "auri.restart" if self.refused_in_secure_mode(id, Instant::now()) => Some((RunOutcome::Unavailable, true)),
            "auri.restart" => {
                self.commands_run += 1;
                self.restart_auri();
                Some((RunOutcome::Done(None), true))
            }
            _ => None,
        }
    }
}
