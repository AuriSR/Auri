//! Text of an accessible object.
//!
//! Offsets are character offsets as the platform counts them. Text content
//! only ever comes from a provider's text queries — which return what the
//! application shows, masked for password fields. Events never carry content.

/// A unit whose boundaries only the application knows (they depend on layout).
/// Characters and words are found inside a line by `auri-text`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextUnit {
    Line,
    Paragraph,
}

/// Where the caret and the selection are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextState {
    pub caret: i32,
    /// Number of characters in the object.
    pub length: i32,
    /// Selected range, start before end; `None` when nothing is selected.
    pub selection: Option<(i32, i32)>,
}

/// A piece of an object's text and where it is.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct TextSpan {
    pub start: i32,
    pub end: i32,
    pub text: String,
    /// Parts of the text, as offsets, that are each one character to the
    /// user, though their text is longer: a picture in an editor, said by
    /// its name. Most text has none.
    pub whole: Vec<(i32, i32)>,
}

impl std::fmt::Debug for TextSpan {
    /// Never prints the text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TextSpan({}..{})", self.start, self.end)
    }
}
