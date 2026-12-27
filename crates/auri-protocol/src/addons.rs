//! Add-ons, as Auri's Add-ons window and the `auri addon` commands ask for
//! and change them. An add-on is known by its identifier, which is also the
//! name of the directory it is installed in.
//!
//! Describing, installing, removing and changing need the `configure` tier,
//! which only Auri's own interface is granted. Two methods are of the
//! `basic` tier, for the `auri addon` commands of the same user:
//! `addons.rescan`, after they changed what is installed, and
//! `addons.open`, which only brings up the window that asks the user.
//!
//! Whatever an add-on says of itself (its name, its description, the names
//! of its commands and settings) comes from the add-on: untrusted.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// What an add-on is doing.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AddonStatus {
    /// It runs.
    #[default]
    Enabled,
    /// The user disabled it.
    Disabled,
    /// It cannot run in this Auri (see [`AddonProblem`]).
    Incompatible,
    /// It could not be started, or stopped working.
    Failed,
    /// It is enabled, and no add-on runs (Auri was started without add-ons).
    NotRunning,
}

/// Why an add-on does not run.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum AddonProblem {
    /// It needs at least this version of Auri.
    NeedsNewerAuri { minimum: String },
    /// It was made for a newer add-on interface than this Auri has.
    NeedsNewerInterface,
    /// It was made for an add-on interface this Auri no longer has.
    TooOld,
    /// It brings no program for this computer's processor.
    NoProgram { processor: String },
    /// Its program could not be started, or did not answer: the technical words, for the curious.
    DidNotStart { why: String },
    /// It ran, and ended by itself.
    Stopped,
}

/// A command an add-on brings.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonCommandInfo {
    /// The command's identifier among Auri's: `addon:<add-on>:<command>`.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The keys the add-on proposes for it.
    #[serde(default)]
    pub gestures: Vec<String>,
    /// The applications it works in; empty: everywhere.
    #[serde(default)]
    pub apps: Vec<String>,
}

/// One add-on, as the Add-ons window lists it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default)]
    pub status: AddonStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<AddonProblem>,
    /// What it asked to be allowed (`screen`, `speech`, `clipboard`, `commands`).
    #[serde(default)]
    pub permissions: Vec<String>,
    /// The commands it brings, while it runs.
    #[serde(default)]
    pub commands: Vec<AddonCommandInfo>,
    /// It has settings the user can change (while it runs).
    #[serde(default)]
    pub has_settings: bool,
    /// It brings documentation.
    #[serde(default)]
    pub has_help: bool,
    /// What changed in this version, in its own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
}

/// Result of `addons.describe`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonsDescription {
    /// Every add-on installed, by name.
    #[serde(default)]
    pub addons: Vec<AddonInfo>,
    /// No add-on runs: Auri was started without add-ons. What is changed
    /// here takes effect when Auri is started with them again.
    #[serde(default)]
    pub all_disabled: bool,
}

/// Parameters of `addons.inspect`, `addons.install` and `addons.open`: the
/// file of a bundle. `None` (not for `addons.open`): the one `addons.open`
/// was last asked to show.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonPath {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// Parameters of `addons.install`: the file that was looked into, and the
/// add-on the user was asked about. When the file holds another by now
/// (its identifier or version differs), nothing is installed.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonInstall {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Result of `addons.rescan`: the directory this Auri keeps its add-ons in.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonsKept {
    pub dir: String,
}

/// Result of `addons.inspect`: what installing a bundle would bring.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonInspection {
    /// The file that was looked at.
    pub path: String,
    /// The add-on in it. Its status is `incompatible`, with the problem,
    /// when it cannot be installed here.
    pub addon: AddonInfo,
    /// The version of this add-on that is installed now, if one is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed: Option<String>,
    /// The version in the file is older than the one installed.
    #[serde(default)]
    pub older: bool,
}

/// Parameters that name one add-on.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonId {
    pub id: String,
}

/// Parameters of `addons.set-enabled`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonEnabled {
    pub id: String,
    pub enabled: bool,
}

/// What kind of setting one of an add-on's is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AddonSettingKind {
    /// On or off.
    #[default]
    Toggle,
    /// One of `choices`.
    Choice,
    /// A whole number from `min` to `max`.
    Number,
    /// A number with `places` digits after the point; `min` and `max` are written without the point.
    Decimal,
    /// A line of text.
    Text,
}

/// One value a setting that is a choice can have.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonChoice {
    pub value: String,
    pub label: String,
}

/// One setting of an add-on, with its value.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AddonSetting {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
    pub kind: AddonSettingKind,
    #[serde(default)]
    pub choices: Vec<AddonChoice>,
    #[serde(default)]
    pub min: i64,
    #[serde(default)]
    pub max: i64,
    /// Of a decimal number: how many digits come after the point.
    #[serde(default)]
    pub places: u8,
    pub value: Value,
    pub default: Value,
}

/// Result of `addons.settings-describe`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AddonSettings {
    pub id: String,
    /// The add-on's name, for the title of the window.
    pub name: String,
    #[serde(default)]
    pub settings: Vec<AddonSetting>,
}

/// Parameters of `addons.settings-set`: the values of the settings named.
/// The others stay as they are.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AddonSettingsSet {
    pub id: String,
    pub values: BTreeMap<String, Value>,
}

/// Result of a change: the add-on as it is now, and what could not be done.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonChanged {
    /// The add-on after the change; `None` when it was removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addon: Option<AddonInfo>,
    /// Some of its commands were left without a key, because the keys it
    /// proposes are taken.
    #[serde(default)]
    pub unbound: Vec<String>,
}

/// Result of `addons.help`: whether the add-on's documentation was shown.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonHelp {
    pub shown: bool,
}

/// What a window an add-on asks the user something in asks for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AddonDialogKind {
    /// One of `buttons`.
    #[default]
    Question,
    /// A line of text, which starts as `value`; `secret` hides it.
    Prompt,
    /// One of `items`.
    Choice,
}

/// Result of `addons.dialog`: what an add-on asks the user. All of its
/// words are the add-on's own.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonDialog {
    /// Names the question when it is answered.
    pub id: u64,
    /// The name of the add-on that asks.
    pub addon: String,
    pub title: String,
    #[serde(default)]
    pub text: String,
    pub kind: AddonDialogKind,
    #[serde(default)]
    pub buttons: Vec<String>,
    #[serde(default)]
    pub items: Vec<String>,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub secret: bool,
}

/// Params of `addons.dialog-answer`: the button, the text or the item
/// chosen; none of them when the user closed the window.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AddonDialogAnswer {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<u32>,
}
