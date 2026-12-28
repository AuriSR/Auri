//! What Auri says of office documents: how text is formatted, in NVDA's
//! words (its format fields, its LibreOffice and Excel modules), and what
//! Orca says where NVDA says nothing (selections of a spreadsheet, the
//! spelling checker's window). Turkish from NVDA's catalog, else Orca's.

use crate::catalog::{get, get_in};
use crate::{count, say};
use crate::Language;

/// Where text stands against its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Superscript,
    Subscript,
    Baseline,
}

/// How a paragraph is aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

/// Something Auri says of an office document.
#[derive(Clone, Debug, PartialEq)]
pub enum OfficeMessage {
    /// The size of the font, in points as the application writes it.
    FontSize(String),
    Bold(bool),
    Italic(bool),
    Underline(bool),
    Strikethrough(bool),
    Position(Position),
    /// The color of text, with the color behind it where that is said too.
    Color {
        color: String,
        background: Option<String>,
    },
    /// The color behind text, alone.
    Background(String),
    /// The paragraph style text is in.
    Style(String),
    Align(Align),
    /// Line spacing in percent of a line (100 is single), or in points.
    LineSpacingPercent(u32),
    LineSpacingPoints(String),
    /// An indent in centimetres, `None` for none: on the left, on the right,
    /// of the first line, and hanging.
    LeftIndent(Option<String>),
    RightIndent(Option<String>),
    FirstLineIndent(Option<String>),
    HangingIndent(Option<String>),
    /// A length in centimetres, written with two decimals.
    Centimetres(f32),
    Page(i32),
    Line(i32),
    Link,
    OutOfLink,
    SpellingError,
    OutOfSpellingError,
    GrammarError,
    OutOfGrammarError,
    /// A comment stands in the text here.
    Comment,
    /// A paragraph that quotes.
    Quotation,
    /// A picture, a formula or another object that stands in the text.
    EmbeddedObject,
    /// A tracked change: text put in, text taken out, text written otherwise.
    Inserted,
    Deleted,
    Reformatted,
    /// The link leads nowhere Auri can go, or where it does not go.
    LinkNotFollowed,
    NoFormatting,
    /// A button of the tool bar went on or off after a formatting key
    /// (NVDA's "{textAttribute} on"): its name, as the application gives it.
    Toggled {
        name: String,
        on: bool,
    },
    /// Two cells of a spreadsheet and what is between them: "A1 through B3".
    Through {
        first: String,
        last: String,
    },
    RowsSelected {
        first: String,
        last: Option<String>,
    },
    RowsUnselected {
        first: String,
        last: Option<String>,
    },
    ColumnsSelected {
        first: String,
        last: Option<String>,
    },
    ColumnsUnselected {
        first: String,
        last: Option<String>,
    },
    EntireDocument {
        selected: bool,
    },
    /// Characters of a cell that do not fit in it.
    TooLong(i32),
    /// The cell at `address` heads the columns (or rows) from now on; it did
    /// already; it no longer does; it never did.
    ColumnHeadersSet(String),
    ColumnHeadersAlready(String),
    ColumnHeadersRemoved(String),
    ColumnHeadersNotFound(String),
    RowHeadersSet(String),
    RowHeadersAlready(String),
    RowHeadersRemoved(String),
    RowHeadersNotFound(String),
    /// A cell reads all of its row when it is come to, or itself.
    SpeakRow(bool),
    /// What a comment says, and who wrote it when.
    CommentText {
        text: String,
        author: Option<String>,
        date: Option<String>,
    },
    NoComment,
    /// The word a spelling checker does not know, and the sentence it is in.
    MisspelledWord(String),
    Context(String),
}

/// The words for `message` in `language`.
pub fn office_text(language: Language, message: &OfficeMessage) -> String {
    use OfficeMessage::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    let either = |on: bool, yes: &'static str, no: &'static str| fixed(if on { yes } else { no });
    match message {
        FontSize(size) => say!(language, "{size} pt", size),
        Bold(on) => either(*on, "bold", "no bold"),
        Italic(on) => either(*on, "italic", "no italic"),
        Underline(on) => either(*on, "underlined", "not underlined"),
        Strikethrough(on) => either(*on, "strikethrough", "no strikethrough"),
        Position(self::Position::Superscript) => fixed("superscript"),
        Position(self::Position::Subscript) => fixed("subscript"),
        Position(self::Position::Baseline) => fixed("baseline"),
        Color { color, background: Some(background) } => say!(language, "{color} on {background}", color, background),
        Color { color, background: None } => color.clone(),
        Background(background) => say!(language, "{background} background", background),
        Style(name) => say!(language, "style {name}", name),
        Align(self::Align::Left) => fixed("align left"),
        Align(self::Align::Center) => fixed("align center"),
        Align(self::Align::Right) => fixed("align right"),
        Align(self::Align::Justify) => fixed("align justify"),
        LineSpacingPercent(100) => fixed("line spacing single"),
        LineSpacingPercent(150) => fixed("line spacing 1.5 lines"),
        LineSpacingPercent(200) => fixed("line spacing double"),
        // NVDA's values of line spacing (its Word module): lines, or exactly so many points.
        LineSpacingPercent(percent) => say!(language, "line spacing {lines} lines", lines = format!("{:.1}", f64::from(*percent) / 100.0)),
        LineSpacingPoints(points) => say!(language, "line spacing exactly {points} pt", points),
        LeftIndent(Some(v)) => say!(language, "left indent {value}", value = v),
        LeftIndent(None) => fixed("no left indent"),
        RightIndent(Some(v)) => say!(language, "right indent {value}", value = v),
        RightIndent(None) => fixed("no right indent"),
        FirstLineIndent(Some(v)) => say!(language, "first line indent {value}", value = v),
        FirstLineIndent(None) => fixed("no first line indent"),
        HangingIndent(Some(v)) => say!(language, "hanging indent {value}", value = v),
        HangingIndent(None) => fixed("no hanging indent"),
        Centimetres(value) => {
            let one = (*value - 1.0).abs() < 0.005;
            count!(language, if one { 1 } else { 2 }, "{value} centimetre", "{value} centimetres", value = format!("{value:.2}"))
        }
        Page(n) => say!(language, "page {n}", n),
        Line(n) => say!(language, "line {n}", n),
        Link => fixed("link"),
        OutOfLink => fixed("out of link"),
        SpellingError => fixed("spelling error"),
        OutOfSpellingError => fixed("out of spelling error"),
        GrammarError => fixed("grammar error"),
        OutOfGrammarError => fixed("out of grammar error"),
        Comment => fixed("comment"),
        Quotation => fixed("block quote"),
        EmbeddedObject => fixed("embedded object"),
        Inserted => fixed("inserted"),
        Deleted => fixed("deleted"),
        Reformatted => fixed("formatting changed"),
        LinkNotFollowed => fixed("This link cannot be followed"),
        NoFormatting => fixed("No formatting information"),
        Toggled { name, on: true } => say!(language, "{name} on", name),
        Toggled { name, on: false } => say!(language, "{name} off", name),
        Through { first, last } => say!(language, "{first} through {last}", first, last),
        RowsSelected { first, last: None } => say!(language, "Row {row} selected", row = first),
        RowsSelected { first, last: Some(last) } => say!(language, "Rows {first} through {last} selected", first, last),
        RowsUnselected { first, last: None } => say!(language, "Row {row} unselected", row = first),
        RowsUnselected { first, last: Some(last) } => say!(language, "Rows {first} through {last} unselected", first, last),
        ColumnsSelected { first, last: None } => say!(language, "Column {column} selected", column = first),
        ColumnsSelected { first, last: Some(last) } => say!(language, "Columns {first} through {last} selected", first, last),
        ColumnsUnselected { first, last: None } => say!(language, "Column {column} unselected", column = first),
        ColumnsUnselected { first, last: Some(last) } => say!(language, "Columns {first} through {last} unselected", first, last),
        EntireDocument { selected } => {
            either(*selected, "entire document selected", "entire document unselected")
        }
        TooLong(count) => count!(language, *count, "1 character too long", "{count} characters too long"),
        // NVDA's Excel module (its catalog's word order put right in "already").
        ColumnHeadersSet(address) => say!(language, "Set {address} as start of column headers", address),
        ColumnHeadersAlready(address) => say!(language, "Already set {address} as start of column headers", address),
        ColumnHeadersRemoved(address) => say!(language, "Removed {address} from column headers", address),
        ColumnHeadersNotFound(address) => say!(language, "Cannot find {address} in column headers", address),
        RowHeadersSet(address) => say!(language, "Set {address} as start of row headers", address),
        RowHeadersAlready(address) => say!(language, "Already set {address} as start of row headers", address),
        RowHeadersRemoved(address) => say!(language, "Removed {address} from row headers", address),
        RowHeadersNotFound(address) => say!(language, "Cannot find {address} in row headers", address),
        SpeakRow(true) => fixed("Speak row"),
        SpeakRow(false) => fixed("Speak cell"),
        // NVDA's words for a comment in Word; a note of a cell is said as it is (its Excel module).
        CommentText { text, author: Some(author), date: Some(date) } => say!(language, "Comment: {text} by {author} on {date}", text, author, date),
        CommentText { text, author: Some(author), date: None } => say!(language, "Comment: {text} by {author}", text, author),
        CommentText { text, author: None, .. } => text.clone(),
        NoComment => fixed("No comments"),
        MisspelledWord(word) => say!(language, "Misspelled word: {word}", word),
        Context(sentence) => say!(language, "Context is {sentence}", sentence),
    }
}

/// The name of a color, as NVDA names it (`colors.RGB.name`): a grey by its
/// lightness; any other by its hue, how pale it is and how dark, brown for
/// a dark orange.
pub fn color_name(language: Language, (r, g, b): (u8, u8, u8)) -> String {
    let (h, s, v) = hsv(r, g, b);
    if s * v < 0.02 {
        let (_, name) = GREYS.iter().min_by(|a, b| (a.0 - v * 100.0).abs().total_cmp(&(b.0 - v * 100.0).abs())).expect("greys are named");
        return get_in(language, "color", name).to_string();
    }
    let (h, s, v) = (h * 360.0, s * 100.0, v * 100.0);
    let around = |k: f64| 180.0 - ((k - h).abs() - 180.0).abs();
    let hue = HUES.iter().min_by(|a, b| around(a.0).total_cmp(&around(b.0))).expect("hues are named");
    let nearest = |keys: &[f64], x: f64| *keys.iter().min_by(|a, b| (*a - x).abs().total_cmp(&(*b - x).abs())).expect("keys");
    let saturation = nearest(&[100.0, 60.0, 10.0], s);
    let mut brightness = nearest(&[100.0, 72.0, 44.0, 16.0], v);
    let mut name = hue.1;
    // A dark orange is brown.
    if let Some(brown) = BROWNS.iter().find(|(k, _)| *k == hue.0).filter(|_| brightness == 44.0 || brightness == 16.0) {
        brightness = if brightness == 44.0 { 72.0 } else { 44.0 };
        name = brown.1;
    }
    let template = TEMPLATES
        .iter()
        .find(|(sat, val, _)| *sat == saturation && *val == brightness)
        .map_or("{color}", |(_, _, template)| *template);
    crate::catalog::filled(get_in(language, "color", template), &[("color", &get_in(language, "color", name))])
}

/// Hue, saturation and value, each from 0 to 1, as Python's `colorsys` gives them.
fn hsv(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let v = max;
    if max == min {
        return (0.0, 0.0, v);
    }
    let s = (max - min) / max;
    let (rc, gc, bc) = ((max - r) / (max - min), (max - g) / (max - min), (max - b) / (max - min));
    let h = if r == max {
        bc - gc
    } else if g == max {
        2.0 + rc - bc
    } else {
        4.0 + gc - rc
    };
    ((h / 6.0).rem_euclid(1.0), s, v)
}

/// NVDA's greys, by lightness in percent.
const GREYS: &[(f64, &str)] = &[
    (100.0, "white"),
    (84.0, "very light grey"),
    (66.0, "light grey"),
    (50.0, "grey"),
    (34.0, "dark grey"),
    (16.0, "very dark grey"),
    (0.0, "black"),
];

/// NVDA's hues, by degrees.
const HUES: &[(f64, &str)] = &[
    (0.0, "red"),
    (15.0, "red-orange"),
    (30.0, "orange"),
    (45.0, "orange-yellow"),
    (60.0, "yellow"),
    (90.0, "yellow-green"),
    (120.0, "green"),
    (150.0, "green-aqua"),
    (180.0, "aqua"),
    (210.0, "aqua-blue"),
    (240.0, "blue"),
    (270.0, "blue-purple"),
    (300.0, "purple"),
    (312.0, "purple-pink"),
    (324.0, "pink"),
    (342.0, "pink-red"),
];

/// The dark oranges NVDA calls brown, by hue.
const BROWNS: &[(f64, &str)] = &[(15.0, "red-brown"), (30.0, "brown"), (45.0, "brown-yellow")];

/// How NVDA words a hue: by saturation and brightness.
const TEMPLATES: &[(f64, f64, &str)] = &[
    (100.0, 100.0, "bright {color}"),
    (100.0, 72.0, "{color}"),
    (100.0, 44.0, "dark {color}"),
    (100.0, 16.0, "very dark {color}"),
    (60.0, 100.0, "light pale {color}"),
    (60.0, 72.0, "pale {color}"),
    (60.0, 44.0, "dark pale {color}"),
    (60.0, 16.0, "very dark pale {color}"),
    (10.0, 100.0, "{color} white"),
    (10.0, 72.0, "{color} grey"),
    (10.0, 44.0, "dark {color} grey"),
    (10.0, 16.0, "very dark {color} grey"),
];

/// The words colors are named and described with.
pub(crate) fn color_words() -> impl Iterator<Item = &'static str> {
    let names = GREYS.iter().chain(HUES).chain(BROWNS).map(|(_, name)| *name);
    // A color as it is needs no words but its name.
    names.chain(TEMPLATES.iter().map(|(_, _, template)| *template).filter(|template| *template != "{color}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn office_messages_are_whole_in_each_language() {
        assert_eq!(office_text(English, &OfficeMessage::Toggled { name: "Bold".into(), on: true }), "Bold on");
        assert_eq!(office_text(Turkish, &OfficeMessage::Toggled { name: "Kalın".into(), on: false }), "Kalın kapalı");
        assert_eq!(office_text(Turkish, &OfficeMessage::Through { first: "A1 Ürün".into(), last: "B3 42".into() }), "A1 Ürün ile B3 42 arasında");
        assert_eq!(office_text(English, &OfficeMessage::RowsSelected { first: "3".into(), last: Some("5".into()) }), "Rows 3 through 5 selected");
        assert_eq!(office_text(Turkish, &OfficeMessage::ColumnsSelected { first: "B".into(), last: None }), "Sütun B seçildi");
        assert_eq!(office_text(English, &OfficeMessage::Centimetres(1.0)), "1.00 centimetre");
        assert_eq!(office_text(English, &OfficeMessage::TooLong(3)), "3 characters too long");
        assert_eq!(office_text(English, &OfficeMessage::ColumnHeadersRemoved("B2".into())), "Removed B2 from column headers");
        assert_eq!(office_text(Turkish, &OfficeMessage::EmbeddedObject), "gömülü nesne");
        assert_eq!(office_text(Turkish, &OfficeMessage::Inserted), "eklenmiş");
        assert_eq!(office_text(Turkish, &OfficeMessage::LineSpacingPercent(150)), "satır aralığı 1.5 satır");
    }

    #[test]
    fn colors_are_named_as_nvda_names_them() {
        assert_eq!(color_name(English, (0, 0, 0)), "black");
        assert_eq!(color_name(English, (255, 255, 255)), "white");
        assert_eq!(color_name(English, (255, 0, 0)), "bright red");
        assert_eq!(color_name(Turkish, (255, 0, 0)), "parlak kırmızı");
        assert_eq!(color_name(English, (0, 0, 128)), "dark blue");
        assert_eq!(color_name(English, (128, 64, 0)), "brown");
        assert_eq!(color_name(English, (128, 128, 128)), "grey");
    }
}
