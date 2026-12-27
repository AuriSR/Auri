//! The names of the languages Auri has the symbols of, as the Unicode CLDR
//! has them, by the names NVDA's locales have.

use crate::Language;

const NAMES: &[(&str, &str, &str)] = &[
    ("af_ZA", "Afrikaans", "Afrikaanca"),
    ("am", "Amharic", "Amharca"),
    ("an", "Aragonese", "Aragonca"),
    ("ar", "Arabic", "Arapça"),
    ("as", "Assamese", "Assamca"),
    ("be", "Belarusian", "Belarusça"),
    ("bg", "Bulgarian", "Bulgarca"),
    ("bn", "Bangla", "Bengalce"),
    ("bs", "Bosnian", "Boşnakça"),
    ("ca", "Catalan", "Katalanca"),
    ("ckb", "Central Kurdish", "Orta Kürtçe"),
    ("cs", "Czech", "Çekçe"),
    ("da", "Danish", "Danca"),
    ("de", "German", "Almanca"),
    ("de_CH", "German (Switzerland)", "Almanca (İsviçre)"),
    ("el", "Greek", "Yunanca"),
    ("en", "English", "İngilizce"),
    ("es", "Spanish", "İspanyolca"),
    ("es_CO", "Spanish (Colombia)", "İspanyolca (Kolombiya)"),
    ("fa", "Persian", "Farsça"),
    ("fi", "Finnish", "Fince"),
    ("fr", "French", "Fransızca"),
    ("ga", "Irish", "İrlandaca"),
    ("gl", "Galician", "Galiçyaca"),
    ("gu", "Gujarati", "Güceratça"),
    ("he", "Hebrew", "İbranice"),
    ("hi", "Hindi", "Hintçe"),
    ("hr", "Croatian", "Hırvatça"),
    ("hu", "Hungarian", "Macarca"),
    ("id", "Indonesian", "Endonezce"),
    ("is", "Icelandic", "İzlandaca"),
    ("it", "Italian", "İtalyanca"),
    ("ja", "Japanese", "Japonca"),
    ("ka", "Georgian", "Gürcüce"),
    ("kmr", "Kurdish (Kurmanji)", "Kürtçe (Kurmancî)"),
    ("kn", "Kannada", "Kannada dili"),
    ("ko", "Korean", "Korece"),
    ("kok", "Konkani", "Konkani dili"),
    ("ky", "Kyrgyz", "Kırgızca"),
    ("lb", "Luxembourgish", "Lüksemburgca"),
    ("lt", "Lithuanian", "Litvanca"),
    ("mk", "Macedonian", "Makedonca"),
    ("ml", "Malayalam", "Malayalam dili"),
    ("mn", "Mongolian", "Moğolca"),
    ("mni", "Manipuri", "Manipuri dili"),
    ("my", "Burmese", "Birman dili"),
    ("nb_NO", "Norwegian Bokmål", "Norveççe Bokmål"),
    ("ne", "Nepali", "Nepalce"),
    ("nl", "Dutch", "Felemenkçe"),
    ("nn_NO", "Norwegian Nynorsk", "Norveççe Nynorsk"),
    ("pa", "Punjabi", "Pencapça"),
    ("pl", "Polish", "Lehçe"),
    ("pt_BR", "Portuguese (Brazil)", "Portekizce (Brezilya)"),
    ("pt_PT", "Portuguese (Portugal)", "Portekizce (Portekiz)"),
    ("ro", "Romanian", "Rumence"),
    ("ru", "Russian", "Rusça"),
    ("sk", "Slovak", "Slovakça"),
    ("sl", "Slovenian", "Slovence"),
    ("so", "Somali", "Somalice"),
    ("sq", "Albanian", "Arnavutça"),
    ("sr", "Serbian", "Sırpça"),
    ("sv", "Swedish", "İsveççe"),
    ("ta", "Tamil", "Tamilce"),
    ("te", "Telugu", "Telugu dili"),
    ("th", "Thai", "Tayca"),
    ("tr", "Turkish", "Türkçe"),
    ("uk", "Ukrainian", "Ukraynaca"),
    ("ur", "Urdu", "Urduca"),
    ("vi", "Vietnamese", "Vietnamca"),
    ("zh_CN", "Chinese (China)", "Çince (Çin)"),
    ("zh_HK", "Chinese (Hong Kong)", "Çince (Hong Kong)"),
    ("zh_TW", "Chinese (Taiwan)", "Çince (Tayvan)"),
];

/// The name of a language by its locale (`tr`, `pt_BR`); the locale itself
/// for one not named here.
pub fn language_name(language: Language, locale: &str) -> String {
    match NAMES.iter().find(|(l, _, _)| *l == locale) {
        Some((_, english, turkish)) => (if language == Language::Turkish { *turkish } else { *english }).to_string(),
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
