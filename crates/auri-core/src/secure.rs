//! NVDA's secure mode, which it is in on a secure screen (the sign-in
//! screen): what could show or change more than that screen is not done, and
//! is said to be unavailable (NVDA's `blockAction`, `SECURE_MODE`). Nothing is
//! saved there either, which the settings do without the state owner.

use super::*;

impl<P: Provider> Core<P> {
    /// Run in secure mode, as on the login screen.
    pub fn with_secure_mode(mut self) -> Self {
        self.secure = true;
        self
    }

    /// Whether a command is not run in secure mode; it is said to be unavailable.
    pub(super) fn refused_in_secure_mode(&mut self, id: &str, at: Instant) -> bool {
        if !self.secure || !unavailable_in_secure_mode(id) {
            return false;
        }
        self.say_result(&self.msg(Message::SecureContext), Some(at));
        true
    }
}

/// The commands NVDA blocks in secure mode: the speech viewer, the speech
/// dictionaries, the symbols, the input gestures and connecting Remote Access.
/// And the configuration profiles, none of which can be kept there, and
/// the add-ons, which are not run there (NVDA's add-on store is blocked too).
/// Auri Agent is not for there either, nor a window with the text of another, nor the system tray and the open windows.
/// Nor is Auri restarted: it ends with the greeter that started it, and a new one would not.
fn unavailable_in_secure_mode(id: &str) -> bool {
    matches!(id, "tools.speech-viewer" | "symbols.open" | "shortcuts.open" | "profiles.open" | "addons.open" | "remote.connect" | "remote.toggle-connection" | "read.window-text" | "auri.restart" | "auri.restart-debug" | "tray.open")
        || (id.starts_with("dictionary.") && id.ends_with(".open"))
        // Auri's own: no model is asked for whoever stands at a login screen.
        || id.starts_with("agent.")
        // No add-on of NVDA runs there, so neither what was said before nor the clipboard can be had.
        || id.starts_with("said.")
}

#[cfg(test)]
mod tests {
    use super::unavailable_in_secure_mode;

    #[test]
    fn what_nvda_blocks_in_secure_mode_is_unavailable_and_reading_is_not() {
        for id in ["tools.speech-viewer", "dictionary.voice.open", "dictionary.application.open", "symbols.open", "shortcuts.open", "remote.connect", "profiles.open", "addons.open", "read.window-text", "auri.restart", "auri.restart-debug", "tray.open", "agent.chat", "agent.stop", "said.copy", "said.list"]
        {
            assert!(unavailable_in_secure_mode(id), "{id}");
        }
        for id in ["read.line", "settings.open", "menu.open", "auri.quit", "ocr.recognize", "remote.disconnect", "help.input"] {
            assert!(!unavailable_in_secure_mode(id), "{id}");
        }
    }
}
