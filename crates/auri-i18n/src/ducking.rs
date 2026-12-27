//! NVDA's audio ducking: its setting, the modes it is chosen from (said by
//! the command that goes through them), and the word that it cannot be
//! done here. In NVDA's words, the Turkish of its catalog, with Auri for
//! NVDA; Auri ducks while it speaks, not for its sounds alone.

use crate::settings::Words;
use crate::Language::{self, English, Turkish};

/// The setting of NVDA's audio ducking mode.
const KEY: &str = "speech.audio_ducking";

/// The setting, in the speech category (NVDA's synthesizer dialog had it).
pub(crate) const SETTINGS: &[Words] = &[Words {
    key: KEY,
    category: "speech",
    label: ("Audio ducking mode", "Ses zayıflaması modu"),
    description: "Auri'nin duyulabilmesi için diğer programların sesinin ne zaman kısılacağı: hiçbir zaman, Auri konuşurken ya da Auri çalıştığı sürece. Masaüstünün ses sunucusu PulseAudio protokolünü kabul ettiğinde (PipeWire eder).",
}];

/// NVDA's audio output device, beside it: its synthesizer dialog had both.
pub(crate) const DEVICE: &[Words] = &[Words {
    key: "speech.output_device",
    category: "speech",
    label: ("Audio output device", "Ses çıkış cihazı"),
    description: "Auri'nin kendi sentezleyicilerinin ve seslerinin çalındığı ses çıkışı. Speech Dispatcher kendi çıkışını kullanır. Varsayılan: masaüstünün kullandığı çıkış.",
}];

/// The modes (NVDA's `AudioDuckingMode`).
pub(crate) const CHOICES: &[(&str, &str, &str, &str)] = &[
    ("speech.output_device", "", "Default", "Varsayılan"),
    (KEY, "none", "No ducking", "Ses zayıflaması kapalı"),
    (KEY, "outputting", "Duck when outputting speech", "Ses zayıflaması açık, Auri konuşurken"),
    (KEY, "always", "Always duck", "Ses zayıflaması açık, her zaman"),
];

/// What the command that goes through the modes says when the sound of
/// other programs cannot be made lower here.
pub fn ducking_not_supported(language: Language) -> &'static str {
    match language {
        English => "Audio ducking not supported",
        Turkish => "Ses zayıflaması desteklenmiyor",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
