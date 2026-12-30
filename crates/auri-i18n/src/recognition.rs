//! What Auri says of content recognition (NVDA's Windows OCR; Tesseract
//! here), the settings of its category, and the names of the languages it
//! recognizes. NVDA's words and its Turkish catalog; where NVDA names
//! Windows OCR, Auri's own words name OCR.

use crate::catalog::get;
use crate::settings::Words;
use crate::Language;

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
    /// The desktop did not let Auri take a picture of the screen.
    NotAllowed,
    /// The Screen Curtain is on, and a picture of the screen shows only that.
    BehindCurtain,
}

/// The words for `message` in `language`.
pub fn recognition_text(language: Language, message: RecognitionMessage) -> &'static str {
    use RecognitionMessage::*;
    let fixed = |text| get(language, text);
    match message {
        Recognizing => fixed("Recognizing"),
        NotVisible => fixed("Content is not visible"),
        AlreadyInResult => fixed("Already in a content recognition result"),
        Failed => fixed("Recognition failed"),
        Result => fixed("Result"),
        NotSupported => fixed("Not supported in this document"),
        AlreadyRefreshed => fixed("The result of content recognition is already automatically updated"),
        RefreshFailed => fixed("Refresh of recognition result failed"),
        AutoRefreshOn => fixed("Automatic refresh enabled"),
        AutoRefreshOff => fixed("Automatic refresh disabled"),
        NotAvailable => fixed("OCR not available in this session"),
        NotInstalled => fixed("OCR not available: Tesseract is not installed"),
        NoLanguage => fixed("OCR not available: Tesseract has no data for the recognition language"),
        NotAllowed => fixed("OCR not available: the desktop did not allow a picture of the screen"),
        BehindCurtain => fixed("Content recognition is unavailable while Screen Curtain is enabled on this system. Please disable Screen Curtain and try again."),
    }
}

/// The languages Tesseract recognizes that are named here: its code, and the name.
pub(crate) const RECOGNIZED: &[(&str, &str)] = &[
    ("eng", "English"),
    ("tur", "Turkish"),
    ("deu", "German"),
    ("fra", "French"),
    ("spa", "Spanish"),
    ("ita", "Italian"),
    ("por", "Portuguese"),
    ("nld", "Dutch"),
    ("rus", "Russian"),
    ("ukr", "Ukrainian"),
    ("pol", "Polish"),
    ("ara", "Arabic"),
    ("fas", "Persian"),
    ("ell", "Greek"),
    ("heb", "Hebrew"),
    ("hin", "Hindi"),
    ("jpn", "Japanese"),
    ("kor", "Korean"),
    ("chi_sim", "Chinese (Simplified)"),
    ("chi_tra", "Chinese (Traditional)"),
    ("aze", "Azerbaijani"),
    ("kur", "Kurdish"),
];

/// The name of a language Tesseract recognizes, by its code; the code
/// itself for one not named here.
pub fn recognition_language_name(language: Language, code: &str) -> String {
    match RECOGNIZED.iter().find(|(c, _)| *c == code) {
        Some((_, english)) => get(language, english).to_string(),
        None => code.to_string(),
    }
}

const fn words(key: &'static str, label: &'static str) -> Words {
    Words { key, category: "vision", label }
}

/// The settings of NVDA's Windows OCR panel.
pub(crate) const SETTINGS: &[Words] = &[
    words("ocr.language", "Recognition language"),
    words("ocr.auto_refresh", "Periodically refresh recognized content"),
    words("ocr.auto_say_all", "Automatically say all on result"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};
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
