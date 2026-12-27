//! The Auri modifier state machine. Pure: time is passed in.

use std::time::{Duration, Instant};

/// What to do with a press of an Auri modifier key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Hold it as the Auri modifier: following keys are chords.
    Hold,
    /// Second press in quick succession with nothing in between: let the key
    /// do what it normally does.
    PassThrough,
}

/// Tracks presses of the Auri modifier and repetitions of chords.
#[derive(Debug)]
pub struct Modifier {
    window: Duration,
    held: bool,
    /// A chord was typed during the current or previous hold.
    used: bool,
    last_release: Option<Instant>,
    /// The chord typed last: its key and modifiers, when, and how often in a row.
    last_chord: Option<((u32, u8), Instant, u8)>,
}

impl Modifier {
    /// `window` is the longest gap that still counts as a double press or as a
    /// repetition of a chord.
    pub fn new(window: Duration) -> Self {
        Modifier { window, held: false, used: false, last_release: None, last_chord: None }
    }

    /// Change the longest gap that counts as a double press or a repetition.
    pub fn set_window(&mut self, window: Duration) {
        self.window = window;
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    pub fn press(&mut self, now: Instant) -> Press {
        let double = !self.used && self.last_release.is_some_and(|t| now.saturating_duration_since(t) <= self.window);
        self.last_release = None;
        if double {
            self.held = false;
            self.used = false;
            return Press::PassThrough;
        }
        self.held = true;
        self.used = false;
        Press::Hold
    }

    pub fn release(&mut self, now: Instant) {
        if self.held {
            self.held = false;
            // Only a bare press-and-release arms the double press.
            self.last_release = (!self.used).then_some(now);
        }
    }

    /// A chord key was pressed while the modifier is held. Returns how many
    /// times in a row this chord has now been typed (from 1). A chord is its
    /// key and the other modifiers held with it (`mods`, any encoding that
    /// tells them apart): the same key with Shift is another chord.
    pub fn chord(&mut self, key: u32, mods: u8, now: Instant) -> u8 {
        self.used = true;
        let count = match self.last_chord {
            Some((chord, t, n)) if chord == (key, mods) && now.saturating_duration_since(t) <= self.window => n.saturating_add(1),
            _ => 1,
        };
        self.last_chord = Some(((key, mods), now, count));
        count
    }

    /// A key that is neither the Auri modifier nor part of a chord was
    /// pressed: whatever comes next is not the second half of a double press.
    pub fn other_key(&mut self) {
        self.last_release = None;
    }

    /// Forget everything (grabs were released).
    pub fn reset(&mut self) {
        self.held = false;
        self.used = false;
        self.last_release = None;
        self.last_chord = None;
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
    fn single_press_holds() {
        let (mut m, t) = (Modifier::new(W), Instant::now());
        assert_eq!(m.press(t), Press::Hold);
        assert!(m.is_held());
        m.release(at(t, 80));
        assert!(!m.is_held());
    }

    #[test]
    fn quick_second_press_passes_through_once() {
        let (mut m, t) = (Modifier::new(W), Instant::now());
        assert_eq!(m.press(t), Press::Hold);
        m.release(at(t, 80));
        assert_eq!(m.press(at(t, 200)), Press::PassThrough);
        m.release(at(t, 260));
        // a third press starts over
        assert_eq!(m.press(at(t, 300)), Press::Hold);
    }

    #[test]
    fn slow_second_press_is_not_a_double_press() {
        let (mut m, t) = (Modifier::new(W), Instant::now());
        m.press(t);
        m.release(at(t, 80));
        assert_eq!(m.press(at(t, 900)), Press::Hold);
    }

    #[test]
    fn a_key_typed_in_between_cancels_the_double_press() {
        let (mut m, t) = (Modifier::new(W), Instant::now());
        m.press(t);
        m.release(at(t, 80));
        // A letter is typed, and then the Auri key is held for a chord.
        m.other_key();
        assert_eq!(m.press(at(t, 200)), Press::Hold);
    }

    #[test]
    fn the_same_key_with_other_modifiers_is_another_chord() {
        let (mut m, t) = (Modifier::new(W), Instant::now());
        m.press(t);
        // Auri+Shift+Up, and right after it Auri+Up: not "Auri+Up twice".
        assert_eq!(m.chord(0xff52, 1, at(t, 10)), 1);
        assert_eq!(m.chord(0xff52, 0, at(t, 200)), 1);
        assert_eq!(m.chord(0xff52, 0, at(t, 300)), 2);
    }

    #[test]
    fn a_chord_in_between_cancels_the_double_press() {
        let (mut m, t) = (Modifier::new(W), Instant::now());
        m.press(t);
        assert_eq!(m.chord(0x61, 0, at(t, 30)), 1);
        m.release(at(t, 80));
        assert_eq!(m.press(at(t, 150)), Press::Hold);
    }

    #[test]
    fn chord_repetitions_are_counted_within_the_window() {
        let (mut m, t) = (Modifier::new(W), Instant::now());
        m.press(t);
        assert_eq!(m.chord(0xff09, 0, at(t, 10)), 1);
        assert_eq!(m.chord(0xff09, 0, at(t, 200)), 2);
        assert_eq!(m.chord(0xff09, 0, at(t, 400)), 3);
        assert_eq!(m.chord(0x61, 0, at(t, 450)), 1);
        assert_eq!(m.chord(0xff09, 0, at(t, 2000)), 1);
    }
}
