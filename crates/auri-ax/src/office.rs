//! What office documents say beyond what every object says: how text is
//! formatted, where in a document the caret is, what is selected in a
//! spreadsheet, the error a spelling checker shows, and a comment.

/// The kind of an office document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OfficeKind {
    Text,
    Spreadsheet,
    Presentation,
}

/// Where text stands against its line: NVDA's `text-position`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TextPosition {
    #[default]
    Baseline,
    Superscript,
    Subscript,
}

/// How a paragraph is aligned: NVDA's `text-align`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Alignment {
    Left,
    Center,
    Right,
    Justify,
}

/// The space between the lines of a paragraph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineSpacing {
    /// A part of the height of a line, in percent: 100 is single.
    Proportional(u32),
    /// A height of its own, in points.
    Points(f32),
}

/// A color as red, green and blue.
pub type Rgb = (u8, u8, u8);

/// How the text at one place is formatted, as NVDA's format fields have it:
/// what the application gives, with the defaults of the paragraph included.
/// `start..end` is the stretch written the same way around that place.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TextFormat {
    pub start: i32,
    pub end: i32,
    pub font: Option<String>,
    /// The size of the font in points, as the application writes it.
    pub size: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub position: TextPosition,
    pub color: Option<Rgb>,
    pub background: Option<Rgb>,
    /// The paragraph style the text is in ("Heading 1").
    pub style: Option<String>,
    pub alignment: Option<Alignment>,
    pub line_spacing: Option<LineSpacing>,
    /// Indents of the paragraph in millimetres: on the left, on the right,
    /// and of its first line against the others (negative: hanging).
    pub left_indent: Option<f32>,
    pub right_indent: Option<f32>,
    pub first_line_indent: Option<f32>,
    /// The spelling checker marks the text as misspelled.
    pub spelling_error: bool,
    pub grammar_error: bool,
    /// The text is (part of) a link.
    pub link: bool,
}

/// Where the caret of an office document is, as the document says it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DocumentPlace {
    /// The page (a sheet, a slide) counted from one, and how many there are.
    pub page: Option<i32>,
    pub pages: Option<i32>,
    /// What the page is called: a sheet's, a slide's name.
    pub page_name: Option<String>,
    /// The line of the page, counted from one, and the column of the text.
    pub line: Option<i32>,
    pub column: Option<i32>,
    /// The title of a slide.
    pub title: Option<String>,
}

/// What is selected in a spreadsheet: how many cells, the first and the
/// last of them (row and column, from zero), and the rows and columns that
/// are selected whole. Rows and columns are counted only up to a bound:
/// beyond it, only their number is known.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SheetSelection {
    pub cells: i64,
    pub first: Option<(i32, i32)>,
    pub last: Option<(i32, i32)>,
    pub rows: i32,
    pub columns: i32,
    /// The table's own number of rows and of columns.
    pub table_rows: i32,
    pub table_columns: i32,
    /// The rows and the columns selected whole, when there are few.
    pub whole_rows: Option<Vec<i32>>,
    pub whole_columns: Option<Vec<i32>>,
}

/// The error a spelling checker's window shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SpellingError {
    /// The word it does not know, and where it starts in its sentence.
    pub word: String,
    pub at: i32,
    /// The sentence the word is in.
    pub sentence: String,
    /// The suggestion chosen in its list, and what the list is called.
    pub suggestion: Option<String>,
    pub suggestions_label: Option<String>,
}

/// What a spreadsheet's window shows of its current cell: the address its
/// Name Box shows ("B4", "A1:C4"), and the line that writes what the cell
/// holds, a formula in full.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct InputLine {
    pub address: Option<String>,
    pub text: String,
}

/// A comment on text or on a cell: what it says, and who wrote it when,
/// where the application says.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Comment {
    pub text: String,
    pub author: Option<String>,
    pub date: Option<String>,
}

/// What stands for an object in the text of a paragraph (the character
/// U+FFFC): a comment, or another object, by its role and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Embedded {
    Comment,
    Object { role: crate::Role, name: String },
}

/// Something browse mode looks for in a paragraph of a text document of an
/// office program, and where in the paragraph's text it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextMark {
    pub start: i32,
    pub end: i32,
    pub kind: MarkKind,
}

/// What a [`TextMark`] is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkKind {
    /// The paragraph is a heading, of this level.
    Heading(u32),
    /// The paragraph is a quotation, or an item of a list.
    Quote,
    Item(ListItem),
    /// The paragraph is in a table: the innermost one, and those around it.
    Table(Vec<crate::NodeId>),
    /// A link, and the address it leads to.
    Link(String),
    /// A picture or a formula in the text, which the program says nothing
    /// more of.
    Object,
    Comment,
    /// Text a tracked change put in, took away, or formatted anew.
    Inserted,
    Deleted,
    Reformatted,
    /// A word the spelling checker does not know.
    Misspelled,
}

/// An item of a list of an office document, by what tells which list it is
/// of: the document says no more of its lists than how their items look.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ListItem {
    /// What its paragraph is in: the text, a cell of a table, a frame.
    pub within: Option<crate::NodeId>,
    /// How far in it starts, in hundredths of the height of its line.
    pub indent: i32,
    /// What it is marked with: a sign ("•"), or its number ("2.").
    pub label: String,
}

impl ListItem {
    /// Items that start less than this apart are of the same level: the
    /// numbers of one list are not all as wide.
    const SAME_LEVEL: i32 = 65;

    /// Whether `next`, the paragraph after this one, is of the same list,
    /// the lists inside it included.
    pub fn goes_on_with(&self, next: &ListItem) -> bool {
        if self.within != next.within {
            return false;
        }
        // Into a list inside this one, or back out of it.
        if (self.indent - next.indent).abs() >= Self::SAME_LEVEL {
            return true;
        }
        match (self.count(), next.count()) {
            (None, None) => self.label == next.label,
            // Counted from the start again. The letter after "h" is "i", which is also a one.
            (Some(count), Some(next)) => {
                let starts = matches!(next, "1" | "a" | "A" | "i" | "I");
                !starts || matches!((count, next), ("h", "i") | ("H", "I"))
            }
            _ => false,
        }
    }

    /// The number or the letters it is counted with, without what stands around them.
    fn count(&self) -> Option<&str> {
        let count = self.label.trim_matches(|c: char| !c.is_alphanumeric());
        (!count.is_empty()).then_some(count)
    }
}

/// A picture that stands beside the text of an office document, and the
/// paragraph it stands at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floating {
    pub paragraph: crate::NodeId,
    pub name: String,
}

/// The letters of a spreadsheet's column, counted from zero: A to Z, AA …
pub fn column_letters(column: i32) -> String {
    let mut n = i64::from(column.max(0)) + 1;
    let mut letters = Vec::new();
    while n > 0 {
        let rest = (n - 1) % 26;
        letters.push(char::from(b'A' + rest as u8));
        n = (n - 1) / 26;
    }
    letters.iter().rev().collect()
}

/// The address of a cell of a spreadsheet, counted from zero: "B3".
pub fn cell_address(row: i32, column: i32) -> String {
    format!("{}{}", column_letters(column), i64::from(row.max(0)) + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_one_after_the_other_are_of_one_list_until_it_is_marked_or_counted_anew() {
        let item = |indent: i32, label: &str| ListItem { within: None, indent, label: label.into() };
        let goes_on = |a: (i32, &str), b: (i32, &str)| item(a.0, a.1).goes_on_with(&item(b.0, b.1));
        assert!(goes_on((200, "•"), (200, "•")));
        assert!(goes_on((200, "9."), (160, "10.")), "a wider number starts further out");
        assert!(goes_on((200, "h)"), (200, "i)")));
        assert!(goes_on((200, "1."), (200, "1.1")));
        // A list in the list, and back.
        assert!(goes_on((200, "2."), (320, "1.")) && goes_on((320, "◦"), (200, "•")));
        assert!(!goes_on((200, "3."), (200, "•")) && !goes_on((200, "•"), (200, "–")));
        assert!(!goes_on((200, "3."), (200, "1.")) && !goes_on((200, "(iv)"), (200, "(i)")));
        let of_a_cell = ListItem { within: Some(crate::NodeId::new(":1.1", "/cell", 0)), ..item(200, "•") };
        assert!(!item(200, "•").goes_on_with(&of_a_cell));
    }

    #[test]
    fn columns_are_lettered_as_spreadsheets_letter_them() {
        assert_eq!(column_letters(0), "A");
        assert_eq!(column_letters(25), "Z");
        assert_eq!(column_letters(26), "AA");
        assert_eq!(column_letters(701), "ZZ");
        assert_eq!(column_letters(702), "AAA");
        assert_eq!(column_letters(16383), "XFD");
        assert_eq!(cell_address(3, 1), "B4");
    }
}
