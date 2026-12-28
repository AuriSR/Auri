//! The words of NVDA's Braille settings and their choices, with the
//! labels of its Turkish catalog.

use crate::settings::{words, Words};

pub(crate) const SETTINGS: &[Words] = &[
    words("braille.display", "braille", "Braille display"),
    words("braille.table", "braille", "Output table"),
    words("braille.input_table", "braille", "Input table"),
    words("braille.expand_at_cursor", "braille", "Expand to computer braille for the word at the cursor"),
    words("braille.show_cursor", "braille", "Show cursor"),
    words("braille.cursor_blink", "braille", "Blink cursor"),
    words("braille.show_messages", "braille", "Show messages"),
    words("braille.message_timeout", "braille", "Message timeout (sec)"),
    words("braille.tether", "braille", "Tether Braille"),
    words("braille.text_wrap", "braille", "Text wrap"),
    words("braille.focus_context", "braille", "Focus context presentation"),
    words("braille.show_selection", "braille", "Show selection"),
    words("general.start_after_sign_in", "general", "Start Auri after I sign in"),
];

/// The labels of the braille settings' choices: (setting, value, English, Turkish).
pub(crate) const CHOICES: &[(&str, &str, &str)] = &[
    ("braille.display", "automatic", "Automatic"),
    ("braille.display", "off", "No braille"),
    ("braille.table", "", "Automatic"),
    ("braille.input_table", "", "Automatic"),
    ("braille.show_messages", "timeout", "Use timeout"),
    ("braille.show_messages", "indefinitely", "Show indefinitely"),
    ("braille.show_messages", "off", "Disabled"),
    ("braille.tether", "auto", "automatically"),
    ("braille.tether", "focus", "to focus"),
    ("braille.tether", "review", "to review"),
    ("braille.text_wrap", "word", "At word boundaries"),
    ("braille.text_wrap", "off", "Off"),
    ("braille.focus_context", "changed", "Fill display for context changes"),
    ("braille.focus_context", "fill", "Always fill display"),
    ("braille.focus_context", "scroll", "Only when scrolling back"),
];
