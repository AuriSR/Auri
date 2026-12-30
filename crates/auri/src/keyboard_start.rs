//! Starting and stopping the keyboard backend.
//!
//! The key helper may let Auri wait for seconds before it serves it, or not.
//! The rest of Auri goes on meanwhile: whoever starts a backend keeps only
//! others who would start one waiting. So the user can turn the keys off
//! while a start is under way, and whatever was asked for last counts: a
//! backend that is no longer wanted once it is there is stopped again, and
//! holds nothing.

use super::*;
use std::sync::{MutexGuard, TryLockError};

/// Whether keys are to be captured, and with what.
#[derive(Default)]
pub(super) struct Wanted {
    /// `None` when they are not. It stays when a start fails: the key helper
    /// may serve Auri later than now.
    setup: Option<Setup>,
    /// Counts how often the user asked for keys, or for none: a start finds
    /// out by it that something else was asked for since.
    turn: u64,
}

impl Wanted {
    fn ask(&mut self, setup: Option<Setup>) -> u64 {
        self.setup = setup;
        self.turn += 1;
        self.turn
    }

    /// Something of the setup is different from now on, also for a keyboard
    /// that is started later, or again.
    pub(super) fn change(&mut self, change: impl FnOnce(&mut Setup)) {
        if let Some(setup) = &mut self.setup {
            change(setup);
        }
    }
}

/// What a start is made for.
struct Asked {
    setup: Setup,
    turn: u64,
    /// How often the keys had been given back at once by then.
    releases: u32,
}

/// The Auri keys of these names, or Insert when there is none among them.
fn auri_keys(names: &[String]) -> Vec<AuriKey> {
    let mut keys = Vec::new();
    for name in names {
        match AuriKey::parse(name) {
            Some(key) if !keys.contains(&key) => keys.push(key),
            Some(_) => {}
            None => tracing::warn!(key = %name, "unknown Auri key; ignored"),
        }
    }
    if keys.is_empty() {
        keys = vec![AuriKey::Insert, AuriKey::KeypadInsert];
    }
    keys
}

impl Keyboard {
    pub(super) fn wanted(&self) -> MutexGuard<'_, Wanted> {
        self.0.wanted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Start capturing keys, or start anew with another setup. A backend
    /// that runs is stopped first: its keys are given back and Caps Lock
    /// locks again before the new one takes what it needs, so the keyboard
    /// is never left between two states. Returns what the user should be
    /// told (a key that could not be used); an error when no key is
    /// captured afterwards. Of the key helper, what there is to tell comes
    /// later, by itself (see `watch`).
    ///
    /// It may take seconds. When the keys are turned off in that time, none
    /// is captured, and that is no error.
    pub fn start(&self, setup: &Setup) -> Result<Vec<String>, InputError> {
        let releases = self.0.releases.load(Ordering::SeqCst);
        let turn = self.wanted().ask(Some(setup.clone()));
        let _one = self.0.starting.lock().unwrap_or_else(PoisonError::into_inner);
        // Asked for by the user: what stopped the keys before is over.
        self.0.flags.released.store(false, Ordering::SeqCst);
        self.begin(&Asked { setup: setup.clone(), turn, releases }).map(Option::unwrap_or_default)
    }

    /// Start capturing keys as it was asked for last, if they are not
    /// captured and the user did not take the keyboard back. `None` when
    /// nothing was started, or somebody else is starting it.
    pub(super) fn start_again(&self) -> Option<Result<(), InputError>> {
        let _one = match self.0.starting.try_lock() {
            Ok(one) => one,
            Err(TryLockError::Poisoned(one)) => one.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        if self.is_running() || self.0.flags.released.load(Ordering::SeqCst) {
            return None;
        }
        let releases = self.0.releases.load(Ordering::SeqCst);
        let (setup, turn) = {
            let wanted = self.wanted();
            (wanted.setup.clone()?, wanted.turn)
        };
        self.begin(&Asked { setup, turn, releases }).map(|started| started.map(|_| ())).transpose()
    }

    /// Stop capturing keys: every key is the applications' again. A start
    /// that is under way captures none either.
    pub fn stop(&self) {
        self.wanted().ask(None);
        self.stop_backend();
        if !self.by_helper() {
            // It may have changed the keyboard description by now, for Caps
            // Lock, and puts that right before it ends, which is soon.
            drop(self.0.starting.lock().unwrap_or_else(PoisonError::into_inner));
        }
    }

    /// Give every key back at once, from any thread (for the guardian).
    pub fn release(&self) {
        // First, for a backend that is being started: it is released once it is there.
        self.0.releases.fetch_add(1, Ordering::SeqCst);
        if let Some(backend) = self.backend().as_ref() {
            backend.release();
        }
    }

    fn stop_backend(&self) {
        // Taken away first, so that nobody waits for it while it ends.
        let old = self.backend().take();
        if let Some(old) = old {
            old.stop();
        }
    }

    /// Start a backend, by whoever holds `starting`. `None` when it was no
    /// longer wanted by the time it was there.
    fn begin(&self, asked: &Asked) -> Result<Option<Vec<String>>, InputError> {
        self.stop_backend();
        self.0.flags.lost.store(false, Ordering::SeqCst);
        let layout = self.0.layout.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let started = self.connect(&asked.setup, &layout);
        let mut slot = self.backend();
        let wanted = {
            let wanted = self.wanted();
            wanted.setup.clone().filter(|_| wanted.turn == asked.turn)
        };
        let Some(wanted) = wanted else {
            drop(slot);
            if let Ok(backend) = started {
                backend.stop();
            }
            return Ok(None);
        };
        let backend = started?;
        // What was changed since found no backend to change. What is changed
        // from here on waits for `slot`, and finds this one.
        if wanted.bindings != asked.setup.bindings {
            backend.set_keymap(wanted.bindings.chords);
            backend.set_layers(wanted.bindings.layers);
        }
        if wanted.double_press != asked.setup.double_press {
            backend.set_double_press(wanted.double_press);
        }
        let newest = self.0.layout.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if newest != layout {
            backend.set_layout(newest);
        }
        if let Some((delay, interval)) = *self.0.repeat.lock().unwrap_or_else(PoisonError::into_inner) {
            backend.set_repeat(delay, interval);
        }
        let warnings = backend.warnings();
        let mask = self.0.mask.load(Ordering::SeqCst);
        if mask != 0 && !backend.set_mask(mask) {
            tracing::warn!("some keys of browse mode are held by another program");
        }
        backend.set_typed_characters(self.0.typed_characters.load(Ordering::SeqCst));
        if self.0.releases.load(Ordering::SeqCst) != asked.releases {
            backend.release();
        }
        *slot = Some(backend);
        Ok(Some(warnings))
    }

    /// Have the X server or the key helper give Auri its keys. This is what
    /// takes its time.
    fn connect(&self, setup: &Setup, layout: &XkbNames) -> Result<Backend, InputError> {
        let auri_keys = auri_keys(&setup.auri_keys);
        let sink = events::sink(self.0.speech.clone(), self.0.commands.clone(), self.0.flags.clone());
        let (keymap, layers, double_press) = (setup.bindings.chords.clone(), setup.bindings.layers.clone(), setup.double_press);
        match &self.0.route {
            Route::X11(display) => {
                // Started before the keyboard is modified, so that even an immediate kill is covered.
                if auri_keys.contains(&AuriKey::CapsLock) {
                    let mut pipe = self.0.guardian_pipe.lock().unwrap_or_else(PoisonError::into_inner);
                    if pipe.is_none() {
                        *pipe = guard::spawn_keymap_guardian(display);
                    }
                }
                X11Backend::start(X11Config { display: Some(display.clone()), auri_keys, keymap, layers, double_press }, sink).map(Backend::X11)
            }
            Route::Helper(socket) => {
                let cfg = HelperConfig { socket: socket.clone(), auri_keys, keymap, layers, double_press, layout: layout.clone() };
                HelperBackend::start(cfg, sink).map(Backend::Helper)
            }
        }
    }
}
