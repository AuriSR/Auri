//! What is said of documents: NVDA's Document Formatting settings, as the
//! state owner is given them.

/// What is said of documents: NVDA's Document Formatting settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattingSettings {
    /// An element that does something when it is clicked is said to be clickable.
    pub clickable: bool,
    /// Which headers of a table are said when a cell is come to.
    pub table_headers: TableHeaders,
    /// The row and column of a cell are said when it is come to.
    pub cell_coordinates: bool,
    /// Text marked as inserted or deleted is said to be so (NVDA's `reportRevisions`).
    pub revisions: bool,
    /// Text a page highlights is said to be so (NVDA's `reportHighlight`).
    pub highlight: bool,
    /// Whether the name of the font is said where it changes, as the caret moves through text being edited, and by the command that reports formatting.
    pub font_name: bool,
    /// Whether the size of the font is said where it changes, as the caret moves through text being edited.
    pub font_size: bool,
    /// Whether bold, italic, underlined and struck-through text is said to be so where that changes, as the caret moves through text being edited.
    pub font_attributes: bool,
    /// Whether superscript and subscript text is said to be so where that changes, as the caret moves through text being edited.
    pub superscripts: bool,
    /// Whether the colors of text are said where they change, as the caret moves through text being edited.
    pub colors: bool,
    /// Whether the style of a paragraph (Heading 1, Body Text) is said where it changes, as the caret moves through text being edited.
    pub style: bool,
    /// Whether text the spelling checker marks as misspelled is said to be so, as the caret comes to it in text being edited.
    pub spelling_errors: bool,
    /// Whether the alignment of a paragraph is said where it changes, as the caret moves through text being edited.
    pub alignment: bool,
    /// Whether the line spacing of a paragraph is said where it changes, as the caret moves through text being edited.
    pub line_spacing: bool,
    /// Whether the indentation of a paragraph is said where it changes, as the caret moves through text being edited.
    pub paragraph_indentation: bool,
    /// Whether the page is said when the caret comes to another page of an office document.
    pub pages: bool,
    /// Whether the number of the line on its page is said as the caret moves through an office document.
    pub line_numbers: bool,
    /// How the indentation a line begins with is reported (NVDA's `reportLineIndentation`).
    pub line_indentation: LineIndentation,
    /// Blank lines are passed over when it is reported (NVDA's `ignoreBlankLinesForRLI`).
    pub ignore_blank_lines: bool,
    /// How long its tone lasts, in milliseconds (NVDA's `indentToneDuration`, 10 to 2000).
    pub indent_tone_duration: u16,
    /// Whether a link in text being edited is said to be one where the caret comes to it.
    pub links: bool,
    /// Whether a comment in a document, and a comment on a cell of a spreadsheet, is said to be there.
    pub comments: bool,
    /// Whether formatting that changes inside a line is said where it changes when the line is read, not only where the caret is.
    pub after_cursor: bool,
    /// Whether all of the row (the cells of it that are on screen) is read when a cell of another row of a spreadsheet is come to, as Orca reads it.
    pub sheet_row: bool,
    /// Whether all of what is selected in a spreadsheet is said whenever the selection changes, instead of what was added to it or taken from it.
    pub sheet_range: bool,
    /// Whether the misspelled word a spelling checker's window shows is also spelled letter by letter.
    pub spell_error: bool,
    /// Whether the suggestion a spelling checker's window chose is also spelled letter by letter.
    pub spell_suggestion: bool,
    /// Whether the sentence the misspelled word is in is said after the word.
    pub spell_context: bool,
}

impl Default for FormattingSettings {
    fn default() -> Self {
        FormattingSettings {
            clickable: true,
            table_headers: TableHeaders::RowsAndColumns,
            cell_coordinates: true,
            revisions: true,
            highlight: true,
            font_name: false,
            font_size: false,
            font_attributes: false,
            superscripts: false,
            colors: false,
            style: false,
            spelling_errors: true,
            alignment: false,
            line_spacing: false,
            paragraph_indentation: false,
            pages: true,
            line_numbers: false,
            line_indentation: LineIndentation::Off,
            ignore_blank_lines: false,
            indent_tone_duration: 40,
            links: true,
            comments: true,
            after_cursor: false,
            sheet_row: false,
            sheet_range: false,
            spell_error: true,
            spell_suggestion: true,
            spell_context: true,
        }
    }
}

/// Which headers of a table are said (NVDA's `ReportTableHeaders`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableHeaders {
    Off,
    #[default]
    RowsAndColumns,
    Rows,
    Columns,
}

impl TableHeaders {
    /// From the value of the setting; anything else is NVDA's default.
    pub fn from_setting(value: &str) -> TableHeaders {
        match value {
            "off" => TableHeaders::Off,
            "rows" => TableHeaders::Rows,
            "columns" => TableHeaders::Columns,
            _ => TableHeaders::RowsAndColumns,
        }
    }

    /// The headers of a cell's row are said.
    pub fn rows(self) -> bool {
        matches!(self, TableHeaders::RowsAndColumns | TableHeaders::Rows)
    }

    /// The headers of a cell's column are said.
    pub fn columns(self) -> bool {
        matches!(self, TableHeaders::RowsAndColumns | TableHeaders::Columns)
    }
}

/// How the indentation a line begins with is reported (NVDA's
/// `ReportLineIndentation`), in its order: its command goes through them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineIndentation {
    #[default]
    Off,
    Speech,
    Tones,
    SpeechAndTones,
}

impl LineIndentation {
    /// Every way, in NVDA's order.
    pub const ALL: [LineIndentation; 4] = [LineIndentation::Off, LineIndentation::Speech, LineIndentation::Tones, LineIndentation::SpeechAndTones];

    /// From the value of the setting; anything else is NVDA's default, off.
    pub fn from_setting(value: &str) -> LineIndentation {
        LineIndentation::ALL.into_iter().find(|l| l.key() == value).unwrap_or_default()
    }

    /// The value of the setting.
    pub fn key(self) -> &'static str {
        match self {
            LineIndentation::Off => "off",
            LineIndentation::Speech => "speech",
            LineIndentation::Tones => "tones",
            LineIndentation::SpeechAndTones => "speech-and-tones",
        }
    }

    /// It is said in words.
    pub fn speech(self) -> bool {
        matches!(self, LineIndentation::Speech | LineIndentation::SpeechAndTones)
    }

    /// A tone tells it.
    pub fn tones(self) -> bool {
        matches!(self, LineIndentation::Tones | LineIndentation::SpeechAndTones)
    }

    /// The next way, around the end (NVDA's `script_toggleReportLineIndentation`).
    pub fn next(self) -> LineIndentation {
        let at = LineIndentation::ALL.iter().position(|l| *l == self).unwrap_or(0);
        LineIndentation::ALL[(at + 1) % LineIndentation::ALL.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_indentation_is_read_from_its_setting_and_goes_around_in_nvdas_order() {
        assert_eq!(LineIndentation::from_setting("speech-and-tones"), LineIndentation::SpeechAndTones);
        assert_eq!(LineIndentation::from_setting("tones"), LineIndentation::Tones);
        assert_eq!(LineIndentation::from_setting("loud"), LineIndentation::Off);
        let keys: Vec<&str> = LineIndentation::ALL.iter().map(|l| l.key()).collect();
        assert_eq!(keys, ["off", "speech", "tones", "speech-and-tones"]);
        assert!(LineIndentation::ALL.iter().all(|l| LineIndentation::from_setting(l.key()) == *l));
        let (said, toned): (Vec<bool>, Vec<bool>) = LineIndentation::ALL.iter().map(|l| (l.speech(), l.tones())).unzip();
        assert_eq!(said, [false, true, false, true]);
        assert_eq!(toned, [false, false, true, true]);
        assert_eq!(LineIndentation::Off.next(), LineIndentation::Speech);
        assert_eq!(LineIndentation::SpeechAndTones.next(), LineIndentation::Off);
        let defaults = FormattingSettings::default();
        assert_eq!((defaults.line_indentation, defaults.ignore_blank_lines, defaults.indent_tone_duration), (LineIndentation::Off, false, 40));
    }
}
