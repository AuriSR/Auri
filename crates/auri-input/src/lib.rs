//! Auri's keyboard input.
//!
//! * [`gesture`] — normalized key chords and their text form (`auri+shift+tab`).
//! * [`keymap`] — the mapping from gestures to command identifiers.
//! * [`modifier`] — the Auri modifier state machine (hold, chord, double press).
//! * [`x11`] — the X11 backend: observes every key, consumes Auri's chords,
//!   passes everything else through.
//! * [`helper`] — the key helper backend, for a session without an X
//!   server of its own (Wayland): the same, through `auri-inputd`.
//! * [`capslock`] — making Caps Lock usable as the Auri modifier, and undoing it.
//! * [`layout`] and [`keysyms`] — what a key that Auri holds for itself types.
//!
//! The backend never records which keys were typed: it reports commands and
//! the fact that a key was pressed, nothing else. The one exception is text
//! typed into Auri itself: while one of its prompts holds the keys that
//! type, a character that arrived through Auri's own grab is reported. A
//! key that Auri took for a command and passes on to the application is
//! kept only until it has been typed again for it, and never reported.
//! The other exception is asked for, and only then made: while the state
//! owner says it needs them (the text typed into an editor of a web page
//! that reports none of it, never a hidden field), the character a key
//! types for the application is reported after the key.
//!
//! Both backends report by the same [`InputEvent`] contract; another
//! (a compositor's keyboard interface) would attach behind it too.

pub mod capslock;
pub mod gesture;
mod groups;
pub mod helper;
pub mod keymap;
pub mod keysyms;
pub mod layout;
pub mod modifier;
mod taps;
pub mod typing;
pub mod user;
pub mod x11;

pub use gesture::{command_key, Gesture, Mods};
pub use keymap::{KeyLayer, Keymap, Layout};

/// What the input backend reports. Called from the backend's own thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputEvent {
    /// A key was pressed that is not part of an Auri chord. `cancels` is true
    /// when it should silence speech. Which key it was is deliberately not
    /// reported — only what kind of key, so that what the application does
    /// next (the caret moves, a character disappears) can be explained.
    KeyPressed { cancels: bool, class: KeyClass, at: std::time::Instant },
    /// The key reported next (by `KeyPressed`, `Command` or `Unbound`) is
    /// one of NVDA's command keys (see [`command_key`]), which types no
    /// character: its name, said when command keys are spoken. `cancels`
    /// is the `cancels` of that next report: speech is silenced before the
    /// name, and not again after it.
    CommandKey { name: Gesture, cancels: bool },
    /// The key last reported by `KeyPressed` was released.
    KeyReleased { at: std::time::Instant },
    /// A bound chord: run this command. `repeat` counts quick repetitions,
    /// from 1; `at` is when the key arrived.
    Command { id: String, repeat: u8, at: std::time::Instant },
    /// A key that types a character was pressed while Auri held such keys for
    /// itself (browse mode, one of its own lists): the character is for Auri
    /// and did not reach the application. Never reported for a key the
    /// application received.
    Typed { character: char, at: std::time::Instant },
    /// The key just reported by `KeyPressed` types this character for the
    /// application. Reported only while such characters are asked for
    /// (`set_typed_characters` of a backend), which they are not by default.
    TypedThrough { character: char, at: std::time::Instant },
    /// Caps Lock was switched: by its own key, or, where it is the Auri
    /// modifier, by pressing it twice.
    CapsLock { on: bool },
    /// Num Lock was switched by its key.
    NumLock { on: bool },
    /// Scroll Lock was switched by its key.
    ScrollLock { on: bool },
    /// A chord with the Auri modifier that is bound to nothing.
    Unbound,
    /// An Auri modifier key went down or up. While it is down the keyboard is
    /// grabbed, which makes some applications report that their window lost
    /// focus; whoever presents focus changes needs to know.
    Modifier { held: bool, at: std::time::Instant },
    /// A key of this computer while every key goes to another one (Remote
    /// Access): by its evdev code, with whether Num Lock was on and the
    /// letter or digit it types on its first level, which the other computer
    /// names it by. It reached no application here.
    RemoteKey { code: u16, pressed: bool, num_lock: bool, first_level: Option<char>, at: std::time::Instant },
    /// The emergency chord: every grab has already been released.
    Panic,
    /// The backend stopped unexpectedly; keys are no longer captured.
    Lost(String),
}

/// The commands that still run on this computer while its keys go to
/// another one, as NVDA keeps them: giving the keyboard back, and sending
/// Control+Alt+Delete.
pub const REMOTE_LOCAL_COMMANDS: [&str; 2] = ["remote.switch-control", "remote.send-sas"];

/// What kind of key was pressed. Navigation and editing keys are named;
/// every key that types something is just `Typing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyClass {
    /// A caret movement key. `select` is true with Shift held.
    Move {
        unit: MoveUnit,
        select: bool,
    },
    /// Backspace, alone or with Control or Alt.
    Backspace,
    Delete,
    /// A key that types a character (which one is not reported).
    Typing,
    /// Enter: in a terminal, what a command writes follows it.
    Enter,
    /// The keys that paste (Control+Shift+V, Shift+Insert).
    Paste,
    /// A typing key with Control, Alt or Super held: an application shortcut.
    Shortcut,
    /// One of the shortcuts with which office programs format text, as
    /// NVDA knows them in LibreOffice (Control+B and the others).
    Format(FormatKey),
    /// Tab: focus is about to move.
    Focus,
    /// A modifier by itself.
    Modifier,
    /// A key of a group in front of the others ([`KeyLayer::front`]) that is
    /// on: the command it runs, which comes right after, tells the rest.
    InFront,
    Other,
}

/// What a formatting shortcut of an office program changes, as NVDA tells
/// them apart: a style of the text that goes on or off (Control+B, I, U,
/// D; Control+Shift+P, B), the alignment of the paragraph (Control+L, E,
/// R, J), the size of the font (Control+[ and ]), the paragraph's style
/// (Control+0 to 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FormatKey {
    Toggle,
    Align,
    Size,
    Style,
}

/// The formatting shortcut a key with Control (and maybe Shift) is, by its keysym.
fn format_key(sym: u32, shift: bool) -> Option<FormatKey> {
    let letter = match sym {
        0x41..=0x5a => Some((sym as u8 + 32) as char),
        0x61..=0x7a => Some(sym as u8 as char),
        _ => None,
    };
    match (letter, sym, shift) {
        (Some('b' | 'i' | 'u' | 'd'), _, false) | (Some('p' | 'b'), _, true) => Some(FormatKey::Toggle),
        (Some('l' | 'e' | 'r' | 'j'), _, false) => Some(FormatKey::Align),
        (_, 0x5b | 0x5d, false) => Some(FormatKey::Size),
        (_, 0x30..=0x35, false) => Some(FormatKey::Style),
        _ => None,
    }
}

/// How far a caret movement key moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveUnit {
    Character,
    Word,
    Line,
    Paragraph,
    /// Home and End.
    LineEdge,
    Page,
    /// Control+Home and Control+End.
    DocumentEdge,
}

/// The keypad's navigation keys as the keys they act as. With Num Lock on
/// they type digits instead, which is all that is said about them.
pub fn keypad_equivalent(sym: u32, num_lock: bool) -> u32 {
    use gesture::keysym as k;
    if !(0xff95..=0xff9f).contains(&sym) {
        return sym;
    }
    if num_lock {
        return 0xffb0; // a keypad digit: a typing key
    }
    match sym {
        0xff95 => k::HOME,
        0xff96 => k::LEFT,
        0xff97 => k::UP,
        0xff98 => k::RIGHT,
        0xff99 => k::DOWN,
        0xff9a => k::PAGE_UP,
        0xff9b => k::PAGE_DOWN,
        0xff9c => k::END,
        0xff9f => k::DELETE,
        other => other,
    }
}

/// Classify a key by its keysym and the modifiers held. Pure.
pub fn classify_key(sym: u32, control: bool, alt_or_super: bool, shift: bool) -> KeyClass {
    use gesture::keysym as k;
    let moved = |plain: MoveUnit, with_control: MoveUnit| KeyClass::Move { unit: if control { with_control } else { plain }, select: shift };
    // With Alt it takes a word away, in terminals above all.
    if sym == k::BACKSPACE {
        return KeyClass::Backspace;
    }
    // Pasting is told from other shortcuts: what it inserts was not typed.
    if !alt_or_super && shift && ((control && matches!(sym, 0x56 | 0x76)) || (!control && matches!(sym, k::INSERT | k::KP_INSERT))) {
        return KeyClass::Paste;
    }
    if alt_or_super && !matches!(sym, k::LEFT | k::RIGHT | k::UP | k::DOWN) {
        return if k::is_modifier(sym) { KeyClass::Modifier } else { KeyClass::Shortcut };
    }
    match sym {
        _ if k::is_modifier(sym) => KeyClass::Modifier,
        _ if alt_or_super => KeyClass::Other,
        k::LEFT | k::RIGHT => moved(MoveUnit::Character, MoveUnit::Word),
        k::UP | k::DOWN => moved(MoveUnit::Line, MoveUnit::Paragraph),
        k::HOME | k::END => moved(MoveUnit::LineEdge, MoveUnit::DocumentEdge),
        k::PAGE_UP | k::PAGE_DOWN => moved(MoveUnit::Page, MoveUnit::Page),
        k::DELETE => KeyClass::Delete,
        k::TAB | k::ISO_LEFT_TAB => KeyClass::Focus,
        k::RETURN | k::KP_ENTER if !control => KeyClass::Enter,
        k::RETURN | k::KP_ENTER => KeyClass::Shortcut,
        0x20..=0x7e | 0xa0..=0xfcff | 0x0100_0000..=0x0110_ffff | 0xffaa..=0xffb9 => {
            if control {
                format_key(sym, shift).map_or(KeyClass::Shortcut, KeyClass::Format)
            } else {
                KeyClass::Typing
            }
        }
        _ => KeyClass::Other,
    }
}

/// Which keys act as the Auri modifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AuriKey {
    Insert,
    KeypadInsert,
    CapsLock,
}

impl AuriKey {
    pub fn parse(s: &str) -> Option<AuriKey> {
        match s.trim().to_ascii_lowercase().as_str() {
            "insert" => Some(AuriKey::Insert),
            "kp-insert" | "keypad-insert" | "numpad-insert" => Some(AuriKey::KeypadInsert),
            "capslock" | "caps-lock" => Some(AuriKey::CapsLock),
            _ => None,
        }
    }

    pub(crate) fn keysym(self) -> u32 {
        match self {
            AuriKey::Insert => gesture::keysym::INSERT,
            AuriKey::KeypadInsert => gesture::keysym::KP_INSERT,
            AuriKey::CapsLock => gesture::keysym::CAPS_LOCK,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum InputError {
    #[error("no X11 display: {0}")]
    NoDisplay(String),
    #[error("the X server lacks a required extension: {0}")]
    MissingExtension(&'static str),
    #[error("X11 error: {0}")]
    X11(String),
    #[error("{0} is already grabbed by another program")]
    GrabRefused(String),
    #[error("Caps Lock cannot be used as the Auri modifier: {0}")]
    CapsLock(String),
    /// The key helper is not installed, not running, or does not serve Auri:
    /// which of them, and the whole of it in a sentence for the log.
    #[error("the key helper: {1}")]
    Helper(helper::NotServed, String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use gesture::keysym as k;

    #[test]
    fn the_formatting_shortcuts_of_office_programs_are_told_apart() {
        let c = classify_key;
        assert_eq!(c(0x62, true, false, false), KeyClass::Format(FormatKey::Toggle));
        assert_eq!(c(0x50, true, false, true), KeyClass::Format(FormatKey::Toggle));
        assert_eq!(c(0x65, true, false, false), KeyClass::Format(FormatKey::Align));
        assert_eq!(c(0x5d, true, false, false), KeyClass::Format(FormatKey::Size));
        assert_eq!(c(0x31, true, false, false), KeyClass::Format(FormatKey::Style));
        // Not formatting: Control+S saves, Control+Shift+V pastes, B alone types.
        assert_eq!(c(0x73, true, false, false), KeyClass::Shortcut);
        assert_eq!(c(0x56, true, false, true), KeyClass::Paste);
        assert_eq!(c(0x62, false, false, false), KeyClass::Typing);
    }

    #[test]
    fn keys_are_classified_without_identifying_typed_characters() {
        let c = classify_key;
        assert_eq!(c(k::LEFT, false, false, false), KeyClass::Move { unit: MoveUnit::Character, select: false });
        assert_eq!(c(k::RIGHT, true, false, true), KeyClass::Move { unit: MoveUnit::Word, select: true });
        assert_eq!(c(k::DOWN, false, false, false), KeyClass::Move { unit: MoveUnit::Line, select: false });
        assert_eq!(c(k::UP, true, false, false), KeyClass::Move { unit: MoveUnit::Paragraph, select: false });
        assert_eq!(c(k::HOME, false, false, true), KeyClass::Move { unit: MoveUnit::LineEdge, select: true });
        assert_eq!(c(k::END, true, false, false), KeyClass::Move { unit: MoveUnit::DocumentEdge, select: false });
        assert_eq!(c(k::PAGE_DOWN, false, false, false), KeyClass::Move { unit: MoveUnit::Page, select: false });
        // Alone, and with Control or Alt, with which it takes a word.
        for (control, alt) in [(false, false), (true, false), (false, true)] {
            assert_eq!(c(k::BACKSPACE, control, alt, false), KeyClass::Backspace);
        }
        assert_eq!(c(k::DELETE, false, false, false), KeyClass::Delete);
        assert_eq!(c(k::TAB, false, false, true), KeyClass::Focus);
        assert_eq!(c(k::SHIFT_L, false, false, true), KeyClass::Modifier);
        assert_eq!(c(k::F1, false, false, false), KeyClass::Other);
        // Every typing key looks the same.
        assert_eq!(c(k::RETURN, false, false, false), KeyClass::Enter);
        assert_eq!(c(k::KP_ENTER, false, false, true), KeyClass::Enter);
        assert_eq!(c('v' as u32, true, false, true), KeyClass::Paste);
        assert_eq!(c(k::INSERT, false, false, true), KeyClass::Paste);
        for sym in ['a' as u32, 'Z' as u32, '7' as u32, ' ' as u32, 0xe7, 0x0100_011f] {
            assert_eq!(c(sym, false, false, false), KeyClass::Typing, "{sym:#x}");
        }
        assert_eq!(c('v' as u32, true, false, false), KeyClass::Shortcut);
        // Keypad keys act as navigation keys without Num Lock and type digits with it.
        assert_eq!(c(keypad_equivalent(0xff96, false), false, false, false), KeyClass::Move { unit: MoveUnit::Character, select: false });
        assert_eq!(c(keypad_equivalent(0xff95, false), true, false, true), KeyClass::Move { unit: MoveUnit::DocumentEdge, select: true });
        assert_eq!(c(keypad_equivalent(0xff9a, false), false, false, false), KeyClass::Move { unit: MoveUnit::Page, select: false });
        assert_eq!(c(keypad_equivalent(0xff9f, false), false, false, false), KeyClass::Delete);
        assert_eq!(c(keypad_equivalent(0xff9d, false), false, false, false), KeyClass::Other, "keypad 5 moves nothing");
        for sym in 0xff95..=0xff9f {
            assert_eq!(c(keypad_equivalent(sym, true), false, false, false), KeyClass::Typing, "{sym:#x} with Num Lock");
        }
        assert_eq!(keypad_equivalent(k::LEFT, true), k::LEFT);
        assert_eq!(c('f' as u32, false, true, false), KeyClass::Shortcut);
    }
}
