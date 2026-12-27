//! NVDA's Document Formatting settings as Auri's parts are given them, and
//! what one of them requires of another in the settings window.

use auri_config::Settings;
use serde_json::{json, Value as Json};

/// What is said of documents, from the settings.
pub fn formatting_settings(s: &Settings) -> auri_control::FormattingSettings {
    auri_control::FormattingSettings {
        clickable: s.formatting_clickable,
        table_headers: auri_control::TableHeaders::from_setting(&s.formatting_table_headers),
        cell_coordinates: s.formatting_cell_coordinates,
        revisions: s.formatting_revisions,
        highlight: s.formatting_highlight,
        font_name: s.formatting_font_name,
        font_size: s.formatting_font_size,
        font_attributes: s.formatting_font_attributes,
        superscripts: s.formatting_superscripts,
        colors: s.formatting_colors,
        style: s.formatting_style,
        spelling_errors: s.formatting_spelling_errors,
        alignment: s.formatting_alignment,
        line_spacing: s.formatting_line_spacing,
        paragraph_indentation: s.formatting_paragraph_indentation,
        pages: s.formatting_pages,
        line_numbers: s.formatting_line_numbers,
        line_indentation: auri_control::LineIndentation::from_setting(&s.formatting_line_indentation),
        ignore_blank_lines: s.formatting_ignore_blank_lines,
        indent_tone_duration: s.formatting_indent_tone_duration,
        links: s.formatting_links,
        comments: s.formatting_comments,
        after_cursor: s.formatting_after_cursor,
        sheet_row: s.tables_spreadsheet_row,
        sheet_range: s.tables_spreadsheet_range,
        spell_error: s.spelling_spell_error,
        spell_suggestion: s.spelling_spell_suggestion,
        spell_context: s.spelling_present_context,
    }
}

/// The settings a setting of document formatting can be changed with
/// only, as NVDA's panel enables its controls: "ignore blank lines" while
/// line indentation is reported at all, the tone's duration while it is
/// reported by tones. A list is any of its values, `{"not": value}` any
/// other value: what is required this way greys the control out, and keeps its value.
pub(super) fn requires(key: &str) -> Vec<(&'static str, Json)> {
    match key {
        "formatting.ignore_blank_lines" => vec![("formatting.line_indentation", json!({ "not": "off" }))],
        "formatting.indent_tone_duration" => vec![("formatting.line_indentation", json!(["tones", "speech-and-tones"]))],
        _ => Vec::new(),
    }
}
