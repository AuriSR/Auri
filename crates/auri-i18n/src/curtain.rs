//! What Auri says of the Screen Curtain, as NVDA says it: what its
//! commands say, the warning before the screen is made black, and the
//! settings of its Privacy and Security category. Turkish from NVDA's catalog.

use crate::settings::Words;
use crate::Language::{self, English, Turkish};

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
    match (message, language) {
        (NotAvailable, English) => "Screen curtain not available",
        (NotAvailable, Turkish) => "Ekran perdesi mevcut değil",
        (Disabled, English) => "Screen curtain disabled",
        (Disabled, Turkish) => "Ekran perdesi devre dışı",
        (Enabled, English) => "Screen curtain enabled",
        (Enabled, Turkish) => "Ekran perdesi etkin",
        (Temporary, English) => "Temporary Screen curtain, enabled until next restart",
        (Temporary, Turkish) => "Geçici ekran perdesi, bir sonraki yeniden başlatmaya kadar etkin",
        (CouldNotEnable, English) => "Could not enable screen curtain",
        (CouldNotEnable, Turkish) => "Ekran perdesi etkinleştirilemiyor",
        (StartupProblem, English) => {
            "There was a problem enabling Screen Curtain. The contents of your screen are still visible. You may attempt to enable Screen Curtain manually."
        }
        (StartupProblem, Turkish) => {
            "Ekran perdesi etkinleştirilirken sorun oluştu. Ekranınızın içeriği hâlâ görünüyor. Ekran perdesini elle etkinleştirmeyi deneyebilirsiniz."
        }
        (WarningTitle, English) => "Warning",
        (WarningTitle, Turkish) => "Uyarı",
        (Warning, English) => {
            "Enabling Screen Curtain will make the screen of your computer completely black. Ensure you will be able to navigate without any use of your screen before continuing. \n\nDo you wish to continue?"
        }
        (Warning, Turkish) => {
            "Ekran Perdesini Etkinleştirmek, bilgisayarınızın ekranını tamamen karartır. Devam etmeden önce ekransız bilgisayar kullanabileceğinizden emin olun. \n\nDevam etmek istiyor musunuz?"
        }
        (AlwaysWarn, English) => "Always _show a warning when enabling Screen Curtain",
        (AlwaysWarn, Turkish) => "Ekran perdesi etkinleştirilirken her zaman _uyarı göster",
    }
}

const fn words(key: &'static str, english: &'static str, turkish: &'static str, description: &'static str) -> Words {
    Words { key, category: "vision", label: (english, turkish), description }
}

/// The settings of the Screen Curtain: NVDA's labels and its Turkish catalog.
/// Black as the settings are kept, not at once as NVDA's check box makes it.
pub(crate) const SETTINGS: &[Words] = &[
    words(
        "screen_curtain.enabled",
        "Make screen black",
        "Ekranı karart",
        "Ekranın, Auri başladığından itibaren karartılıp karartılmayacağı (ekran perdesi). Auri+Control+Escape ekranı Auri kapanana kadar karartır; iki kez basılırsa kapatılana kadar.",
    ),
    words(
        "screen_curtain.warn_on_load",
        "Always show a warning when enabling Screen Curtain",
        "Ekran perdesi etkinleştirilirken her zaman uyarı göster",
        "Auri'nin ekranı karartmadan önce sorup sormayacağı.",
    ),
    words(
        "screen_curtain.play_toggle_sounds",
        "Play sound when toggling Screen Curtain",
        "Ekran Perdesi açılıp kapanırken ses çal",
        "Ekran karartılırken ve yeniden gösterilirken bir ses çalınıp çalınmayacağı.",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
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
