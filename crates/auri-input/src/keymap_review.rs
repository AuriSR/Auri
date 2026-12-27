//! The keys of the Auri Cursor, NVDA's review cursor, and of NVDA's object
//! navigation: NVDA's keypad, with the Auri modifier in the place of
//! NVDA's. Orca's keys of flat review (whose picture of the window is the
//! screen review of the Auri Cursor) stay for what NVDA has no command for:
//! find (beside NVDA's reports of locations, with Control), the word above
//! and below (beside NVDA's object navigation, with Shift), and the laptop
//! layout.
//!
//! On a keyboard with a keypad the keypad reviews by itself while Num Lock
//! is off, and with the Auri modifier whatever is locked. On one without,
//! every command is a chord with the Auri modifier.

use super::{KeyLayer, Keymap, Layout};

/// The keypad by itself: (key, command). In force only while Num Lock is
/// off; with it on the keys type what they type.
pub const REVIEW_KEYPAD_BINDINGS: &[(&str, &str)] = &[
    ("kp7", "review.previous-line"),
    ("kp8", "review.current-line"),
    ("kp9", "review.next-line"),
    ("kp4", "review.previous-word"),
    ("kp5", "review.current-word"),
    ("kp6", "review.next-word"),
    ("kp1", "review.previous-character"),
    ("kp2", "review.current-character"),
    ("kp3", "review.next-character"),
    // NVDA's Shift with the keypad: the top and the bottom, the start and the end of the line.
    ("shift+kp7", "review.home"),
    ("shift+kp9", "review.end"),
    ("shift+kp1", "review.start-of-line"),
    ("shift+kp3", "review.end-of-line"),
    ("kpdivide", "review.left-click"),
    ("kpmultiply", "review.right-click"),
    // NVDA's Shift+Numpad Slash and Star: the left and the right mouse button locked down and let go.
    ("shift+kpdivide", "mouse.left-lock"),
    ("shift+kpmultiply", "mouse.right-lock"),
    ("kpplus", "review.say-all"),
    ("kpdelete", "review.find"),
];

/// The keypad with the Auri modifier, in the desktop layout.
pub const REVIEW_DESKTOP_BINDINGS: &[(&str, &str)] = &[
    // NVDA+Numpad 7 and 1: the next and the previous review mode.
    ("auri+kp7", "review.next-mode"),
    ("auri+kp1", "review.previous-mode"),
    // NVDA's object navigation: the containing object, the first inside,
    // the previous and the next, and through the flattened view; Enter presses it.
    ("auri+kp8", "object.parent"),
    ("auri+kp2", "object.first-child"),
    ("auri+kp4", "object.previous"),
    ("auri+kp6", "object.next"),
    ("auri+kp9", "object.previous-in-flow"),
    ("auri+kp3", "object.next-in-flow"),
    ("auri+kpenter", "object.activate"),
    ("auri+kp5", "review.current-object"),
    // Orca's word above and below, beside NVDA's keys for the previous and next object.
    ("auri+shift+kp4", "review.above"),
    ("auri+shift+kp6", "review.below"),
    // Orca's copy and append, which it gives no keys: the key of the current line, with Shift and with Control.
    ("auri+shift+kp8", "review.copy"),
    ("auri+control+kp8", "review.append"),
    // NVDA+Numpad Minus: to the focus; with Shift, the focus here.
    ("auri+kpminus", "review.to-focus"),
    ("auri+shift+kpminus", "review.focus-here"),
    // NVDA+Numpad Slash: the mouse to the review; NVDA+Numpad Star: the review to the mouse.
    ("auri+kpdivide", "review.route-pointer"),
    ("auri+kpmultiply", "review.to-pointer"),
    // NVDA+Numpad Delete: where the caret is; with Shift, where the review cursor is.
    ("auri+kpdelete", "read.location"),
    ("auri+shift+kpdelete", "review.location"),
    ("auri+control+kpdelete", "review.find-next"),
    ("auri+control+shift+kpdelete", "review.find-previous"),
];

/// The Auri Cursor in the laptop layout: Orca's keys of flat review, and
/// NVDA's laptop keys for what Orca has none. Orca's key for the next word,
/// the modifier with L, reads the current line in Auri and stays that:
/// `review.next-word` has no key in this layout.
pub const REVIEW_LAPTOP_BINDINGS: &[(&str, &str)] = &[
    ("auri+u", "review.previous-line"),
    ("auri+i", "review.current-line"),
    ("auri+o", "review.next-line"),
    ("auri+j", "review.previous-word"),
    ("auri+k", "review.current-word"),
    ("auri+m", "review.previous-character"),
    ("auri+comma", "review.current-character"),
    ("auri+period", "review.next-character"),
    ("auri+control+u", "review.home"),
    ("auri+control+o", "review.end"),
    ("auri+control+m", "review.end-of-line"),
    ("auri+home", "review.start-of-line"),
    ("auri+pageup", "review.next-mode"),
    ("auri+pagedown", "review.previous-mode"),
    ("auri+backspace", "review.to-focus"),
    ("auri+shift+backspace", "review.focus-here"),
    ("auri+shift+n", "review.to-pointer"),
    ("auri+control+j", "review.above"),
    ("auri+control+l", "review.below"),
    // As in the desktop layout: the key of the current line, with Shift and with Control.
    ("auri+shift+i", "review.copy"),
    ("auri+control+i", "review.append"),
    // NVDA's laptop keys of object navigation.
    ("auri+shift+o", "review.current-object"),
    ("auri+shift+up", "object.parent"),
    ("auri+shift+down", "object.first-child"),
    ("auri+shift+left", "object.previous"),
    ("auri+shift+right", "object.next"),
    ("auri+shift+[", "object.previous-in-flow"),
    ("auri+shift+]", "object.next-in-flow"),
    ("auri+enter", "object.activate"),
    ("auri+7", "review.left-click"),
    ("auri+8", "review.right-click"),
    ("auri+9", "review.route-pointer"),
    ("auri+semicolon", "review.say-all"),
    ("auri+[", "review.find"),
    ("auri+]", "review.find-next"),
    ("auri+control+]", "review.find-previous"),
    // NVDA+Shift+Delete. Its NVDA+Delete, where the caret is, is the report of DSR's cursor here.
    ("auri+shift+delete", "review.location"),
];

/// The laptop gestures of Orca's table that Auri had given to another
/// command before: (gesture, the review command left without a key, the
/// command that keeps the gesture).
pub const REVIEW_LAPTOP_UNBOUND: &[(&str, &str, &str)] = &[("auri+l", "review.next-word", "read.line")];

/// The chords of the Auri Cursor and of object navigation in a layout.
pub(super) fn chords(layout: Layout) -> &'static [(&'static str, &'static str)] {
    match layout {
        Layout::Desktop => REVIEW_DESKTOP_BINDINGS,
        Layout::Laptop => REVIEW_LAPTOP_BINDINGS,
    }
}

/// The group of keys that reviews on the keypad by itself: there in the
/// desktop layout, empty in the laptop layout, where the keypad (if there is
/// one after all) stays the application's.
pub(super) fn keypad_layer(layout: Layout) -> KeyLayer {
    let keymap = match layout {
        Layout::Desktop => Keymap::of(&[REVIEW_KEYPAD_BINDINGS, super::cursors::CURSOR_KEYPAD_BINDINGS].concat()),
        Layout::Laptop => Keymap::empty(),
    };
    KeyLayer { keymap, characters: false, exclusive: false, num_lock_off: true }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::{COMMON_BINDINGS, DESKTOP_BINDINGS, LAPTOP_BINDINGS, RESERVED};
    use crate::Gesture;

    fn g(text: &str) -> Gesture {
        Gesture::parse(text).unwrap_or_else(|| panic!("{text} must parse"))
    }

    #[test]
    fn the_keypad_reviews_as_in_nvda_s_desktop_layout() {
        let layers = Keymap::layers();
        let keypad = &layers[5];
        assert!(keypad.num_lock_off && !keypad.exclusive && !keypad.characters);
        for (key, command) in [
            ("kp7", "previous-line"),
            ("kp5", "current-word"),
            ("kp3", "next-character"),
            ("shift+kp7", "home"),
            ("shift+kp1", "start-of-line"),
            ("shift+kp3", "end-of-line"),
            ("kpplus", "say-all"),
            ("kpdelete", "find"),
        ] {
            assert_eq!(keypad.keymap.command(&g(key)), Some(format!("review.{command}").as_str()), "{key}");
        }
        // The key that may be the Auri modifier (keypad 0), the keypad's Enter and its Minus are left alone.
        assert_eq!(keypad.keymap.command(&g("kp0")), None);
        assert_eq!(keypad.keymap.command(&g("kpenter")), None);
        assert_eq!(keypad.keymap.command(&g("kpminus")), None);
        let desktop = Keymap::for_layout(Layout::Desktop);
        assert_eq!(desktop.command(&g("auri+kp7")), Some("review.next-mode"));
        assert_eq!(desktop.command(&g("auri+kp1")), Some("review.previous-mode"));
        assert_eq!(desktop.command(&g("auri+kpminus")), Some("review.to-focus"));
        // NVDA's object navigation; Orca's word above and below beside it, with Shift.
        assert_eq!(desktop.command(&g("auri+kp5")), Some("review.current-object"));
        assert_eq!(desktop.command(&g("auri+kp8")), Some("object.parent"));
        assert_eq!(desktop.command(&g("auri+kp4")), Some("object.previous"));
        assert_eq!(desktop.command(&g("auri+shift+kp4")), Some("review.above"));
        assert_eq!((desktop.command(&g("auri+shift+kp8")), desktop.command(&g("auri+control+kp8"))), (Some("review.copy"), Some("review.append")));
        assert_eq!(desktop.command(&g("auri+kpenter")), Some("object.activate"));
        assert_eq!(desktop.command(&g("auri+control+shift+kpdelete")), Some("review.find-previous"));
        assert_eq!(desktop.command(&g("auri+shift+kpdelete")), Some("review.location"));
        assert_eq!(desktop.command(&g("auri+i")), None, "the laptop keys are the laptop layout's");
        // NVDA's own keys there: progress bar output, the focus moving the navigator object.
        assert_eq!(desktop.command(&g("auri+u")), Some("speech.progress-bars"));
        assert_eq!(desktop.command(&g("auri+7")), Some("review.follow-focus"));
        let laptop = Keymap::for_layout(Layout::Laptop);
        assert_eq!((laptop.command(&g("auri+u")), laptop.command(&g("auri+7"))), (Some("review.previous-line"), Some("review.left-click")));
    }

    #[test]
    fn the_laptop_layout_has_no_keypad_group_and_keeps_what_was_bound_before() {
        assert_eq!(Keymap::layers_for(Layout::Laptop)[5].keymap.bindings().count(), 0);
        let laptop = Keymap::for_layout(Layout::Laptop);
        assert_eq!(laptop.command(&g("auri+i")), Some("review.current-line"));
        assert_eq!(laptop.command(&g("auri+control+]")), Some("review.find-previous"));
        assert_eq!(laptop.command(&g("auri+kp7")), None);
        // NVDA's laptop keys for what Orca has none, and its object navigation.
        for (key, command) in [
            ("auri+pageup", "review.next-mode"),
            ("auri+pagedown", "review.previous-mode"),
            ("auri+home", "review.start-of-line"),
            ("auri+backspace", "review.to-focus"),
            ("auri+shift+backspace", "review.focus-here"),
            ("auri+shift+n", "review.to-pointer"),
            ("auri+shift+i", "review.copy"),
            ("auri+control+i", "review.append"),
            ("auri+shift+o", "review.current-object"),
            ("auri+shift+up", "object.parent"),
            ("auri+shift+down", "object.first-child"),
            ("auri+shift+left", "object.previous"),
            ("auri+shift+right", "object.next"),
            ("auri+shift+[", "object.previous-in-flow"),
            ("auri+shift+]", "object.next-in-flow"),
            ("auri+enter", "object.activate"),
            // The selection is NVDA's laptop key, as Auri+Shift+Up is the containing object.
            ("auri+shift+s", "read.selection"),
        ] {
            assert_eq!(laptop.command(&g(key)), Some(command), "{key}");
        }
        for (gesture, review, kept) in REVIEW_LAPTOP_UNBOUND {
            assert_eq!(laptop.command(&g(gesture)), Some(*kept), "{gesture} stays what it was");
            assert!(laptop.bindings().all(|(_, c)| c != *review), "{review} has no key in the laptop layout");
        }
    }

    #[test]
    fn no_review_gesture_takes_a_key_that_was_bound_or_is_reserved() {
        for (layout, own) in [(Layout::Desktop, DESKTOP_BINDINGS), (Layout::Laptop, LAPTOP_BINDINGS)] {
            let before: Vec<Gesture> = COMMON_BINDINGS.iter().chain(own).map(|(key, _)| g(key)).collect();
            let reserved: Vec<Gesture> = RESERVED.iter().filter(|(_, _, l)| l.is_none_or(|l| l == layout)).map(|(key, _, _)| g(key)).collect();
            for (key, command) in chords(layout) {
                assert!(!before.contains(&g(key)), "{key} ({command}) was bound before");
                assert!(!reserved.contains(&g(key)), "{key} ({command}) is reserved");
            }
            // One gesture a command, counting the keypad by itself.
            let mut seen = std::collections::HashSet::new();
            let keypad = Keymap::layers_for(layout);
            for command in chords(layout).iter().map(|(_, c)| c.to_string()).chain(keypad[5].keymap.bindings().map(|(_, c)| c.to_string())) {
                assert!(seen.insert(command.clone()), "{command} has two gestures in {layout:?}");
            }
        }
    }
}
