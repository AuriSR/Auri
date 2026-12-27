//! What Auri says of content recognition (NVDA's Windows OCR; Tesseract
//! here), the settings of its category, and the names of the languages it
//! recognizes. NVDA's words and its Turkish catalog; where NVDA names
//! Windows OCR, Auri's own words name OCR.

use crate::settings::Words;
use crate::Language::{self, English, Turkish};

/// Something Auri says of content recognition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecognitionMessage {
    /// Recognition began.
    Recognizing,
    /// The navigator object is nowhere on the screen.
    NotVisible,
    /// The user is reading a result already.
    AlreadyInResult,
    Failed,
    /// What the result is called: NVDA's name of its document.
    Result,
    /// Finding in the result.
    NotSupported,
    /// A refresh asked for while the result is refreshed by itself.
    AlreadyRefreshed,
    RefreshFailed,
    AutoRefreshOn,
    AutoRefreshOff,
    /// The screen cannot be captured in this session.
    NotAvailable,
    /// Tesseract, which recognizes, is not installed.
    NotInstalled,
    /// Tesseract has no data for the language chosen.
    NoLanguage,
}

/// The words for `message` in `language`.
pub fn recognition_text(language: Language, message: RecognitionMessage) -> &'static str {
    use RecognitionMessage::*;
    match (message, language) {
        (Recognizing, English) => "Recognizing",
        (Recognizing, Turkish) => "Tanınıyor",
        (NotVisible, English) => "Content is not visible",
        (NotVisible, Turkish) => "İçerik görünür değil",
        (AlreadyInResult, English) => "Already in a content recognition result",
        (AlreadyInResult, Turkish) => "Zaten içerik tanıma sonucu gösteriliyor",
        (Failed, English) => "Recognition failed",
        (Failed, Turkish) => "Tanıma başarısız",
        (Result, English) => "Result",
        (Result, Turkish) => "Sonuç",
        (NotSupported, English) => "Not supported in this document",
        (NotSupported, Turkish) => "Bu belge için desteklenmiyor",
        (AlreadyRefreshed, English) => "The result of content recognition is already automatically updated",
        (AlreadyRefreshed, Turkish) => "İçerik tanıma sonucu zaten otomatik olarak güncelleniyor",
        (RefreshFailed, English) => "Refresh of recognition result failed",
        (RefreshFailed, Turkish) => "Tanıma sonucu yenilenemedi",
        (AutoRefreshOn, English) => "Automatic refresh enabled",
        (AutoRefreshOn, Turkish) => "Otomatik Yenileme Etkin",
        (AutoRefreshOff, English) => "Automatic refresh disabled",
        (AutoRefreshOff, Turkish) => "Otomatik Yenileme Devre Dışı",
        (NotAvailable, English) => "OCR not available in this session",
        (NotAvailable, Turkish) => "OCR bu oturumda mevcut değil",
        (NotInstalled, English) => "OCR not available: Tesseract is not installed",
        (NotInstalled, Turkish) => "OCR mevcut değil: Tesseract kurulu değil",
        (NoLanguage, English) => "OCR not available: Tesseract has no data for the recognition language",
        (NoLanguage, Turkish) => "OCR mevcut değil: Tesseract'ta tanıma dilinin verisi yok",
    }
}

/// The name of a language Tesseract recognizes, by its code; the code
/// itself for one not named here.
pub fn recognition_language_name(language: Language, code: &str) -> String {
    let names: &[(&str, &str, &str)] = &[
        ("eng", "English", "İngilizce"),
        ("tur", "Turkish", "Türkçe"),
        ("deu", "German", "Almanca"),
        ("fra", "French", "Fransızca"),
        ("spa", "Spanish", "İspanyolca"),
        ("ita", "Italian", "İtalyanca"),
        ("por", "Portuguese", "Portekizce"),
        ("nld", "Dutch", "Felemenkçe"),
        ("rus", "Russian", "Rusça"),
        ("ukr", "Ukrainian", "Ukraynaca"),
        ("pol", "Polish", "Lehçe"),
        ("ara", "Arabic", "Arapça"),
        ("fas", "Persian", "Farsça"),
        ("ell", "Greek", "Yunanca"),
        ("heb", "Hebrew", "İbranice"),
        ("hin", "Hindi", "Hintçe"),
        ("jpn", "Japanese", "Japonca"),
        ("kor", "Korean", "Korece"),
        ("chi_sim", "Chinese (Simplified)", "Çince (Basitleştirilmiş)"),
        ("chi_tra", "Chinese (Traditional)", "Çince (Geleneksel)"),
        ("aze", "Azerbaijani", "Azerbaycanca"),
        ("kur", "Kurdish", "Kürtçe"),
    ];
    match names.iter().find(|(c, _, _)| *c == code) {
        Some((_, english, turkish)) => (if language == Turkish { *turkish } else { *english }).to_string(),
        None => code.to_string(),
    }
}

const fn words(key: &'static str, english: &'static str, turkish: &'static str, description: &'static str) -> Words {
    Words { key, category: "vision", label: (english, turkish), description }
}

/// The settings of NVDA's Windows OCR panel.
pub(crate) const SETTINGS: &[Words] = &[
    words(
        "ocr.language",
        "Recognition language",
        "Tanıma dili",
        "Tesseract'ın tanıdığı dilin kodu (eng, tur...); boşsa Auri'nin dili. Tesseract'ın o dil için verisi kurulu olmalıdır.",
    ),
    words(
        "ocr.auto_refresh",
        "Periodically refresh recognized content",
        "Tanınan içeriği düzenli olarak yenile",
        "Tanıma sonucunun okunurken bir buçuk saniyede bir yeniden tanınıp tanınmayacağı; yeni metin söylenir.",
    ),
    words(
        "ocr.auto_say_all",
        "Automatically say all on result",
        "Sonuç penceresinde otomatik olarak tümünü oku",
        "Tanıma sonucunun geldiğinde baştan sona okunup okunmayacağı.",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{setting_category, setting_category_name, setting_label};

    #[test]
    fn recognition_is_said_in_nvda_s_words() {
        assert_eq!(recognition_text(Turkish, RecognitionMessage::Recognizing), "Tanınıyor");
        assert_eq!(recognition_text(English, RecognitionMessage::NotVisible), "Content is not visible");
        assert_eq!(recognition_language_name(Turkish, "tur"), "Türkçe");
        assert_eq!(recognition_language_name(English, "xyz"), "xyz");
        assert_eq!(setting_label(Turkish, "ocr.language"), "Tanıma dili");
        assert_eq!(setting_category("ocr.auto_refresh"), "vision");
        assert_eq!(setting_category_name(Turkish, "vision"), "Görsellik ve OCR");
    }
}
