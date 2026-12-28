//! What Auri says of the Screen Curtain, as NVDA says it: what its
//! commands say, the warning before the screen is made black, and the
//! settings of its Privacy and Security category. Turkish from NVDA's catalog.

use crate::catalog::get;
use crate::settings::Words;
use crate::Language;

/// Something Auri says of the Screen Curtain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurtainMessage {
    /// The screen cannot be made black in this session.
    NotAvailable,
    /// The screen shows again.
    Disabled,
    /// The screen is black until it is turned off.
    Enabled,
    /// The screen is black until Auri ends.
    Temporary,
    /// The screen could not be made black.
    CouldNotEnable,
    /// The screen was to be black from the start, and is not.
    StartupProblem,
    /// The title of the warning before the screen is made black.
    WarningTitle,
    /// The warning itself.
    Warning,
    /// The warning's check box that keeps it asked.
    AlwaysWarn,
}

/// The words for `message` in `language`.
pub fn curtain_text(language: Language, message: CurtainMessage) -> &'static str {
    use CurtainMessage::*;
    let fixed = |text| get(language, text);
    match message {
        NotAvailable => fixed("Screen curtain not available"),
        Disabled => fixed("Screen curtain disabled"),
        Enabled => fixed("Screen curtain enabled"),
        Temporary => fixed("Temporary Screen curtain, enabled until next restart"),
        CouldNotEnable => fixed("Could not enable screen curtain"),
        StartupProblem => fixed("There was a problem enabling Screen Curtain. The contents of your screen are still visible. You may attempt to enable Screen Curtain manually."),
        WarningTitle => fixed("Warning"),
        Warning => fixed("Enabling Screen Curtain will make the screen of your computer completely black. Ensure you will be able to navigate without any use of your screen before continuing. \n\nDo you wish to continue?"),
        AlwaysWarn => fixed("Always _show a warning when enabling Screen Curtain"),
    }
}

const fn words(key: &'static str, label: &'static str) -> Words {
    Words { key, category: "vision", label }
}

/// The settings of the Screen Curtain: NVDA's labels and its Turkish catalog.
/// Black as the settings are kept, not at once as NVDA's check box makes it.
pub(crate) const SETTINGS: &[Words] = &[
    words("screen_curtain.enabled", "Make screen black"),
    words("screen_curtain.warn_on_load", "Always show a warning when enabling Screen Curtain"),
    words("screen_curtain.play_toggle_sounds", "Play sound when toggling Screen Curtain"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};
    use crate::{setting_category, setting_category_name, setting_label};

    #[test]
    fn the_curtain_is_said_in_nvda_s_words() {
        assert_eq!(curtain_text(English, CurtainMessage::Temporary), "Temporary Screen curtain, enabled until next restart");
        assert_eq!(curtain_text(Turkish, CurtainMessage::Disabled), "Ekran perdesi devre dışı");
        assert!(curtain_text(English, CurtainMessage::Warning).ends_with("Do you wish to continue?"));
    }

    #[test]
    fn its_settings_are_of_privacy_and_security() {
        assert_eq!(setting_label(Turkish, "screen_curtain.play_toggle_sounds"), "Ekran Perdesi açılıp kapanırken ses çal");
        assert_eq!(setting_category("screen_curtain.enabled"), "vision");
        assert_eq!(setting_category_name(Turkish, "vision"), "Görsellik ve OCR");
    }
}
