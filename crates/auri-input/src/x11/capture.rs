//! The keys pressed while the next shortcut is asked for.
//!
//! The whole keyboard is held meanwhile, so every key arrives on the key
//! thread, whatever it is. None runs a command and none reaches an
//! application. Auri's own key and the keys that only modify are waited
//! through; the first other key, with what is held with it, is the
//! shortcut, and Escape alone gives up.

use super::shared::{Captured, Shared};
use super::tables::Tables;
use crate::gesture::{keysym, normalize_key};
use crate::{Gesture, Mods};
use std::sync::PoisonError;
use x11rb::protocol::xproto::{KeyPressEvent, ModMask};

/// Whether an Auri key is down, for the shortcut that is asked for.
#[derive(Default)]
pub(super) struct Capturing {
    /// An Auri key is down while a shortcut is being asked for.
    auri: bool,
}

impl Capturing {
    /// A key went down or up, however it was seen. An Auri key is followed
    /// here: its release after a shortcut was captured reaches Auri in no
    /// other way.
    pub(super) fn raw(&mut self, tables: &Tables, code: u8, pressed: bool) {
        if tables.auri_codes.contains_key(&code) {
            self.auri = pressed;
        }
    }

    /// A key arrived through a grab while no shortcut is asked for: an Auri
    /// key seen before counts for no shortcut asked for later.
    pub(super) fn not_asked(&mut self) {
        self.auri = false;
    }

    /// A key pressed while the next shortcut is asked for. It runs nothing
    /// and reaches no application.
    pub(super) fn press(&mut self, shared: &Shared, tables: &Tables, e: &KeyPressEvent) {
        if shared.capture_ignored.lock().unwrap_or_else(PoisonError::into_inner).contains(&e.detail) {
            return; // the key that asked for the shortcut, repeating
        }
        if tables.auri_codes.contains_key(&e.detail) {
            self.auri = true;
            return;
        }
        let sym = normalize_key(tables.sym(e.detail));
        if sym == 0 || keysym::is_modifier(sym) {
            return;
        }
        let state = u16::from(e.state);
        let mods = Mods {
            auri: self.auri,
            shift: state & u16::from(ModMask::SHIFT) != 0,
            control: state & u16::from(ModMask::CONTROL) != 0,
            alt: state & tables.alt != 0,
            super_: state & tables.super_ != 0,
        };
        let outcome = if sym == keysym::ESCAPE && mods == Mods::default() { Captured::Cancelled } else { Captured::Gesture(Gesture::new(mods, sym)) };
        shared.end_capture(Some(outcome));
    }

    /// A key went up, as seen through a grab. A key that was down when the
    /// shortcut began to be asked for may be the shortcut once it is up.
    pub(super) fn released(&mut self, shared: &Shared, tables: &Tables, code: u8) {
        if tables.auri_codes.contains_key(&code) {
            self.auri = false;
        }
        shared.capture_ignored.lock().unwrap_or_else(PoisonError::into_inner).retain(|c| *c != code);
    }
}
