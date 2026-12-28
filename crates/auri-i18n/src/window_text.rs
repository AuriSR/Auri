//! The words of the window that shows the text of the window in front.

use crate::catalog::get;
use crate::say;
use crate::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowText<'a> {
    /// The title of the window that shows the text of `window`.
    Title { window: &'a str },
    /// There is no text in the window in front that could be shown.
    Nothing,
}

pub fn window_text(language: Language, what: WindowText<'_>) -> String {
    let fixed = |text| get(language, text).to_string();
    match what {
        WindowText::Title { window } => say!(language, "Text of the window: {window}", window),
        WindowText::Nothing => fixed("No text to show"),
    }
}

/// What a window without a title is called.
pub fn unnamed_window(language: Language) -> &'static str {
    get(language, "A window")
}
