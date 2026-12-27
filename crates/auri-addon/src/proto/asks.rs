//! What an add-on asks beyond the focus and the clipboard: the objects
//! around one it knows, their text, acting on them, the keyboard, windows
//! that ask the user something, Auri's own settings, and what is spoken.

use super::Object;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Which object is asked for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Which {
    /// The object with the focus.
    #[default]
    Focus,
    /// The object Auri's navigation is on: where the review keys, the Auri
    /// Cursor or browse mode are, which need not be where the focus is.
    Navigator,
    /// The window in front.
    Window,
    /// The object that holds the one named.
    Parent,
    /// The first and the last of the objects the one named holds.
    FirstChild,
    LastChild,
    /// The one after and the one before the one named, of those their parent holds.
    Next,
    Previous,
}

/// `object.get`: which object, and of which one (a handle: [`Object::handle`])
/// where that is asked. Answered with a [`super::FocusAnswer`].
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectGet {
    pub which: Which,
    #[serde(default)]
    pub of: u64,
}

/// `object.children`: the objects the one named holds, from the one
/// numbered `from` (the first is 0) on.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChildrenGet {
    pub of: u64,
    #[serde(default)]
    pub from: u32,
}

/// The answer to `object.children`: as many as fit one answer, and
/// whether there are more after them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ChildrenAnswer {
    #[serde(default)]
    pub objects: Vec<Object>,
    #[serde(default)]
    pub more: bool,
}

/// What is done to an object.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    /// What Enter or a click does to it.
    Activate,
    /// Move the focus to it.
    Focus,
    /// Bring it into the part of its window that shows.
    Scroll,
    /// Open its context menu.
    Menu,
}

/// `object.act`: do `action` to the object named. Answered with a [`super::Done`].
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectAct {
    pub of: u64,
    pub action: Action,
}

/// Which part of a text is asked for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum TextPart {
    /// Nothing of the text itself: where the caret is, how long the text is and what is selected.
    #[default]
    State,
    /// The character, the word, the line or the paragraph at `at`.
    Character,
    Word,
    Line,
    Paragraph,
    /// What is selected.
    Selection,
    /// From the character `at` up to the character `end`.
    Range,
    /// All of it, as far as one answer holds.
    All,
}

/// `text.get`: a part of the text of the object named (0: the one with
/// the focus). `at` is a character counted from 0; without it, the caret.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextGet {
    #[serde(default)]
    pub of: u64,
    #[serde(default)]
    pub part: TextPart,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<i32>,
}

/// The answer to `text.get`. `text` is the part asked for, from the
/// character `start` up to the character `end`. Never the content of a
/// field that hides what it holds.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct TextAnswer {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub start: i32,
    #[serde(default)]
    pub end: i32,
    /// The character the caret is before.
    #[serde(default)]
    pub caret: i32,
    /// How many characters the whole text has.
    #[serde(default)]
    pub length: i32,
    /// What is selected: from one character up to another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<(i32, i32)>,
}

/// `text.set-caret`: put the caret before the character `offset` of the
/// text of the object named (0: the one with the focus).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaretSet {
    #[serde(default)]
    pub of: u64,
    pub offset: i32,
}

/// `text.insert`: write `text` into the text of the object named (0: the
/// one with the focus), before the character `at`; without it, at the caret.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct TextInsert {
    #[serde(default)]
    pub of: u64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i32>,
}

/// `keys.send`: press a key for the user, with the keys held with it:
/// `control+shift+t`, `alt+f4`, `enter`. It goes to the application as if typed.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct KeysSend {
    pub keys: String,
}

/// `keys.hold`: give the add-on every key pressed from now on (`on`), as
/// [`super::Event::Key`], instead of acting on it; or stop that.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeysHold {
    pub on: bool,
}

/// `config.get`: one of Auri's own settings, by its name (`speech.rate`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigGet {
    pub key: String,
}

/// The answer to `config.get`; nothing when there is no setting of that name.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ConfigAnswer {
    #[serde(default)]
    pub value: Value,
}

/// `config.set`: change one of Auri's own settings, as the settings window would.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ConfigSet {
    pub key: String,
    pub value: Value,
}

/// What a window that asks the user something asks for.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DialogKind {
    /// One of a few buttons: `buttons` are their words. NVDA's `MessageDialog`.
    Question { buttons: Vec<String> },
    /// A line of text, with OK and Cancel; `secret` hides what is typed.
    Prompt {
        #[serde(default)]
        value: String,
        #[serde(default)]
        secret: bool,
    },
    /// One of a list, with OK and Cancel.
    Choice { items: Vec<String> },
}

/// `dialog`: show a window that asks the user something. The answer comes
/// later, as `answer`, with the same `tag`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Dialog {
    pub tag: String,
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(flatten)]
    pub kind: DialogKind,
}

/// `answer` (Auri tells): what the user answered in the window asked for
/// with `tag`. Nothing of it is set when the user closed the window or
/// chose Cancel.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct DialogAnswer {
    pub tag: String,
    /// The button chosen, counted from 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<u32>,
    /// The text entered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The item chosen from the list, counted from 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<u32>,
}

impl DialogAnswer {
    /// The user closed the window without answering.
    pub fn cancelled(&self) -> bool {
        self.button.is_none() && self.text.is_none() && self.item.is_none()
    }
}

/// The answer to `status`: how Auri is working now.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// On a page: whether browse mode is on. Nothing where there is no page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browse_mode: Option<bool>,
    /// `talk`, `beeps`, `off` or `on-demand`.
    #[serde(default)]
    pub speech_mode: String,
    /// How many cells the braille display has; 0 without one.
    #[serde(default)]
    pub braille_cells: u32,
    /// The language of Auri's own words now.
    #[serde(default)]
    pub language: String,
}

/// One way to say something otherwise: a line of a speech dictionary.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeechRule {
    pub pattern: String,
    pub replacement: String,
    #[serde(default)]
    pub case_sensitive: bool,
    /// `anywhere` (the pattern wherever it stands), `word` (as a whole word only) or `regex` (a regular expression).
    #[serde(default)]
    pub kind: String,
}

/// `speech.rules`: these are the add-on's ways to say things otherwise from
/// now on, applied to everything Auri says before the user's own
/// dictionaries. An empty list takes them away.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeechRules {
    #[serde(default)]
    pub rules: Vec<SpeechRule>,
}

/// `speech.filter` (Auri asks): this is about to be said.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeechFilter {
    pub text: String,
}

/// The answer to `speech.filter`: what to say instead; nothing leaves it
/// as it is, an empty text has nothing said.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeechFiltered {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
