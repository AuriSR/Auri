//! Counting quick presses of a plain key that is a command.
//!
//! Chords with the Auri modifier are counted by the modifier itself. A key
//! of one of the switchable groups arrives without it (through a grab of its
//! own in an X11 session, as any key from the key helper): pressed again
//! within the time of a double press it is a second press, and a third. A
//! key that is held down repeats without going up in between: that is one
//! press, however long it lasts. Pure: time is passed in. A key is named by
//! a number the backend chooses (a keycode of the X server, a code of the
//! kernel).

use std::time::{Duration, Instant};

pub(crate) struct Taps {
    window: Duration,
    /// The key pressed last: which, with which modifiers, when, how often in
    /// a row, and whether it has gone up since.
    last: Option<(u16, u8, Instant, u8, bool)>,
    /// The command that key ran: the same key running another command (a
    /// group was switched in between) is not a second press of it.
    command: String,
}

impl Taps {
    /// `window` is the longest gap between two presses that count as one after the other.
    pub(crate) fn new(window: Duration) -> Taps {
        Taps { window, last: None, command: String::new() }
    }

    /// Change the longest gap between two presses that count as one after
    /// the other. The next press is counted with it.
    pub(crate) fn set_window(&mut self, window: Duration) {
        self.window = window;
    }

    /// Another key was pressed: what comes next is a first press again.
    /// A press of the key counted last changes nothing.
    pub(crate) fn other_key(&mut self, code: u16) {
        if self.last.is_some_and(|(last, ..)| last != code) {
            self.last = None;
        }
    }

    /// The key with this code went up.
    pub(crate) fn released(&mut self, code: u16) {
        if let Some((last, _, _, _, up)) = &mut self.last {
            *up |= *last == code;
        }
    }

    /// A plain key that runs `command` was pressed. Returns how many times
    /// in a row it has now been pressed for that command (from 1). `mods`
    /// tells apart the same key with other modifiers, in any encoding.
    pub(crate) fn press(&mut self, code: u16, mods: u8, command: &str, now: Instant) -> u8 {
        if self.command != command {
            self.last = None;
            self.command = command.to_string();
        }
        let count = match self.last {
            // Still down: the keyboard repeating it.
            Some((last, held, _, _, false)) if (last, held) == (code, mods) => return 1,
            Some((last, held, at, count, true)) if (last, held) == (code, mods) && now.saturating_duration_since(at) <= self.window => {
                count.saturating_add(1)
            }
            _ => 1,
        };
        self.last = Some((code, mods, now, count, false));
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Duration = Duration::from_millis(500);
    fn at(base: Instant, ms: u64) -> Instant {
        base + Duration::from_millis(ms)
    }

    #[test]
    fn quick_presses_of_one_key_are_counted_and_slow_ones_start_again() {
        let (mut taps, t) = (Taps::new(W), Instant::now());
        assert_eq!(taps.press(80, 0, "a", t), 1);
        taps.released(80);
        assert_eq!(taps.press(80, 0, "a", at(t, 200)), 2);
        taps.released(80);
        assert_eq!(taps.press(80, 0, "a", at(t, 400)), 3);
        taps.released(80);
        assert_eq!(taps.press(80, 0, "a", at(t, 1000)), 1, "too late to be a fourth");
    }

    #[test]
    fn another_key_or_other_modifiers_start_again() {
        let (mut taps, t) = (Taps::new(W), Instant::now());
        assert_eq!(taps.press(80, 0, "a", t), 1);
        taps.released(80);
        assert_eq!(taps.press(81, 0, "a", at(t, 100)), 1);
        taps.released(81);
        assert_eq!(taps.press(81, 1, "a", at(t, 200)), 1, "with Shift it is another key");
        taps.released(80);
        assert_eq!(taps.press(81, 1, "a", at(t, 300)), 1, "another key going up says nothing about this one");
        taps.released(81);
        assert_eq!(taps.press(81, 1, "b", at(t, 400)), 1, "the same key running another command starts again");
        // A key that is no command, pressed in between, ends the row; the key's own press does not.
        taps.released(81);
        taps.other_key(81);
        assert_eq!(taps.press(81, 1, "b", at(t, 500)), 2);
        taps.released(81);
        taps.other_key(40);
        assert_eq!(taps.press(81, 1, "b", at(t, 600)), 1);
    }

    #[test]
    fn a_changed_window_counts_from_the_next_press() {
        let (mut taps, t) = (Taps::new(W), Instant::now());
        taps.set_window(Duration::from_millis(1000));
        assert_eq!(taps.press(80, 0, "a", t), 1);
        taps.released(80);
        assert_eq!(taps.press(80, 0, "a", at(t, 800)), 2, "slower presses count once the window is longer");
        taps.released(80);
        taps.set_window(Duration::from_millis(100));
        assert_eq!(taps.press(80, 0, "a", at(t, 1000)), 1, "and no longer once it is shorter");
    }

    #[test]
    fn a_key_held_down_is_one_press_however_often_it_repeats() {
        let (mut taps, t) = (Taps::new(W), Instant::now());
        assert_eq!(taps.press(80, 0, "a", t), 1);
        for ms in [300, 330, 360, 390] {
            assert_eq!(taps.press(80, 0, "a", at(t, ms)), 1);
        }
        taps.released(80);
        // The press that was held began too long ago to be doubled.
        assert_eq!(taps.press(80, 0, "a", at(t, 600)), 1);
        taps.released(80);
        assert_eq!(taps.press(80, 0, "a", at(t, 800)), 2);
    }
}
