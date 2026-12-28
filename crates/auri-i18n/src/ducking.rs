//! NVDA's audio ducking: its setting, the modes it is chosen from (said by
//! the command that goes through them), and the word that it cannot be
//! done here. In NVDA's words, the Turkish of its catalog, with Auri for
//! NVDA; Auri ducks while it speaks, not for its sounds alone.

use crate::catalog::get;
use crate::settings::Words;
use crate::Language;

/// The setting of NVDA's audio ducking mode.
const KEY: &str = "speech.audio_ducking";

/// The setting, in the speech category (NVDA's synthesizer dialog had it).
pub(crate) const SETTINGS: &[Words] = &[Words {
    key: KEY,
    category: "speech",
    label: "Audio ducking mode",
}];

/// NVDA's audio output device, beside it: its synthesizer dialog had both.
pub(crate) const DEVICE: &[Words] = &[Words {
    key: "speech.output_device",
    category: "speech",
    label: "Audio output device",
}];

/// The modes (NVDA's `AudioDuckingMode`).
pub(crate) const CHOICES: &[(&str, &str, &str)] = &[
    ("speech.output_device", "", "Default"),
    (KEY, "none", "No ducking"),
    (KEY, "outputting", "Duck when outputting speech"),
    (KEY, "always", "Always duck"),
];

/// What the command that goes through the modes says when the sound of
/// other programs cannot be made lower here.
pub fn ducking_not_supported(language: Language) -> &'static str {
    let fixed = |text| get(language, text);
    fixed("Audio ducking not supported")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};
    use crate::{choice_label, setting_category, setting_label};

    #[test]
    fn the_setting_and_its_modes_have_nvdas_words() {
        assert_eq!(setting_label(Turkish, KEY), "Ses zayıflaması modu");
        assert_eq!(setting_category(KEY), "speech");
        assert_eq!(choice_label(English, KEY, "always"), "Always duck");
        assert_eq!(choice_label(Turkish, KEY, "outputting"), "Ses zayıflaması açık, Auri konuşurken");
        assert_eq!(ducking_not_supported(Turkish), "Ses zayıflaması desteklenmiyor");
    }
}
