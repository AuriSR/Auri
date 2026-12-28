//! The words of the settings only Eloquence has.

use crate::settings::Words;

const fn words(key: &'static str, label: &'static str) -> Words {
    Words { key, category: "speech", label }
}

pub(crate) const SETTINGS: &[Words] = &[
    words("speech.head_size", "Head size"),
    words("speech.roughness", "Roughness"),
    words("speech.breathiness", "Breathiness"),
    words("speech.expand_abbreviations", "Expand abbreviations"),
    words("speech.phrase_prediction", "Phrase prediction"),
    words("speech.shorten_pauses", "Shorten pauses"),
    words("speech.voice_tags", "Allow backquote voice tags"),
    words("speech.sample_rate", "Sample rate"),
];

pub(crate) const CHOICES: &[(&str, &str, &str)] = &[
    ("speech.shorten_pauses", "never", "Never"),
    ("speech.shorten_pauses", "end", "At end of text only"),
    ("speech.shorten_pauses", "always", "Always"),
    ("speech.sample_rate", "8000", "8 kHz"),
    ("speech.sample_rate", "11025", "11.025 kHz"),
    ("speech.sample_rate", "16000", "16 kHz"),
    ("speech.sample_rate", "22050", "22.05 kHz"),
    ("speech.sample_rate", "32000", "32 kHz"),
    ("speech.sample_rate", "44100", "44.1 kHz"),
    ("speech.sample_rate", "48000", "48 kHz"),
];

#[cfg(test)]
mod tests {
    use crate::Language::{English, Turkish};
    use crate::{choice_label, setting_category, setting_label};

    #[test]
    fn they_are_in_the_speech_category() {
        assert!(super::SETTINGS.iter().all(|w| setting_category(w.key) == "speech"));
        assert_eq!(setting_label(English, "speech.head_size"), "Head size");
        assert_eq!(setting_label(Turkish, "speech.shorten_pauses"), "Duraklamaları kısalt");
        assert_eq!(choice_label(Turkish, "speech.sample_rate", "11025"), "11,025 kHz");
    }
}
