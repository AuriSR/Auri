//! The keys of the Touch Cursor, as DSR gives them (its Touch Cursor is
//! JAWS's): a group of plain keys that stands alone while it is on. The
//! Auri Cursor keeps the keypad (the owner's choice): Keypad Plus returns
//! to the PC cursor only while the Touch Cursor is on, and it is turned on
//! with Shift. Keypad Slash and Star click, also the owner's choice: DSR's
//! Touch Cursor has them for its text review and for advanced navigation,
//! which is Auri+A here.

use super::{KeyLayer, Keymap, Layout};

/// The Touch Cursor, while it is on.
pub const TOUCH_BINDINGS: &[(&str, &str)] = &[
    ("right", "touch.next"),
    ("tab", "touch.next"),
    ("left", "touch.previous"),
    ("shift+tab", "touch.previous"),
    ("down", "touch.next-of-kind"),
    ("up", "touch.previous-of-kind"),
    ("pagedown", "touch.next-kind"),
    ("pageup", "touch.previous-kind"),
    ("control+home", "touch.first"),
    ("control+end", "touch.last"),
    ("enter", "touch.activate"),
    ("kpenter", "touch.activate"),
    ("space", "touch.activate"),
    ("kp5", "touch.current"),
    ("applications", "touch.context-menu"),
    ("shift+f10", "touch.context-menu"),
    ("kpdivide", "touch.left-click"),
    ("kpmultiply", "touch.right-click"),
    ("kpplus", "cursor.pc"),
    ("shift+kpplus", "touch.start"),
];

/// A recognition result, while it is read: the keys of NVDA's document of
/// it, and Escape to leave it. A group that stands alone, as the Touch
/// Cursor's: nothing else of Auri's plain keys is on beside it.
pub const RESULT_BINDINGS: &[(&str, &str)] = &[
    ("down", "result.next-line"),
    ("up", "result.previous-line"),
    ("right", "result.next-character"),
    ("left", "result.previous-character"),
    ("control+right", "result.next-word"),
    ("control+left", "result.previous-word"),
    ("home", "result.line-start"),
    ("end", "result.line-end"),
    ("control+home", "result.first-line"),
    ("control+end", "result.last-line"),
    ("enter", "result.activate"),
    ("kpenter", "result.activate"),
    ("space", "result.activate"),
    ("escape", "result.exit"),
];

/// The key that turns the Touch Cursor on in the desktop layout, with the
/// keypad, as a plain key: in the keypad's group, which is in force while
/// Num Lock is off (DSR's keypad keys are commands only then too).
pub const CURSOR_KEYPAD_BINDINGS: &[(&str, &str)] = &[("shift+kpplus", "touch.start")];

/// The chords of the cursors in the desktop layout.
pub const CURSOR_DESKTOP_BINDINGS: &[(&str, &str)] = &[
    // DSR's Insert+Keypad Plus: the Touch Cursor to the focus.
    ("auri+kpplus", "cursor.route-in"),
    // DSR's Insert+A: advanced navigation of the Touch Cursor.
    ("auri+a", "touch.advanced"),
];

/// The chords of the cursors in the laptop layout. DSR's Caps Lock keys
/// where the Auri Cursor leaves them free; Shift with them where it does not.
pub const CURSOR_LAPTOP_BINDINGS: &[(&str, &str)] = &[
    ("auri+shift+semicolon", "touch.start"),
    ("auri+'", "cursor.route-in"),
    ("auri+shift+9", "touch.advanced"),
];

/// The chords of the cursors in both layouts.
pub const CURSOR_COMMON_BINDINGS: &[(&str, &str)] = &[("auri+delete", "cursor.report")];

/// The chords of the cursors in a layout.
pub(super) fn chords(layout: Layout) -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    let own = match layout {
        Layout::Desktop => CURSOR_DESKTOP_BINDINGS,
        Layout::Laptop => CURSOR_LAPTOP_BINDINGS,
    };
    CURSOR_COMMON_BINDINGS.iter().chain(own)
}

/// The group of the Touch Cursor: it stands alone while it is on; what it
/// does not take goes to the application.
pub(super) fn layer(bindings: &[(&str, &str)]) -> KeyLayer {
    KeyLayer { keymap: Keymap::of(bindings), characters: false, exclusive: true, num_lock_off: false }
}
