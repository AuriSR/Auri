//! The words of the settings only Eloquence has.

use crate::settings::Words;

const fn words(key: &'static str, english: &'static str, turkish: &'static str, description: &'static str) -> Words {
    Words { key, category: "speech", label: (english, turkish), description }
}

pub(crate) const SETTINGS: &[Words] = &[
    words("speech.head_size", "Head size", "Baş büyüklüğü", "Eloquence sesinin ne kadar büyük bir baştan geliyormuş gibi duyulacağı: -100 (en küçük) ile 100 (en büyük) arası. 0: sesin kendi değeri."),
    words("speech.roughness", "Roughness", "Pürüzlülük", "Eloquence sesinin ne kadar pürüzlü olacağı: -100 (hiç) ile 100 arası. 0: sesin kendi değeri."),
    words("speech.breathiness", "Breathiness", "Nefeslilik", "Eloquence sesinin ne kadar nefesli olacağı: -100 (hiç) ile 100 arası. 0: sesin kendi değeri."),
    words("speech.expand_abbreviations", "Expand abbreviations", "Kısaltmaların açılımını söyle", "Eloquence'ın kısaltmaları açılımlarıyla söyleyip söylemeyeceği, örneğin Dr. yerine doctor."),
    words("speech.phrase_prediction", "Phrase prediction", "Söz öbeklerini tahmin et", "Eloquence'ın uzun bir cümlenin söz öbekleri arasında kendiliğinden duraklayıp duraklamayacağı."),
    words(
        "speech.shorten_pauses",
        "Shorten pauses",
        "Duraklamaları kısalt",
        "Eloquence'ın hangi duraklamaları kısaltacağı: hiçbirini, yalnızca noktalama işaretiyle bitmeyen bir metnin sonundakini ya da noktalama işaretlerindekileri de.",
    ),
    words(
        "speech.voice_tags",
        "Allow backquote voice tags",
        "Ters tırnakla başlayan ses komutlarına izin ver",
        "Metindeki bir ters tırnağın (`) Eloquence'ın konuşmasını değiştiren kendi komutlarından birini başlatıp başlatmayacağı. Kapalıyken boşluk sayılır.",
    ),
    words(
        "speech.sample_rate",
        "Sample rate",
        "Örnekleme hızı",
        "Eloquence'ın sesini saniyede kaç örnekle üreteceği. Kendi hızı 11,025 kHz'dir; üstünde sesler aynı duyulur, geniş bant açıksa tizleri artar.",
    ),
    words("speech.wideband", "Wideband above 11 kHz", "11 kHz üzerinde geniş bant", "Örnekleme hızı 11,025 kHz'in üzerindeyken Eloquence'ın seslerine tiz sesler ekleyip eklemeyeceği."),
];

pub(crate) const CHOICES: &[(&str, &str, &str, &str)] = &[
    ("speech.shorten_pauses", "never", "Never", "Hiçbir zaman"),
    ("speech.shorten_pauses", "end", "At end of text only", "Yalnızca metnin sonunda"),
    ("speech.shorten_pauses", "always", "Always", "Her zaman"),
    ("speech.sample_rate", "8000", "8 kHz", "8 kHz"),
    ("speech.sample_rate", "11025", "11.025 kHz", "11,025 kHz"),
    ("speech.sample_rate", "16000", "16 kHz", "16 kHz"),
    ("speech.sample_rate", "22050", "22.05 kHz", "22,05 kHz"),
    ("speech.sample_rate", "32000", "32 kHz", "32 kHz"),
    ("speech.sample_rate", "44100", "44.1 kHz", "44,1 kHz"),
    ("speech.sample_rate", "48000", "48 kHz", "48 kHz"),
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
