//! Auri's braille, as NVDA presents it.
//!
//! - [`translate`]: text to cells through liblouis's tables, and cells typed back to text.
//! - [`syllables`]: where a word may be divided between two rows.
//! - [`tables`]: the tables there are to choose from.
//! - [`input`]: typing on the display's braille keyboard.
//! - [`buffer`]: the regions shown and the window the display keys move.
//! - [`keys`]: the keys of a display, as BRLTTY gives them; [`key_names`], their names.
//! - [`bound`]: the commands they run, and the wait for one of them.
//! - [`brlapi`]: BRLTTY's BrlAPI, spoken over its socket, without the client library.
//! - [`device`]: the display, taken whenever BRLTTY offers one.

pub mod bound;
pub mod brlapi;
pub mod buffer;
pub mod device;
pub mod input;
pub mod key_names;
pub mod keys;
pub mod syllables;
pub mod tables;
pub mod translate;

pub use bound::DisplayKeys;
pub use buffer::{Buffer, Options, Region, Routed, Wrap};
pub use device::{DisplayNews, Frame, Out, Source};
pub use keys::Key;
pub use input::{Action as InputAction, Context as InputContext, Input, Modifier};
pub use syllables::Language;
pub use translate::{BackTranslator, Emphasis, Translator};
