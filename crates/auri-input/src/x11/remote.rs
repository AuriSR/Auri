//! The keys of this computer while they go to another one (Remote Access,
//! as NVDA has it): the whole keyboard is held, and every key, pressed and
//! released, is reported by where it is (its evdev code), for the other
//! computer to type. None reaches an application here and none runs a
//! command here, but the commands NVDA keeps local: the one that gives the
//! keyboard back, and the one that sends Control+Alt+Delete.
//!
//! The Auri key is a key like any other: it goes to the other computer too
//! (NVDA's key goes there), and is followed here only to know a local
//! command when it comes.

use super::shared::Shared;
use super::tables::Tables;
use crate::gesture::{keysym, normalize_key};
use crate::{Gesture, InputEvent, Mods, REMOTE_LOCAL_COMMANDS};
use std::collections::BTreeSet;
use std::sync::PoisonError;
use std::time::Instant;
use x11rb::protocol::xproto::{KeyPressEvent, ModMask};

/// What is held while keys go to the other computer.
#[derive(Default)]
pub(super) struct Sending {
    /// The Auri keys that are down.
    auri: BTreeSet<u8>,
    /// The keys whose press ran a local command: their release stays here too.
    local: BTreeSet<u8>,
}

/// The character a key types on its first level, when it is a letter or a
/// digit of the Latin alphabet: what Windows names such a key by.
fn first_level(sym: u32) -> Option<char> {
    char::from_u32(sym).filter(|c| c.is_ascii_alphanumeric())
}

/// The evdev code of an X key code.
fn evdev(code: u8) -> u16 {
    u16::from(code).saturating_sub(8)
}

impl Sending {
    pub(super) fn press(&mut self, shared: &Shared, tables: &Tables, e: &KeyPressEvent, sink: &impl Fn(InputEvent)) {
        let code = e.detail;
        let state = u16::from(e.state);
        if tables.auri_codes.contains_key(&code) {
            self.auri.insert(code);
        }
        let sym = normalize_key(tables.sym(code));
        if !self.auri.is_empty() && sym != 0 && !keysym::is_modifier(sym) && !tables.auri_codes.contains_key(&code) {
            let mods = Mods {
                auri: true,
                shift: state & u16::from(ModMask::SHIFT) != 0,
                control: state & u16::from(ModMask::CONTROL) != 0,
                alt: state & tables.alt != 0,
                super_: state & tables.super_ != 0,
            };
            let keymap = shared.keymap.lock().unwrap_or_else(PoisonError::into_inner).clone();
            if let Some(id) = keymap.command(&Gesture::new(mods, sym)).filter(|id| REMOTE_LOCAL_COMMANDS.contains(id)) {
                self.local.insert(code);
                sink(InputEvent::Command { id: id.to_string(), repeat: 1, at: Instant::now() });
                return;
            }
        }
        sink(InputEvent::RemoteKey {
            code: evdev(code),
            pressed: true,
            num_lock: state & tables.numlock != 0,
            first_level: first_level(tables.sym(code)),
            at: Instant::now(),
        });
    }

    pub(super) fn release(&mut self, tables: &Tables, code: u8, sink: &impl Fn(InputEvent)) {
        self.auri.remove(&code);
        if self.local.remove(&code) {
            return;
        }
        sink(InputEvent::RemoteKey { code: evdev(code), pressed: false, num_lock: false, first_level: first_level(tables.sym(code)), at: Instant::now() });
    }

    /// The keys go to this computer again: nothing held here counts any more.
    pub(super) fn reset(&mut self) {
        *self = Sending::default();
    }
}

/// Sends every key of this computer to another one, or types keys that came
/// from one (Remote Access).
#[derive(Clone)]
pub struct Remote(pub(super) std::sync::Arc<Shared>);

impl Remote {
    /// Every key goes to the other computer (`true`), or to this one again.
    /// False when the keyboard cannot be held: another program holds it,
    /// Auri has given its keys back, or a shortcut is being asked for.
    pub fn send_keys(&self, on: bool) -> bool {
        use std::sync::atomic::Ordering;
        use x11rb::connection::Connection as _;
        use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, GrabStatus};
        let shared = &self.0;
        if !on {
            if shared.remote.swap(false, Ordering::SeqCst) {
                let _ = shared.conn.ungrab_keyboard(x11rb::CURRENT_TIME);
                let _ = shared.conn.flush();
            }
            return true;
        }
        if !shared.may_take() || shared.capturing() {
            return false;
        }
        let taken = shared
            .conn
            .grab_keyboard(false, shared.root, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|r| r.status == GrabStatus::SUCCESS);
        if taken {
            shared.remote.store(true, Ordering::SeqCst);
        }
        taken
    }

    /// What the keys of the letter block type on their first level in the
    /// layout in use now, by evdev code: what a key another computer names
    /// by its letter is looked for by. `None` when the keyboard cannot be read.
    pub fn letters(&self) -> Option<std::collections::HashMap<u16, char>> {
        use x11rb::protocol::xkb::{ConnectionExt as _, ID};
        let layout = self.0.layout()?;
        let group = self.0.conn.xkb_get_state(ID::USE_CORE_KBD.into()).ok().and_then(|c| c.reply().ok()).map_or(0, |s| u16::from(s.group) & 3);
        let letters = (layout.min..=u8::MAX)
            .filter_map(|code| Some((evdev(code), layout.character(code, group << 13).filter(char::is_ascii_alphanumeric)?)))
            .collect();
        Some(letters)
    }

    /// Press or release the key with this evdev code, as the keyboard
    /// would: applications get it, and Auri takes it when it is Auri's (the
    /// other computer's user runs Auri's commands here). False when it could
    /// not be typed.
    pub fn type_key(&self, code: u16, pressed: bool) -> bool {
        use x11rb::connection::Connection as _;
        use x11rb::protocol::xproto::{KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
        use x11rb::protocol::xtest::ConnectionExt as _;
        let shared = &self.0;
        let Ok(x_code) = u8::try_from(code + 8) else { return false };
        if shared.stop.load(std::sync::atomic::Ordering::SeqCst) {
            return false;
        }
        let kind = if pressed { KEY_PRESS_EVENT } else { KEY_RELEASE_EVENT };
        let sent = shared.conn.xtest_fake_input(kind, x_code, 0, shared.root, 0, 0, 0).is_ok();
        let _ = shared.conn.flush();
        sent
    }
}
