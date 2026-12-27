//! The key thread's part in passing keys on to the application (see
//! `passing`): typing them while the keyboard is not Auri's, and taking
//! the keyboard again after the next key, while the Auri key is still held.

use super::Worker;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, GrabStatus};

impl Worker {
    /// A key went up, seen raw or through a grab (while Auri holds the
    /// keyboard its raw events may not come). A key that waited to be let
    /// go of goes on to the application now; the next key may be over.
    pub(super) fn passing_up(&mut self, code: u8) {
        if let Some(key) = self.shared.passing.released(code) {
            self.shared.passing.ready(key);
        }
        // Typed before the keyboard can be Auri's again.
        self.type_ready();
        if !self.shared.passing.next_key(code, false) {
            return;
        }
        if !self.shared.retake_layers() {
            tracing::warn!("after the next key not every key of the groups that are on could be taken again");
        }
        self.hold_again();
    }

    /// Type the keys that wait to go on to the application, unless an Auri
    /// key holds the whole keyboard: then they would come back to Auri, as
    /// chords, and they go when it is let go of.
    pub(super) fn type_ready(&self) {
        if self.grabbed {
            return;
        }
        for key in self.shared.passing.take_ready() {
            self.shared.type_for_application(&key);
        }
    }

    /// The next key is over. If it was pressed while the Auri key is held,
    /// the keyboard was let go of for it: it is taken again, so that the
    /// keys pressed with the Auri key from now on are chords, as they were
    /// before. An Auri key that is up already ends its hold with its release.
    fn hold_again(&mut self) {
        let Some(code) = self.held_code.filter(|_| !self.grabbed) else { return };
        if !self.shared.may_take() || self.shared.capturing() {
            return;
        }
        let conn = &self.shared.conn;
        let down = conn.query_keymap().ok().and_then(|c| c.reply().ok()).is_some_and(|k| k.keys[usize::from(code / 8)] & (1 << (code % 8)) != 0);
        if !down {
            return;
        }
        let taken = conn
            .grab_keyboard(false, self.shared.root, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|r| r.status == GrabStatus::SUCCESS);
        if !taken {
            tracing::debug!("the keyboard could not be taken again after the next key");
        }
        (self.grabbed, self.regrabbed) = (taken, taken);
        let _ = conn.flush();
    }
}
