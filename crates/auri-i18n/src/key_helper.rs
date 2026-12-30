//! What Auri says of its key helper, which gives it the keys in a Wayland
//! session: why there are none, which keyboards it does not have, and how
//! the user gets the keyboard back.

use crate::catalog::get;
use crate::{say, Language};

/// Something Auri says of its key helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyHelperMessage<'a> {
    /// No commands: it is not installed, or not running.
    Absent,
    /// No commands: it does not serve this session.
    Refused,
    /// No commands: it serves another program.
    Busy,
    /// No commands: it and Auri are of different versions.
    Version,
    /// No commands: something failed in it, or on the way to it.
    Failed,
    /// The user took the keyboard back with the emergency keys.
    Released,
    /// How to take it back: said once, when keys are taken for the first time.
    WayOut,
    /// The system does not know the layout of the desktop.
    UnknownLayout { layout: &'a str },
    /// The same, of a layout without a name.
    UnknownLayoutInUse,
    /// The helper leaves this keyboard to the desktop.
    LeftAlone { keyboard: &'a str },
    /// Another program holds this keyboard.
    HeldByAnother { keyboard: &'a str },
    /// There is no keyboard but this, which another program makes.
    MadeByAnother { keyboard: &'a str },
    /// One of these three, of a keyboard without a name.
    WithoutCommands,
}

/// The words for `message` in `language`.
pub fn key_helper_text(language: Language, message: KeyHelperMessage<'_>) -> String {
    use KeyHelperMessage::*;
    let fixed = |text| get(language, text).to_string();
    match message {
        Absent => fixed("Auri keyboard commands are not available: the key helper, auri-inputd, is not installed or not running"),
        Refused => fixed(
            "Auri keyboard commands are not available: the key helper, auri-inputd, refused this session. It is not the one in front, or the policy of this computer does not allow it",
        ),
        Busy => fixed("Auri keyboard commands are not available: the key helper, auri-inputd, is serving another program"),
        Version => fixed("Auri keyboard commands are not available: the key helper, auri-inputd, and Auri are of different versions. Update the key helper"),
        Failed => fixed("Auri keyboard commands are not available: something failed in the key helper, auri-inputd"),
        Released => fixed("Keyboard released. Auri commands are off. To switch them on again, press Alt+F2, type auri and press Enter"),
        WayOut => fixed("To take the keyboard back from Auri at any time, press both Shift keys and Escape together"),
        UnknownLayout { layout } => {
            say!(language, "The keyboard layout {layout} is not known to this system. Auri reads the keys by the default layout", layout)
        }
        UnknownLayoutInUse => fixed("The keyboard layout in use is not known to this system. Auri reads the keys by the default layout"),
        LeftAlone { keyboard } => {
            say!(language, "Auri commands do not work on this keyboard, because it is a pointing device too: {keyboard}", keyboard)
        }
        HeldByAnother { keyboard } => {
            say!(language, "Auri commands do not work on this keyboard, because another program holds it: {keyboard}", keyboard)
        }
        MadeByAnother { keyboard } => {
            say!(language, "Auri commands do not work on this keyboard, because another program makes it: {keyboard}", keyboard)
        }
        WithoutCommands => fixed("Auri commands do not work on one of the keyboards"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn what_the_user_has_to_do_is_named_in_both_languages() {
        let both = |message| [key_helper_text(English, message), key_helper_text(Turkish, message)];
        for text in both(KeyHelperMessage::Released) {
            assert!(text.contains("Alt+F2") && text.contains("auri") && text.contains("Enter"), "{text}");
        }
        for (text, shift) in both(KeyHelperMessage::WayOut).iter().zip(["Shift", "şift"]) {
            assert!(text.contains(shift) && text.contains("Escape"), "{text}");
        }
        for text in both(KeyHelperMessage::HeldByAnother { keyboard: "Macro {pad}" }) {
            assert!(text.ends_with(": Macro {pad}"), "{text}");
        }
        let [english, turkish] = both(KeyHelperMessage::Absent);
        assert_ne!(english, turkish);
    }
}
