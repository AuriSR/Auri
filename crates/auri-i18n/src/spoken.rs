//! The languages Auri speaks its own words in.

/// The value of the setting that stands for the language of the session.
pub const SESSION: &str = "system";

/// Writes the type, its list and what is known of each language.
macro_rules! languages {
    ($($(#[$note:meta])* $name:ident $code:literal $english:literal $own:literal,)*) => {
        /// A language Auri speaks its own messages in.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        pub enum Language {
            $($(#[$note])* $name,)*
        }

        /// What the setting of the language can be: that of the session, or
        /// one of the codes, in the order they are offered.
        pub const LANGUAGE_CHOICES: &[&str] = &[SESSION, $($code),*];

        impl Language {
            /// Every language, in the order they are offered.
            pub const ALL: [Language; LANGUAGE_CHOICES.len() - 1] = [$(Language::$name),*];

            /// The code of the language, as the settings have it: `en`, `pt_BR`.
            pub const fn code(self) -> &'static str {
                match self {
                    $(Language::$name => $code,)*
                }
            }

            /// What the language is called in English.
            pub const fn english_name(self) -> &'static str {
                match self {
                    $(Language::$name => $english,)*
                }
            }

            /// What the language calls itself.
            pub const fn own_name(self) -> &'static str {
                match self {
                    $(Language::$name => $own,)*
                }
            }
        }
    };
}

// To add a language, add a row here and a file in `po/` (docs/developer/translating.md).
languages! {
    #[default]
    English "en" "English" "English",
    Turkish "tr" "Turkish" "Türkçe",
    Arabic "ar" "Arabic" "العربية",
    Bulgarian "bg" "Bulgarian" "Български",
    Catalan "ca" "Catalan" "Català",
    SimplifiedChinese "zh_CN" "Chinese (Simplified)" "简体中文",
    TraditionalChinese "zh_TW" "Chinese (Traditional)" "繁體中文",
    Croatian "hr" "Croatian" "Hrvatski",
    Czech "cs" "Czech" "Čeština",
    Danish "da" "Danish" "Dansk",
    Dutch "nl" "Dutch" "Nederlands",
    Finnish "fi" "Finnish" "Suomi",
    French "fr" "French" "Français",
    Galician "gl" "Galician" "Galego",
    German "de" "German" "Deutsch",
    Greek "el" "Greek" "Ελληνικά",
    Hebrew "he" "Hebrew" "עברית",
    Hungarian "hu" "Hungarian" "Magyar",
    Italian "it" "Italian" "Italiano",
    Japanese "ja" "Japanese" "日本語",
    Korean "ko" "Korean" "한국어",
    Norwegian "nb_NO" "Norwegian" "Norsk bokmål",
    Persian "fa" "Persian" "فارسی",
    Polish "pl" "Polish" "Polski",
    BrazilianPortuguese "pt_BR" "Portuguese (Brazil)" "Português (Brasil)",
    Portuguese "pt_PT" "Portuguese (Portugal)" "Português (Portugal)",
    Romanian "ro" "Romanian" "Română",
    Russian "ru" "Russian" "Русский",
    Serbian "sr" "Serbian" "Srpski",
    Slovak "sk" "Slovak" "Slovenčina",
    Spanish "es" "Spanish" "Español",
    Swedish "sv" "Swedish" "Svenska",
    Ukrainian "uk" "Ukrainian" "Українська",
    Vietnamese "vi" "Vietnamese" "Tiếng Việt",
}

impl Language {
    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The language of a locale as the system names it (`de_AT.UTF-8`,
    /// `pt-BR`); `None` for one Auri has no words in.
    pub fn from_locale(locale: &str) -> Option<Language> {
        let name = locale.split(['.', '@']).next()?.replace('-', "_");
        let (language, region) = name.split_once('_').map_or((name.as_str(), ""), |(l, r)| (l, r));
        let (language, region) = (language.to_ascii_lowercase(), region.to_ascii_uppercase());
        match (language.as_str(), region.as_str()) {
            ("pt", "BR") => Some(Language::BrazilianPortuguese),
            ("pt", _) => Some(Language::Portuguese),
            ("zh", region) if ["TW", "HK", "MO", "HANT"].iter().any(|r| region.starts_with(r)) => Some(Language::TraditionalChinese),
            ("zh", _) => Some(Language::SimplifiedChinese),
            ("no" | "nb" | "nn", _) => Some(Language::Norwegian),
            ("iw", _) => Some(Language::Hebrew),
            (language, _) => Language::from_code(language),
        }
    }

    /// The language of the session: that of its messages. English when it is not said or Auri has no words in it.
    pub fn of_the_session() -> Language {
        let named = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()));
        named.and_then(|locale| Language::from_locale(&locale)).unwrap_or_default()
    }

    /// The language as a synthesizer is asked for it: `pt-BR`.
    pub fn tag(self) -> String {
        match self {
            Language::Norwegian => "nb".into(),
            _ => self.code().replace('_', "-"),
        }
    }

    /// What Tesseract calls the language.
    pub const fn tesseract(self) -> &'static str {
        match self {
            Language::English => "eng",
            Language::Turkish => "tur",
            Language::Arabic => "ara",
            Language::Bulgarian => "bul",
            Language::Catalan => "cat",
            Language::SimplifiedChinese => "chi_sim",
            Language::TraditionalChinese => "chi_tra",
            Language::Croatian => "hrv",
            Language::Czech => "ces",
            Language::Danish => "dan",
            Language::Dutch => "nld",
            Language::Finnish => "fin",
            Language::French => "fra",
            Language::Galician => "glg",
            Language::German => "deu",
            Language::Greek => "ell",
            Language::Hebrew => "heb",
            Language::Hungarian => "hun",
            Language::Italian => "ita",
            Language::Japanese => "jpn",
            Language::Korean => "kor",
            Language::Norwegian => "nor",
            Language::Persian => "fas",
            Language::Polish => "pol",
            Language::BrazilianPortuguese | Language::Portuguese => "por",
            Language::Romanian => "ron",
            Language::Russian => "rus",
            Language::Serbian => "srp",
            Language::Slovak => "slk",
            Language::Spanish => "spa",
            Language::Swedish => "swe",
            Language::Ukrainian => "ukr",
            Language::Vietnamese => "vie",
        }
    }

    /// Whether the language is written from right to left.
    pub const fn right_to_left(self) -> bool {
        matches!(self, Language::Arabic | Language::Hebrew | Language::Persian)
    }

    /// What the language is called in `language`, and by those who speak
    /// it, so that someone who reads neither the one nor the other finds theirs.
    pub fn named_in(self, language: Language) -> String {
        let name = crate::catalog::get(language, self.english_name());
        match self == language {
            true => name.to_string(),
            false => format!("{name} ({})", self.own_name()),
        }
    }
}
