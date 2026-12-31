//! What quick navigation in a document can look for.

use crate::Role;

/// A kind of element in a document. The names follow the single keys of
/// browse mode; what each one matches in an application is the provider's
/// business.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// Any heading, or headings of one level (1 to 6).
    Heading(Option<u8>),
    Link,
    VisitedLink,
    UnvisitedLink,
    Button,
    /// Anything a form is filled in with: fields, boxes, buttons.
    FormField,
    /// Something text can be typed into.
    Edit,
    CheckBox,
    RadioButton,
    ComboBox,
    List,
    ListItem,
    Table,
    Landmark,
    Graphic,
    BlockQuote,
    Separator,
    /// A document inside the document.
    Frame,
    /// Something embedded that is operated by itself: audio, video, a plug-in, an application.
    EmbeddedObject,
    /// Text marked as inserted or deleted.
    Annotation,
    /// Something the page marks as filled in wrongly.
    Error,
    Slider,
    Article,
    /// A named group of controls.
    Grouping,
    Tab,
    Figure,
    MenuItem,
    ToggleButton,
    ProgressBar,
    Math,
    /// Something the page does something with when it is clicked, and that
    /// says so by offering a click: an element with a click handler.
    Clickable,
    /// A reference to a note. No browser says what is one: asked for in a
    /// document, it is not supported there.
    Reference,
    /// Anything that takes focus: where Tab goes. Not a key of its own.
    Focusable,
    /// Any table, those that only lay the page out included: what the key
    /// for tables looks for while layout tables are included. Not a key of
    /// its own.
    AnyTable,
}

impl Target {
    /// Every target, headings by level included.
    pub fn all() -> Vec<Target> {
        use Target::*;
        let mut v = vec![Heading(None)];
        v.extend((1..=6).map(|l| Heading(Some(l))));
        v.extend([
            Link,
            VisitedLink,
            UnvisitedLink,
            Button,
            FormField,
            Edit,
            CheckBox,
            RadioButton,
            ComboBox,
            List,
            ListItem,
            Table,
            Landmark,
            Graphic,
            BlockQuote,
            Separator,
            Frame,
            EmbeddedObject,
            Annotation,
            Error,
            Slider,
            Article,
            Grouping,
            Tab,
            Figure,
            MenuItem,
            ToggleButton,
            ProgressBar,
            Math,
            Clickable,
            Reference,
            Focusable,
            AnyTable,
        ]);
        v
    }

    /// The word used in command identifiers: `nav.heading.next`.
    pub fn id(self) -> &'static str {
        use Target::*;
        match self {
            Heading(None) => "heading",
            Heading(Some(1)) => "heading-1",
            Heading(Some(2)) => "heading-2",
            Heading(Some(3)) => "heading-3",
            Heading(Some(4)) => "heading-4",
            Heading(Some(5)) => "heading-5",
            Heading(Some(_)) => "heading-6",
            Link => "link",
            VisitedLink => "visited-link",
            UnvisitedLink => "unvisited-link",
            Button => "button",
            FormField => "form-field",
            Edit => "edit",
            CheckBox => "check-box",
            RadioButton => "radio-button",
            ComboBox => "combo-box",
            List => "list",
            ListItem => "list-item",
            Table => "table",
            Landmark => "landmark",
            Graphic => "graphic",
            BlockQuote => "block-quote",
            Separator => "separator",
            Frame => "frame",
            EmbeddedObject => "embedded-object",
            Annotation => "annotation",
            Error => "error",
            Slider => "slider",
            Article => "article",
            Grouping => "grouping",
            Tab => "tab",
            Figure => "figure",
            MenuItem => "menu-item",
            ToggleButton => "toggle-button",
            ProgressBar => "progress-bar",
            Math => "math",
            Clickable => "clickable",
            Reference => "reference",
            Focusable => "focusable",
            AnyTable => "any-table",
        }
    }

    /// True for the kinds that have commands of their own (`nav.<id>.next`).
    pub fn has_commands(self) -> bool {
        !matches!(self, Target::Focusable | Target::AnyTable)
    }

    pub fn from_id(id: &str) -> Option<Target> {
        Target::all().into_iter().find(|t| t.id() == id)
    }

    /// The roles of Auri's own model that are this target, as far as roles
    /// alone decide it (the in-memory provider uses this; a platform provider
    /// asks the application in its own terms).
    pub fn roles(self) -> &'static [Role] {
        use Target::*;
        match self {
            Heading(_) => &[Role::Heading],
            Link | VisitedLink | UnvisitedLink => &[Role::Link],
            Button => &[Role::Button, Role::ToggleButton],
            FormField => &[
                Role::Button,
                Role::ToggleButton,
                Role::CheckBox,
                Role::RadioButton,
                Role::ComboBox,
                Role::Entry,
                Role::PasswordEntry,
                Role::SpinButton,
                Role::Slider,
                Role::Switch,
            ],
            Edit => &[Role::Entry, Role::PasswordEntry, Role::SpinButton, Role::ComboBox],
            CheckBox => &[Role::CheckBox, Role::Switch],
            RadioButton => &[Role::RadioButton],
            ComboBox => &[Role::ComboBox],
            List => &[Role::List],
            ListItem => &[Role::ListItem],
            Table | AnyTable => &[Role::Table],
            Landmark => &[Role::Landmark],
            Graphic => &[Role::Image],
            Math => &[Role::Math],
            BlockQuote | Frame | EmbeddedObject | Annotation | Error | Article | Figure | Clickable | Reference | Focusable => &[],
            Separator => &[Role::Separator],
            Slider => &[Role::Slider],
            Grouping => &[Role::Grouping],
            Tab => &[Role::Tab],
            MenuItem => &[Role::MenuItem, Role::CheckMenuItem, Role::RadioMenuItem],
            ToggleButton => &[Role::ToggleButton],
            ProgressBar => &[Role::ProgressBar, Role::LevelBar],
        }
    }
}

/// What a part of a web page is beyond its role, as the page declares it
/// (with an ARIA role or by the HTML element it is made of) and the
/// browser passes on. The reader is told of these parts when the reading
/// enters and leaves them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PagePart {
    /// The landmarks of a page, by their kind.
    Banner,
    Complementary,
    ContentInfo,
    Main,
    Navigation,
    Search,
    Form,
    /// A part of the page with a name of its own.
    Region,
    BlockQuote,
    Article,
    Figure,
    /// What is written under a figure or above a table to say what it is.
    Caption,
    /// A table that the browser judges to be there only to lay the page out.
    LayoutTable,
}

impl PagePart {
    /// The landmark of the kind an ARIA role names: `"main"`, `"navigation"`.
    pub fn landmark(role: &str) -> Option<PagePart> {
        use PagePart::*;
        Some(match role {
            "banner" => Banner,
            "complementary" => Complementary,
            "contentinfo" => ContentInfo,
            "main" => Main,
            "navigation" => Navigation,
            "search" => Search,
            "form" => Form,
            _ => return None,
        })
    }

    /// True for the kinds of landmark.
    pub fn is_landmark(self) -> bool {
        use PagePart::*;
        matches!(self, Banner | Complementary | ContentInfo | Main | Navigation | Search | Form)
    }
}

/// Where a cell is in its table. Rows and columns count from zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The cell itself (the object asked about may be inside it).
    pub node: crate::NodeId,
    pub table: crate::NodeId,
    pub row: i32,
    pub column: i32,
    /// How many rows and columns the cell covers; at least one each.
    pub row_span: i32,
    pub column_span: i32,
    /// What the headers of its row and of its column say.
    pub row_headers: Vec<String>,
    pub column_headers: Vec<String>,
    /// The numbers the page gives its row and its column, counted from
    /// one (`aria-rowindex`, `aria-colindex`): a table the page shows only
    /// part of. Said in place of the place counted in the table.
    pub shown_row: Option<i32>,
    pub shown_column: Option<i32>,
    /// How the cell, a header, sorts what it heads (`aria-sort`).
    pub sort: Option<crate::Sort>,
}

/// Something inside a piece of a document that is more than its text: a
/// link, a button, an image. Offsets count characters of the piece's text.
#[derive(Clone, Debug, PartialEq)]
pub struct Inline {
    pub start: usize,
    pub end: usize,
    pub node: crate::NodeId,
    pub role: Role,
    pub states: crate::StateSet,
    /// What the page says it is the current one of.
    pub current: Option<crate::Current>,
    /// That it has details, and of what kind.
    pub details: Option<crate::Details>,
    /// Its description, when the page wrote it to be heard (`aria-description`).
    pub description: Option<String>,
    /// The MathML of a formula, which is one [`OBJECT_CHAR`] in the text:
    /// what it says is made from this.
    pub math: Option<std::sync::Arc<str>>,
    /// The level of a heading that stands in the line.
    pub level: Option<u32>,
}

/// The character that stands in the text of a piece for an object inside
/// it that has neither text nor name (a check box without a label): the
/// object has a place of its own in the text that way. It is never said.
pub const OBJECT_CHAR: char = '\u{fffc}';

/// A picture of a font of icons: a character of private use, which means
/// nothing outside its font and which no voice says.
pub fn is_icon(c: char) -> bool {
    matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10fffd}')
}

/// `text` is pictures of a font of icons and nothing else (NVDA's
/// `nodeHasUsefulContent` takes such text for none).
pub fn only_icons(text: &str) -> bool {
    let mut shown = text.chars().filter(|c| !c.is_whitespace()).peekable();
    shown.peek().is_some() && shown.all(is_icon)
}

/// A place in the text of a piece of a document: the piece and a
/// character of its text (as `piece_text` gives it), or its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextPlace {
    pub piece: crate::NodeId,
    pub offset: usize,
}

/// One piece of a document as text: its own text with the text of the
/// objects inside it in place, and where each of those objects is. Lines
/// the application breaks are kept as line breaks; other white space is
/// one space. A control inside it without text and name is one
/// [`OBJECT_CHAR`].
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PieceText {
    pub text: String,
    /// In the order of the text. One may lie inside another.
    pub inline: Vec<Inline>,
    /// The piece has more text than is given here: it was cut at a bound.
    pub truncated: bool,
    /// The language parts of the text are in, where the application says so
    /// (where each starts and ends, and its language). Empty when that was
    /// not asked.
    pub languages: Vec<(usize, usize, String)>,
}

/// How text is written, in what tells one style from another when moving
/// by style: NVDA's style attributes (font, size, bold, italic, underline,
/// strike-through, colors) and whether the page marks it (highlights it).
/// Values are as the application gives them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextStyle {
    pub font: String,
    pub size: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub color: String,
    pub background: String,
    /// The colours of the text and of its ground are exchanged (reverse video).
    pub exchanged: bool,
    pub marked: bool,
}

/// A stretch of the text of a piece written in one style. Offsets count
/// characters of the piece's text as [`PieceText`] gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleRun {
    pub start: usize,
    pub end: usize,
    pub style: TextStyle,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_unique_and_round_trip() {
        let all = Target::all();
        for t in &all {
            assert_eq!(Target::from_id(t.id()), Some(*t));
        }
        assert_eq!(all.len(), 40);
        assert_eq!(Target::from_id("nothing"), None);
    }
}
