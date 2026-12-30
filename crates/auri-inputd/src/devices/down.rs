//! The keys of one keyboard that are down, as far as was read from it, held
//! against what the kernel says.
//!
//! The kernel drops what waits for a program that does not read for a
//! moment, and says so. The `evdev` crate then compares the keys, but what
//! it finds is lost when nothing more waits at that time. A key whose
//! release was among it would stay down for the desktop, which repeats it,
//! until the user presses it again. So the kernel is asked now and then.

use auri_inputd_proto::KeyValue;
use std::collections::BTreeSet;

#[derive(Debug, Default)]
pub(super) struct Down {
    /// The keys whose press was read, and whose release was not.
    keys: BTreeSet<u16>,
    /// Those of them that the kernel had up at the last look. The release
    /// may still wait to be read, behind other keys: whoever let go of the
    /// key before them would change what they type.
    doubted: BTreeSet<u16>,
    /// Everything that waited was read since the last look.
    all_read: bool,
}

impl Down {
    /// This was read from the keyboard.
    pub(super) fn read(&mut self, code: u16, value: KeyValue) {
        self.doubted.remove(&code);
        match value {
            KeyValue::Press => {
                self.keys.insert(code);
            }
            KeyValue::Release => {
                self.keys.remove(&code);
            }
            KeyValue::Repeat => {}
        }
    }

    /// Nothing waits to be read any more.
    pub(super) fn all_read(&mut self) {
        self.all_read = true;
    }

    pub(super) fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Whether to look again soon.
    pub(super) fn in_doubt(&self) -> bool {
        !self.doubted.is_empty()
    }

    /// Looks at the kernel's account, `is_down`: the keys that went up and
    /// whose release was lost. A key is one of them when the kernel has it
    /// up at two looks in a row, everything that waited was read in between,
    /// and nothing of the key was among it.
    pub(super) fn missed(&mut self, is_down: impl Fn(u16) -> bool) -> Vec<u16> {
        let up: BTreeSet<u16> = self.keys.iter().copied().filter(|code| !is_down(*code)).collect();
        let lost: Vec<u16> = if self.all_read { up.intersection(&self.doubted).copied().collect() } else { Vec::new() };
        self.all_read = false;
        self.keys.retain(|code| !lost.contains(code));
        self.doubted = up.into_iter().filter(|code| !lost.contains(code)).collect();
        lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: u16 = 42;
    const A: u16 = 30;
    const B: u16 = 48;

    fn with(keys: &[u16]) -> Down {
        let mut down = Down::default();
        keys.iter().for_each(|code| down.read(*code, KeyValue::Press));
        down.all_read();
        down
    }

    #[test]
    fn a_key_whose_release_was_lost_is_let_go_of_at_the_second_look() {
        let mut down = with(&[SHIFT, A]);
        let kernel = |code| code == A;
        assert!(down.missed(kernel).is_empty(), "its release may still wait to be read");
        assert!(down.in_doubt());
        down.all_read();
        assert_eq!(down.missed(kernel), [SHIFT]);
        // Once, and the key that is held stays down.
        assert!(!down.in_doubt() && !down.is_empty());
        for _ in 0..2 {
            down.all_read();
            assert!(down.missed(kernel).is_empty());
        }
    }

    #[test]
    fn a_release_that_waits_behind_other_keys_is_never_overtaken() {
        let mut down = with(&[SHIFT]);
        assert!(down.missed(|_| false).is_empty());
        // The loop stood still, and nothing was read before the next look.
        assert!(down.missed(|_| false).is_empty());
        assert!(down.in_doubt());
        // Now it is read, as it was typed.
        down.read(A, KeyValue::Press);
        down.read(SHIFT, KeyValue::Release);
        down.all_read();
        assert!(down.missed(|code| code == A).is_empty());
        assert!(!down.in_doubt());
    }

    #[test]
    fn a_key_pressed_again_between_two_looks_stays_down() {
        let mut down = with(&[A, B]);
        assert!(down.missed(|_| false).is_empty());
        for value in [KeyValue::Release, KeyValue::Press] {
            down.read(A, value);
        }
        // B goes on repeating: it is down, whatever the kernel said a moment ago.
        down.read(B, KeyValue::Repeat);
        down.all_read();
        // Pressed and let go of since: up for the kernel, and the release not read yet.
        assert!(down.missed(|_| false).is_empty());
        down.all_read();
        assert_eq!(down.missed(|_| false), [A, B]);
        assert!(down.is_empty());
    }
}
