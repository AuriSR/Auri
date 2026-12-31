//! Text to cells, through liblouis's tables, as NVDA's `louisHelper`
//! translates: with braille characters in the text passing through as
//! their dots (`braille-patterns.cti`), the word at the cursor in computer
//! braille when asked, and the maps between characters and cells that the
//! cursor, the selection and the routing keys go by.
//!
//! Where no table can be read (liblouis's tables are not installed),
//! cells are North American computer braille, built in: one cell for each
//! character, a full cell for a character outside ASCII.

use crate::syllables::Language;
use louis::{Direction, EmphasisSpan, TranslationMode, TranslationModes, TranslationOptions};
use std::ops::Range;
use std::path::PathBuf;

/// The table NVDA uses where its language has none of its own.
pub const DEFAULT_TABLE: &str = "en-ueb-g1.ctb";

/// The table for a language, as NVDA's `getDefaultTableForCurLang` gives it.
pub fn table_for_language(language: &str) -> &'static str {
    match language.split(['_', '-']).next().unwrap_or_default() {
        "ar" => "ar-ar-g1.utb",
        "bg" => "bg.utb",
        "ca" => "ca-g1.ctb",
        "cs" => "cs-g1.ctb",
        "da" => "da-dk-g16.ctb",
        "de" => "de-g1.ctb",
        "el" => "el.ctb",
        "es" | "gl" => "Es-Es-G0.utb",
        "fa" => "fa-ir-g1.utb",
        "fi" => "fi-fi-8dot.ctb",
        "fr" => "fr-bfu-comp8.utb",
        "he" => "he-IL-comp8.utb",
        "hr" => "hr-comp8.utb",
        "hu" => "hu-hu-g1.ctb",
        "it" => "it-it-comp6.utb",
        "ja" => "ja-kantenji.utb",
        "ko" => "ko-g1.ctb",
        "nb" | "nn" | "no" => "no-no-g1.ctb",
        "nl" => "nl-comp8.utb",
        "pl" => "pl-pl-comp8.ctb",
        "pt" => "pt-pt-g1.utb",
        "ro" => "ro-g0.utb",
        "ru" => "ru-litbrl.ctb",
        "sk" => "sk-g1.ctb",
        // NVDA has none for Serbian, where its English one would show nothing of Cyrillic.
        "sr" => "sr-g1.ctb",
        "sv" => "sv-g0.utb",
        "tr" => "tr-g1.ctb",
        "uk" => "uk.utb",
        "vi" => "vi-vn-g1.ctb",
        "zh" if ["TW", "HK", "Hant"].iter().any(|r| language.ends_with(r)) => "zh-tw.ctb",
        "zh" => "zhcn-cbs.ctb",
        _ => DEFAULT_TABLE,
    }
}

/// Where tables are looked for: `LOUIS_TABLE_PATH`, then where liblouis installs them.
pub(crate) fn search_path() -> Vec<PathBuf> {
    let mut path: Vec<PathBuf> = std::env::var_os("LOUIS_TABLE_PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    path.extend(["/usr/share/liblouis/tables", "/usr/local/share/liblouis/tables"].map(PathBuf::from));
    path
}

/// Text translated.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cells {
    /// The dots of each cell, dot 1 the lowest bit.
    pub dots: Vec<u8>,
    /// For each character of the text, the cell its translation starts at.
    pub to_cell: Vec<usize>,
    /// For each cell, the character it was translated from.
    pub to_char: Vec<usize>,
    /// The cell of the cursor, when it was given.
    pub cursor: Option<usize>,
}

/// How letters stand out, where the table has signs for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    Bold,
    Italic,
    Underline,
}

impl Emphasis {
    /// The class liblouis's tables declare it under.
    fn class(self) -> &'static str {
        match self {
            Emphasis::Bold => "bold",
            Emphasis::Italic => "italic",
            Emphasis::Underline => "underline",
        }
    }
}

/// How a text is translated.
#[derive(Clone, Copy, Debug, Default)]
pub struct Manner<'a> {
    /// The character the cursor is at.
    pub cursor: Option<usize>,
    /// The word at the cursor in computer braille.
    pub expand_at_cursor: bool,
    /// What stands out, in characters of the text.
    pub emphasis: &'a [(Range<usize>, Emphasis)],
    /// Characters that are another way of writing a letter are translated as that letter (NVDA's Unicode normalization).
    pub normalize: bool,
}

/// A table, compiled; or the built-in computer braille, when it could not be read.
pub struct Translator {
    table: Option<louis::Translator>,
    name: String,
    /// The language the table is for, when its words can be divided.
    language: Option<Language>,
}

impl std::fmt::Debug for Translator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Translator({}{})", self.name, if self.table.is_some() { "" } else { ", built-in" })
    }
}

impl Translator {
    /// The table named (a file of liblouis's tables, such as `en-ueb-g1.ctb`).
    pub fn new(table: &str) -> Translator {
        let compiled = louis::Translator::with_search_path(&[table, "braille-patterns.cti"], Direction::Forward, search_path());
        match compiled {
            Ok(t) => Translator { table: Some(t), name: table.to_string(), language: metadata(table, "language").and_then(|l| Language::of(&l)) },
            Err(e) => {
                tracing::warn!(table, error = %e, "the braille table could not be read: computer braille instead");
                Translator::computer_braille()
            }
        }
    }

    /// The first of `tables` that can be read: one that is gone, or was never
    /// installed, leaves braille in the next, not in computer braille.
    pub fn first_of(tables: &[&str]) -> Translator {
        let mut found = Translator::computer_braille();
        for table in tables {
            found = Translator::new(table);
            if found.has_table() {
                break;
            }
        }
        found
    }

    /// The built-in computer braille.
    pub fn computer_braille() -> Translator {
        Translator { table: None, name: "computer braille".into(), language: None }
    }

    /// The language words are divided in where the text says none: the
    /// table's, else `tag`.
    pub fn or_language(mut self, tag: &str) -> Translator {
        self.language = self.language.or_else(|| Language::of(tag));
        self
    }

    /// The language words are divided in where the text says none.
    pub fn language(&self) -> Option<Language> {
        self.language
    }

    /// The table's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the table was read (else it is the built-in computer braille).
    pub fn has_table(&self) -> bool {
        self.table.is_some()
    }

    /// Translate `text`, the cursor at character `cursor`, the word at it
    /// in computer braille when `expand_at_cursor`.
    pub fn translate(&self, text: &str, cursor: Option<usize>, expand_at_cursor: bool) -> Cells {
        self.translate_as(text, &Manner { cursor, expand_at_cursor, ..Manner::default() })
    }

    /// Translate `text` in a `manner`.
    pub fn translate_as(&self, text: &str, manner: &Manner<'_>) -> Cells {
        if !manner.normalize || text.is_ascii() {
            return self.translate_plain(text, manner);
        }
        let (plain, places) = auri_text::normalized_places(text);
        // For each character of the text, the first one it became: that of
        // what is seen as one character with it.
        let mut became = Vec::with_capacity(text.len());
        for place in 0..text.chars().count() {
            became.push(places.partition_point(|p| *p <= place).checked_sub(1).map_or(0, |last| places.partition_point(|p| *p < places[last])));
        }
        let end = places.len();
        let at = |place: usize| became.get(place).copied().unwrap_or(end);
        let emphasis: Vec<_> = manner.emphasis.iter().map(|(range, e)| (at(range.start)..at(range.end), *e)).collect();
        let cells = self.translate_plain(&plain, &Manner { cursor: manner.cursor.map(at), emphasis: &emphasis, ..*manner });
        Cells {
            to_cell: became.iter().map(|b| cells.to_cell.get(*b).copied().unwrap_or(cells.dots.len())).collect(),
            to_char: cells.to_char.iter().map(|c| places.get(*c).copied().unwrap_or(0)).collect(),
            ..cells
        }
    }

    fn translate_plain(&self, text: &str, manner: &Manner<'_>) -> Cells {
        let cursor = manner.cursor;
        let Some(table) = &self.table else { return computer_braille(text, cursor) };
        let mut options = TranslationOptions::default();
        if let Some(cursor) = cursor {
            options = options.with_cursor_position(cursor);
            if manner.expand_at_cursor {
                options = options.with_modes([TranslationMode::CompbrlAtCursor].into_iter().collect::<TranslationModes>());
            }
        }
        if !manner.emphasis.is_empty() {
            options = options.with_emphasis(manner.emphasis.iter().map(|(range, e)| EmphasisSpan::new(e.class(), range.clone())).collect());
        }
        // Tabs and line ends are spaces on a display.
        let flat: String = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
        let result = table.translate_with_options(&flat, &options);
        let dots: Vec<u8> = result.output().chars().map(dots_of).collect();
        let mut to_char = result.input_positions().to_vec();
        let mut to_cell = result.output_positions().to_vec();
        let (chars, cells) = (flat.chars().count(), dots.len());
        // The maps are whole whatever the table did.
        to_char.resize(cells, chars.saturating_sub(1));
        to_cell.resize(chars, cells.saturating_sub(1));
        let cursor = cursor.map(|c| result.cursor_position().unwrap_or_else(|| to_cell.get(c).copied().unwrap_or(cells)));
        Cells { dots, to_cell, to_char, cursor }
    }
}

/// Cells to text, through a table read backwards, as NVDA's braille input
/// back-translates what is typed on a display's keyboard.
pub struct BackTranslator {
    table: Option<louis::Translator>,
    name: String,
    contracted: bool,
}

impl std::fmt::Debug for BackTranslator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BackTranslator({}{})", self.name, if self.table.is_some() { "" } else { ", built-in" })
    }
}

impl BackTranslator {
    /// The table named; the built-in computer braille when it cannot be read.
    pub fn new(table: &str) -> BackTranslator {
        match louis::Translator::with_search_path(&[table, "braille-patterns.cti"], Direction::Backward, search_path()) {
            Ok(t) => BackTranslator { table: Some(t), name: table.to_string(), contracted: contracted(table) },
            Err(e) => {
                tracing::warn!(table, error = %e, "the braille input table could not be read: computer braille instead");
                BackTranslator { table: None, name: table.to_string(), contracted: false }
            }
        }
    }

    /// The first of `tables` that can be read, under the name of the first: what was asked for.
    pub fn first_of(tables: &[&str]) -> BackTranslator {
        let read = tables.iter().map(|table| BackTranslator::new(table)).find(|t| t.table.is_some());
        let asked = tables.first().copied().unwrap_or(DEFAULT_TABLE);
        read.map_or_else(|| BackTranslator::new(asked), |t| BackTranslator { name: asked.to_string(), ..t })
    }

    /// The name of the table that was asked for.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the table contracts words: what cells mean is known only once the word ends.
    pub fn contracted(&self) -> bool {
        self.contracted
    }

    /// The text of `cells`; `partial` when the word may go on (no word
    /// ends after the last cell). Cells the table makes nothing of (yet: the
    /// first of a sign of two) are left out, as NVDA reads them back
    /// (`noUndefinedDots`), not written as their dots.
    pub fn back(&self, cells: &[u8], partial: bool) -> String {
        let Some(table) = &self.table else { return cells.iter().map(|d| computer_braille_char(*d)).collect() };
        let mut modes = vec![TranslationMode::NoUndefined];
        if partial {
            modes.push(TranslationMode::PartialTrans);
        }
        let options = TranslationOptions::default().with_modes(modes.into_iter().collect::<TranslationModes>());
        table.translate_with_options(&unicode(cells), &options).output().to_string()
    }
}

/// The tables NVDA takes as contracted (its `brailleTables`, `contracted=True`):
/// many say nothing of it in their metadata, and a few whose later cells change
/// what earlier ones meant (Indic, Hebrew, Thai) are not contracted by name.
const CONTRACTED: &[&str] = &[
    "afr-za-g2.ctb",
    "ar-ar-g2.ctb",
    "as-in-g1.utb",
    "be-in-g1.utb",
    "cy-cy-g2.ctb",
    "da-dk-g26.ctb",
    "da-dk-g26_1993.ctb",
    "da-dk-g28.ctb",
    "da-dk-g28_1993.ctb",
    "de-g2.ctb",
    "de-g2-detailed.ctb",
    "en-GB-g2.ctb",
    "en-g3.ctb",
    "en-nz-g2.ctb",
    "en-ueb-g2.ctb",
    "en-us-g2.ctb",
    "es-g2.ctb",
    "fil-g2.ctb",
    "fr-bfu-g2.ctb",
    "ga-g2.ctb",
    "gu-in-g1.utb",
    "hbo.utb",
    "hbo-cantillated.utb",
    "hbo-slim.utb",
    "hi-in-g1.utb",
    "hu-hu-g2.ctb",
    "ka-in-g1.utb",
    "ko-2006-g2.ctb",
    "ko-g2.ctb",
    "ks-in-g1.utb",
    "ml-in-g1.utb",
    "mn-in-g1.utb",
    "ms-my-g2.ctb",
    "mn-MN-g2.ctb",
    "mr-in-g1.utb",
    "my-g2.ctb",
    "No-No-g2.ctb",
    "No-No-g3.ctb",
    "np-in-g1.utb",
    "nso-za-g2.ctb",
    "or-in-g1.utb",
    "Pt-Pt-g2.ctb",
    "pu-in-g1.utb",
    "ru-ru-g1.ctb",
    "sa-in-g1.utb",
    "sot-za-g2.ctb",
    "sv-g1.ctb",
    "sv-6g1d.ctb",
    "sv-g2.ctb",
    "sv-6g2d.ctb",
    "sv-8g1n.ctb",
    "sv-8g1d.ctb",
    "sv-8g2n.ctb",
    "sv-8g2d.ctb",
    "sw-ke-g1-2.ctb",
    "sw-ke-g1-3.ctb",
    "sw-ke-g1-4.ctb",
    "sw-ke-g1-5.ctb",
    "sw-ke-g2.ctb",
    "te-in-g1.utb",
    "th-g1.utb",
    "th-g2.ctb",
    "tr-g2.ctb",
    "tsn-za-g2.ctb",
    "ur-pk-g2.ctb",
    "ve-za-g2.ctb",
    "vi-vn-g2.ctb",
    "xh-za-g2.ctb",
    "zhcn-g2.ctb",
    "zu-za-g2.ctb",
];

/// Tables NVDA takes as not contracted whose metadata says they are.
const NOT_CONTRACTED: &[&str] = &["de-g1.ctb", "de-g1-detailed.ctb", "el.ctb", "vi-vn-g1.ctb", "vi-saigon-g1.ctb"];

/// Whether a table contracts words: as NVDA has it for the tables it knows,
/// else as the table says among its metadata (`#+contraction: full` or `partial`).
fn contracted(table: &str) -> bool {
    let name = std::path::Path::new(table).file_name().and_then(|n| n.to_str()).unwrap_or(table);
    if CONTRACTED.contains(&name) {
        return true;
    }
    if NOT_CONTRACTED.contains(&name) {
        return false;
    }
    metadata(table, "contraction").is_some_and(|v| matches!(v.as_str(), "full" | "partial"))
}

/// What a table says of itself under `key` in the lines it starts with (`#+language: tr`).
fn metadata(table: &str, key: &str) -> Option<String> {
    let text = search_path().into_iter().find_map(|dir| std::fs::read(dir.join(table)).ok())?;
    let text = String::from_utf8_lossy(&text);
    let mut lines = text.lines().take_while(|l| l.trim().is_empty() || l.starts_with('#'));
    lines.find_map(|l| l.strip_prefix("#+")?.strip_prefix(key)?.strip_prefix(':').map(|v| v.trim().to_string()))
}

/// The character of a cell in the built-in computer braille.
fn computer_braille_char(dots: u8) -> char {
    match COMPUTER_BRAILLE.iter().position(|d| *d == dots) {
        Some(i) => char::from(0x20 + i as u8),
        None => char::from_u32(0x2800 + u32::from(dots)).unwrap_or(' '),
    }
}

/// The dots of a Unicode braille character; any other character, which a
/// table should not give, is a full cell.
fn dots_of(c: char) -> u8 {
    match u32::from(c) {
        n @ 0x2800..=0x28FF => (n - 0x2800) as u8,
        _ => 0xFF,
    }
}

/// North American computer braille (liblouis's `en-us-comp8-ext.utb`),
/// for the characters from space to `~`.
const COMPUTER_BRAILLE: [u8; 95] = [
    0x00, 0x2E, 0x10, 0x3C, 0x2B, 0x29, 0x2F, 0x04, 0x37, 0x3E, 0x21, 0x2C, 0x20, 0x24, 0x28, 0x0C, 0x34, 0x02, 0x06, 0x12, 0x32, 0x22, 0x16, 0x36,
    0x26, 0x14, 0x31, 0x30, 0x23, 0x3F, 0x1C, 0x39, 0x48, 0x41, 0x43, 0x49, 0x59, 0x51, 0x4B, 0x5B, 0x53, 0x4A, 0x5A, 0x45, 0x47, 0x4D, 0x5D, 0x55,
    0x4F, 0x5F, 0x57, 0x4E, 0x5E, 0x65, 0x67, 0x7A, 0x6D, 0x7D, 0x75, 0x6A, 0x73, 0x7B, 0x58, 0x38, 0x08, 0x01, 0x03, 0x09, 0x19, 0x11, 0x0B, 0x1B,
    0x13, 0x0A, 0x1A, 0x05, 0x07, 0x0D, 0x1D, 0x15, 0x0F, 0x1F, 0x17, 0x0E, 0x1E, 0x25, 0x27, 0x3A, 0x2D, 0x3D, 0x35, 0x2A, 0x33, 0x3B, 0x18,
];

fn computer_braille(text: &str, cursor: Option<usize>) -> Cells {
    let dots: Vec<u8> = text
        .chars()
        .map(|c| match c {
            ' '..='~' => COMPUTER_BRAILLE[c as usize - 0x20],
            c if c.is_whitespace() => 0,
            '\u{2800}'..='\u{28FF}' => dots_of(c),
            _ => 0xFF,
        })
        .collect();
    let identity: Vec<usize> = (0..dots.len()).collect();
    Cells { cursor: cursor.map(|c| c.min(dots.len())), dots, to_cell: identity.clone(), to_char: identity }
}

/// The cells as Unicode braille, as the output log and the tests show them.
pub fn unicode(dots: &[u8]) -> String {
    dots.iter().map(|d| char::from_u32(0x2800 + u32::from(*d)).unwrap_or(' ')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed() -> bool {
        std::path::Path::new("/usr/share/liblouis/tables/en-ueb-g1.ctb").exists()
    }

    #[test]
    fn a_table_translates_and_maps_characters_to_cells_and_back() {
        if !installed() {
            return;
        }
        let t = Translator::new("en-ueb-g1.ctb");
        assert!(t.has_table());
        let c = t.translate("Hello 42", Some(6), false);
        assert_eq!(unicode(&c.dots), "⠠⠓⠑⠇⠇⠕⠀⠼⠙⠃");
        // The capital sign and the number sign are cells of the letter and the digit after them.
        assert_eq!(c.to_cell, [0, 2, 3, 4, 5, 6, 7, 9]);
        assert_eq!(c.to_char, [0, 0, 1, 2, 3, 4, 5, 6, 6, 7]);
        assert_eq!(c.cursor, Some(7));
        // The word at the cursor expanded: computer braille, without the number sign.
        assert_eq!(unicode(&t.translate("Hello 42", Some(6), true).dots[7..]), "⠲⠆");
        // Braille in the text is itself; a tab is a space.
        assert_eq!(unicode(&t.translate("a\t⠿", None, true).dots), "⠁⠀⠿");
    }

    #[test]
    fn turkish_has_its_own_table() {
        assert_eq!(table_for_language("tr"), "tr-g1.ctb");
        assert_eq!(table_for_language("tr_TR"), "tr-g1.ctb");
        assert_eq!(table_for_language("en"), DEFAULT_TABLE);
        if installed() {
            assert_eq!(unicode(&Translator::new("tr-g1.ctb").translate("şiş", None, true).dots), "⠩⠊⠩");
        }
    }

    #[test]
    fn a_character_that_is_another_way_of_writing_letters_is_those_letters_where_it_is_asked_for() {
        if !installed() {
            return;
        }
        let t = Translator::new("en-ueb-g1.ctb");
        assert!(t.language().is_some());
        let manner = Manner { cursor: Some(2), normalize: true, ..Manner::default() };
        // A ligature, a letter and its mark, and a letter after them.
        let c = t.translate_as("ﬁe\u{301}x", &manner);
        assert_eq!(c.dots, t.translate("fiéx", None, false).dots);
        // The ligature is two cells; the letter with its mark is one character, whose cells both are.
        assert_eq!((c.to_cell[0], c.to_cell[1] == c.to_cell[2], c.cursor), (0, true, Some(c.to_cell[1])));
        assert_eq!(c.to_char[..2], [0, 0]);
        assert_eq!(c.to_char.last(), Some(&3));
        assert_ne!(t.translate("ﬁ", None, false).dots, t.translate("fi", None, false).dots);
    }

    #[test]
    fn what_stands_out_has_the_signs_of_the_table() {
        if !installed() {
            return;
        }
        let t = Translator::new("en-ueb-g1.ctb");
        let emphasis = [(2..5, Emphasis::Bold)];
        let c = t.translate_as("a big cat", &Manner { emphasis: &emphasis, ..Manner::default() });
        // The sign of a word in bold.
        assert_eq!(unicode(&c.dots), "⠁⠀⠘⠂⠃⠊⠛⠀⠉⠁⠞");
    }

    #[test]
    fn typed_cells_are_read_back_into_text() {
        if !installed() {
            return;
        }
        let g1 = BackTranslator::new("en-ueb-g1.ctb");
        assert!(!g1.contracted());
        assert_eq!(g1.back(&Translator::new("en-ueb-g1.ctb").translate("Hello 42", None, false).dots, false), "Hello 42");
        // The number sign alone is no text yet; nor the first cell of a sign of two ("@").
        assert_eq!(g1.back(&[0x3C], true), "");
        assert_eq!(g1.back(&[0x08], true), "");
        assert_eq!(g1.back(&[0x08, 0x01], true), "@");
        // NVDA's contracted tables, also where the table does not say so; and one it takes as not.
        assert!(BackTranslator::new("en-us-g2.ctb").contracted() && BackTranslator::new("tr-g2.ctb").contracted());
        assert!(!BackTranslator::new("de-g1.ctb").contracted());
        let g2 = BackTranslator::new("en-ueb-g2.ctb");
        assert!(g2.contracted());
        // "tgr" is "together" once the word ends.
        assert_eq!(g2.back(&[0x1E, 0x1B, 0x17, 0x00], false), "together ");
        assert_eq!(BackTranslator::new("tr-g1.ctb").back(&[0x29, 0x0A, 0x29], false), "şiş");
    }

    #[test]
    fn without_the_table_it_is_computer_braille() {
        let t = Translator::new("no-such-table.ctb");
        assert!(!t.has_table());
        let c = t.translate("Ab 1é", Some(2), true);
        assert_eq!(unicode(&c.dots), "⡁⠃⠀⠂⣿");
        assert_eq!((c.to_cell, c.to_char, c.cursor), (vec![0, 1, 2, 3, 4], vec![0, 1, 2, 3, 4], Some(2)));
        let back = BackTranslator::new("no-such-table.ctb");
        assert_eq!(back.back(&c.dots, false), "Ab 1\u{28FF}");
    }
}
