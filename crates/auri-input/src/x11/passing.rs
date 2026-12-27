//! Passing keys on to the application: a plain key that Auri took for one
//! of its commands, when the command finds that the key is the
//! application's after all (the context menu key in browse mode, Tab past
//! the last element of a page), and the next key the user presses,
//! whatever Auri would do with it.
//!
//! A key taken through a grab has reached Auri and no one else, and cannot
//! be handed on as it is: it is typed again through the server's test
//! extension. Not
//! before the user has let go of it, since the server drops a press of a
//! key that is held down; with the modifiers it was pressed with, the ones
//! the user has let go of meanwhile pressed for it; and with Auri's own
//! grabs of that key given back around it, so that it reaches the
//! application and not Auri again. While it waits, the keyboard repeating
//! it is no command. It is typed on the key thread, and not while an Auri
//! key holds the whole keyboard: it would come back to Auri, as a chord.
//! The keys typed this way come back to Auri as raw events, as every key
//! does: they are known as Auri's own and are not reported. Which key it
//! was is forgotten once it is handed out to be typed.
//!
//! The next key goes to the application with the keys of the groups given
//! back, and an Auri key replayed, from its press until every key pressed
//! since is up again.

use super::shared::Shared;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;

/// The keys taken for commands that are remembered, newest last.
const REMEMBERED: usize = 8;
/// A key Auri typed itself comes back within this time, or not at all.
const ECHO_WITHIN: Duration = Duration::from_millis(500);
/// How long a key typed for the application is held down, in
/// milliseconds: some applications (Firefox's context menu) take a press
/// that is let go of at once for none.
const HELD_MS: u32 = 20;

/// A plain key taken for a command.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Taken {
    code: u8,
    /// When its press was reported, and when the keyboard repeated it last:
    /// a command reported at any of these times was run by this key.
    first: Instant,
    last: Instant,
    /// The modifiers it was pressed with, each with a key that is that modifier.
    modifiers: Vec<(u16, u8)>,
    /// It is still held down.
    down: bool,
    /// It is to go on to the application, or has gone.
    asked: bool,
}

/// A key to type for the application, and the modifiers to type it with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Typing {
    pub(super) code: u8,
    pub(super) modifiers: Vec<(u16, u8)>,
}

/// What came of asking for a key to go on to the application.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Asked {
    /// Type it now.
    Now(Typing),
    /// It is still held down: it goes when it is up.
    AtRelease(u8),
    /// No key taken at that time, or it was passed on already.
    Nothing,
}

#[derive(Default)]
struct State {
    taken: Vec<Taken>,
    /// The keys pressed since the next key was asked to go to the
    /// application; `None` while it is not asked for.
    next: Option<Vec<u8>>,
    /// The keys to type for the application as soon as the keyboard is
    /// not Auri's, in the order they were asked for.
    ready: Vec<Typing>,
    /// Key events Auri typed itself, and when: (key, pressed, when).
    echoes: Vec<(u8, bool, Instant)>,
}

/// What is known of the keys that go on to the application. Shared by the
/// key thread and whoever asks for a key to be passed on.
#[derive(Default)]
pub(super) struct Passing {
    state: Mutex<State>,
}

impl Passing {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A plain key ran a command, reported as run at `at`. False when it is
    /// the keyboard repeating a key that waits to go on to the application:
    /// that runs nothing.
    pub(super) fn took(&self, code: u8, modifiers: Vec<(u16, u8)>, at: Instant) -> bool {
        let mut state = self.state();
        if let Some(key) = state.taken.iter_mut().find(|k| k.code == code && k.down) {
            if key.asked {
                return false;
            }
            key.last = at;
            return true;
        }
        if state.taken.len() >= REMEMBERED {
            state.taken.remove(0);
        }
        state.taken.push(Taken { code, first: at, last: at, modifiers, down: true, asked: false });
        true
    }

    /// The key that ran the command reported at `at` is to go on to the
    /// application. One that is handed out to be typed is forgotten.
    pub(super) fn ask(&self, at: Instant) -> Asked {
        let mut state = self.state();
        let Some(i) = state.taken.iter().rposition(|k| k.first <= at && at <= k.last) else { return Asked::Nothing };
        let key = &mut state.taken[i];
        if key.asked {
            return Asked::Nothing;
        }
        key.asked = true;
        if key.down {
            return Asked::AtRelease(key.code);
        }
        let key = state.taken.remove(i);
        Asked::Now(Typing { code: key.code, modifiers: key.modifiers })
    }

    /// A key arrived for Auri while the next key is the application's: it
    /// goes on to the application as soon as it is up, as a key taken for a
    /// command and passed on does. It is part of the next key, also when
    /// its raw press was read before the next key was asked for.
    pub(super) fn took_for_next(&self, code: u8, modifiers: Vec<(u16, u8)>, at: Instant) {
        let mut state = self.state();
        if let Some(down) = state.next.as_mut().filter(|down| !down.contains(&code)) {
            down.push(code);
        }
        state.taken.retain(|k| !(k.code == code && k.down));
        if state.taken.len() >= REMEMBERED {
            state.taken.remove(0);
        }
        state.taken.push(Taken { code, first: at, last: at, modifiers, down: true, asked: true });
    }

    /// The key went up. What is to be typed for the application now, if
    /// anything; that key is forgotten.
    pub(super) fn released(&self, code: u8) -> Option<Typing> {
        let mut state = self.state();
        let i = state.taken.iter().position(|k| k.code == code && k.down)?;
        let key = &mut state.taken[i];
        key.down = false;
        if !key.asked {
            return None;
        }
        let key = state.taken.remove(i);
        Some(Typing { code, modifiers: key.modifiers })
    }

    /// `key` is to be typed for the application, after those that wait already.
    pub(super) fn ready(&self, key: Typing) {
        self.state().ready.push(key);
    }

    /// The keys to type for the application now, oldest first: they are
    /// no longer kept here.
    pub(super) fn take_ready(&self) -> Vec<Typing> {
        std::mem::take(&mut self.state().ready)
    }

    /// The next key the user presses goes to the application.
    pub(super) fn arm_next(&self) {
        self.state().next.get_or_insert_with(Vec::new);
    }

    /// Whether the next key goes to the application.
    pub(super) fn next_armed(&self) -> bool {
        self.state().next.is_some()
    }

    /// A key went down or up. True when that was the end of the next key:
    /// every key pressed since it was asked for is up again.
    pub(super) fn next_key(&self, code: u8, pressed: bool) -> bool {
        let mut state = self.state();
        let Some(down) = state.next.as_mut() else { return false };
        if pressed {
            if !down.contains(&code) {
                down.push(code);
            }
            return false;
        }
        // A key that was down before (the keys that asked for it) is no part of it.
        let Some(i) = down.iter().position(|c| *c == code) else { return false };
        down.remove(i);
        if !down.is_empty() {
            return false;
        }
        state.next = None;
        true
    }

    /// Auri is about to type these key events itself.
    fn expect(&self, events: &[(u8, bool)], now: Instant) {
        self.state().echoes.extend(events.iter().map(|(code, pressed)| (*code, *pressed, now)));
    }

    /// Whether this key event is one Auri typed itself. Each is known once.
    pub(super) fn is_echo(&self, code: u8, pressed: bool, now: Instant) -> bool {
        let mut state = self.state();
        state.echoes.retain(|(_, _, at)| now.saturating_duration_since(*at) < ECHO_WITHIN);
        match state.echoes.iter().position(|(c, p, _)| *c == code && *p == pressed) {
            Some(i) => {
                state.echoes.remove(i);
                true
            }
            None => false,
        }
    }
}

/// The key events that type `key`: the modifiers it was pressed with that
/// are not held now (`held` is the state of the keyboard) go down before
/// it and up after it, in the opposite order.
pub(super) fn events(key: &Typing, held: u16) -> Vec<(u8, bool)> {
    let pressed: Vec<u8> = key.modifiers.iter().filter(|(bit, _)| held & bit == 0).map(|(_, code)| *code).collect();
    let mut events: Vec<(u8, bool)> = pressed.iter().map(|c| (*c, true)).collect();
    events.extend([(key.code, true), (key.code, false)]);
    events.extend(pressed.iter().rev().map(|c| (*c, false)));
    events
}

impl Shared {
    /// The plain key that ran the command reported at `at` goes on to the
    /// application: now, or once it is up. False when no key was taken
    /// then, or it was passed on already. The key thread types it.
    pub(super) fn pass_taken(&self, at: Instant) -> bool {
        match self.passing.ask(at) {
            Asked::Now(key) => self.passing.ready(key),
            Asked::AtRelease(code) => {
                // Its release may have been missed: the server knows.
                let down =
                    self.conn.query_keymap().ok().and_then(|c| c.reply().ok()).is_none_or(|k| k.keys[usize::from(code / 8)] & (1 << (code % 8)) != 0);
                if let Some(key) = (!down).then(|| self.passing.released(code)).flatten() {
                    self.passing.ready(key);
                }
            }
            Asked::Nothing => return false,
        }
        self.wake();
        true
    }

    /// The next key the user presses goes to the application. The keys of
    /// the groups are given back until it is up again.
    pub(super) fn pass_next(&self) {
        self.passing.arm_next();
        if !self.retake_layers() {
            tracing::warn!("the keys of the groups could not be given back for the next key");
        }
    }

    /// Type `key` for the application through the test extension, with
    /// Auri's grabs of it given back meanwhile. Only on the key thread,
    /// while no Auri key holds the whole keyboard.
    pub(super) fn type_for_application(&self, key: &Typing) {
        if self.stop.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let conn = &self.conn;
        let held = conn.query_pointer(self.root).ok().and_then(|c| c.reply().ok()).map_or(0, |p| u16::from(p.mask));
        let events = events(key, held & !u16::from(KeyButMask::LOCK));
        tracing::debug!(events = events.len(), "a key goes on to the application");
        // Known as Auri's own before they can come back.
        self.passing.expect(&events, Instant::now());
        self.layers.without_key(conn, self.root, key.code, &|| self.may_take_plain_keys(), || {
            for (code, pressed) in &events {
                let kind = if *pressed { KEY_PRESS_EVENT } else { KEY_RELEASE_EVENT };
                // The server waits before it takes the release (and what this
                // connection asks after it): this thread does not.
                let delay = if !*pressed && *code == key.code { HELD_MS } else { 0 };
                if let Err(e) = conn.xtest_fake_input(kind, *code, delay, self.root, 0, 0, 0) {
                    tracing::warn!(error = %e, "a key could not be passed on to the application");
                }
            }
        });
        let _ = conn.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: (u16, u8) = (1, 50);
    const ALT: (u16, u8) = (8, 64);

    #[test]
    fn a_key_goes_on_once_and_only_when_it_is_up() {
        let p = Passing::default();
        let at = Instant::now();
        assert!(p.took(76, vec![SHIFT], at));
        // Still held: it goes when it is let go of.
        assert_eq!(p.ask(at), Asked::AtRelease(76));
        // The keyboard repeating it runs nothing more, and asking again changes nothing.
        let later = at + Duration::from_millis(600);
        assert!(!p.took(76, vec![SHIFT], later));
        assert_eq!(p.ask(at), Asked::Nothing);
        assert_eq!(p.released(76), Some(Typing { code: 76, modifiers: vec![SHIFT] }));
        // Once only.
        assert_eq!(p.released(76), None);
        assert_eq!(p.ask(at), Asked::Nothing);
    }

    #[test]
    fn a_key_let_go_of_before_it_was_asked_for_goes_at_once() {
        let p = Passing::default();
        let at = Instant::now();
        p.took(23, vec![], at);
        assert_eq!(p.released(23), None, "nobody asked for it yet");
        assert_eq!(p.ask(at), Asked::Now(Typing { code: 23, modifiers: vec![] }));
        assert_eq!(p.ask(at), Asked::Nothing);
    }

    #[test]
    fn the_key_of_the_command_is_passed_on_not_the_key_pressed_last() {
        let p = Passing::default();
        let first = Instant::now();
        let second = first + Duration::from_millis(50);
        p.took(76, vec![SHIFT], first);
        p.took(43, vec![], second);
        p.released(76);
        // The command of the first key asks after the second key was taken.
        assert_eq!(p.ask(first), Asked::Now(Typing { code: 76, modifiers: vec![SHIFT] }));
        assert_eq!(p.ask(second), Asked::AtRelease(43));
        // A time no key ran a command at.
        assert_eq!(p.ask(first + Duration::from_millis(20)), Asked::Nothing);
        // The keyboard repeating a key that is not to be passed on runs its command each time, and a command of a repeat passes the key.
        let repeat = second + Duration::from_millis(500);
        let p = Passing::default();
        assert!(p.took(116, vec![], second));
        assert!(p.took(116, vec![], repeat));
        assert_eq!(p.ask(repeat), Asked::AtRelease(116));
        assert!(!p.took(116, vec![], repeat + Duration::from_millis(30)));
    }

    #[test]
    fn modifiers_let_go_of_are_typed_with_the_key_and_released_after_it() {
        let key = Typing { code: 116, modifiers: vec![SHIFT, ALT] };
        // Both still held: the key alone.
        assert_eq!(events(&key, 1 | 8), [(116, true), (116, false)]);
        // Both let go of: pressed around it, the last one first up.
        assert_eq!(events(&key, 0), [(50, true), (64, true), (116, true), (116, false), (64, false), (50, false)]);
        assert_eq!(events(&key, 1), [(64, true), (116, true), (116, false), (64, false)]);
    }

    #[test]
    fn the_next_key_lasts_until_every_key_pressed_since_is_up() {
        let p = Passing::default();
        assert!(!p.next_key(10, true), "not asked for: nothing");
        p.arm_next();
        assert!(p.next_armed());
        // The keys that asked for it go up: no part of it.
        assert!(!p.next_key(118, false));
        assert!(!p.next_key(10, true));
        assert!(!p.next_key(37, true));
        assert!(!p.next_key(37, true), "repeated");
        assert!(!p.next_key(10, false));
        assert!(p.next_key(37, false), "the last key is up");
        assert!(!p.next_armed());
        assert!(!p.next_key(37, false));
    }

    #[test]
    fn keys_auri_typed_itself_are_known_once_and_not_for_long() {
        let p = Passing::default();
        let now = Instant::now();
        p.expect(&[(50, true), (116, true), (116, false), (50, false)], now);
        assert!(p.is_echo(116, true, now));
        assert!(!p.is_echo(116, true, now), "once");
        assert!(!p.is_echo(117, false, now));
        assert!(p.is_echo(50, true, now));
        // One that never came back is not taken for a key of the user's later.
        assert!(!p.is_echo(116, false, now + ECHO_WITHIN));
        assert!(!p.is_echo(50, false, now + ECHO_WITHIN));
    }

    #[test]
    fn a_key_for_the_next_key_goes_when_it_is_up() {
        let p = Passing::default();
        let at = Instant::now();
        p.took_for_next(28, vec![SHIFT], at);
        assert_eq!(p.released(28), Some(Typing { code: 28, modifiers: vec![SHIFT] }));
        assert_eq!(p.ask(at), Asked::Nothing);
        assert!(!p.next_armed(), "a key that came for it does not ask for the next key");
    }

    #[test]
    fn a_key_that_came_through_a_grab_for_the_next_key_is_the_next_key() {
        let p = Passing::default();
        p.arm_next();
        // Its raw press was read before the next key was asked for: only
        // the press that came through the grab of its group says it.
        p.took_for_next(43, vec![], Instant::now());
        assert_eq!(p.released(43), Some(Typing { code: 43, modifiers: vec![] }));
        assert!(p.next_key(43, false), "the next key is over with it");
        assert!(!p.next_armed());
    }

    #[test]
    fn a_key_handed_out_to_be_typed_is_forgotten() {
        let p = Passing::default();
        let at = Instant::now();
        let kept = |p: &Passing| p.state().taken.iter().map(|k| k.code).collect::<Vec<_>>();
        // Passed on once it is up; up before it was asked for; the next key.
        p.took(76, vec![SHIFT], at);
        p.ask(at);
        p.released(76);
        p.took(23, vec![], at + Duration::from_millis(50));
        p.released(23);
        p.ask(at + Duration::from_millis(50));
        p.took_for_next(28, vec![], at);
        p.released(28);
        assert_eq!(kept(&p), Vec::<u8>::new());
        // One that is not passed on stays, for its command to ask.
        p.took(43, vec![], at);
        assert_eq!(kept(&p), [43]);
        // Those waiting to be typed are handed out once, in order.
        let (first, second) = (Typing { code: 76, modifiers: vec![SHIFT] }, Typing { code: 23, modifiers: vec![] });
        p.ready(first.clone());
        p.ready(second.clone());
        assert_eq!(p.take_ready(), [first, second]);
        assert_eq!(p.take_ready(), []);
    }
}
