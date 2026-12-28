//! The names of the languages Auri has the symbols of, as the Unicode CLDR
//! has them, by the names NVDA's locales have.

use crate::catalog::get;
use crate::Language;

pub(crate) const NAMES: &[(&str, &str)] = &[
    ("af_ZA", "Afrikaans"),
    ("am", "Amharic"),
    ("an", "Aragonese"),
    ("ar", "Arabic"),
    ("as", "Assamese"),
    ("be", "Belarusian"),
    ("bg", "Bulgarian"),
    ("bn", "Bangla"),
    ("bs", "Bosnian"),
    ("ca", "Catalan"),
    ("ckb", "Central Kurdish"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("de", "German"),
    ("de_CH", "German (Switzerland)"),
    ("el", "Greek"),
    ("en", "English"),
    ("es", "Spanish"),
    ("es_CO", "Spanish (Colombia)"),
    ("fa", "Persian"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("ga", "Irish"),
    ("gl", "Galician"),
    ("gu", "Gujarati"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("hr", "Croatian"),
    ("hu", "Hungarian"),
    ("id", "Indonesian"),
    ("is", "Icelandic"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ka", "Georgian"),
    ("kmr", "Kurdish (Kurmanji)"),
    ("kn", "Kannada"),
    ("ko", "Korean"),
    ("kok", "Konkani"),
    ("ky", "Kyrgyz"),
    ("lb", "Luxembourgish"),
    ("lt", "Lithuanian"),
    ("mk", "Macedonian"),
    ("ml", "Malayalam"),
    ("mn", "Mongolian"),
    ("mni", "Manipuri"),
    ("my", "Burmese"),
    ("nb_NO", "Norwegian Bokmål"),
    ("ne", "Nepali"),
    ("nl", "Dutch"),
    ("nn_NO", "Norwegian Nynorsk"),
    ("pa", "Punjabi"),
    ("pl", "Polish"),
    ("pt_BR", "Portuguese (Brazil)"),
    ("pt_PT", "Portuguese (Portugal)"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("so", "Somali"),
    ("sq", "Albanian"),
    ("sr", "Serbian"),
    ("sv", "Swedish"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("th", "Thai"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("vi", "Vietnamese"),
    ("zh_CN", "Chinese (China)"),
    ("zh_HK", "Chinese (Hong Kong)"),
    ("zh_TW", "Chinese (Taiwan)"),
];

/// The name of a language by its locale (`tr`, `pt_BR`); the locale itself
/// for one not named here.
pub fn language_name(language: Language, locale: &str) -> String {
    match NAMES.iter().find(|(l, _)| *l == locale) {
        Some((_, english)) => get(language, english).to_string(),
        None => locale.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_named_in_auri_s_own() {
        assert_eq!(language_name(Language::English, "tr"), "Turkish");
        assert_eq!(language_name(Language::Turkish, "de"), "Almanca");
        assert_eq!(language_name(Language::English, "pt_BR"), "Portuguese (Brazil)");
        assert_eq!(language_name(Language::English, "eo"), "eo");
    }
}
