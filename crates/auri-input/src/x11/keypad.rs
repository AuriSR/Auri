//! The keypad's navigation keys in a group that stands alone.
//!
//! While one of Auri's prompts is open, a key that moves or edits must not
//! act on the application behind it. The keys of the keypad do that while
//! Num Lock is off, under names of their own, so the bindings of the prompt
//! do not name them. Here they are taken with the rest: one does what the
//! key it stands for does in the prompt, and the others do nothing.

use super::layers::{active, modifiers};
use super::tables::Keyboard;
// Which keys these are, and what each stands for, is the same for every backend.
pub(super) use crate::groups::{navigates, stands_for};
use crate::KeyLayer;

/// Every (keycode, modifiers) of the keypad to take for the groups of `mask`
/// that stand alone: each navigation key by itself, and with the modifiers
/// of every gesture the group binds to the key it stands for. Whatever is
/// locked: with Num Lock on the key types, which is read when it arrives.
/// A key named by one of `reserved` is the Auri modifier and is left to it.
pub(super) fn wanted(groups: &[KeyLayer], mask: u32, keyboard: &Keyboard, reserved: &[u32]) -> Vec<(u8, u16)> {
    let mut out: Vec<(u8, u16)> = Vec::new();
    for group in active(groups, mask).filter(|g| g.exclusive) {
        for (i, name) in keyboard.names.iter().enumerate().filter(|(_, s)| navigates(**s) && !reserved.contains(s)) {
            let mut held: Vec<u16> = vec![0];
            held.extend(group.keymap.bindings().filter(|(g, _)| g.key == stands_for(*name)).map(|(g, _)| modifiers(g, keyboard)));
            for (base, lock) in held.iter().flat_map(|b| keyboard.locks.iter().map(move |l| (b, l))) {
                let grab = (keyboard.min + i as u8, base | lock);
                if !out.contains(&grab) {
                    out.push(grab);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gesture::keysym;
    use crate::layout::{self, Layout};
    use crate::{Gesture, Keymap};

    #[test]
    fn a_group_that_stands_alone_takes_the_navigation_keys_of_the_keypad() {
        let (num, alt) = (1u16 << 4, 1u16 << 3);
        // Keycode 8 is keypad 2 (Down), 9 keypad 4 (Left), 10 keypad 0 (Insert), 11 the keypad's Enter, 12 Down.
        let names = vec![0xff99, 0xff96, keysym::KP_INSERT, keysym::KP_ENTER, keysym::DOWN];
        let keyboard = Keyboard {
            min: 8,
            names,
            locks: vec![0, layout::LOCK, num, layout::LOCK | num],
            num_lock: num,
            alt,
            shortcut: layout::CONTROL | alt | 1 << 6,
            layout: Layout::from_core(8, 1, &[], 1 << 7, num).into(),
        };
        let group = |keys: &[&str], exclusive: bool| {
            let mut keymap = Keymap::empty();
            for key in keys {
                keymap.bind(Gesture::parse(key).unwrap(), "modal.any");
            }
            KeyLayer { keymap, characters: true, exclusive, ..KeyLayer::default() }
        };
        let groups = [group(&["down"], false), group(&["down", "shift+enter", "control+alt+down"], true)];
        let of = |mask: u32, reserved: &[u32], code: u8| -> Vec<u16> {
            let mut m: Vec<u16> = wanted(&groups, mask, &keyboard, reserved).into_iter().filter(|g| g.0 == code).map(|g| g.1).collect();
            m.sort_unstable();
            m
        };
        let all = |bases: &[u16]| -> Vec<u16> {
            let mut m: Vec<u16> = bases.iter().flat_map(|b| keyboard.locks.iter().map(move |l| b | l)).collect();
            m.sort_unstable();
            m
        };
        // Only for a group that stands alone: elsewhere the keypad is the application's.
        assert_eq!(wanted(&groups, 1, &keyboard, &[]), Vec::new());
        // By itself, and with what the key it stands for is bound with.
        assert_eq!(of(2, &[], 8), all(&[0, layout::CONTROL | alt]));
        assert_eq!(of(2, &[], 9), all(&[0]), "a key that is bound to nothing is taken all the same");
        assert_eq!(of(2, &[], 10), all(&[0]));
        assert_eq!(of(2, &[], 11), all(&[0, layout::SHIFT]));
        assert_eq!(of(2, &[], 12), Vec::<u16>::new(), "the arrow itself is taken for its binding, not here");
        // The Auri modifier stays the Auri modifier.
        assert_eq!(of(2, &[keysym::KP_INSERT], 10), Vec::<u16>::new());
        assert_eq!(of(2, &[keysym::KP_INSERT], 8), all(&[0, layout::CONTROL | alt]));
        assert_eq!(
            [0xff95, 0xff97, 0xff98, 0xff9a, 0xff9b, 0xff9c, 0xff9f, 0xff9d].map(stands_for),
            [keysym::HOME, keysym::UP, keysym::RIGHT, keysym::PAGE_UP, keysym::PAGE_DOWN, keysym::END, keysym::DELETE, keysym::KP_BEGIN]
        );
        assert!(!navigates(keysym::DOWN) && !navigates(keysym::KP_5) && !navigates(keysym::RETURN));
    }
}
