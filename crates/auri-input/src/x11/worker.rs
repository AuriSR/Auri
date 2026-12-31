//! The key thread: every event of the connection, read and answered in turn.

use super::capture::Capturing;
use super::remote::Sending;
use super::shared::Shared;
use super::tables::{keyboard_notice, Tables};
#[path = "handover.rs"]
mod handover;
#[path = "plain.rs"]
mod plain;
#[path = "worker_locks.rs"]
mod locks;
#[path = "worker_raw.rs"]
mod raw;
pub(super) use locks::changes_of_the_locks;
use super::{keypad, USE_CORE_KBD};
use crate::gesture::{keysym, normalize_key};
use crate::layout::Layout;
use crate::modifier::{Modifier, Press};
use crate::taps::Taps;
use crate::{classify_key, keypad_equivalent, AuriKey, Gesture, InputEvent, Mods};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};
use std::time::Instant;
use x11rb::connection::Connection;
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{ConnectionExt as _, *};
use x11rb::protocol::Event;

pub(super) struct Worker {
    shared: Arc<Shared>,
    tables: Tables,
    keys: Vec<AuriKey>,
    modifier: Modifier,
    detectable: bool,
    /// The Auri key being held.
    held_code: Option<u8>,
    /// An Auri key whose press was passed on while its grab is still active.
    passing: Option<u8>,
    /// The whole keyboard is Auri's: the grab of the Auri key held is
    /// active, or Auri took the keyboard again while that key is held. A key
    /// typed for the application meanwhile would come back to Auri: it waits.
    grabbed: bool,
    /// Auri took the keyboard again itself, after the next key: the server
    /// does not let go of it with the Auri key, as it does of the key's own grab.
    regrabbed: bool,
    /// Chord keys currently down (auto-repeat is not a new press).
    down: HashSet<u8>,
    shift_left: bool,
    shift_right: bool,
    /// Left and right Control, Alt, Super: held or not.
    control: (bool, bool),
    alt: (bool, bool),
    super_: (bool, bool),
    /// The level-3 modifier (AltGr): held or not.
    level3: bool,
    /// The key whose press was last reported, until it is released.
    last_reported: Option<u8>,
    /// Quick presses in a row of a plain key that is a command.
    taps: Taps,
    panicked: bool,
    /// The keys pressed while the next shortcut is asked for.
    capture: Capturing,
    sending: Sending,
    locks: locks::Locks,
}

impl Worker {
    /// A worker that holds nothing yet: no key is down, no chord under way.
    pub(super) fn new(shared: Arc<Shared>, tables: Tables, keys: Vec<AuriKey>, modifier: Modifier, taps: Taps, detectable: bool) -> Worker {
        Worker {
            taps,
            shared,
            tables,
            keys,
            modifier,
            detectable,
            held_code: None,
            passing: None,
            grabbed: false,
            regrabbed: false,
            down: HashSet::new(),
            shift_left: false,
            shift_right: false,
            control: (false, false),
            alt: (false, false),
            super_: (false, false),
            level3: false,
            last_reported: None,
            panicked: false,
            capture: Capturing::default(),
            sending: Sending::default(),
            locks: locks::Locks::default(),
        }
    }

    pub(super) fn run(mut self, sink: impl Fn(InputEvent)) {
        self.read_locks();
        // An event read while looking for more notices of one change of the
        // keyboard: it is answered next, in its turn.
        let mut read_ahead = None;
        loop {
            let event = match read_ahead.take().unwrap_or_else(|| self.shared.conn.wait_for_event()) {
                Ok(e) => e,
                Err(e) => {
                    if !self.shared.stop.load(Ordering::SeqCst) {
                        // The keys are gone with the connection; the keyboard
                        // description is not, and is put back another way.
                        self.shared.restore_caps_lock();
                        sink(InputEvent::Lost(e.to_string()));
                    }
                    return;
                }
            };
            if self.shared.stop.load(Ordering::SeqCst) {
                return;
            }
            if let Some(mut whole) = keyboard_notice(&event) {
                // One change of the keyboard is told in several notices, and
                // each would have everything read again. Those that wait
                // already are answered with this one. An event of another
                // kind ends them, so that nothing is answered out of turn.
                read_ahead = loop {
                    match self.shared.conn.poll_for_event() {
                        Ok(Some(next)) => match keyboard_notice(&next) {
                            Some(more) => whole |= more,
                            None => break Some(Ok(next)),
                        },
                        Ok(None) => break None,
                        Err(e) => break Some(Err(e)),
                    }
                };
                self.reload();
                self.read_locks();
                if whole {
                    self.shared.refresh_caps_lock();
                }
                continue;
            }
            match event {
                Event::XinputRawKeyPress(e) => {
                    // When, never which: what a window opened by this key shows to be let in front.
                    self.shared.key_time.store(e.time, Ordering::Relaxed);
                    self.raw(e.detail, true, &sink)
                }
                Event::XinputRawKeyRelease(e) => self.raw(e.detail, false, &sink),
                Event::KeyPress(e) => self.press(e, &sink),
                Event::KeyRelease(e) => self.release(e, &sink),
                Event::XkbStateNotify(e) => self.locks_changed(&e),
                Event::SelectionRequest(e) => self.shared.answer(&e),
                Event::SelectionClear(e) if e.selection == self.shared.clipboard_atom => {
                    *self.shared.clipboard.lock().unwrap_or_else(PoisonError::into_inner) = None;
                }
                Event::Error(e) => tracing::debug!(kind = ?e.error_kind, "X11 error"),
                // Among the others, being woken: for the end, or for a key
                // to type for the application, which is done below.
                _ => {}
            }
            self.type_ready();
        }
    }

    fn reload(&mut self) {
        // Whatever comes of reading: the groups' keys are no longer chosen from the keyboard read before.
        self.shared.layers.keyboard_changed();
        *self.shared.remote_layout.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        match Tables::load(&self.shared.conn, &self.keys) {
            // Grabs stay on the keycodes they were made for.
            Ok(t) => {
                self.tables = Tables { auri_codes: std::mem::take(&mut self.tables.auri_codes), ..t };
                // The keys of the groups are taken by where they are on the
                // keyboard: with a new mapping they are somewhere else. Only
                // those are given back and taken again, and what is asked
                // for is read where a switch from another thread writes it.
                if !self.shared.retake_layers() {
                    tracing::warn!("after a keyboard change not every key of the groups that are on could be taken again");
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "could not reload the key mapping");
                // A switch made since the keyboard changed may have chosen
                // its keys from the keyboard as it was before: they are
                // chosen again from the keyboard as it is now.
                if !self.shared.retake_layers() {
                    tracing::warn!("after a keyboard change not every key of the groups that are on could be taken again");
                }
            }
        }
    }

    /// A keypad navigation key as the key it acts as now (Num Lock asked, for these keys only).
    fn keypad(&self, sym: u32) -> u32 {
        if !(0xff95..=0xff9f).contains(&sym) {
            return sym;
        }
        let num_lock = self
            .shared
            .conn
            .query_pointer(self.shared.root)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|p| u16::from(p.mask) & self.tables.numlock != 0);
        keypad_equivalent(sym, num_lock)
    }

    /// Whether a keypad key that came through a grab navigates rather than types: what it gives
    /// at the level the event chose (Num Lock, or Shift for it); without the layout, Num Lock.
    fn keypad_navigates(&self, code: u8, state: u16, layout: Option<&Layout>) -> bool {
        match layout {
            Some(l) => keypad::navigates(l.symbol(code, self.with_layout(state)).0),
            None => state & self.tables.numlock == 0,
        }
    }

    /// What the keypad's Auri key types into Auri with Num Lock on: its character, while a group
    /// that is on holds the keys that type and no modifier makes a shortcut of it.
    fn digit_for_auri(&self, code: u8, state: u16) -> Option<char> {
        let (mask, layout) = self.shared.layers.now();
        let shortcut = u16::from(ModMask::CONTROL) | self.tables.alt | self.tables.super_;
        if mask == 0 || state & shortcut != 0 {
            return None;
        }
        layout.and_then(|l| l.character(code, self.with_layout(state))).filter(|c| self.shared.layers.takes(mask, *c))
    }

    /// The state of a key event with the layout in use in bits 13 and 14, which the server leaves
    /// empty through a grab: asked, for a key that types into Auri; without an answer, as it came.
    fn with_layout(&self, state: u16) -> u16 {
        match self.shared.conn.xkb_get_state(USE_CORE_KBD).ok().and_then(|c| c.reply().ok()) {
            Some(now) => state & 0x1fff | (u16::from(now.group) & 3) << 13,
            None => state,
        }
    }

    /// A key arrived through a grab: the keyboard is frozen until we answer.
    fn press(&mut self, e: KeyPressEvent, sink: &impl Fn(InputEvent)) {
        let now = Instant::now();
        if self.shared.passing.is_echo(e.detail, true, now) {
            // A key Auri typed for the application that Auri's own grab
            // took (an Auri key was pressed as it was typed): no chord.
            tracing::debug!("a key typed for the application came back to Auri");
            let _ = self.shared.conn.allow_events(Allow::ASYNC_KEYBOARD, e.time);
            let _ = self.shared.conn.flush();
            return;
        }
        let state = u16::from(e.state);
        self.shared.key_time.store(e.time, Ordering::Relaxed);
        // The time of a double press may have been changed since the last key.
        let window = std::time::Duration::from_millis(self.shared.double_press_ms.load(Ordering::Relaxed));
        self.modifier.set_window(window);
        self.taps.set_window(window);
        if self.emergency(self.tables.sym(e.detail), true, sink) {
            return; // every grab is gone, and with it the frozen keyboard
        }
        if self.shared.remote.load(Ordering::SeqCst) {
            return self.sending.press(&self.shared, &self.tables, &e, sink);
        }
        self.sending.reset();
        if self.shared.capturing() {
            self.capture.press(&self.shared, &self.tables, &e);
            return;
        }
        self.capture.not_asked();
        let conn = &self.shared.conn;
        if let (Some(&key), None) = (self.tables.auri_codes.get(&e.detail), self.held_code) {
            // Even a press that is handed on activates the grab for a moment.
            sink(InputEvent::Modifier { held: true, at: now });
            if key == AuriKey::KeypadInsert && state & self.tables.numlock != 0 {
                // With Num Lock on this key types a digit. While a group
                // holds the keys that type, the digit is for Auri as theirs
                // are: this key is not taken with them, it arrives here.
                if let Some(c) = self.digit_for_auri(e.detail, state) {
                    let _ = conn.allow_events(Allow::ASYNC_KEYBOARD, e.time);
                    let _ = conn.ungrab_keyboard(e.time);
                    let _ = conn.flush();
                    sink(InputEvent::Typed { character: c, at: now });
                    sink(InputEvent::Modifier { held: false, at: Instant::now() });
                    return;
                }
                // Otherwise it is the application's.
                let _ = conn.allow_events(Allow::REPLAY_KEYBOARD, e.time);
                let _ = conn.flush();
                sink(InputEvent::Modifier { held: false, at: Instant::now() });
                sink(InputEvent::KeyPressed { cancels: true, class: crate::KeyClass::Typing, at: Instant::now() });
                self.typed_through(e.detail, sink);
                return;
            }
            // The next key is the application's: an Auri key too.
            let press = if self.shared.passing.next_armed() { Press::PassThrough } else { self.modifier.press(now) };
            match press {
                Press::Hold => {
                    self.held_code = Some(e.detail);
                    self.grabbed = true;
                    self.down.clear();
                    let _ = conn.allow_events(Allow::ASYNC_KEYBOARD, e.time);
                }
                Press::PassThrough if key == AuriKey::CapsLock => {
                    // The key no longer locks by itself: switch the lock for it.
                    let lock = u16::from(ModMask::LOCK);
                    let on = state & lock == 0;
                    let _ = conn.allow_events(Allow::ASYNC_KEYBOARD, e.time);
                    let _ = conn.xkb_latch_lock_state(
                        USE_CORE_KBD,
                        ModMask::LOCK,
                        if on { ModMask::LOCK } else { ModMask::from(0u16) },
                        false,
                        xkb::Group::M1,
                        ModMask::from(0u16),
                        false,
                        0,
                    );
                    sink(InputEvent::CapsLock { on });
                    self.passing = Some(e.detail);
                    self.grabbed = true;
                }
                Press::PassThrough => {
                    // Hand this press to the application as if Auri were not there.
                    let _ = conn.allow_events(Allow::REPLAY_KEYBOARD, e.time);
                    sink(InputEvent::Modifier { held: false, at: Instant::now() });
                    sink(InputEvent::KeyPressed { cancels: true, class: crate::KeyClass::Other, at: Instant::now() });
                }
            }
            let _ = conn.flush();
            return;
        }
        let _ = conn.allow_events(Allow::ASYNC_KEYBOARD, e.time);
        let _ = conn.flush();
        if !self.modifier.is_held() {
            return self.plain(&e, now, sink);
        }
        let sym = normalize_key(self.tables.sym(e.detail));
        if self.detectable && self.down.contains(&e.detail) {
            // The keyboard repeating a chord key: Auri's as its press was,
            // and no new key, not even when it asked for the next key.
            return;
        }
        if self.shared.passing.next_armed() && !self.tables.auri_codes.contains_key(&e.detail) {
            // The next key is the application's, also while an Auri key is
            // held: the keyboard is let go of, and the key is typed again for
            // the application once it is up (a modifier is down for it already).
            let _ = conn.ungrab_keyboard(e.time);
            let _ = conn.flush();
            self.grabbed = false;
            // Its raw press does not come while Auri holds the keyboard.
            self.shared.passing.next_key(e.detail, true);
            if sym != 0 && !keysym::is_modifier(sym) {
                self.shared.passing.took_for_next(e.detail, self.tables.shortcut_modifiers(state), now);
            }
            return;
        }
        if sym == 0 || keysym::is_modifier(sym) || self.tables.auri_codes.contains_key(&e.detail) {
            return;
        }
        self.down.insert(e.detail);
        let mods = Mods {
            auri: true,
            shift: state & u16::from(ModMask::SHIFT) != 0,
            control: state & u16::from(ModMask::CONTROL) != 0,
            alt: state & self.tables.alt != 0,
            super_: state & self.tables.super_ != 0,
        };
        let gesture = Gesture::new(mods, sym);
        let held = u8::from(mods.shift) | u8::from(mods.control) << 1 | u8::from(mods.alt) << 2 | u8::from(mods.super_) << 3;
        let repeat = self.modifier.chord(sym, held, now);
        if let Some(name) = crate::command_key(mods, sym) {
            sink(InputEvent::CommandKey { name, cancels: false });
        }
        let keymap = self.shared.keymap.lock().unwrap_or_else(PoisonError::into_inner).clone();
        match keymap.command(&gesture) {
            Some(id) => sink(InputEvent::Command { id: id.to_string(), repeat, at: now }),
            None => sink(InputEvent::Unbound),
        }
    }

    fn release(&mut self, e: KeyReleaseEvent, sink: &impl Fn(InputEvent)) {
        if self.shared.passing.is_echo(e.detail, false, Instant::now()) {
            return; // typed for the application, and taken by Auri's grab as its press was
        }
        // Without detectable auto-repeat a release may be the keyboard repeating the key.
        if self.detectable {
            self.passing_up(e.detail);
            // A plain key that went up may be pressed a second time: also
            // where no raw release is reported (keys a test types).
            self.taps.released(e.detail.into());
        }
        if self.shared.remote.load(Ordering::SeqCst) {
            self.sending.release(&self.tables, e.detail, sink);
        }
        self.capture.released(&self.shared, &self.tables, e.detail);
        self.emergency(self.tables.sym(e.detail), false, sink);
        if !self.end_hold(e.detail, sink) {
            self.down.remove(&e.detail);
        }
    }

    /// The key with this code went up. If it was the Auri modifier in use, the
    /// hold ends. Called for both the ordinary and the raw release; the second
    /// call finds nothing to do.
    fn end_hold(&mut self, code: u8, sink: &impl Fn(InputEvent)) -> bool {
        let now = Instant::now();
        if self.held_code == Some(code) {
            self.held_code = None;
            self.down.clear();
            self.modifier.release(now);
        } else if self.passing == Some(code) {
            self.passing = None;
        } else {
            return false;
        }
        self.grabbed = false;
        if std::mem::take(&mut self.regrabbed) && !self.shared.capturing() && !self.shared.remote.load(Ordering::SeqCst) {
            // Taken again by Auri, the keyboard is not let go of with the key.
            let _ = self.shared.conn.ungrab_keyboard(x11rb::CURRENT_TIME);
            let _ = self.shared.conn.flush();
        }
        sink(InputEvent::Modifier { held: false, at: now });
        true
    }
}
