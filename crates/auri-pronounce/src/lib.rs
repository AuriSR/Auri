//! How Auri's speech is pronounced, as NVDA pronounces it: its speech
//! symbols and symbol levels (`characterProcessing`), its speech
//! dictionaries (`speechDictHandler`), its Unicode normalization, its
//! spelling of characters (`getSpellingSpeech`) with the words that stand
//! for letters (`CharacterDescriptions`), and an application
//! dictionary of Auri's own, applied only while its application has the focus.
//!
//! Nothing here reads or writes a file: the text of NVDA's built-in files
//! is part of the crate, and the user's files are given as text.

mod descriptions;
pub mod dictionary;
pub mod locale;
pub mod processor;
pub mod pronouncer;
pub mod spelling;
pub mod symbols;

pub use dictionary::{Dictionary, Entry, EntryKind};
pub use locale::locale_of;
pub use pronouncer::{Pronouncer, Which};
pub use spelling::{normalized, Spelled};
pub use symbols::{Computed, Preserve, Symbol, SymbolLevel, SymbolTable};
