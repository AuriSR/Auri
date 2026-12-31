//! Auri's own wording, per language.
//!
//! The rules (docs/developer/configuration-and-localization.md): one complete message per announcement, never pieces
//! of translated text glued together; every count has the form its language
//! needs; no grammatical suffix is attached to a value that is put into a
//! message, so messages are phrased for the value to stand alone; messages
//! are known in code by a stable key, not by their English text; case is
//! changed only here, by the rules of the language.
//!
//! The English wording stands in this crate. The other languages are in the
//! folder `po/` of the repository, one file for each, which `catalog` looks
//! the English text up in (docs/developer/translating.md).
#![forbid(unsafe_code)]

mod addons;
mod agent;
mod braille_input;
mod braille_settings;
mod browse_settings;
pub mod catalog;
mod chars;
mod commands;
mod controller;
mod curtain;
mod ducking;
mod eloquence;
mod indent;
mod key_helper;
mod keys;
mod languages;
mod math;
mod messages;
mod window_text;
mod wine_prefixes;
mod wine_window;
mod mouse;
mod office;
pub mod plural;
pub mod po;
mod profiles;
mod recognition;
mod remote;
mod resources;
mod said;
mod settings;
mod spoken;
pub mod template;
mod terminal;
mod ui;
mod updates;
mod vision;

pub use addons::{addon_permission, addon_ui, AddonState, AddonUi};
pub use agent::{agent_approval, agent_text, agent_ui, AgentFailure, AgentMessage, AgentStep, AgentUi};
pub use braille_input::{braille_input_text, BrailleInputMessage, BrailleKeyDoes};
pub use chars::{capital, normalized};
pub use commands::{category_name, command_description, command_name};
pub use curtain::{curtain_text, CurtainMessage};
pub use ducking::ducking_not_supported;
pub use indent::{indent_text, whitespace_name, IndentMessage};
pub use key_helper::{key_helper_text, KeyHelperMessage};
pub use keys::{display_source, gesture_display, gesture_source, key_name};
pub use languages::language_name;
pub use math::{math_text, MathMessage};
pub use window_text::{unnamed_window, window_text, WindowText};
pub use updates::{update_ui, UpdateUi};
pub use wine_prefixes::{wine_ui, WineUi};
pub use wine_window::{wine_window_text, WineWindow};
pub use messages::{text, Message};
pub use mouse::{mouse_text, same_shape, MouseMessage};
pub use office::{color_name, office_text, Align, OfficeMessage, Position};
pub use profiles::{normal_configuration, profile_command_description, profile_text, profile_ui, ProfileMessage, ProfileUi};
pub use recognition::{recognition_language_name, recognition_text, RecognitionMessage};
pub use remote::{remote_text, remote_ui, RemoteMessage, RemoteUi};
pub use resources::{
    resource_report, resource_text, Filesystem, FilesystemPlace, Gpu, ResourceMessage, ResourceReport, ResourceUnits, SizeNotation, Usage, WifiConnection,
    WifiSecurity,
};
pub use said::{said_text, Said};
pub use catalog::{faults, get, translations, use_translations, TRANSLATIONS_ENV};
pub use settings::{choice_label, setting_category, setting_category_home, setting_category_name, setting_group_name, setting_description, setting_label, SETTING_CATEGORIES};
pub use spoken::{Language, LANGUAGE_CHOICES, SESSION};
pub use terminal::{known_column_name, terminal_text, TerminalMessage, KNOWN_COLUMNS};
pub use ui::{ui, Ui};

/// `text` in capitals, by the rules of `language`. Turkish has two letters
/// where English has one: i becomes İ, and ı becomes I.
pub fn uppercase(language: Language, text: &str) -> String {
    match language {
        Language::Turkish => text
            .chars()
            .flat_map(|c| match c {
                'i' => vec!['İ'],
                'ı' => vec!['I'],
                other => other.to_uppercase().collect(),
            })
            .collect(),
        _ => text.to_uppercase(),
    }
}

/// `text` in small letters, by the rules of `language`: in Turkish, I becomes
/// ı and İ becomes i.
pub fn lowercase(language: Language, text: &str) -> String {
    match language {
        Language::Turkish => text
            .chars()
            .flat_map(|c| match c {
                'I' => vec!['ı'],
                'İ' => vec!['i'],
                other => other.to_lowercase().collect(),
            })
            .collect(),
        _ => text.to_lowercase(),
    }
}
