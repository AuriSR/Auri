//! What Auri tells an add-on has happened.

use super::{event, Object};
use serde::{Deserialize, Serialize};

/// `event`: something happened.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    /// The focus is on this now.
    Focus { object: Object },
    /// This window is in front now.
    Window { title: String, application: String },
    /// The focus is in this application now.
    Application { name: String },
    /// Auri said this.
    Spoken { text: String },
    /// The object with the focus is another than it was: `what` names what
    /// changed of it (`name`, `value`, `states`, `description`).
    Changed { object: Object, what: Vec<String> },
    /// The caret moved in the text with the focus: the character it is before now.
    Caret { offset: i32 },
    /// Other text is selected in the text with the focus: from the character
    /// `start` up to the character `end`. Nothing is selected when they are the same.
    Selection { start: i32, end: i32 },
    /// The user typed this into the text with the focus. Never told of a field whose content is hidden.
    Typed { text: String },
    /// Something came up to be read: an alert (`alert`), a notification of
    /// the desktop (`notification`), or what a page or an application
    /// announces (`live`).
    Announcement { text: String, source: String },
    /// On a page, browse mode was switched on (`browse`) or off (focus mode).
    Mode { browse: bool },
    /// The screen was locked, or unlocked. While it is locked the add-on is told nothing else.
    Locked { locked: bool },
    /// Auri's own settings changed, or another configuration profile is in use.
    Configured,
    /// A key was pressed while the add-on holds the keyboard (`keys.capture`).
    Key { gesture: String },
}

/// `event`: what happened, and the application the focus was in then (empty when none is known).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct EventNote {
    pub event: Event,
    #[serde(default)]
    pub application: String,
}

impl Event {
    /// The kind, as [`EventSub::kind`] names it.
    pub fn kind(&self) -> &'static str {
        match self {
            Event::Focus { .. } => event::FOCUS,
            Event::Window { .. } => event::WINDOW,
            Event::Application { .. } => event::APPLICATION,
            Event::Spoken { .. } => event::SPOKEN,
            Event::Changed { .. } => event::CHANGED,
            Event::Caret { .. } => event::CARET,
            Event::Selection { .. } => event::SELECTION,
            Event::Typed { .. } => event::TYPED,
            Event::Announcement { .. } => event::ANNOUNCEMENT,
            Event::Mode { .. } => event::MODE,
            Event::Locked { .. } => event::LOCKED,
            Event::Configured => event::CONFIGURED,
            Event::Key { .. } => event::KEY,
        }
    }
}
