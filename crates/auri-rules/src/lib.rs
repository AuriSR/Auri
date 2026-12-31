//! Auri's presentation engine.
//!
//! A pure function from snapshots, a reason, and context to an ordered list of
//! typed [`Fragment`]s, plus renderers that turn fragments into speech text.
//! No I/O, no clock, no toolkit or application names: data defects are
//! repaired before this layer by quirks in `auri-ax`.
//!
//! The behavior implemented here is specified in `docs/developer/events-and-presentation.md`.

mod braille;
mod cue;
mod engine;
mod fragment;
mod lexicon;
pub mod marks;
mod table;

pub use braille::{braille_column, braille_context, braille_end, braille_format_letters, braille_row, render_braille};
pub use cue::{Cue, RemoteSound};
pub use engine::{context_entered, format_value, landmark_kind, landmark_part, present, present_change, tree_level, Context, Reason, Settings};
pub use fragment::{Fragment, Presentation, StateWord};
pub use lexicon::{render_speech, render_spoken, Lexicon, Spoken};
pub use table::{announced_as_change, rule_for, ContextPolicy, RoleRule, RoleWord};
