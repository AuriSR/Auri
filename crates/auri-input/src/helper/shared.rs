//! What the handles and the key thread of the backend share: the
//! decisions, the way to the helper, and what the user should be told.

use super::keyboard::Keyboard;
use super::link::Link;
use super::machine::Machine;
use super::passing::HELD_FOR;
use super::pointer::Hand;
use super::worker::Incoming;
use super::{Trouble, XkbNames};
use auri_inputd_proto::{ClientMessage, DeviceState};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A key event to have typed for the application, and when.
pub(super) type Timed = (Instant, u16, bool);

pub(super) struct Shared {
    /// Every decision is made under this lock, by the key thread for a key
    /// and by a handle for what it changes: each is short, and none waits
    /// for anything but the other.
    machine: Mutex<Machine>,
    pub(super) link: Link,
    /// The keyboards the helper told of, by the number it gave each.
    devices: Mutex<BTreeMap<u32, (DeviceState, String)>>,
    /// The layout that could not be used, by its name.
    unknown_layout: Mutex<Option<String>>,
    /// What is being done with the pointer.
    pub(super) hand: Hand,
    /// The backend is being stopped: what ends now is no loss.
    pub(super) stop: AtomicBool,
    /// The helper let go of the keyboards and does not take them again by
    /// itself (the emergency chord, the guardian): only when asked.
    pub(super) paused: AtomicBool,
    /// The connection is gone, and with it every key.
    pub(super) gone: AtomicBool,
    /// To the key thread, which keeps time: a key to have typed a moment
    /// later, and a word that something it times has changed.
    wake: Sender<Incoming>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The layout as it is named to the user; empty, when it came without a name.
fn layout_name(names: &XkbNames) -> String {
    match (names.layout.as_str(), names.variant.as_str()) {
        (layout, "") => layout.to_string(),
        (layout, variant) => format!("{layout}({variant})"),
    }
}

/// The keyboard in this layout, or in the default of the system when this
/// one cannot be compiled, with the name of the one that could not. `None`
/// when the system describes no keyboard at all.
pub(super) fn keyboard_for(names: &XkbNames) -> Option<(Keyboard, Option<String>)> {
    if let Some(keyboard) = Keyboard::compile(names) {
        return Some((keyboard, None));
    }
    tracing::warn!(layout = %names.layout, variant = %names.variant, "the keyboard layout could not be compiled: the default is used");
    Some((Keyboard::compile(&XkbNames::default())?, Some(layout_name(names))))
}

impl Shared {
    pub(super) fn new(machine: Machine, link: Link, unknown_layout: Option<String>, wake: Sender<Incoming>) -> Shared {
        Shared {
            machine: Mutex::new(machine),
            link,
            devices: Mutex::new(BTreeMap::new()),
            unknown_layout: Mutex::new(unknown_layout),
            hand: Hand::default(),
            stop: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            gone: AtomicBool::new(false),
            wake,
        }
    }

    pub(super) fn machine(&self) -> MutexGuard<'_, Machine> {
        locked(&self.machine)
    }

    /// Whether keys come to Auri, as far as it knows.
    pub(super) fn captures(&self) -> bool {
        !(self.stop.load(Ordering::SeqCst) || self.paused.load(Ordering::SeqCst) || self.gone.load(Ordering::SeqCst))
    }

    /// The helper told of a keyboard.
    pub(super) fn device(&self, id: u32, state: DeviceState, name: String) {
        let mut devices = locked(&self.devices);
        match state {
            DeviceState::Gone => {
                devices.remove(&id);
            }
            // It is told of again without its name when only its state changes.
            _ if name.is_empty() => match devices.get_mut(&id) {
                Some(known) => known.0 = state,
                None => {
                    devices.insert(id, (state, name));
                }
            },
            _ => {
                devices.insert(id, (state, name));
            }
        }
    }

    /// Whether the helper holds a keyboard for Auri now.
    pub(super) fn holds_a_keyboard(&self) -> bool {
        self.captures() && locked(&self.devices).values().any(|(state, _)| *state == DeviceState::Held)
    }

    /// What the user should be told: a layout that could not be used, and
    /// every keyboard whose keys do not come to Auri. One another program
    /// makes counts only while there is no other: beside a keyboard it is
    /// that program's own way to type (a remote desktop), and in place of one
    /// that program holds, that one is told of.
    pub(super) fn troubles(&self) -> Vec<Trouble> {
        let mut troubles: Vec<Trouble> = locked(&self.unknown_layout).iter().cloned().map(Trouble::Layout).collect();
        let devices = locked(&self.devices);
        let only_made = devices.values().all(|(state, _)| *state == DeviceState::Program);
        troubles.extend(devices.values().filter_map(|(state, name)| match state {
            DeviceState::Ignored => Some(Trouble::LeftAlone(name.clone())),
            DeviceState::Busy => Some(Trouble::Busy(name.clone())),
            DeviceState::Program if only_made => Some(Trouble::Made(name.clone())),
            DeviceState::Program | DeviceState::Held | DeviceState::Gone => None,
        }));
        troubles
    }

    /// The layout in use changed. Compiled here, by whoever says so: the
    /// key thread goes on answering keys meanwhile.
    pub(super) fn set_layout(&self, names: &XkbNames) {
        match keyboard_for(names) {
            Some((keyboard, unknown)) => {
                self.machine().set_keyboard(Arc::new(keyboard));
                *locked(&self.unknown_layout) = unknown;
            }
            None => tracing::warn!("no keyboard layout could be compiled: the keys are read as before"),
        }
    }

    /// The plain key that ran the command reported at `at` is typed for the
    /// application: pressed now, and let go of a moment later.
    pub(super) fn pass_taken(&self, at: Instant) -> bool {
        let now = Instant::now();
        let Some(events) = self.machine().pass_taken(at, now) else { return false };
        // Up to the press of the key itself, which is the first event that lets go of one.
        let pressed = events.iter().position(|(_, pressed)| !pressed).unwrap_or(events.len());
        tracing::debug!(events = events.len(), "a key goes on to the application");
        self.link.emit(&events[..pressed]);
        let rest = &events[pressed..];
        let sent = rest.iter().all(|(code, pressed)| self.wake.send(Incoming::Later((now + HELD_FOR, *code, *pressed))).is_ok());
        if !sent {
            // Nothing keeps time any more: better let go of at once than never.
            self.link.emit(rest);
        }
        true
    }

    /// How long a kept key is held before it repeats, and how often it
    /// repeats then. The key thread is told, so that it wakes by the new times.
    pub(super) fn set_repeat(&self, delay: Duration, interval: Duration) {
        self.machine().set_repeat(delay, interval);
        self.wake();
    }

    /// Have the key thread look at the clock, and at whether it is to stop.
    pub(super) fn wake(&self) {
        let _ = self.wake.send(Incoming::Wake);
    }

    /// Have the key thread report this command, as a key of Auri's would
    /// (one Auri pressed for itself). False when the thread is gone.
    pub(super) fn run(&self, id: String) -> bool {
        self.wake.send(Incoming::Run(id)).is_ok()
    }

    /// Have the key thread report a character Auri typed for itself, as
    /// one typed for a group that takes characters. False when the thread is gone.
    pub(super) fn typed(&self, character: char) -> bool {
        self.wake.send(Incoming::Typed(character)).is_ok()
    }

    /// Have the key thread take a key another computer sent. False when
    /// the helper does not serve Auri, or the key is none it types.
    pub(super) fn remote_type(&self, code: u16, pressed: bool) -> bool {
        self.captures() && auri_inputd_proto::keys::may_be_typed(code) && self.wake.send(Incoming::Remote(code, pressed)).is_ok()
    }

    /// Ask the helper to let go of the keyboards, from any thread. It takes
    /// them again only when asked to (`resume`).
    pub(super) fn release(&self) {
        self.paused.store(true, Ordering::SeqCst);
        // The keys go nowhere any more: not to another computer either.
        self.machine().send_keys(false);
        if !self.link.send(&ClientMessage::Stop) {
            // It lets go by itself when its client is gone.
            self.link.close();
        }
    }

    /// Capture again, after the helper let go and waits to be asked.
    pub(super) fn resume(&self) {
        if self.paused.swap(false, Ordering::SeqCst) && !self.gone.load(Ordering::SeqCst) && !self.stop.load(Ordering::SeqCst) {
            self.link.send(&ClientMessage::Start);
        }
    }
}
