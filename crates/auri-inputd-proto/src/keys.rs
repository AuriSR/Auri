//! The keys the protocol names: by the codes the kernel gives them
//! (`linux/input-event-codes.h`), which are what a keyboard sends whatever
//! its layout. A key's code plus [`XKB_OFFSET`] is its keycode in a
//! keyboard description.

/// What is added to a key's code for its keycode in a keyboard description.
pub const XKB_OFFSET: u16 = 8;

/// Escape.
pub const ESC: u16 = 1;
/// Backspace.
pub const BACKSPACE: u16 = 14;
/// Tab.
pub const TAB: u16 = 15;
/// Enter.
pub const ENTER: u16 = 28;
/// The left Control.
pub const LEFT_CTRL: u16 = 29;
/// The left Shift.
pub const LEFT_SHIFT: u16 = 42;
/// The right Shift.
pub const RIGHT_SHIFT: u16 = 54;
/// The left Alt.
pub const LEFT_ALT: u16 = 56;
/// Caps Lock.
pub const CAPS_LOCK: u16 = 58;
/// Num Lock.
pub const NUM_LOCK: u16 = 69;
/// Scroll Lock.
pub const SCROLL_LOCK: u16 = 70;
/// 0 and Insert on the keypad.
pub const KP_0: u16 = 82;
/// The right Control.
pub const RIGHT_CTRL: u16 = 97;
/// Print Screen, which with Alt is the kernel's own command key.
pub const SYSRQ: u16 = 99;
/// The right Alt (AltGr on most layouts).
pub const RIGHT_ALT: u16 = 100;
/// Insert.
pub const INSERT: u16 = 110;
/// The power key.
pub const POWER: u16 = 116;
/// The left Super.
pub const LEFT_META: u16 = 125;
/// The right Super.
pub const RIGHT_META: u16 = 126;
/// The sleep key.
pub const SLEEP: u16 = 142;
/// The wake key.
pub const WAKEUP: u16 = 143;
/// The suspend key.
pub const SUSPEND: u16 = 205;

/// The first code that is a button (of a mouse, a joystick), not a key.
pub const FIRST_BUTTON: u16 = 0x100;
/// The last code that is a button.
pub const LAST_BUTTON: u16 = 0x15f;
/// The buttons of a game pad that lie among the keys: its direction pad,
/// and the extra buttons after it.
pub const PAD_BUTTONS: [std::ops::RangeInclusive<u16>; 2] = [0x220..=0x223, 0x2c0..=0x2e7];
/// The highest code there is.
pub const MAX: u16 = 0x2ff;

/// The emergency chord: held down together on the keyboards the helper
/// holds, they make it let go of everything. Auri's own chord in an X11
/// session, both Shift keys and Escape.
pub const EMERGENCY: [u16; 3] = [LEFT_SHIFT, RIGHT_SHIFT, ESC];

/// The keys that change what other keys mean. Their releases keep their
/// place among the presses (see the conversation, point 4).
pub const MODIFIERS: [u16; 9] = [LEFT_SHIFT, RIGHT_SHIFT, LEFT_CTRL, RIGHT_CTRL, LEFT_ALT, RIGHT_ALT, LEFT_META, RIGHT_META, CAPS_LOCK];

/// Whether `code` is one of the [`MODIFIERS`].
pub fn is_modifier(code: u16) -> bool {
    MODIFIERS.contains(&code)
}

/// Whether `code` is an Alt.
pub fn is_alt(code: u16) -> bool {
    matches!(code, LEFT_ALT | RIGHT_ALT)
}

/// Whether the virtual keyboard has the key: every code that is a key and
/// no button. A button of a game pad least of all: the device manager
/// takes a device that has one for a joystick, and gives the user of the
/// session access to joysticks, which would let every program of that user
/// read what is typed on the virtual keyboard.
pub fn is_virtual_key(code: u16) -> bool {
    (1..=MAX).contains(&code) && !(FIRST_BUTTON..=LAST_BUTTON).contains(&code) && !PAD_BUTTONS.iter().any(|pad| pad.contains(&code))
}

/// Whether the helper types the key when the client asks it to
/// ([`ClientMessage::Emit`](crate::ClientMessage::Emit)): the keys of a
/// keyboard, and never one that the login manager or the kernel takes as a
/// command for the machine (power, sleep, suspend, wake; Print Screen, which
/// with Alt is the kernel's command key).
pub fn may_be_typed(code: u16) -> bool {
    (1..=248).contains(&code) && !matches!(code, SYSRQ | POWER | SLEEP | WAKEUP | SUSPEND)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_of_a_keyboard_are_typed_and_the_machine_s_own_never() {
        for code in [ESC, TAB, ENTER, 30, INSERT, 103, 108, LEFT_SHIFT, RIGHT_ALT, 59, 88] {
            assert!(may_be_typed(code), "{code}");
        }
        for code in [0, SYSRQ, POWER, SLEEP, WAKEUP, SUSPEND, 0x110, 0x164, 0x198, MAX] {
            assert!(!may_be_typed(code), "{code}");
        }
    }

    #[test]
    fn a_button_is_no_key_of_the_virtual_keyboard() {
        assert!(is_virtual_key(ESC) && is_virtual_key(248) && is_virtual_key(0x160) && is_virtual_key(MAX));
        assert!(!is_virtual_key(0) && !is_virtual_key(0x110) && !is_virtual_key(0x15f) && !is_virtual_key(0x300));
        // Nor a button of a game pad: a device with one is a joystick to the device manager.
        assert!(!is_virtual_key(0x220) && !is_virtual_key(0x223) && !is_virtual_key(0x2c0) && !is_virtual_key(0x2e7));
        assert!(is_virtual_key(0x21f) && is_virtual_key(0x224) && is_virtual_key(0x2bf) && is_virtual_key(0x2e8));
        assert!(EMERGENCY.iter().all(|k| is_virtual_key(*k)));
        assert!(is_modifier(CAPS_LOCK) && is_modifier(RIGHT_META) && !is_modifier(INSERT) && is_alt(RIGHT_ALT) && !is_alt(LEFT_CTRL));
    }
}
