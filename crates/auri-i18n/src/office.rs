//! What Auri says of office documents: how text is formatted, in NVDA's
//! words (its format fields, its LibreOffice and Excel modules), and what
//! Orca says where NVDA says nothing (selections of a spreadsheet, the
//! spelling checker's window). Turkish from NVDA's catalog, else Orca's.

use crate::Language::{self, English, Turkish};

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
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    let either = |on: bool, yes: (&str, &str), no: (&str, &str)| if on { fixed(yes.0, yes.1) } else { fixed(no.0, no.1) };
    let range = |first: &str, last: &Option<String>| match last {
        Some(last) => (first.to_string(), Some(last.clone())),
        None => (first.to_string(), None),
    };
    match message {
        FontSize(size) => match language {
            English => format!("{size} pt"),
            Turkish => format!("{size} punto"),
        },
        Bold(on) => either(*on, ("bold", "kalın"), ("no bold", "kalın değil")),
        Italic(on) => either(*on, ("italic", "italik"), ("no italic", "italik yok")),
        Underline(on) => either(*on, ("underlined", "altı çizili"), ("not underlined", "altı çizili değil")),
        Strikethrough(on) => either(*on, ("strikethrough", "üstü çizili"), ("no strikethrough", "üstü çizili değil")),
        Position(self::Position::Superscript) => fixed("superscript", "üst simge"),
        Position(self::Position::Subscript) => fixed("subscript", "alt simge"),
        Position(self::Position::Baseline) => fixed("baseline", "temel hiza"),
        Color { color, background: Some(background) } => match language {
            English => format!("{color} on {background}"),
            Turkish => format!("{background} üzerine {color}"),
        },
        Color { color, background: None } => color.clone(),
        Background(background) => match language {
            English => format!("{background} background"),
            Turkish => format!("arka plan rengi {background}"),
        },
        Style(name) => match language {
            English => format!("style {name}"),
            Turkish => format!("stil {name}"),
        },
        Align(self::Align::Left) => fixed("align left", "sola hizalı"),
        Align(self::Align::Center) => fixed("align center", "ortalı"),
        Align(self::Align::Right) => fixed("align right", "sağa hizalı"),
        Align(self::Align::Justify) => fixed("align justify", "iki yana hizalı"),
        LineSpacingPercent(100) => fixed("line spacing single", "satır aralığı tek"),
        LineSpacingPercent(150) => fixed("line spacing 1.5 lines", "satır aralığı 1.5 satır"),
        LineSpacingPercent(200) => fixed("line spacing double", "satır aralığı çift"),
        // NVDA's values of line spacing (its Word module): lines, or exactly so many points.
        LineSpacingPercent(percent) => match language {
            English => format!("line spacing {:.1} lines", f64::from(*percent) / 100.0),
            Turkish => format!("satır aralığı {:.1} satır", f64::from(*percent) / 100.0),
        },
        LineSpacingPoints(points) => match language {
            English => format!("line spacing exactly {points} pt"),
            Turkish => format!("satır aralığı tam olarak {points} pt"),
        },
        LeftIndent(Some(v)) => indent(language, ("left indent", "sol girinti"), v),
        LeftIndent(None) => fixed("no left indent", "sol girinti yok"),
        RightIndent(Some(v)) => indent(language, ("right indent", "sağ girinti"), v),
        RightIndent(None) => fixed("no right indent", "sağ girinti yok"),
        FirstLineIndent(Some(v)) => indent(language, ("first line indent", "ilk satır girintisi"), v),
        FirstLineIndent(None) => fixed("no first line indent", "ilk satır girintisi yok"),
        HangingIndent(Some(v)) => indent(language, ("hanging indent", "asılı girinti"), v),
        HangingIndent(None) => fixed("no hanging indent", "asılı girinti yok"),
        Centimetres(value) => match language {
            English if (*value - 1.0).abs() < 0.005 => format!("{value:.2} centimetre"),
            English => format!("{value:.2} centimetres"),
            Turkish => format!("{value:.2} santimetre"),
        },
        Page(n) => match language {
            English => format!("page {n}"),
            Turkish => format!("sayfa {n}"),
        },
        Line(n) => match language {
            English => format!("line {n}"),
            Turkish => format!("satır {n}"),
        },
        Link => fixed("link", "link"),
        OutOfLink => fixed("out of link", "link dışı"),
        SpellingError => fixed("spelling error", "yazım hatası"),
        OutOfSpellingError => fixed("out of spelling error", "yazım hatası dışı"),
        GrammarError => fixed("grammar error", "dilbilgisi hatası"),
        OutOfGrammarError => fixed("out of grammar error", "dilbilgisi hatası dışı"),
        Comment => fixed("comment", "açıklama"),
        Quotation => fixed("block quote", "alıntı"),
        EmbeddedObject => fixed("embedded object", "gömülü nesne"),
        Inserted => fixed("inserted", "eklenmiş"),
        Deleted => fixed("deleted", "silinmiş"),
        Reformatted => fixed("formatting changed", "biçimi değişmiş"),
        LinkNotFollowed => fixed("This link cannot be followed", "Bu link izlenemiyor"),
        NoFormatting => fixed("No formatting information", "Yazı biçimi bilgisi mevcut değil"),
        Toggled { name, on } => match (language, on) {
            (English, true) => format!("{name} on"),
            (English, false) => format!("{name} off"),
            (Turkish, true) => format!("{name} açık"),
            (Turkish, false) => format!("{name} kapalı"),
        },
        Through { first, last } => match language {
            English => format!("{first} through {last}"),
            Turkish => format!("{first} ile {last} arasında"),
        },
        RowsSelected { first, last } => lines(language, range(first, last), true, true),
        RowsUnselected { first, last } => lines(language, range(first, last), true, false),
        ColumnsSelected { first, last } => lines(language, range(first, last), false, true),
        ColumnsUnselected { first, last } => lines(language, range(first, last), false, false),
        EntireDocument { selected } => {
            either(*selected, ("entire document selected", "tüm belge seçildi"), ("entire document unselected", "tüm belge seçimi kaldırıldı"))
        }
        TooLong(count) => match (language, count) {
            (English, 1) => "1 character too long".to_string(),
            (English, n) => format!("{n} characters too long"),
            (Turkish, n) => format!("{n} karakter çok uzun"),
        },
        // NVDA's Excel module (its catalog's word order put right in "already").
        ColumnHeadersSet(address) => match language {
            English => format!("Set {address} as start of column headers"),
            Turkish => format!("{address} sütun başlığı olarak ayarlandı"),
        },
        ColumnHeadersAlready(address) => match language {
            English => format!("Already set {address} as start of column headers"),
            Turkish => format!("{address} zaten sütun başlığı olarak ayarlanmış"),
        },
        ColumnHeadersRemoved(address) => match language {
            English => format!("Removed {address} from column headers"),
            Turkish => format!("Sütun başlıklarından {address} kaldırıldı"),
        },
        ColumnHeadersNotFound(address) => match language {
            English => format!("Cannot find {address} in column headers"),
            Turkish => format!("Sütun başlıklarında {address} bulunamadı"),
        },
        RowHeadersSet(address) => match language {
            English => format!("Set {address} as start of row headers"),
            Turkish => format!("{address} satır başlığı olarak ayarlandı"),
        },
        RowHeadersAlready(address) => match language {
            English => format!("Already set {address} as start of row headers"),
            Turkish => format!("{address} zaten satır başlığı olarak ayarlanmış"),
        },
        RowHeadersRemoved(address) => match language {
            English => format!("Removed {address} from row headers"),
            Turkish => format!("{address} satır başlıklarından silindi"),
        },
        RowHeadersNotFound(address) => match language {
            English => format!("Cannot find {address} in row headers"),
            Turkish => format!("{address} satır başlıkları içinde bulunamadı"),
        },
        SpeakRow(true) => fixed("Speak row", "Satırı seslendir"),
        SpeakRow(false) => fixed("Speak cell", "Hücreyi seslendir"),
        // NVDA's words for a comment in Word; a note of a cell is said as it is (its Excel module).
        CommentText { text, author, date } => match (language, author, date) {
            (English, Some(a), Some(d)) => format!("Comment: {text} by {a} on {d}"),
            (English, Some(a), None) => format!("Comment: {text} by {a}"),
            (Turkish, Some(a), Some(d)) => format!("Açıklama: {text}, {a} tarafından, {d}"),
            (Turkish, Some(a), None) => format!("Açıklama: {text}, yazan: {a}"),
            (_, None, _) => text.clone(),
        },
        NoComment => fixed("No comments", "Açıklama yok"),
        MisspelledWord(word) => match language {
            English => format!("Misspelled word: {word}"),
            Turkish => format!("Yanlış yazılmış sözcük: {word}"),
        },
        Context(sentence) => match language {
            English => format!("Context is {sentence}"),
            Turkish => format!("Bağlam: {sentence}"),
        },
    }
}

/// The name of a color, as NVDA names it (`colors.RGB.name`): a grey by its
/// lightness; any other by its hue, how pale it is and how dark, brown for
/// a dark orange.
pub fn color_name(language: Language, (r, g, b): (u8, u8, u8)) -> String {
    let (h, s, v) = hsv(r, g, b);
    let pick = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    if s * v < 0.02 {
        let (_, en, tr) = GREYS.iter().min_by(|a, b| (a.0 - v * 100.0).abs().total_cmp(&(b.0 - v * 100.0).abs())).expect("greys are named");
        return pick(en, tr);
    }
    let (h, s, v) = (h * 360.0, s * 100.0, v * 100.0);
    let around = |k: f64| 180.0 - ((k - h).abs() - 180.0).abs();
    let hue = HUES.iter().min_by(|a, b| around(a.0).total_cmp(&around(b.0))).expect("hues are named");
    let nearest = |keys: &[f64], x: f64| *keys.iter().min_by(|a, b| (*a - x).abs().total_cmp(&(*b - x).abs())).expect("keys");
    let saturation = nearest(&[100.0, 60.0, 10.0], s);
    let mut brightness = nearest(&[100.0, 72.0, 44.0, 16.0], v);
    let mut name = (hue.1, hue.2);
    // A dark orange is brown.
    if let Some(brown) = BROWNS.iter().find(|(k, _, _)| *k == hue.0).filter(|_| brightness == 44.0 || brightness == 16.0) {
        brightness = if brightness == 44.0 { 72.0 } else { 44.0 };
        name = (brown.1, brown.2);
    }
    let template = TEMPLATES
        .iter()
        .find(|(sat, val, _, _)| *sat == saturation && *val == brightness)
        .map(|(_, _, en, tr)| (*en, *tr))
        .unwrap_or(("{color}", "{color}"));
    match language {
        English => template.0.replace("{color}", name.0),
        Turkish => template.1.replace("{color}", name.1),
    }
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
const GREYS: &[(f64, &str, &str)] = &[
    (100.0, "white", "beyaz"),
    (84.0, "very light grey", "çok açık gri"),
    (66.0, "light grey", "açık gri"),
    (50.0, "grey", "gri"),
    (34.0, "dark grey", "koyu gri"),
    (16.0, "very dark grey", "çok koyu gri"),
    (0.0, "black", "siyah"),
];

/// NVDA's hues, by degrees.
const HUES: &[(f64, &str, &str)] = &[
    (0.0, "red", "kırmızı"),
    (15.0, "red-orange", "kırmızı-turuncu"),
    (30.0, "orange", "turuncu"),
    (45.0, "orange-yellow", "turuncu-sarı"),
    (60.0, "yellow", "sarı"),
    (90.0, "yellow-green", "sarı-yeşil"),
    (120.0, "green", "yeşil"),
    (150.0, "green-aqua", "yeşil-aqua"),
    (180.0, "aqua", "açık deniz mavisi"),
    (210.0, "aqua-blue", "aqua-mavi"),
    (240.0, "blue", "mavi"),
    (270.0, "blue-purple", "mavi-mor"),
    (300.0, "purple", "mor"),
    (312.0, "purple-pink", "mor-pembe"),
    (324.0, "pink", "pembe"),
    (342.0, "pink-red", "pembe-kırmızı"),
];

/// The dark oranges NVDA calls brown, by hue.
const BROWNS: &[(f64, &str, &str)] = &[(15.0, "red-brown", "kızıl-kahve"), (30.0, "brown", "kahverengi"), (45.0, "brown-yellow", "kahve-sarı")];

/// How NVDA words a hue: by saturation and brightness.
const TEMPLATES: &[(f64, f64, &str, &str)] = &[
    (100.0, 100.0, "bright {color}", "parlak {color}"),
    (100.0, 72.0, "{color}", "{color}"),
    (100.0, 44.0, "dark {color}", "koyu {color}"),
    (100.0, 16.0, "very dark {color}", "çok koyu {color}"),
    (60.0, 100.0, "light pale {color}", "açık soluk {color}"),
    (60.0, 72.0, "pale {color}", "soluk {color}"),
    (60.0, 44.0, "dark pale {color}", "koyu soluk {color}"),
    (60.0, 16.0, "very dark pale {color}", "çok koyu soluk {color}"),
    (10.0, 100.0, "{color} white", "{color} beyaz"),
    (10.0, 72.0, "{color} grey", "{color} gri"),
    (10.0, 44.0, "dark {color} grey", "koyu {color} gri"),
    (10.0, 16.0, "very dark {color} grey", "çok koyu {color} gri"),
];

/// An indent of a kind, and how far.
fn indent(language: Language, kind: (&str, &str), value: &str) -> String {
    match language {
        English => format!("{} {value}", kind.0),
        Turkish => format!("{} {value}", kind.1),
    }
}

/// Rows or columns selected whole, or no longer selected (Orca's words).
fn lines(language: Language, (first, last): (String, Option<String>), rows: bool, selected: bool) -> String {
    match (language, rows, selected, last) {
        (English, true, true, None) => format!("Row {first} selected"),
        (English, true, true, Some(last)) => format!("Rows {first} through {last} selected"),
        (English, true, false, None) => format!("Row {first} unselected"),
        (English, true, false, Some(last)) => format!("Rows {first} through {last} unselected"),
        (English, false, true, None) => format!("Column {first} selected"),
        (English, false, true, Some(last)) => format!("Columns {first} through {last} selected"),
        (English, false, false, None) => format!("Column {first} unselected"),
        (English, false, false, Some(last)) => format!("Columns {first} through {last} unselected"),
        (Turkish, true, true, None) => format!("Satır {first} seçildi"),
        (Turkish, true, true, Some(last)) => format!("{first} ile {last} satırları arası seçildi"),
        (Turkish, true, false, None) => format!("Satır {first} seçimi kaldırıldı"),
        (Turkish, true, false, Some(last)) => format!("{first} ile {last} satırları arası seçimi kaldırıldı"),
        (Turkish, false, true, None) => format!("Sütun {first} seçildi"),
        (Turkish, false, true, Some(last)) => format!("{first} ile {last} sütunları arası seçildi"),
        (Turkish, false, false, None) => format!("Sütun {first} seçimi kaldırıldı"),
        (Turkish, false, false, Some(last)) => format!("{first} ile {last} sütunları arası seçimi kaldırıldı"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
