//! The words of NVDA's Browse Mode settings, with the labels of its
//! Turkish catalog.

use crate::settings::{words, Words};

pub(crate) const SETTINGS: &[Words] = &[
    words("browse.max_line_length", "browse", "Maximum number of characters on one line"),
    words("browse.lines_per_page", "browse", "Number of lines per page"),
    words("browse.screen_layout", "browse", "Use screen layout (when supported)"),
    words("browse.on_page_load", "browse", "Enable browse mode on page load"),
    words("browse.layout_tables", "browse", "Include layout tables"),
    words("browse.focus_mode_on_focus_change", "browse", "Automatic focus mode for focus changes"),
    words("browse.focus_mode_on_caret_move", "browse", "Automatic focus mode for caret movement"),
    words("browse.mode_sounds", "browse", "Audio indication of focus and browse modes"),
    words("browse.trap_keys", "browse", "Trap all non-command gestures from reaching the document"),
    words("browse.find_history", "browse", "Keep search history"),
    words("browse.native_selection", "browse", "Native selection mode"),
    words("formatting.clickable", "formatting", "Clickable"),
    words("formatting.table_headers", "formatting", "Headers"),
    words("formatting.cell_coordinates", "formatting", "Cell coordinates"),
    words("formatting.revisions", "formatting", "Editor revisions"),
    words("formatting.highlight", "formatting", "Highlighted (marked) text"),
];
