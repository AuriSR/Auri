//! The keys pressed while the next shortcut is asked for.
//!
//! Every key is Auri's meanwhile, whatever it is: none runs a command and
//! none reaches an application. Auri's own key and the keys that only
//! modify are waited through; the first other key, with what is held with
//! it, is the shortcut, and Escape alone gives up.

use super::Machine;
use crate::gesture::{keysym, normalize_key};
use crate::x11::Captured;
use crate::{AuriKey, Gesture, Mods};
use std::sync::mpsc::{channel, Receiver, Sender};

/// The shortcut that is asked for, if one is.
#[derive(Default)]
pub(in crate::helper) struct Capturing {
    /// Where the shortcut goes, and the number of this asking.
    asking: Option<(u64, Sender<Captured>)>,
    /// How many shortcuts have been asked for: each asking has a number of its own.
    asked: u64,
    /// An Auri key went down since the shortcut was asked for, and is down.
    auri: bool,
}

impl Capturing {
    /// Whether the next shortcut pressed is being asked for.
    pub(in crate::helper) fn asked(&self) -> bool {
        self.asking.is_some()
    }

    /// An Auri key went up.
    pub(super) fn auri_up(&mut self) {
        self.auri = false;
    }

    /// Stop asking. With an outcome, whoever asked is told; without, it
    /// finds that nothing comes.
    pub(super) fn end(&mut self, outcome: Option<Captured>) {
        if let (Some((_, to)), Some(outcome)) = (self.asking.take(), outcome) {
            let _ = to.send(outcome);
        }
    }
}

impl Machine {
    /// Ask for the next shortcut the user presses: it goes to the receiver
    /// that is returned, with the number of this asking. `None` when one is
    /// being asked for already.
    pub(in crate::helper) fn start_capture(&mut self) -> Option<(u64, Receiver<Captured>)> {
        if self.capture.asked() {
            return None;
        }
        let (to, from) = channel();
        self.capture.asked += 1;
        // An Auri key that is down already (it asked for this) is no part
        // of the shortcut: only one pressed while a shortcut is asked for
        // is. One pressed while the one before was asked for, and held
        // since, still is: input help asks for one key after another, and
        // a chord may come as one asking ends and the next begins.
        self.capture.asking = Some((self.capture.asked, to));
        Some((self.capture.asked, from))
    }

    /// Stop asking for the shortcut asked for as `asking`, if it still is
    /// asked for: one asked for after it is left alone.
    pub(in crate::helper) fn give_up_capture(&mut self, asking: u64) {
        if self.capture.asking.as_ref().is_some_and(|(n, _)| *n == asking) {
            self.capture.end(None);
        }
    }

    /// A key pressed while the next shortcut is asked for.
    pub(super) fn capture_press(&mut self, code: u16, auri: Option<AuriKey>) {
        if auri.is_some() {
            self.capture.auri = true;
            return;
        }
        let key = normalize_key(self.keyboard.name(code));
        if key == 0 || keysym::is_modifier(key) {
            return;
        }
        let held = self.held();
        let mods = Mods { auri: self.capture.auri, shift: held.shift, control: held.control, alt: held.alt, super_: held.super_ };
        let outcome = if key == keysym::ESCAPE && mods == Mods::default() { Captured::Cancelled } else { Captured::Gesture(Gesture::new(mods, key)) };
        self.capture.end(Some(outcome));
    }
}
