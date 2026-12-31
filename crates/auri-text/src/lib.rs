//! Text processing shared by everything in Auri that reads text: caret
//! tracking today; review, browse mode, and the exploration cursors later.
//!
//! Pure functions over strings and character offsets. No platform access.
//! Offsets are counted in characters (Unicode scalar values), as the
//! accessibility platform counts them — never in bytes.

mod content;
pub mod indent;
pub mod layout;
mod normalize;
mod paragraph_rule;
mod selection;
mod units;

pub use content::{classify, is_mask_char, Content};
pub use normalize::{normalized, normalized_places};
pub use paragraph_rule::is_text_paragraph;
pub use selection::{selection_after_edit, selection_change, SelectionChange};
pub use units::{char_at, char_len, paragraph_at, slice, is_punctuation_run, word_at, word_unit_at, Range};
