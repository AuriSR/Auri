//! What the handles and the key thread share: the connection, the keys held,
//! the clipboard, and giving everything back.

use super::layers;
use super::passing::Passing;
use crate::{capslock, Gesture, InputError, KeyLayer, Keymap};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, *};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

pub(super) struct Shared {
    pub(super) conn: RustConnection,
    pub(super) root: Window,
    pub(super) wake: Window,
    pub(super) wake_atom: Atom,
    pub(super) display: String,
    /// (keycode, modifier mask) of every grab held.
    pub(super) grabs: Mutex<Vec<(u8, u16)>>,
    pub(super) keymap: Mutex<Arc<Keymap>>,
    /// The switchable groups of plain keys: which are asked for, which are
    /// in force, and the grabs held for those.
    pub(super) layers: layers::Layers,
    /// The server tells of every lock that is switched.
    pub(super) locks_told: bool,
    /// Every key was given back (on stop, on the emergency chord, by the
    /// guardian): from then on none is taken again.
    pub(super) released: AtomicBool,
    pub(super) stop: AtomicBool,
    pub(super) caps_neutralized: AtomicBool,
    /// Text Auri offers on the clipboard, while it owns it.
    pub(super) clipboard: Mutex<Option<String>>,
    /// The longest gap, in milliseconds, between presses that count as repeated.
    pub(super) double_press_ms: AtomicU64,
    /// The server's time of the key pressed last; zero before the first.
    pub(super) key_time: AtomicU32,
    /// Where the next shortcut the user presses goes while one is asked
    /// for, and the number of that asking. The whole keyboard is held meanwhile.
    pub(super) capture: Mutex<Option<(u64, std::sync::mpsc::Sender<Captured>)>>,
    /// How many shortcuts have been asked for: each asking has a number of its own.
    pub(super) captures: AtomicU64,
    /// The keys that were down when a shortcut began to be asked for (the
    /// key that asked, still held): their repetitions are not the shortcut.
    pub(super) capture_ignored: Mutex<Vec<u8>>,
    pub(super) clipboard_atom: Atom,
    pub(super) utf8_atom: Atom,
    pub(super) targets_atom: Atom,
    /// The keys that go on to the application: taken for a command and
    /// passed on, and the next key when it is the application's.
    pub(super) passing: Passing,
    /// Every key goes to another computer (Remote Access): the whole keyboard is held.
    pub(super) remote: AtomicBool,
    /// The keyboard as last read, for the keys another computer names by
    /// their letter (Remote Access) and for the characters reported as
    /// typed; read again after it changes.
    pub(super) remote_layout: Mutex<Option<Arc<crate::layout::Layout>>>,
    /// The symbols of Auri's keys, for a command typed for Auri (braille input).
    pub(super) auri_syms: Vec<u32>,
    /// The character a key types for the application is reported too: asked for, and off until then.
    pub(super) typed_characters: AtomicBool,
}

/// What came of asking for the next shortcut the user presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Captured {
    /// This shortcut was pressed. It ran nothing and reached no application.
    Gesture(Gesture),
    /// Escape was pressed.
    Cancelled,
    /// Nothing more comes: the keyboard was given back, or its backend stopped.
    Ended,
}

impl Shared {
    /// The keyboard as it types, read once and again after it changes.
    /// `None` when it cannot be read.
    pub(super) fn layout(&self) -> Option<Arc<crate::layout::Layout>> {
        let mut kept = self.remote_layout.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.is_none() {
            *kept = super::tables::Keyboard::read(&self.conn).map(|k| k.layout);
        }
        kept.clone()
    }

    /// Hold the whole keyboard and hand the next shortcut pressed to the
    /// receiver that is returned, with the number of this asking. Only one
    /// can be asked for at a time.
    pub(super) fn start_capture(&self) -> Result<(u64, std::sync::mpsc::Receiver<Captured>), InputError> {
        if !self.may_take() {
            return Err(InputError::GrabRefused("the keyboard".into()));
        }
        let mut capture = self.capture.lock().unwrap_or_else(PoisonError::into_inner);
        if capture.is_some() {
            return Err(InputError::GrabRefused("the keyboard".into()));
        }
        let taken = self
            .conn
            .grab_keyboard(false, self.root, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|r| r.status == GrabStatus::SUCCESS);
        if !taken {
            return Err(InputError::GrabRefused("the keyboard".into()));
        }
        let down: Vec<u8> = match self.conn.query_keymap().ok().and_then(|c| c.reply().ok()) {
            Some(keys) => (0..=255u8).filter(|code| keys.keys[usize::from(code / 8)] & (1 << (code % 8)) != 0).collect(),
            None => Vec::new(),
        };
        *self.capture_ignored.lock().unwrap_or_else(PoisonError::into_inner) = down;
        let (tx, rx) = std::sync::mpsc::channel();
        let asking = self.captures.fetch_add(1, Ordering::Relaxed);
        *capture = Some((asking, tx));
        Ok((asking, rx))
    }

    /// Whether the next shortcut pressed is being asked for.
    pub(super) fn capturing(&self) -> bool {
        self.capture.lock().unwrap_or_else(PoisonError::into_inner).is_some()
    }

    /// Stop asking for a shortcut and give the keyboard back. With an
    /// outcome, whoever asked is told; without, it finds that nothing comes.
    pub(super) fn end_capture(&self, outcome: Option<Captured>) {
        self.end_asking(None, outcome);
    }

    /// Stop asking for the shortcut asked for as `asking`, if it still is
    /// asked for: one asked for after it is left alone.
    pub(super) fn give_up_capture(&self, asking: u64) {
        self.end_asking(Some(asking), None);
    }

    /// Stop asking for a shortcut: any (`None`), or only that one. The
    /// keyboard is given back before another can be asked for, so that a
    /// new asking keeps the keyboard it took.
    fn end_asking(&self, asking: Option<u64>, outcome: Option<Captured>) {
        let mut capture = self.capture.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((_, tx)) = capture.take_if(|(n, _)| asking.is_none_or(|a| a == *n)) else { return };
        let _ = self.conn.ungrab_keyboard(x11rb::CURRENT_TIME);
        let _ = self.conn.flush();
        drop(capture);
        if let Some(outcome) = outcome {
            let _ = tx.send(outcome);
        }
    }

    /// Give the groups of plain keys other bindings (see `Layers::replace`).
    pub(super) fn replace_layers(&self, groups: Vec<KeyLayer>) -> bool {
        self.layers.replace(&self.conn, self.root, groups, &|| self.may_take_plain_keys())
    }

    /// Whether keys may be taken at all: not once everything was given back.
    pub(super) fn may_take(&self) -> bool {
        !self.stop.load(Ordering::SeqCst) && !self.released.load(Ordering::SeqCst)
    }

    /// Whether the keys of the groups may be taken: not while the next key
    /// the user presses is the application's.
    pub(super) fn may_take_plain_keys(&self) -> bool {
        self.may_take() && !self.passing.next_armed()
    }

    /// Switch groups of plain keys on (a bit each) and every other off.
    /// Returns false when a key could not be taken (another program holds
    /// it, or the keyboard could not be read); the others still work, and
    /// what was asked for is tried again when the keyboard changes.
    pub(super) fn set_layers(&self, mask: u32) -> bool {
        self.layers.request(&self.conn, self.root, mask, &|| self.may_take_plain_keys())
    }

    /// Switch the groups in front of the others off.
    pub(super) fn drop_front(&self) {
        self.layers.drop_front(&self.conn, self.root, &|| self.may_take_plain_keys());
    }

    /// Take the keys of the groups asked for again, where they are now.
    pub(super) fn retake_layers(&self) -> bool {
        self.layers.reapply(&self.conn, self.root, &|| self.may_take_plain_keys())
    }

    /// Give every key back. Callable from any thread, any number of times.
    pub(super) fn release(&self) {
        self.released.store(true, Ordering::SeqCst);
        self.remote.store(false, Ordering::SeqCst);
        self.end_capture(None);
        self.retake_layers();
        let grabs = std::mem::take(&mut *self.grabs.lock().unwrap_or_else(PoisonError::into_inner));
        for (code, mask) in grabs {
            let _ = self.conn.ungrab_key(code, self.root, ModMask::from(mask));
        }
        let _ = self.conn.allow_events(Allow::ASYNC_KEYBOARD, x11rb::CURRENT_TIME);
        let _ = self.conn.ungrab_keyboard(x11rb::CURRENT_TIME);
        let _ = self.conn.flush();
        self.restore_caps_lock();
    }

    /// A new keyboard description brings Caps Lock's lock action back: take
    /// it away again, if this process had taken it. Off the thread that
    /// asks: it runs a program, and keys must keep being answered.
    pub(super) fn refresh_caps_lock(&self) {
        if !self.caps_neutralized.load(Ordering::SeqCst) {
            return;
        }
        let display = self.display.clone();
        let _ = std::thread::Builder::new().name("auri-keymap".into()).spawn(move || {
            if let Err(e) = capslock::refresh(&display) {
                tracing::warn!(error = %e, "Caps Lock could not be neutralized again after a keyboard change");
            }
        });
    }

    /// Give Caps Lock its lock action back, if this process took it away.
    pub(super) fn restore_caps_lock(&self) {
        if self.caps_neutralized.swap(false, Ordering::SeqCst) {
            if let Err(e) = capslock::restore(&self.display, capslock::Who::Owner(std::process::id())) {
                tracing::error!(error = %e, "could not restore the keyboard description");
            }
        }
    }

    /// Offer `text` on the clipboard. It stays available while Auri runs and
    /// no other program replaces it.
    pub(super) fn offer(&self, text: &str) -> bool {
        *self.clipboard.lock().unwrap_or_else(PoisonError::into_inner) = Some(text.to_string());
        let owned = self
            .conn
            .set_selection_owner(self.wake, self.clipboard_atom, x11rb::CURRENT_TIME)
            .ok()
            .and_then(|c| c.check().ok())
            .and_then(|()| self.conn.get_selection_owner(self.clipboard_atom).ok())
            .and_then(|c| c.reply().ok())
            .is_some_and(|r| r.owner == self.wake);
        if !owned {
            *self.clipboard.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        owned
    }

    /// Another program asks for what Auri put on the clipboard.
    pub(super) fn answer(&self, e: &SelectionRequestEvent) {
        let text = self.clipboard.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let property = if e.property == x11rb::NONE { e.target } else { e.property };
        let stored = match text {
            Some(_) if e.selection != self.clipboard_atom => false,
            Some(_) if e.target == self.targets_atom => {
                self.conn.change_property32(PropMode::REPLACE, e.requestor, property, AtomEnum::ATOM, &[self.targets_atom, self.utf8_atom]).is_ok()
            }
            // Only the type that is advertised; the legacy one would need another encoding.
            Some(t) if e.target == self.utf8_atom => {
                self.conn.change_property8(PropMode::REPLACE, e.requestor, property, e.target, t.as_bytes()).is_ok()
            }
            _ => false,
        };
        let reply = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: e.time,
            requestor: e.requestor,
            selection: e.selection,
            target: e.target,
            property: if stored { property } else { x11rb::NONE },
        };
        let _ = self.conn.send_event(false, e.requestor, EventMask::NO_EVENT, reply);
        let _ = self.conn.flush();
    }

    pub(super) fn wake(&self) {
        let ev = ClientMessageEvent::new(32, self.wake, self.wake_atom, [0u32; 5]);
        let _ = self.conn.send_event(false, self.wake, EventMask::NO_EVENT, ev);
        let _ = self.conn.flush();
    }
}

/// Grab one key with every modifier combination, so that Num Lock, Caps Lock
/// or any other modifier being on makes no difference.
pub(super) fn grab(shared: &Shared, code: u8) -> Result<(), InputError> {
    let try_grab = |mask: u16| -> bool {
        shared
            .conn
            .grab_key(false, shared.root, ModMask::from(mask), code, GrabMode::ASYNC, GrabMode::SYNC)
            .ok()
            .and_then(|c| c.check().ok())
            .is_some()
    };
    let any = u16::from(ModMask::ANY);
    let mut grabs = shared.grabs.lock().unwrap_or_else(PoisonError::into_inner);
    if try_grab(any) {
        grabs.push((code, any));
        return Ok(());
    }
    // Another program holds the key with some combination: take every combination that is free.
    let before = grabs.len();
    for mask in 0u16..=0xff {
        if try_grab(mask) {
            grabs.push((code, mask));
        }
    }
    // The plain key (with or without lock modifiers) is what matters.
    if grabs.len() == before || !grabs[before..].iter().any(|g| g.1 == 0) {
        for (c, m) in grabs.drain(before..) {
            let _ = shared.conn.ungrab_key(c, shared.root, ModMask::from(m));
        }
        return Err(InputError::GrabRefused("the key".into()));
    }
    Ok(())
}
