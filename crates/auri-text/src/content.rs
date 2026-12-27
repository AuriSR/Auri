//! Deciding whether text may be spoken as it is.
//!
//! Toolkits replace the content of password fields with a mask character.
//! Auri treats text that consists only of mask characters as hidden content,
//! whatever the field claims to be: a field that is not marked as a password
//! field but shows only bullets is handled as one.

/// Characters toolkits use to hide content.
pub fn is_mask_char(c: char) -> bool {
    matches!(c, '\u{25cf}' | '\u{2022}' | '*' | '\u{2731}' | '\u{26ab}' | '\u{2b24}' | '\u{25e6}' | '\u{2217}')
}

/// What a piece of text is, for presentation.
#[derive(Clone, PartialEq, Eq)]
pub enum Content<'a> {
    /// Nothing, or only white space.
    Blank,
    /// Only mask characters: `n` hidden characters.
    Masked(usize),
    Text(&'a str),
}

impl std::fmt::Debug for Content<'_> {
    /// Never prints the text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Content::Blank => write!(f, "Blank"),
            Content::Masked(n) => write!(f, "Masked({n})"),
            Content::Text(t) => write!(f, "Text({} characters)", t.chars().count()),
        }
    }
}

/// Classify text read from an object. `protected` forces hidden treatment.
pub fn classify(text: &str, protected: bool) -> Content<'_> {
    let n = text.chars().filter(|c| !matches!(c, '\n' | '\r')).count();
    if n == 0 {
        return Content::Blank;
    }
    if protected || text.chars().all(|c| is_mask_char(c) || matches!(c, '\n' | '\r')) {
        return Content::Masked(n);
    }
    if text.trim().is_empty() {
        return Content::Blank;
    }
    Content::Text(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masked_text_is_hidden_whatever_the_field_claims() {
        assert_eq!(classify("●●●●", false), Content::Masked(4));
        assert_eq!(classify("****\n", false), Content::Masked(4));
        assert_eq!(classify("hunter2", true), Content::Masked(7), "a protected field is hidden even if its text is not masked");
        assert_eq!(classify("a*b", false), Content::Text("a*b"));
        assert_eq!(classify("", true), Content::Blank);
        assert_eq!(classify("  \n", false), Content::Blank);
    }

    #[test]
    fn debug_output_never_contains_the_text() {
        assert_eq!(format!("{:?}", classify("secret words", false)), "Text(12 characters)");
    }
}
