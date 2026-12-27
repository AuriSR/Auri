//! The messages of the configuration methods: describing and changing the
//! settings and the keyboard shortcuts. All of them need the `configure`
//! tier, which only Auri's own interface is granted.
//!
//! As everywhere in the protocol, a field that may be absent is optional
//! and a reader ignores what it does not know.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Something with a stable name and the words shown for it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Labelled {
    pub id: String,
    pub label: String,
}

/// One setting, as `config.describe` describes it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SettingInfo {
    /// `section.name`. Stable, never localized.
    pub key: String,
    /// The category of the settings window it is shown in (an `id` of `categories`).
    pub category: String,
    /// "bool", "integer", "word", "name", "choice" or "choices". A reader
    /// that does not know a kind shows the setting as text it cannot change.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    /// What a "choice" or "choices" setting can be set to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Labelled>,
    /// What it can be set to is not fixed: `config.choices` lists it, and
    /// the list may depend on other settings (named in `depends_on`).
    #[serde(default)]
    pub dynamic: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    /// A bool, an integer, a text, a list of texts, or null for "not set".
    pub default: Value,
    pub value: Value,
    pub label: String,
    pub description: String,
    /// A change is in force only after Auri is started again.
    #[serde(default)]
    pub restart: bool,
    /// The setting can be changed only while each of these settings has the
    /// value given (NVDA's controls that a check box or a choice enables):
    /// see [`requirement_met`] for a list of values, or a value it must not have.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<(String, Value)>,
    /// The name of the group of its category it is shown in, in the
    /// language of the description; empty when it is in none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
}

/// Whether `value`, that of a setting another requires, is what that one
/// requires of it (`wanted`, from [`SettingInfo::requires`]): a value is
/// met by that value; a list by any of its values; `{"not": value}` by any
/// value but that one (NVDA's controls enabled while a choice is not "off");
/// `{"one_of": values}` by any of them, as a list, but the setting is not
/// shown while it is not met, as one that requires a single choice.
pub fn requirement_met(value: &Value, wanted: &Value) -> bool {
    match wanted {
        Value::Array(any) => any.contains(value),
        Value::Object(not) if not.len() == 1 && not.contains_key("not") => not.get("not") != Some(value),
        Value::Object(any) if any.len() == 1 && any.contains_key("one_of") => any["one_of"].as_array().is_some_and(|any| any.contains(value)),
        exact => exact == value,
    }
}

/// Result of `config.describe`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ConfigDescription {
    pub settings: Vec<SettingInfo>,
    /// The categories, in the order they are listed.
    pub categories: Vec<Labelled>,
    /// The language of Auri's own words: "en", "tr".
    pub language: String,
    /// Auri's version.
    #[serde(default)]
    pub version: String,
    /// The configuration profile the settings are those of, and a change
    /// goes into; `None`: the normal configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The categories whose settings are the whole of Auri's, never a
    /// profile's: changed, they go into the normal configuration (NVDA's
    /// General and Remote Access).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base_only_categories: Vec<String>,
    /// Updates of this Auri; `None`: it is not updated from its releases
    /// (built from the source, packed by somebody else, or in secure mode),
    /// and the menu offers nothing of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updates: Option<Updates>,
    /// Auri is in secure mode, as on the login screen: its menu offers none
    /// of what NVDA blocks there, and nothing is saved.
    #[serde(default)]
    pub secure: bool,
}

/// What the menu needs to know of updates.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Updates {
    /// The version of the update that was downloaded and waits to be installed.
    #[serde(default)]
    pub pending: Option<String>,
}

/// `config.set` parameters: the settings to change, by key.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ConfigSet {
    pub values: BTreeMap<String, Value>,
}

/// What was wrong with one setting.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingProblem {
    /// Empty when the file as a whole is meant.
    pub key: String,
    pub message: String,
}

/// Result of `config.set` and `config.reset`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigSetResult {
    /// False when a value was refused: then nothing at all was changed.
    pub applied: bool,
    /// True when the configuration file holds the new values.
    #[serde(default)]
    pub saved: bool,
    /// Values that were refused (`applied` is false), or what went wrong
    /// while applying and saving (`applied` is true).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<SettingProblem>,
}

/// Result of `synthesizer.choose`, whose parameters are those of `config.set`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SynthesizerChosen {
    /// The synthesizer the settings name speaks now. False when it could not
    /// start: nothing was changed.
    pub loaded: bool,
    /// What `config.set` says of the settings; where the synthesizer could
    /// not start, only whether a value was refused.
    pub done: ConfigSetResult,
}

/// `config.choices` parameters.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ConfigChoices {
    pub key: String,
    /// Values of other settings as the user has them in the window, not yet
    /// applied: the voices are listed for the synthesizer given here.
    #[serde(default)]
    pub given: BTreeMap<String, Value>,
}

/// Result of `config.choices`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ChoiceList {
    pub choices: Vec<Labelled>,
    /// True when there were more than could be listed.
    #[serde(default)]
    pub more: bool,
}

/// One command, as `keymap.describe` describes it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapCommand {
    pub id: String,
    /// An `id` of `categories`.
    pub category: String,
    pub name: String,
    pub description: String,
    /// Shown in the window of input gestures. Not a command whose keys are
    /// only the moving keys of a mode, as NVDA lists none of its caret's.
    #[serde(default = "listed")]
    pub listed: bool,
}

fn listed() -> bool {
    true
}

/// `keymap.describe` parameters. The commands come in pieces that fit a message.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapDescribe {
    /// How many commands to skip: `next` of the piece before.
    #[serde(default)]
    pub offset: usize,
}

/// Result of `keymap.describe`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapDescription {
    pub commands: Vec<KeymapCommand>,
    /// Where the next piece starts; absent after the last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
    pub categories: Vec<Labelled>,
    /// The keyboard layout in use: "desktop" or "laptop".
    pub layout: String,
    pub language: String,
}

/// One change the user made to the shortcuts: as it is kept in the file.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapChange {
    /// The shortcut in its text form, as `auri+shift+k`.
    pub gesture: String,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// The group of plain keys it belongs to; absent for a shortcut with the Auri key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// It takes a built-in shortcut away instead of adding one.
    #[serde(default)]
    pub unbind: bool,
}

/// One shortcut that is in force.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct BindingInfo {
    pub command: String,
    pub gesture: String,
    /// The layout it is in force in; absent for every layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// The user added it. Left out when not: most are built in, and the
    /// whole list goes in one message.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub user: bool,
    /// False for a shortcut that cannot be removed or changed.
    #[serde(default)]
    pub editable: bool,
}

/// A change to try on a list of changes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum KeymapEdit {
    /// Give a shortcut to a command.
    Add {
        gesture: String,
        command: String,
        #[serde(default)]
        layout: Option<String>,
        /// Take it from the command that has it. Without this, a shortcut
        /// that is taken is reported and nothing changes.
        #[serde(default)]
        reassign: bool,
    },
    /// Take a shortcut from a command, as it is listed.
    Remove {
        gesture: String,
        command: String,
        #[serde(default)]
        layout: Option<String>,
        #[serde(default)]
        layer: Option<String>,
    },
}

/// `keymap.preview` parameters: nothing is saved or put in force.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapPreview {
    /// The changes to start from; absent: the ones that are saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entries: Option<Vec<KeymapChange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit: Option<KeymapEdit>,
}

/// What came of the edit of a `keymap.preview`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct EditOutcome {
    /// "done", "taken" (another command has the shortcut; see `command`)
    /// or "refused" (see `reason`).
    pub kind: String,
    /// The command that has the shortcut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// "needs-auri", "read-only", "same-command" or "invalid".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Result of `keymap.preview`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapPreviewResult {
    /// The changes, with the edit made when it could be.
    pub entries: Vec<KeymapChange>,
    /// Every shortcut that would be in force with them.
    pub bindings: Vec<BindingInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<EditOutcome>,
}

/// `keymap.set` parameters: the user's changes, replacing those there were.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapSet {
    pub entries: Vec<KeymapChange>,
}

/// Result of `keymap.set` and `keymap.reset`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapSetResult {
    /// False when an entry was refused: then nothing at all was changed.
    pub applied: bool,
    #[serde(default)]
    pub saved: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

/// `keymap.capture` parameters.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapCapture {
    /// How long to wait for the shortcut. Default 20000; at most [`MAX_CAPTURE_MS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}

/// The longest `keymap.capture` holds the keyboard, in milliseconds.
pub const MAX_CAPTURE_MS: u64 = 25_000;

/// Result of `keymap.capture`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapCaptured {
    /// "gesture", "cancelled" (Escape), "timeout", "unusable" (a key that
    /// has no name in a shortcut) or "unavailable" (the keyboard could not
    /// be held).
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gesture: Option<String>,
}
