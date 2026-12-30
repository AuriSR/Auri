//! Auri's reading of terminals.
//!
//! A terminal shows what programs draw on it: there are no buttons, no
//! lists and no tables in it, only characters in rows and columns, and
//! colours. From what a terminal shows at a moment ([`Frame`]) this crate
//! finds what a user of the program sees there: the frames of its windows,
//! what is highlighted, the boxes that are ticked ([`Tracker`]), the
//! columns of a table.
//!
//! Nothing here asks a terminal or speaks: `auri-core` gives it what the
//! terminal in focus shows, and says what it finds.

mod asks;
mod cell;
mod changes;
mod elements;
#[cfg(feature = "emulator")]
mod emulator;
mod frame;
mod erased;
mod highlight;
mod layout;
mod outside;
mod own_cursor;
mod progress;
#[cfg(feature = "emulator")]
mod screen;
#[cfg(feature = "emulator")]
mod screen_edit;
mod table;
mod tracker;
mod widgets;

pub use asks::{asks, prompts};
#[cfg(feature = "emulator")]
pub use cell::Row;
pub use cell::{Cell, Color, Ground, Style};
pub use changes::screenlike;
pub use elements::Element;
#[cfg(feature = "emulator")]
pub use emulator::Emulator;
pub use frame::{Frame, Line};
pub use highlight::Stretch;
pub use layout::{boxes, Area, Boxed};
pub use outside::{row_of_text, Front, Glimpse, Outside, Rows, Runs};
pub use progress::{is_rest_of, written, Meter, Written, NARROWEST};
#[cfg(feature = "emulator")]
pub use screen::{Modes, Screen};
pub use table::{Hints, Known, Label, Table, TableCell, TableRow};
pub use tracker::{Event, Key, Tracker, Unit, Verdict};
pub use widgets::{classify, clean, Item};
