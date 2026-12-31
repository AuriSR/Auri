//! The settings: every key with its type, default, and description.
//!
//! This table is the single source of what a configuration file may contain.
//! Validation, the defaults, and the descriptions shown to the user all come
//! from it.

/// The version of the file format this program writes and fully understands.
pub const SCHEMA_VERSION: i64 = 1;

/// What a setting may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Integer {
        min: i64,
        max: i64,
    },
    /// A short word of ASCII letters, digits, `-`, `_` and `.`; may be unset.
    /// These values are passed on to other programs, so nothing else is let through.
    Word,
    /// A name another program gave to something of its own (a voice): one
    /// line of at most [`MAX_NAME`] characters without control characters;
    /// may be unset.
    Name,
    /// A folder: its whole path, or one that begins with `~/`; may be unset.
    Folder,
    /// One of these.
    Choice(&'static [&'static str]),
    /// One or more of these, each at most once.
    Choices(&'static [&'static str]),
    /// Any of these, each at most once; none is a value too.
    AnyOf(&'static [&'static str]),
    /// What Auri keeps for itself: at most [`MAX_KEPT`] names. No window
    /// shows it, and nobody has to write it.
    Kept,
}

/// A default, as it is written in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixed {
    Bool(bool),
    Integer(i64),
    Text(&'static str),
    List(&'static [&'static str]),
    Unset,
}

/// The value of a setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Integer(i64),
    Text(String),
    List(Vec<String>),
    Unset,
}

/// One setting.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// `section.name`. Stable, ASCII, never localized.
    pub key: &'static str,
    pub kind: Kind,
    pub default: Fixed,
    /// One or two sentences for the person editing the file.
    pub description: &'static str,
}

impl Spec {
    pub fn default_value(&self) -> Value {
        match self.default {
            Fixed::Bool(b) => Value::Bool(b),
            Fixed::Integer(i) => Value::Integer(i),
            Fixed::Text(t) => Value::Text(t.to_string()),
            Fixed::List(l) => Value::List(l.iter().map(|s| s.to_string()).collect()),
            Fixed::Unset => Value::Unset,
        }
    }

    /// The section the setting is in: the part of the key before the dot.
    pub fn section(&self) -> &'static str {
        self.key.split('.').next().unwrap_or("")
    }

    /// The name of the setting within its section.
    pub fn name(&self) -> &'static str {
        self.key.rsplit('.').next().unwrap_or("")
    }
}

const fn spec(key: &'static str, kind: Kind, default: Fixed, description: &'static str) -> Spec {
    Spec { key, kind, default, description }
}

/// Longest [`Kind::Word`], in characters.
pub(crate) const MAX_WORD: usize = 64;
/// Longest [`Kind::Name`], in characters.
pub(crate) const MAX_NAME: usize = 128;
/// Most entries of a [`Kind::Kept`].
pub(crate) const MAX_KEPT: usize = 32;
/// Longest [`Kind::Folder`], in characters.
pub(crate) const MAX_PATH: usize = 1000;
/// Longest name that is a text of the user's own (what they tell Auri Agent), in characters.
pub(crate) const MAX_TEXT: usize = 1000;

#[path = "schema_table.rs"]
mod table;
use table::SPECS as FIRST;
#[path = "schema_math.rs"]
mod math;
#[path = "schema_eloquence.rs"]
mod eloquence;

static ALL: std::sync::LazyLock<Vec<Spec>> = std::sync::LazyLock::new(|| {
    // What only Eloquence has goes after the last of what every voice has.
    let voice = FIRST.iter().position(|s| s.key == "speech.volume").map_or(FIRST.len(), |at| at + 1);
    [&FIRST[..voice], eloquence::SPECS, &FIRST[voice..], math::SPECS].concat()
});

/// Every setting, in the order of the file.
pub fn specs() -> &'static [Spec] {
    &ALL
}

/// The setting with this key.
pub(crate) fn lookup(key: &str) -> Option<&'static Spec> {
    ALL.iter().find(|s| s.key == key)
}

/// Settings Auri had and has no more: a file that still holds one is not
/// told off for it, and the next save leaves it out. `review.restrict`
/// gave way to NVDA's review modes, `speech.punctuation` (the speech
/// server's) to NVDA's symbol level, `speech.symbol_level`,
/// `presentation.progress_bars` to NVDA's progress bar output,
/// `presentation.progress_bar_output`, and `speech.capitals` (the speech
/// server's) to NVDA's ways of telling a capital that is spelled,
/// `speech.capital_pitch_change`, `speech.say_cap_for_capitals` and
/// `speech.beep_for_capitals`.
pub(crate) const REMOVED: &[&str] = &["review.restrict", "speech.punctuation", "presentation.progress_bars", "speech.capitals"];

/// True when `key` is a setting Auri had and has no more.
pub(crate) fn removed(key: &str) -> bool {
    REMOVED.contains(&key)
}

/// True when a section of this name exists.
pub(crate) fn is_section(name: &str) -> bool {
    ALL.iter().any(|s| s.section() == name)
}

/// The sections that apply to the whole of Auri: never in a configuration
/// profile (NVDA's base-only sections that Auri has: General, Remote Access;
/// and Auri Agent, which works for the user whatever application is in front).
const BASE_ONLY_SECTIONS: &[&str] = &["general", "update", "remote", "screen_curtain", "agent"];

/// Settings of other sections that are never in a profile either: Auri
/// takes the keyboard anew to change them, and a profile that let go of
/// the keys would leave no key to leave it with. Whether the speech viewer
/// comes up as Auri starts is shown among the general settings, all of
/// which are the normal configuration's.
const BASE_ONLY_KEYS: &[&str] = &["keyboard.enabled", "keyboard.auri_keys", "speech_viewer.show_at_startup"];

/// The sections whose settings apply to the whole of Auri, whatever
/// profile is active: the settings window titles them "(normal configuration)".
pub fn base_only_sections() -> &'static [&'static str] {
    BASE_ONLY_SECTIONS
}

/// True when the setting `key` (`section.name`) is never taken from a
/// configuration profile: it is always read from, and written to, the
/// normal configuration.
pub fn is_base_only(key: &str) -> bool {
    let section = key.split('.').next().unwrap_or("");
    BASE_ONLY_SECTIONS.contains(&section) || BASE_ONLY_KEYS.contains(&key)
}
