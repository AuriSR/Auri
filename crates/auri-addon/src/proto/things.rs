//! What the messages carry: what an add-on tells Auri and asks it, and what Auri answers.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Something on the screen, as Auri knows it. All of it is what an
/// application says of itself.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Object {
    pub name: String,
    /// What it is, in lower case with `-` (`button`, `check-box`, `menu-item`); empty when unknown.
    #[serde(default)]
    pub role: String,
    /// Its states, in lower case with `-` (`checked`, `expanded`, `focused`).
    #[serde(default)]
    pub states: Vec<String>,
    /// What it holds or shows as its value. Never that of a field that may hold a password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default)]
    pub description: String,
    /// The name of the application it belongs to.
    #[serde(default)]
    pub application: String,
    /// The level of a heading or of an item of a tree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// Its place among its like, and how many there are: (2, 5) is "2 of 5".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<(u32, u32)>,
    /// The key that operates it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// Where it is on the screen. The answers to `focus` and `object.get`
    /// have it (those of `object.children` do not), and only where the
    /// application tells where it is: under Wayland most do not know where
    /// their windows are. A place a toolkit tells in its window only
    /// (GTK 4) is moved by where the window is, in an X session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Bounds>,
    /// By which the add-on names this object when it asks more of it: the
    /// objects around it, its text, or to act on it. 0 when it cannot be
    /// named. It stands for the object while the add-on runs and the
    /// object is there.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub handle: u64,
    /// How many objects it holds.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub children: u32,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// A rectangle of the screen, in pixels from its top left corner.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// `say`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Say {
    pub text: String,
    /// `queued` (after what is being said), `next` (after the sentence being
    /// said, before the rest) or `now` (cutting off what is being said).
    #[serde(default)]
    pub priority: SayPriority,
}

/// When what an add-on says is said.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SayPriority {
    #[default]
    Queued,
    Next,
    Now,
}

/// `braille`, `log`, `clipboard.set`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub text: String,
}

/// `beep`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Beep {
    pub hz: f64,
    pub ms: u32,
    /// How loud, from 0 to 1; without it, as loud as Auri's own beeps (0.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
}

/// The answer to `focus`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct FocusAnswer {
    /// `None`: nothing has the focus, or it cannot be told now.
    #[serde(default)]
    pub object: Option<Object>,
}

/// The answer to `clipboard.get`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardAnswer {
    /// `None`: the clipboard holds no text.
    #[serde(default)]
    pub text: Option<String>,
}

/// The answer to a request that does something.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub done: bool,
}

/// `setting.set`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SettingSet {
    pub key: String,
    pub value: Value,
}

/// `settings`: every setting of the add-on the user changed, as it is now.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SettingsChanged {
    #[serde(default)]
    pub settings: BTreeMap<String, Value>,
}

/// `message`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ShowMessage {
    pub title: String,
    pub text: String,
}
