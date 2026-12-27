//! The words of the window that shows the text of the window in front.

use crate::Language::{self, English, Turkish};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowText<'a> {
    /// The title of the window that shows the text of `window`.
    Title { window: &'a str },
    /// There is no text in the window in front that could be shown.
    Nothing,
}

pub fn window_text(language: Language, what: WindowText<'_>) -> String {
    match (what, language) {
        (WindowText::Title { window }, English) => format!("Text of the window: {window}"),
        (WindowText::Title { window }, Turkish) => format!("Pencerenin metni: {window}"),
        (WindowText::Nothing, English) => "No text to show".into(),
        (WindowText::Nothing, Turkish) => "Gösterilecek metin yok".into(),
    }
}

/// The Turkish name and description of the command.
pub(crate) const COMMANDS: &[(&str, &str, &str)] = &[(
    "read.window-text",
    "Pencerenin metnini göster",
    "Etkin penceredeki tüm metni okunabilen, seçilebilen ve kopyalanabilen bir pencerede gösterir.",
)];
