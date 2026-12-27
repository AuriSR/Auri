//! What Auri and an add-on say to each other.
//!
//! An add-on is a program Auri starts. They talk over the add-on's standard
//! input (Auri to the add-on) and standard output (the add-on to Auri):
//! JSON-RPC 2.0, one message a line, as Auri's control protocol is. Either
//! side asks (a request, which carries an `id` and is answered) and tells
//! (a notification, which is not).
//!
//! Within one version of the interface ([`API`]) changes only add: new
//! methods, new optional fields. Both sides ignore fields they do not know.

mod asks;
mod events;
mod things;

pub use asks::*;
pub use events::{Event, EventNote};
pub use things::*;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The version of the add-on interface this crate speaks.
pub const API: u32 = 1;
/// The oldest version of the interface an Auri of this version still runs
/// add-ons of (NVDA's `BACK_COMPAT_TO`).
pub const API_BACK_COMPAT_TO: u32 = 1;
/// The longest message, in bytes, either side accepts.
pub const MAX_LINE: usize = 64 * 1024;

/// The names of the methods.
pub mod method {
    /// Auri asks: the first message. Answered with a [`super::Registration`].
    pub const INITIALIZE: &str = "initialize";
    /// Auri tells: one of the add-on's commands was asked for ([`super::CommandCall`]).
    pub const COMMAND: &str = "command";
    /// Auri tells: something happened ([`super::EventNote`]).
    pub const EVENT: &str = "event";
    /// Auri tells: the add-on's settings are these now ([`super::SettingsChanged`]).
    pub const SETTINGS: &str = "settings";
    /// Auri tells: end now.
    pub const SHUTDOWN: &str = "shutdown";

    /// The add-on tells: say this ([`super::Say`]).
    pub const SAY: &str = "say";
    /// The add-on tells: show this on the braille display ([`super::Text`]).
    pub const BRAILLE: &str = "braille";
    /// The add-on tells: play a tone ([`super::Beep`]).
    pub const BEEP: &str = "beep";
    /// The add-on tells: stop speaking.
    pub const STOP_SPEECH: &str = "stop-speech";
    /// The add-on tells: write this into Auri's log ([`super::Text`]).
    pub const LOG: &str = "log";
    /// The add-on asks: what has the focus ([`super::FocusAnswer`]).
    pub const FOCUS: &str = "focus";
    /// The add-on asks: the text on the clipboard ([`super::ClipboardAnswer`]).
    pub const CLIPBOARD_GET: &str = "clipboard.get";
    /// The add-on asks: put this text on the clipboard ([`super::Text`]; [`super::Done`]).
    pub const CLIPBOARD_SET: &str = "clipboard.set";
    /// The add-on asks: run one of Auri's commands ([`super::CommandCall`]; [`super::Done`]).
    pub const COMMAND_RUN: &str = "command.run";
    /// The add-on asks: keep this value of one of its settings ([`super::SettingSet`]; [`super::Done`]).
    pub const SETTING_SET: &str = "setting.set";
    /// The add-on asks: show this text in a window to read at leisure ([`super::ShowMessage`]; [`super::Done`]).
    pub const MESSAGE: &str = "message";

    /// The add-on asks: an object ([`super::ObjectGet`]; [`super::FocusAnswer`]).
    pub const OBJECT_GET: &str = "object.get";
    /// The add-on asks: the objects one holds ([`super::ChildrenGet`]; [`super::ChildrenAnswer`]).
    pub const OBJECT_CHILDREN: &str = "object.children";
    /// The add-on asks: do this to an object ([`super::ObjectAct`]; [`super::Done`]).
    pub const OBJECT_ACT: &str = "object.act";
    /// The add-on asks: a part of a text ([`super::TextGet`]; [`super::TextAnswer`]).
    pub const TEXT_GET: &str = "text.get";
    /// The add-on asks: put the caret here ([`super::CaretSet`]; [`super::Done`]).
    pub const TEXT_SET_CARET: &str = "text.set-caret";
    /// The add-on asks: write this into a text ([`super::TextInsert`]; [`super::Done`]).
    pub const TEXT_INSERT: &str = "text.insert";
    /// The add-on asks: press this key for the user ([`super::KeysSend`]; [`super::Done`]).
    pub const KEYS_SEND: &str = "keys.send";
    /// The add-on asks: type this text for the user ([`super::Text`]; [`super::Done`]).
    pub const KEYS_TYPE: &str = "keys.type";
    /// The add-on asks: give it every key pressed, or stop that ([`super::KeysHold`]; [`super::Done`]).
    pub const KEYS_HOLD: &str = "keys.hold";
    /// The add-on asks: one of Auri's own settings ([`super::ConfigGet`]; [`super::ConfigAnswer`]).
    pub const CONFIG_GET: &str = "config.get";
    /// The add-on asks: change one of Auri's own settings ([`super::ConfigSet`]; [`super::Done`]).
    pub const CONFIG_SET: &str = "config.set";
    /// The add-on asks: show a window that asks the user something ([`super::Dialog`]; [`super::Done`]).
    pub const DIALOG: &str = "dialog";
    /// Auri tells: what the user answered in such a window ([`super::DialogAnswer`]).
    pub const ANSWER: &str = "answer";
    /// The add-on asks: how Auri is working now ([`super::Status`]).
    pub const STATUS: &str = "status";
    /// The add-on asks: say things otherwise by these rules ([`super::SpeechRules`]; [`super::Done`]).
    pub const SPEECH_RULES: &str = "speech.rules";
    /// Auri asks: this is about to be said ([`super::SpeechFilter`]; [`super::SpeechFiltered`]).
    pub const SPEECH_FILTER: &str = "speech.filter";
}

/// What an add-on may be allowed, as its manifest asks (`permissions`).
/// Speaking, braille, tones, its own commands and its own settings need none.
pub mod permission {
    /// What has the focus, which window is in front, which application.
    pub const SCREEN: &str = "screen";
    /// What Auri says.
    pub const SPEECH: &str = "speech";
    /// The text on the clipboard, read and replaced.
    pub const CLIPBOARD: &str = "clipboard";
    /// Running Auri's own commands.
    pub const COMMANDS: &str = "commands";
    /// Acting on what is on the screen: activating an object, moving the
    /// focus and the caret, writing into a text.
    pub const CONTROL: &str = "control";
    /// The keyboard: what the user types, pressing keys for the user, and
    /// holding the keyboard to be given every key.
    pub const KEYS: &str = "keys";
    /// Auri's own settings, read and changed.
    pub const SETTINGS: &str = "settings";
    /// Every permission there is.
    pub const ALL: &[&str] = &[SCREEN, SPEECH, CLIPBOARD, COMMANDS, CONTROL, KEYS, SETTINGS];
}

/// The kinds of events, as [`EventSub::kind`] names them.
pub mod event {
    pub const FOCUS: &str = "focus";
    pub const WINDOW: &str = "window";
    pub const APPLICATION: &str = "application";
    pub const SPOKEN: &str = "spoken";
    pub const CHANGED: &str = "changed";
    pub const CARET: &str = "caret";
    pub const SELECTION: &str = "selection";
    pub const TYPED: &str = "typed";
    pub const ANNOUNCEMENT: &str = "announcement";
    pub const MODE: &str = "mode";
    pub const LOCKED: &str = "locked";
    pub const CONFIGURED: &str = "configured";
    pub const KEY: &str = "key";
    /// Every kind, with the permission it needs (none when empty).
    pub const ALL: &[(&str, &str)] = &[
        (FOCUS, super::permission::SCREEN),
        (WINDOW, super::permission::SCREEN),
        (APPLICATION, super::permission::SCREEN),
        (SPOKEN, super::permission::SPEECH),
        (CHANGED, super::permission::SCREEN),
        (CARET, super::permission::SCREEN),
        (SELECTION, super::permission::SCREEN),
        (TYPED, super::permission::KEYS),
        (ANNOUNCEMENT, super::permission::SCREEN),
        (MODE, super::permission::SCREEN),
        (LOCKED, ""),
        (CONFIGURED, ""),
        (KEY, super::permission::KEYS),
    ];
}

/// One line: a request (`method` and `id`), a notification (`method`
/// alone), or an answer (`id` with `result` or `error`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Message {
    pub jsonrpc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub params: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<WireError>,
}

impl Message {
    fn empty() -> Message {
        Message { jsonrpc: "2.0".into(), id: None, method: None, params: Value::Null, result: None, error: None }
    }

    pub fn request(id: u64, method: &str, params: Value) -> Message {
        Message { id: Some(id), method: Some(method.into()), params, ..Message::empty() }
    }

    pub fn notification(method: &str, params: Value) -> Message {
        Message { method: Some(method.into()), params, ..Message::empty() }
    }

    pub fn answer(id: u64, result: Value) -> Message {
        Message { id: Some(id), result: Some(result), ..Message::empty() }
    }

    pub fn refusal(id: u64, error: WireError) -> Message {
        Message { id: Some(id), error: Some(error), ..Message::empty() }
    }

    /// The message as its line, without the line break. `None` when it is
    /// longer than a line may be.
    pub fn line(&self) -> Option<String> {
        serde_json::to_string(self).ok().filter(|line| line.len() < MAX_LINE)
    }

    /// The message a line holds; `None` when the line is no message.
    pub fn parse(line: &str) -> Option<Message> {
        let message: Message = serde_json::from_str(line.trim()).ok()?;
        (message.jsonrpc == "2.0" && (message.method.is_some() || message.id.is_some())).then_some(message)
    }
}

/// Why a request was refused.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct WireError {
    /// Stable: `denied` (the manifest does not ask for the permission),
    /// `unavailable` (not possible now), `invalid` (not understood), `busy`.
    pub kind: String,
    pub message: String,
}

impl WireError {
    pub fn new(kind: &str, message: impl Into<String>) -> WireError {
        WireError { kind: kind.into(), message: message.into() }
    }
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.kind)
    }
}

/// `initialize`: what Auri tells an add-on as it starts it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Initialize {
    /// The newest version of the interface this Auri speaks.
    pub api: u32,
    /// Auri's version.
    pub auri: String,
    /// The language of Auri's own words: `en`, `tr`.
    pub language: String,
    /// The add-on's identifier, as its manifest names it.
    pub id: String,
    /// Where the add-on is installed.
    pub dir: String,
    /// Where the add-on keeps files of its own: a folder that stays when
    /// the add-on is updated, and goes when it is removed. Empty from an
    /// Auri that has none.
    #[serde(default)]
    pub data: String,
    /// The values of the add-on's settings the user changed; the others are at their defaults.
    #[serde(default)]
    pub settings: BTreeMap<String, Value>,
}

/// The answer to `initialize`: what the add-on brings.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Registration {
    /// The version of the interface the add-on was built for.
    pub api: u32,
    #[serde(default)]
    pub commands: Vec<CommandDecl>,
    #[serde(default)]
    pub events: Vec<EventSub>,
    #[serde(default)]
    pub settings: Vec<SettingDecl>,
    /// The add-on is to be asked before Auri says something (`speech.filter`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub speech_filter: bool,
}

/// One command of an add-on.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandDecl {
    /// Its name among the add-on's commands: lower case ASCII letters, digits and `-`.
    pub id: String,
    /// What the window of input gestures calls it, in Auri's language.
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The keys it comes with, each with the Auri key (`auri+shift+h`). A
    /// key something else has already is left to that; the user can give
    /// the command another in the window of input gestures.
    #[serde(default)]
    pub gestures: Vec<String>,
    /// The applications it is a command in; empty: in every one.
    #[serde(default)]
    pub apps: Vec<String>,
}

/// One kind of event an add-on wants to be told of.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct EventSub {
    /// One of [`event`].
    pub kind: String,
    /// Only while the focus is in one of these applications; empty: always.
    #[serde(default)]
    pub apps: Vec<String>,
}

/// One setting of an add-on, as Auri's window shows and keeps it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SettingDecl {
    /// Lower case ASCII letters, digits, `-` and `_`.
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(flatten)]
    pub kind: SettingKind,
    pub default: Value,
}

/// What a setting holds.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SettingKind {
    /// On or off.
    Toggle,
    /// One of a few values.
    Choice { choices: Vec<Choice> },
    /// A whole number between two bounds, both included.
    Number { min: i64, max: i64 },
    /// A number with `places` digits after the point. The bounds are
    /// written without the point: with one place, 5 to 20 is 0.5 to 2.0.
    Decimal { min: i64, max: i64, places: u8 },
    /// A line of text.
    Text,
}

/// One value a setting of several can have, and the words for it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// `command`, and `command.run`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CommandCall {
    pub id: String,
    /// How many times its key was pressed quickly; from 1.
    #[serde(default = "one")]
    pub repeat: u8,
}

fn one() -> u8 {
    1
}

/// Whether something scoped to `apps` holds in `application`: everywhere
/// when `apps` is empty, else where the names are the same but for case.
pub fn in_apps(apps: &[String], application: &str) -> bool {
    apps.is_empty() || apps.iter().any(|a| a.to_lowercase() == application.to_lowercase())
}

/// Whether `id` can name an add-on or one of its commands: lower case ASCII
/// letters, digits and `-`, beginning with a letter, at most 48 characters.
pub fn is_identifier(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && id.len() <= 48
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.ends_with('-')
}

#[cfg(test)]
mod tests;
