//! Passing keys on to the application: a plain key that Auri kept for one
//! of its commands, when the command finds that the key is the
//! application's after all, and the next key the user presses, whatever
//! Auri would do with it.
//!
//! A key Auri kept never reached the helper's virtual keyboard, so it can
//! be typed there at once, also while the user still holds it down: the
//! modifiers it was pressed with that are no longer down are pressed for
//! it and let go of after it. While it is held, the keyboard repeating it
//! is no command. A key is remembered for a short time only, and which key
//! it was is told to no one. Pure: time is passed in.

use std::time::{Duration, Instant};

/// The keys kept for commands that are remembered, newest last.
const REMEMBERED: usize = 8;
/// How long one is remembered: a command that has not asked for its key by
/// then no longer does.
const REMEMBERED_FOR: Duration = Duration::from_secs(5);
/// How long a key typed for the application is held down: some
/// applications take a press that is let go of at once for none.
pub(super) const HELD_FOR: Duration = Duration::from_millis(20);

/// A plain key kept for a command.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Taken {
    /// The number of its press in the helper's count.
    seq: u32,
    code: u16,
    /// When its press was reported, and when the keyboard repeated it last:
    /// a command reported at any of these times was run by this key.
    first: Instant,
    last: Instant,
    /// The modifier keys that were down when it was pressed.
    modifiers: Vec<u16>,
    /// It is still held down.
    down: bool,
    /// The application has it.
    gone: bool,
}

/// A key to type for the application, and the modifier keys it was pressed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Typing {
    pub(super) code: u16,
    pub(super) modifiers: Vec<u16>,
}

/// What is known of the keys that go on to the application.
#[derive(Default)]
pub(super) struct Passing {
    taken: Vec<Taken>,
    /// The keys pressed since the next key was asked to go to the
    /// application; `None` while it is not asked for.
    next: Option<Vec<u16>>,
}

impl Passing {
    /// A plain key was pressed and ran a command, reported as run at `at`.
    pub(super) fn took(&mut self, seq: u32, code: u16, modifiers: Vec<u16>, at: Instant) {
        // An earlier press of the same key that is up again stays, for its
        // command to ask; one still down had a release that was not seen.
        self.taken.retain(|k| !(k.code == code && k.down) && at.saturating_duration_since(k.last) < REMEMBERED_FOR);
        if self.taken.len() >= REMEMBERED {
            self.taken.remove(0);
        }
        self.taken.push(Taken { seq, code, first: at, last: at, modifiers, down: true, gone: false });
    }

    /// The keyboard repeats a key that ran a command. False when the key
    /// went on to the application meanwhile: its repeating runs nothing.
    pub(super) fn again(&mut self, code: u16, at: Instant) -> bool {
        match self.taken.iter_mut().find(|k| k.code == code && k.down) {
            Some(key) if key.gone => false,
            Some(key) => {
                key.last = at;
                true
            }
            // Forgotten since: it runs its command, and cannot be asked for.
            None => true,
        }
    }

    /// The key went up.
    pub(super) fn released(&mut self, code: u16) {
        // One that went on to the application was kept only so that its
        // repeating would run nothing.
        self.taken.retain(|k| !(k.code == code && k.gone));
        for key in self.taken.iter_mut().filter(|k| k.code == code) {
            key.down = false;
        }
    }

    /// The key that ran the command reported at `at` goes on to the
    /// application: what to type, once. `None` when no key ran a command at
    /// that time, it is no longer remembered, or the application has it.
    pub(super) fn ask(&mut self, at: Instant, now: Instant) -> Option<Typing> {
        self.taken.retain(|k| k.down || now.saturating_duration_since(k.last) < REMEMBERED_FOR);
        let i = self.taken.iter().rposition(|k| k.first <= at && at <= k.last && !k.gone)?;
        let key = &mut self.taken[i];
        key.gone = true;
        let typing = Typing { code: key.code, modifiers: key.modifiers.clone() };
        if !key.down {
            self.taken.remove(i);
        }
        Some(typing)
    }

    /// The helper passed a press on that Auri answered too late to keep:
    /// the application has that key, and it is not typed for it again.
    pub(super) fn reached_the_application(&mut self, seq: u32) {
        for key in self.taken.iter_mut().filter(|k| k.seq == seq) {
            key.gone = true;
        }
        self.taken.retain(|k| !(k.seq == seq && !k.down));
    }

    /// The next key the user presses goes to the application.
    pub(super) fn arm_next(&mut self) {
        self.next.get_or_insert_with(Vec::new);
    }

    /// Whether the next key goes to the application.
    pub(super) fn next_armed(&self) -> bool {
        self.next.is_some()
    }

    /// A key went down or up. True when that was the end of the next key:
    /// every key pressed since it was asked for is up again.
    pub(super) fn next_key(&mut self, code: u16, pressed: bool) -> bool {
        let Some(down) = self.next.as_mut() else { return false };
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
        self.next = None;
        true
    }

    /// Every key is up, and the helper holds none: nothing waits any more.
    pub(super) fn all_up(&mut self) {
        self.taken.clear();
        self.next = None;
    }
}

/// The key events that type `key`: the modifiers it was pressed with that
/// are not down for the application now go down before it and up after it,
/// in the opposite order.
pub(super) fn events(key: &Typing, down: impl Fn(u16) -> bool) -> Vec<(u16, bool)> {
    let pressed: Vec<u16> = key.modifiers.iter().copied().filter(|code| !down(*code)).collect();
    let mut events: Vec<(u16, bool)> = pressed.iter().map(|c| (*c, true)).collect();
    events.extend([(key.code, true), (key.code, false)]);
    events.extend(pressed.iter().rev().map(|c| (*c, false)));
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: u16 = 42;
    const ALT: u16 = 56;

    fn typing(code: u16, modifiers: &[u16]) -> Option<Typing> {
        Some(Typing { code, modifiers: modifiers.to_vec() })
    }

    #[test]
    fn a_key_goes_on_once_and_at_once_also_while_it_is_held() {
        let mut p = Passing::default();
        let at = Instant::now();
        p.took(1, 35, vec![SHIFT], at);
        assert_eq!(p.ask(at, at), typing(35, &[SHIFT]));
        // The keyboard repeating it runs nothing more, and asking again passes nothing more.
        let later = at + Duration::from_millis(600);
        assert!(!p.again(35, later));
        assert_eq!(p.ask(at, later), None);
        p.released(35);
        assert_eq!(p.ask(at, later), None);
        assert!(p.taken.is_empty(), "a key that went on is forgotten once it is up");
    }

    #[test]
    fn the_key_of_the_command_is_passed_on_not_the_key_pressed_last() {
        let mut p = Passing::default();
        let first = Instant::now();
        let second = first + Duration::from_millis(50);
        p.took(1, 35, vec![SHIFT], first);
        p.released(35);
        p.took(2, 15, vec![], second);
        // The command of the first key asks after the second key was kept.
        assert_eq!(p.ask(first, second), typing(35, &[SHIFT]));
        assert_eq!(p.ask(second, second), typing(15, &[]));
        // A time no key ran a command at.
        assert_eq!(p.ask(first + Duration::from_millis(20), second), None);
        // The keyboard repeating a key runs its command each time, and a command of a repeat passes the key.
        let mut p = Passing::default();
        let repeat = second + Duration::from_millis(500);
        p.took(3, 108, vec![], second);
        assert!(p.again(108, repeat));
        assert_eq!(p.ask(repeat, repeat), typing(108, &[]));
        assert!(!p.again(108, repeat + Duration::from_millis(30)));
    }

    #[test]
    fn a_key_is_remembered_for_a_short_time_only_and_not_more_than_a_few() {
        let mut p = Passing::default();
        let at = Instant::now();
        p.took(1, 35, vec![], at);
        p.released(35);
        assert_eq!(p.ask(at, at + REMEMBERED_FOR), None, "too late");
        assert!(p.taken.is_empty());
        for (i, code) in (20..32u16).enumerate() {
            p.took(i as u32, code, vec![], at + Duration::from_millis(i as u64));
            p.released(code);
        }
        assert_eq!(p.taken.len(), REMEMBERED);
        assert_eq!(p.ask(at, at + Duration::from_millis(20)), None, "the oldest are forgotten");
        assert_eq!(p.ask(at + Duration::from_millis(11), at + Duration::from_millis(20)), typing(31, &[]));
    }

    #[test]
    fn a_key_the_helper_passed_on_by_itself_is_not_typed_again() {
        let mut p = Passing::default();
        let at = Instant::now();
        p.took(7, 35, vec![], at);
        p.reached_the_application(7);
        assert_eq!(p.ask(at, at), None);
        assert!(!p.again(35, at), "and its repeating runs nothing");
        p.released(35);
        assert!(p.taken.is_empty());
    }

    #[test]
    fn modifiers_let_go_of_are_typed_with_the_key_and_released_after_it() {
        let key = Typing { code: 108, modifiers: vec![SHIFT, ALT] };
        // Both still down for the application: the key alone.
        assert_eq!(events(&key, |_| true), [(108, true), (108, false)]);
        // Both let go of: pressed around it, the last one first up.
        assert_eq!(events(&key, |_| false), [(SHIFT, true), (ALT, true), (108, true), (108, false), (ALT, false), (SHIFT, false)]);
        assert_eq!(events(&key, |code| code == SHIFT), [(ALT, true), (108, true), (108, false), (ALT, false)]);
    }

    #[test]
    fn the_next_key_lasts_until_every_key_pressed_since_is_up() {
        let mut p = Passing::default();
        assert!(!p.next_key(10, true), "not asked for: nothing");
        p.arm_next();
        assert!(p.next_armed());
        // The keys that asked for it go up: no part of it.
        assert!(!p.next_key(60, false));
        assert!(!p.next_key(10, true));
        assert!(!p.next_key(37, true));
        assert!(!p.next_key(10, false));
        assert!(p.next_key(37, false), "the last key is up");
        assert!(!p.next_armed());
        assert!(!p.next_key(37, false));
        // Everything let go of by the helper: nothing waits.
        p.arm_next();
        p.all_up();
        assert!(!p.next_armed());
    }
}
