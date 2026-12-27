//! NVDA's speech symbols: what a punctuation mark or symbol is called, at
//! which symbol level it is spoken, and whether the symbol itself still
//! goes to the synthesizer (for its pause). The files are NVDA's
//! `symbols.dic`, in its format: a `complexSymbols:` section of names and
//! patterns, and a `symbols:` section of the symbols with their fields.

use std::collections::HashMap;

/// NVDA's symbol levels (`characterProcessing.SymbolLevel`), with its values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SymbolLevel {
    None = 0,
    Some = 100,
    Most = 200,
    All = 300,
    /// Spoken even when a character is spoken by itself only.
    Char = 1000,
}

impl SymbolLevel {
    /// The levels a user can choose, in NVDA's order (NVDA+P goes through them).
    pub const CONFIGURABLE: [SymbolLevel; 4] = [SymbolLevel::None, SymbolLevel::Some, SymbolLevel::Most, SymbolLevel::All];

    /// The name of the level in files and settings: NVDA's.
    pub fn key(self) -> &'static str {
        match self {
            SymbolLevel::None => "none",
            SymbolLevel::Some => "some",
            SymbolLevel::Most => "most",
            SymbolLevel::All => "all",
            SymbolLevel::Char => "char",
        }
    }

    pub fn parse(key: &str) -> Option<SymbolLevel> {
        [SymbolLevel::None, SymbolLevel::Some, SymbolLevel::Most, SymbolLevel::All, SymbolLevel::Char].into_iter().find(|l| l.key() == key)
    }

    /// The next configurable level, around the end (NVDA's NVDA+P).
    pub fn next(self) -> SymbolLevel {
        SymbolLevel::CONFIGURABLE.into_iter().find(|l| *l > self).unwrap_or(SymbolLevel::None)
    }
}

/// When the symbol itself is sent to the synthesizer as well (NVDA's "preserve").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preserve {
    Never,
    Always,
    /// Only when the level is below the symbol's: then it is not replaced.
    NoRep,
}

impl Preserve {
    pub fn key(self) -> &'static str {
        match self {
            Preserve::Never => "never",
            Preserve::Always => "always",
            Preserve::NoRep => "norep",
        }
    }

    pub fn parse(key: &str) -> Option<Preserve> {
        [Preserve::Never, Preserve::Always, Preserve::NoRep].into_iter().find(|p| p.key() == key)
    }
}

/// One symbol as a file gives it: a field left out (`-`) is `None`, and
/// comes from the file below it (the built-in one, then English's).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Symbol {
    pub identifier: String,
    pub replacement: Option<String>,
    pub level: Option<SymbolLevel>,
    pub preserve: Option<Preserve>,
    pub display_name: Option<String>,
}

/// The symbols of one file, in its order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SymbolTable {
    /// Complex symbols: their name and their pattern (Python's syntax).
    pub complex: Vec<(String, String)>,
    pub symbols: Vec<Symbol>,
}

/// The escapes of an identifier that begins with a backslash.
const IDENTIFIER_ESCAPES: [(char, char); 8] =
    [('0', '\0'), ('t', '\t'), ('n', '\n'), ('r', '\r'), ('f', '\u{c}'), ('v', '\u{b}'), ('#', '#'), ('\\', '\\')];

impl SymbolTable {
    /// Read a file in NVDA's format. Lines that are not understood are
    /// passed over, as NVDA passes over them (it writes a warning). Of a
    /// symbol the file has more than once (NVDA's Turkish one does), the
    /// last line counts, all of it, in the place of the first.
    pub fn parse(text: &str) -> SymbolTable {
        #[derive(PartialEq)]
        enum Section {
            Before,
            Complex,
            Symbols,
        }
        let mut table = SymbolTable::default();
        let mut section = Section::Before;
        let mut known: HashMap<String, usize> = HashMap::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            match line {
                "complexSymbols:" => section = Section::Complex,
                "symbols:" => section = Section::Symbols,
                _ if section == Section::Complex => {
                    if let Some((identifier, pattern)) = line.split_once('\t') {
                        if !pattern.contains('\t') {
                            match table.complex.iter_mut().find(|(i, _)| i == identifier) {
                                Some(again) => again.1 = pattern.to_string(),
                                None => table.complex.push((identifier.to_string(), pattern.to_string())),
                            }
                        }
                    }
                }
                _ if section == Section::Symbols => {
                    if let Some(symbol) = parse_symbol(line) {
                        match known.get(&symbol.identifier) {
                            Some(at) => table.symbols[*at] = symbol,
                            None => {
                                known.insert(symbol.identifier.clone(), table.symbols.len());
                                table.symbols.push(symbol);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        table
    }

    /// The file in NVDA's format: what is left as it comes below is written `-`.
    pub fn render(&self) -> String {
        let mut out = String::new();
        if !self.complex.is_empty() {
            out.push_str("complexSymbols:\n");
            for (identifier, pattern) in &self.complex {
                out.push_str(&format!("{identifier}\t{pattern}\n"));
            }
            out.push('\n');
        }
        if !self.symbols.is_empty() {
            out.push_str("symbols:\n");
            for symbol in &self.symbols {
                out.push_str(&render_symbol(symbol));
                out.push('\n');
            }
        }
        out
    }

    /// The symbol of this identifier.
    pub fn get(&self, identifier: &str) -> Option<&Symbol> {
        self.symbols.iter().find(|s| s.identifier == identifier)
    }
}

fn field(text: &str) -> Option<String> {
    (text != "-").then(|| text.to_string())
}

fn parse_symbol(line: &str) -> Option<Symbol> {
    let mut fields: Vec<&str> = line.split('\t').collect();
    // Whatever the count, a last field that is a comment is the display name.
    let display_name = match fields.last() {
        Some(last) if last.starts_with('#') => {
            let name = last[1..].trim_start().to_string();
            fields.pop();
            Some(name)
        }
        _ => None,
    };
    let mut fields = fields.into_iter();
    let mut identifier = fields.next().filter(|i| !i.is_empty())?.to_string();
    if let Some(rest) = identifier.strip_prefix('\\') {
        let mut chars = rest.chars();
        if let Some(first) = chars.next() {
            let escaped = IDENTIFIER_ESCAPES.iter().find(|(e, _)| *e == first).map_or(first, |(_, c)| *c);
            identifier = std::iter::once(escaped).chain(chars).collect();
        }
    }
    let replacement = field(fields.next()?);
    let level = match fields.next() {
        Some(level) => match field(level) {
            Some(level) => Some(SymbolLevel::parse(&level)?),
            None => None,
        },
        None => None,
    };
    let preserve = match fields.next() {
        Some(preserve) => match field(preserve) {
            Some(preserve) => Some(Preserve::parse(&preserve)?),
            None => None,
        },
        None => None,
    };
    Some(Symbol { identifier, replacement, level, preserve, display_name })
}

fn render_symbol(symbol: &Symbol) -> String {
    let mut identifier = symbol.identifier.clone();
    if let Some(first) = identifier.chars().next() {
        if let Some((e, _)) = IDENTIFIER_ESCAPES.iter().find(|(_, c)| *c == first) {
            identifier = format!("\\{e}{}", &identifier[first.len_utf8()..]);
        }
    }
    let mut fields = vec![
        identifier,
        symbol.replacement.clone().unwrap_or_else(|| "-".into()),
        symbol.level.map_or("-", SymbolLevel::key).to_string(),
        symbol.preserve.map_or("-", Preserve::key).to_string(),
    ];
    // Optional fields left as they come are not written.
    while fields.len() > 2 && fields.last().is_some_and(|f| f == "-") {
        fields.pop();
    }
    if let Some(name) = &symbol.display_name {
        fields.push(format!("# {name}"));
    }
    fields.join("\t")
}

/// The built-in symbols of a language (`tr`, `pt_BR`): NVDA's file of it.
pub fn builtin(locale: &str) -> Option<SymbolTable> {
    crate::locale::symbols(locale).map(|text| SymbolTable::parse(&text))
}

/// The Unicode Consortium's names (CLDR) of the characters of a language,
/// emoji among them: NVDA's `cldr` symbol dictionary. Read each time it is
/// asked for: that takes a millisecond, and kept it would hold a megabyte
/// nobody looks at once the symbols are ready.
pub fn cldr(locale: &str) -> Option<SymbolTable> {
    crate::locale::cldr(locale).map(|text| SymbolTable::parse(&text))
}

/// Auri's own English names for symbols NVDA's Turkish symbols name and
/// its English ones do not: below English's, so that a language never has
/// a symbol English has no name for.
pub fn english_supplement() -> SymbolTable {
    SymbolTable::parse(include_str!("../data/symbols-en-auri.dic"))
}

/// A symbol with every field known: what a processor works with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Computed {
    pub identifier: String,
    pub replacement: String,
    pub level: SymbolLevel,
    pub preserve: Preserve,
    pub display_name: String,
    /// The pattern of a complex symbol.
    pub pattern: Option<String>,
}

/// NVDA's merge of the sources of a locale (`SpeechSymbolProcessor`):
/// `sources` first to last (the user's, the locale's, English's), the first
/// that gives a field gives it. Symbols without a replacement are left out;
/// the level is "all" and preserve "never" where no source says.
pub fn compute(sources: &[&SymbolTable]) -> Vec<Computed> {
    let mut order: Vec<String> = Vec::new();
    let mut merged: HashMap<String, (Symbol, Option<String>)> = HashMap::new();
    // Complex symbols first, as they take priority.
    for source in sources {
        for (identifier, pattern) in &source.complex {
            if !merged.contains_key(identifier) {
                order.push(identifier.clone());
                merged.insert(identifier.clone(), (Symbol { identifier: identifier.clone(), ..Default::default() }, Some(pattern.clone())));
            }
        }
    }
    for source in sources {
        for symbol in &source.symbols {
            let entry = merged.entry(symbol.identifier.clone()).or_insert_with(|| {
                order.push(symbol.identifier.clone());
                (Symbol { identifier: symbol.identifier.clone(), ..Default::default() }, None)
            });
            let known = &mut entry.0;
            known.replacement = known.replacement.take().or_else(|| symbol.replacement.clone());
            known.level = known.level.or(symbol.level);
            known.preserve = known.preserve.or(symbol.preserve);
            known.display_name = known.display_name.take().or_else(|| symbol.display_name.clone());
        }
    }
    order
        .into_iter()
        .filter_map(|identifier| {
            let (symbol, pattern) = merged.remove(&identifier)?;
            Some(Computed {
                replacement: symbol.replacement?,
                level: symbol.level.unwrap_or(SymbolLevel::All),
                preserve: symbol.preserve.unwrap_or(Preserve::Never),
                display_name: symbol.display_name.unwrap_or_else(|| identifier.clone()),
                identifier,
                pattern,
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "symbols_tests.rs"]
mod tests;
