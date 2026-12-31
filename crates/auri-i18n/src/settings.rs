//! The words of Auri's settings: the label of each, its description, the
//! labels of what it can be set to, and the categories the settings window
//! shows them in.
//!
//! A setting is known here by its key (`speech.rate`) only. The English
//! description is the one the configuration schema carries; this table
//! holds the labels and the Turkish. Turkish labels are those of NVDA's
//! Turkish catalog where NVDA has the same setting.

use crate::catalog::{get, translated};
use crate::Language;

/// The categories of the settings window, in the order they are listed:
/// (key, English, Turkish). A new category is added as a row at the end.
pub const SETTING_CATEGORIES: &[(&str, &str)] = &[
    ("general", "General"),
    ("speech", "Speech"),
    ("keyboard", "Keyboard and Mouse"),
    ("presentation", "Objects and Auri Cursor"),
    ("browse", "Browse Mode"),
    ("formatting", "Documents"),
    ("braille", "Braille"),
    ("vision", "Vision and OCR"),
    ("remote", "Remote Access"),
    ("agent", "Auri Agent"),
    ("resources", "Resource Monitor"),
];

/// The categories there were once, each with the one its settings are in
/// now: a key or a link that opens the settings on one of them still does.
const FORMER_CATEGORIES: &[(&str, &str)] =
    &[("mouse", "keyboard"), ("review", "presentation"), ("tables", "formatting"), ("spelling", "formatting"), ("privacy", "vision"), ("ocr", "vision")];

/// The groups some settings are shown in inside their category: the start
/// of their keys, and the name of the group.
pub(crate) const SETTING_GROUPS: &[(&str, &str)] = &[
    ("keyboard.controller_", "Game Controllers"),
    ("mouse.", "Mouse"),
    ("review.", "Auri Cursor"),
    ("tables.", "Tables"),
    ("spelling.", "Spell Check"),
    ("screen_curtain.", "Screen Curtain"),
    ("visual_highlight.", "Visual Highlight"),
    ("ocr.", "OCR"),
    ("math.", "Math"),
];

/// The name of the group the setting `key` is shown in inside its
/// category, when it is in one.
pub fn setting_group_name(language: Language, key: &str) -> Option<&'static str> {
    SETTING_GROUPS.iter().find(|(start, _)| key.starts_with(start)).map(|(_, english)| get(language, english))
}

/// The category `id` names: itself, or the one a former category went into.
pub fn setting_category_home(id: &str) -> &str {
    FORMER_CATEGORIES.iter().find(|(former, _)| *former == id).map_or(id, |(_, home)| home)
}

pub(crate) struct Words {
    pub(crate) key: &'static str,
    pub(crate) category: &'static str,
    /// The English label.
    pub(crate) label: &'static str,
}

pub(crate) const fn words(key: &'static str, category: &'static str, label: &'static str) -> Words {
    Words { key, category, label }
}

/// One row for each setting. A new setting is added as a row at the end.
const SETTINGS: &[Words] = &[
    words("general.language", "general", "Auri language"),
    // NVDA's, and in its place there: after the language.
    words("general.show_exit_options", "general", "Show exit options when exiting Auri"),
    words("general.announce_start_and_exit", "general", "Announce when Auri starts and exits"),
    words("general.debug_log_folder", "general", "Folder for the debug log"),
    words("general.keep_display_on", "general", "Prevent display from turning off during say all or reading with braille"),
    // The check box of NVDA's speech viewer, with the words of its Turkish catalog.
    words("speech_viewer.show_at_startup", "general", "Show Speech Viewer on Startup"),
    // NVDA's updates, with the words of its Turkish catalog.
    words("update.auto_check", "general", "Automatically check for updates to Auri"),
    words("update.startup_notification", "general", "Notify for pending update on startup"),
    // NVDA's synthesizer, with the word of its Turkish catalog.
    words("speech.synthesizer", "speech", "Synthesizer"),
    words("speech.module", "speech", "Output module"),
    words("speech.language", "speech", "Language"),
    words("speech.rate", "speech", "Rate"),
    // NVDA's eSpeak NG settings, with the labels of its Turkish catalog.
    words("speech.rate_boost", "speech", "Rate boost"),
    words("keyboard.enabled", "keyboard", "Capture keys for Auri commands"),
    words("keyboard.auri_keys", "keyboard", "Select Auri Modifier Keys"),
    words("keyboard.layout", "keyboard", "Keyboard layout"),
    words("keyboard.echo", "keyboard", "Speak while typing"),
    words("presentation.context", "presentation", "Announce containers that are entered"),
    words("presentation.position", "presentation", "Report object position information"),
    words("presentation.description", "presentation", "Report object descriptions"),
    words("presentation.shortcut_keys", "presentation", "Report object shortcut keys"),
    words("presentation.progress_bar_output", "presentation", "Progress bar output"),
    words("presentation.dynamic_content", "presentation", "Report dynamic content changes"),
    words("presentation.terminal_programs", "presentation", "Read programs that draw the terminal's screen"),
    words("presentation.read_pages_on_load", "browse", "Automatic Say All on page load"),
    words("speech.voice", "speech", "Voice"),
    words("speech.variant", "speech", "Variant"),
    words("speech.pitch", "speech", "Pitch"),
    words("speech.inflection", "speech", "Inflection"),
    words("speech.volume", "speech", "Volume"),
    // NVDA's "Punctuation/symbol level", with the words of its Turkish catalog.
    words("speech.symbol_level", "speech", "Punctuation/symbol level"),
    words("speech.trust_voice_language", "speech", "Trust voice's language when processing characters and symbols"),
    // NVDA's list of extra symbol dictionaries, with the words of its Turkish catalog.
    words("speech.symbol_dictionaries", "speech", "Extra dictionaries for character and symbol processing"),
    // NVDA's voice settings, with the words of its Turkish catalog.
    words("speech.unicode_normalization", "speech", "Unicode normalization"),
    words("speech.report_normalized_for_character_navigation", "speech", "Report 'Normalized' when navigating by character"),
    words("speech.capital_pitch_change", "speech", "Capital pitch change percentage"),
    words("speech.say_cap_for_capitals", "speech", "Say cap before capitals"),
    words("speech.beep_for_capitals", "speech", "Beep for capitals"),
    words("speech.delayed_character_descriptions", "speech", "Delayed descriptions for characters on cursor movement"),
    words("speech.auto_language", "speech", "Automatic language switching (when supported)"),
    words("speech.auto_dialect", "speech", "Automatic dialect switching (when supported)"),
    words("keyboard.multiple_press_timeout", "keyboard", "Multiple key press timeout (ms)"),
    // NVDA's label, in the words of its Turkish catalog.
    words("keyboard.speak_command_keys", "keyboard", "Speak command keys"),
    words("keyboard.first_letter_navigation", "keyboard", "Go to items of lists by their first letters"),
    // NVDA's label, in the words of its Turkish catalog.
    words("keyboard.alert_for_spelling_errors", "keyboard", "Play sound for spelling errors while typing"),
    // NVDA's Review Cursor settings, with the labels of its Turkish catalog.
    words("review.follow_focus", "presentation", "Follow system focus"),
    words("review.follow_caret", "presentation", "Follow system caret"),
    words("review.simple_review_mode", "presentation", "Simple review mode"),
    // Document formatting of edited text: NVDA's labels and its Turkish catalog.
    words("formatting.font_name", "formatting", "Font name"),
    words("formatting.font_size", "formatting", "Font size"),
    words("formatting.font_attributes", "formatting", "Font attributes"),
    words("formatting.superscripts", "formatting", "Superscripts and subscripts"),
    words("formatting.colors", "formatting", "Colors"),
    words("formatting.style", "formatting", "Style"),
    words("formatting.spelling_errors", "formatting", "Spelling or grammar errors"),
    words("formatting.alignment", "formatting", "Alignment"),
    words("formatting.line_spacing", "formatting", "Line spacing"),
    words("formatting.paragraph_indentation", "formatting", "Paragraph indentation"),
    words("formatting.pages", "formatting", "Pages"),
    words("formatting.line_numbers", "formatting", "Line numbers"),
    words("formatting.links", "formatting", "Links"),
    words("formatting.comments", "formatting", "Comments"),
    words("formatting.after_cursor", "formatting", "Report formatting changes after the cursor"),
    // Tables and spell check: Orca's labels and its Turkish catalog (NVDA has no such settings).
    words("tables.spreadsheet_row", "formatting", "Speak full row in spreadsheets"),
    words("tables.spreadsheet_range", "formatting", "Always speak selected spreadsheet range"),
    words("spelling.spell_error", "formatting", "Spell error"),
    words("spelling.spell_suggestion", "formatting", "Spell suggestion"),
    words("spelling.present_context", "formatting", "Present context of error"),
    // Remote Access: NVDA's labels and its Turkish catalog.
    words("remote.enabled", "remote", "Enable Remote Access"),
    words("remote.confirm_disconnect_as_follower", "remote", "Confirm before disconnecting when controlled"),
    words("remote.mute_on_local_control", "remote", "Mute when controlling the local computer"),
    words("remote.autoconnect", "remote", "Automatically connect after Auri starts"),
    words("remote.mode", "remote", "Mode"),
    words("remote.server", "remote", "Server"),
    words("remote.host", "remote", "Host"),
    words("remote.port", "remote", "Port"),
    words("remote.key", "remote", "Key"),
    // NVDA's words and those of its Turkish catalog.
    words("general.use_during_sign_in", "general", "Use Auri during sign-in (requires administrator privileges)"),
];

/// The labels of the values a setting can be chosen from:
/// (setting, value, label). The value `""` is "not set". A
/// value without a row is shown as it is written.
const CHOICES: &[(&str, &str, &str)] = &[
    ("general.language", crate::SESSION, "User default"),
    ("keyboard.auri_keys", "insert", "Insert"),
    ("keyboard.auri_keys", "kp-insert", "Numpad insert"),
    ("keyboard.auri_keys", "capslock", "Caps lock"),
    ("keyboard.layout", "desktop", "desktop"),
    ("keyboard.layout", "laptop", "laptop"),
    ("keyboard.echo", "characters", "Characters"),
    ("keyboard.echo", "words", "Words"),
    ("keyboard.echo", "both", "Characters and words"),
    ("keyboard.echo", "none", "Off"),
    // NVDA's choices of progress bar output, in the words of its Turkish catalog.
    ("presentation.progress_bar_output", "off", "Off"),
    ("presentation.progress_bar_output", "speak", "Speak"),
    ("presentation.progress_bar_output", "beep", "Beep"),
    ("presentation.progress_bar_output", "both", "Speak and beep"),
    ("speech.symbol_level", "none", "none"),
    ("speech.symbol_level", "some", "some"),
    ("speech.symbol_level", "most", "most"),
    ("speech.symbol_level", "all", "all"),
    ("speech.symbol_dictionaries", "cldr", "Unicode Consortium data (including emoji)"),
    ("formatting.table_headers", "rows-and-columns", "Rows and columns"),
    ("formatting.table_headers", "rows", "Rows"),
    ("formatting.table_headers", "columns", "Columns"),
    ("formatting.table_headers", "off", "Off"),
    ("speech.synthesizer", "speech_dispatcher", "Speech Dispatcher"),
    ("speech.synthesizer", "espeak", "eSpeak NG"),
    ("speech.synthesizer", "eloquence", "Eloquence"),
    ("speech.module", "", "Default"),
    ("speech.voice", "", "Default"),
    ("speech.variant", "", "None"),
    ("remote.mode", "follower", "Allow this computer to be controlled"),
    ("remote.mode", "leader", "Control another computer"),
    ("remote.server", "existing", "Use existing"),
    ("remote.server", "local", "Host locally"),
];

/// The words of every setting, those kept beside their other words too.
pub(crate) fn rows() -> impl Iterator<Item = &'static Words> {
    [
        SETTINGS,
        crate::browse_settings::SETTINGS,
        crate::braille_settings::SETTINGS,
        crate::indent::SETTINGS,
        crate::mouse::SETTINGS,
        crate::curtain::SETTINGS,
        crate::controller::SETTINGS,
        crate::vision::SETTINGS,
        crate::recognition::SETTINGS,
        crate::ducking::DEVICE,
        crate::ducking::SETTINGS,
        crate::agent::SETTINGS,
        crate::math::SETTINGS,
        crate::eloquence::SETTINGS,
        crate::resources::SETTINGS,
        crate::said::SETTINGS,
    ]
    .into_iter()
    .flatten()
}

/// The labels of every setting's choices.
pub(crate) fn choices() -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str)> {
    [CHOICES, crate::eloquence::CHOICES, crate::braille_settings::CHOICES, crate::indent::CHOICES, crate::mouse::CHOICES, crate::controller::CHOICES, crate::ducking::CHOICES, crate::agent::CHOICES, crate::math::CHOICES, crate::resources::CHOICES, crate::said::CHOICES].into_iter().flatten()
}

fn row(key: &str) -> Option<&'static Words> {
    rows().find(|w| w.key == key)
}

/// The label of a setting. One that has no row is labelled by its key.
pub fn setting_label(language: Language, key: &str) -> String {
    row(key).map_or(key, |w| get(language, w.label)).to_string()
}

/// The description of a setting. `english` is the one it was defined
/// with, which is also what a language without words for it falls back to.
pub fn setting_description(language: Language, english: &str) -> String {
    translated(language, english).to_string()
}

/// The category of the settings window a setting is shown in. One that has
/// no row is shown in a category named like its section.
pub fn setting_category(key: &str) -> &str {
    row(key).map_or_else(|| key.split('.').next().unwrap_or(key), |w| w.category)
}

/// The words of a category of settings. An unknown one is said by its key.
pub fn setting_category_name(language: Language, category: &str) -> String {
    SETTING_CATEGORIES.iter().find(|(key, _)| *key == category).map_or(category, |(_, english)| get(language, english)).to_string()
}

/// The label of one of the values a setting can be chosen from.
pub fn choice_label(language: Language, key: &str, value: &str) -> String {
    if let Some(named) = Language::from_code(value).filter(|_| key == "general.language") {
        return named.named_in(language);
    }
    choices().find(|(k, v, _)| *k == key && *v == value).map_or(value, |(_, _, english)| get(language, english)).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn settings_are_labelled_with_the_words_of_the_catalog() {
        assert_eq!(setting_label(Turkish, "speech.rate"), "Hız");
        assert_eq!(setting_label(English, "speech.synthesizer"), "Synthesizer");
        assert_eq!(setting_label(Turkish, "speech.synthesizer"), "Sentezleyici");
        assert_eq!(choice_label(Turkish, "speech.synthesizer", "espeak"), "eSpeak NG");
        assert_eq!(setting_label(Turkish, "keyboard.layout"), "Klavye düzeni");
        assert_eq!(choice_label(Turkish, "keyboard.layout", "desktop"), "masa üstü");
        assert_eq!(choice_label(Turkish, "keyboard.layout", "laptop"), "dizüstü");
        assert_eq!(setting_category_name(Turkish, setting_category("presentation.position")), "Nesneler ve Auri İmleci");
        assert_eq!(setting_group_name(Turkish, "mouse.tracking"), Some("Fare"));
        assert_eq!(setting_group_name(English, "keyboard.controller_dead_zone"), Some("Game Controllers"));
        assert_eq!(setting_group_name(English, "keyboard.layout"), None);
        assert_eq!(setting_category_home("mouse"), "keyboard");
        assert_eq!(setting_category_home("speech"), "speech");
        assert!(FORMER_CATEGORIES.iter().all(|(former, home)| setting_category(former) == *former && SETTING_CATEGORIES.iter().any(|(key, _)| key == home)));
        assert_eq!(setting_category_name(Turkish, setting_category("presentation.read_pages_on_load")), "Tarama Kipi");
        assert_eq!(setting_description(English, "How fast."), "How fast.");
        assert!(setting_description(Turkish, "How fast Auri speaks, from -100 (slowest) to 100 (fastest).").contains("hız"));
    }

    #[test]
    fn a_setting_without_words_falls_back_to_its_key_and_its_section() {
        assert_eq!(setting_label(Turkish, "later.thing"), "later.thing");
        assert_eq!(setting_category("later.thing"), "later");
        assert_eq!(setting_category_name(English, "later"), "later");
        assert_eq!(setting_description(Turkish, "English words."), "English words.");
        assert_eq!(choice_label(Turkish, "speech.module", "espeak-ng"), "espeak-ng");
    }

    #[test]
    fn every_row_names_a_listed_category_and_no_setting_twice() {
        let all: Vec<&Words> = rows().collect();
        for (i, w) in all.iter().enumerate() {
            assert!(SETTING_CATEGORIES.iter().any(|(key, _)| *key == w.category), "{}", w.key);
            assert!(!w.label.is_empty(), "{}", w.key);
            assert!(all[i + 1..].iter().all(|o| o.key != w.key), "{} twice", w.key);
        }
    }
}
