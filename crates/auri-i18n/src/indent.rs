//! What Auri says of the indentation of lines, as NVDA says it: the words
//! of an indentation, its settings, and what its commands say. Turkish from
//! NVDA's catalog and its Turkish symbols.

use crate::settings::Words;
use crate::Language::{self, English, Turkish};

/// Something Auri says of line indentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentMessage<'a> {
    /// A line without indentation after one with some (NVDA's "no indent").
    NoIndent,
    /// A run of one character, by its name: "4 space", or "tab" alone for one.
    Run { count: usize, name: &'a str },
    /// The command that goes through the ways of reporting it chose this
    /// one, by the value of the setting ("off", "speech", "tones", "speech-and-tones").
    Reporting(&'a str),
    /// The command that toggles ignoring blank lines turned it on or off.
    IgnoreBlankLines(bool),
}

/// The words for `message` in `language`.
pub fn indent_text(language: Language, message: &IndentMessage<'_>) -> String {
    match (*message, language) {
        (IndentMessage::NoIndent, English) => "no indent".into(),
        (IndentMessage::NoIndent, Turkish) => "girinti yok".into(),
        // The count in digits, then the name; one alone is the name.
        (IndentMessage::Run { count: 1, name }, _) => name.to_string(),
        (IndentMessage::Run { count, name }, _) => format!("{count} {name}"),
        (IndentMessage::Reporting(mode), English) => format!("Report line indentation {}", crate::choice_label(English, KEY, mode)),
        (IndentMessage::Reporting(mode), Turkish) => format!("Satır girintisi bildirimi {}", crate::choice_label(Turkish, KEY, mode)),
        (IndentMessage::IgnoreBlankLines(on), English) => {
            format!("Ignore blank lines for line indentation reporting {}", if on { "on" } else { "off" })
        }
        (IndentMessage::IgnoreBlankLines(on), Turkish) => {
            format!("Satır girintilerini bildirirken boş satırları yok say, {}", if on { "açık" } else { "kapalı" })
        }
    }
}

/// The name of a white space character where no symbols are at hand: the
/// names NVDA's symbols give a space and a tab. Others have none.
pub fn whitespace_name(language: Language, c: char) -> Option<&'static str> {
    match (c, language) {
        (' ' | '\u{a0}', English) => Some("space"),
        (' ' | '\u{a0}', Turkish) => Some("aralık"),
        ('\t', English) => Some("tab"),
        ('\t', Turkish) => Some("sekme"),
        _ => None,
    }
}

/// The setting of how indentation is reported.
const KEY: &str = "formatting.line_indentation";

/// A setting of document formatting, as the settings window words it.
const fn words(key: &'static str, category: &'static str, english: &'static str, turkish: &'static str, description: &'static str) -> Words {
    Words { key, category, label: (english, turkish), description }
}

/// The settings of line indentation: NVDA's labels and its Turkish catalog.
pub(crate) const SETTINGS: &[Words] = &[
    words(
        KEY,
        "formatting",
        "Line indentation reporting",
        "Satır girintilerinin bildirimi",
        "Bir satır okunurken satırın başındaki boşlukların nasıl bildirileceği: hiç, sözcüklerle (4 aralık, sekme), girintiyle yükselen bir tonla veya ikisiyle; yalnızca değiştiği yerde.",
    ),
    words(
        "formatting.ignore_blank_lines",
        "formatting",
        "Ignore blank lines for line indentation reporting",
        "Satır girintilerini bildirirken boş satırları yok say",
        "Satır girintileri bildirilirken boş satırların atlanıp atlanmayacağı; atlanırsa boş satırdan sonraki satır, ondan önceki satırla karşılaştırılır.",
    ),
    words(
        "formatting.indent_tone_duration",
        "formatting",
        "Indent tone duration (ms)",
        "Girinti tonu süresi (ms)",
        "Satır girintisi tonunun milisaniye cinsinden süresi: 10 ile 2000 arası.",
    ),
];

/// The ways of reporting it (NVDA's `ReportLineIndentation`, context "line indentation setting").
pub(crate) const CHOICES: &[(&str, &str, &str, &str)] = &[
    (KEY, "off", "Off", "Kapalı"),
    (KEY, "speech", "Speech", "Konuşma"),
    (KEY, "tones", "Tones", "Ses çalarak"),
    (KEY, "speech-and-tones", "Both Speech and Tones", "Konuşarak ve Ses çalarak"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{choice_label, setting_category, setting_description, setting_label};

    #[test]
    fn an_indentation_is_said_run_by_run_in_nvdas_words() {
        assert_eq!(indent_text(English, &IndentMessage::Run { count: 4, name: "space" }), "4 space");
        assert_eq!(indent_text(English, &IndentMessage::Run { count: 1, name: "tab" }), "tab");
        assert_eq!(indent_text(Turkish, &IndentMessage::Run { count: 2, name: "sekme" }), "2 sekme");
        assert_eq!(indent_text(Turkish, &IndentMessage::Run { count: 72, name: "aralık" }), "72 aralık");
        assert_eq!(indent_text(English, &IndentMessage::NoIndent), "no indent");
        assert_eq!(indent_text(Turkish, &IndentMessage::NoIndent), "girinti yok");
        assert_eq!(whitespace_name(English, ' '), Some("space"));
        assert_eq!(whitespace_name(Turkish, '\t'), Some("sekme"));
        assert_eq!(whitespace_name(Turkish, '\u{a0}'), Some("aralık"));
        assert_eq!(whitespace_name(English, '\u{2003}'), None);
    }

    #[test]
    fn the_commands_say_the_setting_as_nvdas_do() {
        assert_eq!(indent_text(English, &IndentMessage::Reporting("speech-and-tones")), "Report line indentation Both Speech and Tones");
        assert_eq!(indent_text(Turkish, &IndentMessage::Reporting("tones")), "Satır girintisi bildirimi Ses çalarak");
        assert_eq!(indent_text(English, &IndentMessage::Reporting("off")), "Report line indentation Off");
        assert_eq!(indent_text(English, &IndentMessage::IgnoreBlankLines(true)), "Ignore blank lines for line indentation reporting on");
        assert_eq!(indent_text(Turkish, &IndentMessage::IgnoreBlankLines(false)), "Satır girintilerini bildirirken boş satırları yok say, kapalı");
    }

    #[test]
    fn the_settings_have_nvdas_labels_in_document_formatting() {
        assert_eq!(setting_label(Turkish, KEY), "Satır girintilerinin bildirimi");
        assert_eq!(setting_label(English, "formatting.ignore_blank_lines"), "Ignore blank lines for line indentation reporting");
        assert_eq!(setting_label(Turkish, "formatting.indent_tone_duration"), "Girinti tonu süresi (ms)");
        assert_eq!(setting_category("formatting.indent_tone_duration"), "formatting");
        assert!(setting_description(Turkish, "formatting.ignore_blank_lines", "x").contains("boş satır"));
        assert_eq!(choice_label(Turkish, KEY, "speech-and-tones"), "Konuşarak ve Ses çalarak");
        assert_eq!(choice_label(English, KEY, "speech"), "Speech");
        assert_eq!(choice_label(Turkish, KEY, "off"), "Kapalı");
    }
}
