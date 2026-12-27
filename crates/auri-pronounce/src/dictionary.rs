//! NVDA's speech dictionaries (`speechDictHandler`): entries that replace a
//! pattern in what is spoken, each anywhere, as a whole word, as part of a
//! word, at the start or the end of one, as a regular expression, or as a
//! shell-style wildcard; in NVDA's file format.

use fancy_regex::{Captures, Regex, RegexBuilder};

/// How the pattern of an entry matches (NVDA's `EntryType`, with its values).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EntryKind {
    #[default]
    Anywhere = 0,
    Regex = 1,
    WholeWord = 2,
    PartOfWord = 3,
    StartOfWord = 4,
    EndOfWord = 5,
    Unix = 6,
}

impl EntryKind {
    pub const ALL: [EntryKind; 7] = [
        EntryKind::Anywhere,
        EntryKind::WholeWord,
        EntryKind::PartOfWord,
        EntryKind::StartOfWord,
        EntryKind::EndOfWord,
        EntryKind::Regex,
        EntryKind::Unix,
    ];

    pub fn from_number(n: u8) -> Option<EntryKind> {
        EntryKind::ALL.into_iter().find(|k| *k as u8 == n)
    }

    /// The stable name of the kind, for the interface: ASCII, never shown.
    pub fn key(self) -> &'static str {
        match self {
            EntryKind::Anywhere => "anywhere",
            EntryKind::Regex => "regex",
            EntryKind::WholeWord => "word",
            EntryKind::PartOfWord => "part-of-word",
            EntryKind::StartOfWord => "start-of-word",
            EntryKind::EndOfWord => "end-of-word",
            EntryKind::Unix => "unix",
        }
    }

    pub fn parse(key: &str) -> Option<EntryKind> {
        EntryKind::ALL.into_iter().find(|k| k.key() == key)
    }
}

/// One entry of a dictionary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub pattern: String,
    pub replacement: String,
    pub comment: String,
    pub case_sensitive: bool,
    pub kind: EntryKind,
}

/// Python's `re.escape`, as far as a pattern needs it: everything but letters, digits and `_`.
fn escape(text: &str) -> String {
    text.chars().map(|c| if c.is_alphanumeric() || c == '_' { c.to_string() } else { format!("\\x{{{:x}}}", c as u32) }).collect()
}

/// Python's `fnmatch.translate` without its end anchor: `*`, `?` and `[...]`.
fn wildcard(pattern: &str, case_sensitive: bool) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::from("(?s:");
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '*' => out.push_str(".*"),
            '?' => out.push('.'),
            '[' => {
                // A class runs to its closing bracket; one that does not close is a bracket.
                let mut j = i + 1;
                if j < chars.len() && chars[j] == '!' {
                    j += 1;
                }
                if j < chars.len() && chars[j] == ']' {
                    j += 1;
                }
                while j < chars.len() && chars[j] != ']' {
                    j += 1;
                }
                if j >= chars.len() {
                    out.push_str("\\[");
                } else {
                    let inner: String = chars[i + 1..j].iter().collect();
                    let (negated, inner) = match inner.strip_prefix('!') {
                        Some(rest) => (true, rest.to_string()),
                        None => (false, inner),
                    };
                    let inner: String = inner.chars().map(|c| if c == '-' { "-".to_string() } else { escape(&c.to_string()) }).collect();
                    out.push('[');
                    if negated {
                        out.push('^');
                    }
                    out.push_str(&inner);
                    out.push(']');
                    i = j;
                }
            }
            c => out.push_str(&fold_i(&escape(&c.to_string()), case_sensitive)),
        }
        i += 1;
    }
    out.push(')');
    out
}

/// The letters Python's `re` takes for one another when case does not count:
/// i, I, the dotless ı and the dotted İ (its `_equivalences`, and its lower
/// case of İ). Turkish text needs them; Rust's case folding pairs I and i alone.
const TURKISH_I: [char; 4] = ['i', 'I', 'ı', 'İ'];

/// A literal of a pattern (escaped) as it is matched when case does not count.
fn fold_i(escaped: &str, case_sensitive: bool) -> String {
    if case_sensitive {
        return escaped.to_string();
    }
    escaped.chars().map(|c| if TURKISH_I.contains(&c) { "[iIıİ]".to_string() } else { c.to_string() }).collect()
}

/// The groups a replacement names (Python's `\1`, `\g<n>`, `\g<name>`): by number, and by name.
fn named_groups(template: &str) -> (Vec<usize>, Vec<String>) {
    let chars: Vec<char> = template.chars().collect();
    let (mut numbers, mut names) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i + 1 < chars.len() {
        if chars[i] != '\\' {
            i += 1;
            continue;
        }
        match chars[i + 1] {
            d @ '1'..='9' => {
                let mut n = d.to_digit(10).unwrap_or(0) as usize;
                if let Some(e) = chars.get(i + 2).and_then(|c| c.to_digit(10)) {
                    n = n * 10 + e as usize;
                }
                numbers.push(n);
            }
            'g' if chars.get(i + 2) == Some(&'<') => {
                if let Some(close) = chars[i + 3..].iter().position(|c| *c == '>') {
                    let name: String = chars[i + 3..i + 3 + close].iter().collect();
                    match name.parse::<usize>() {
                        Ok(n) => numbers.push(n),
                        Err(_) => names.push(name),
                    }
                }
            }
            _ => {}
        }
        i += 2;
    }
    (numbers, names)
}

impl Entry {
    /// The pattern as it is matched, as NVDA builds it (`SpeechDictEntry.__post_init__`).
    fn regex_source(&self) -> String {
        let escaped = fold_i(&escape(&self.pattern), self.case_sensitive);
        match self.kind {
            EntryKind::Anywhere => escaped,
            EntryKind::Regex => self.pattern.clone(),
            EntryKind::WholeWord => format!(r"\b{escaped}\b"),
            EntryKind::PartOfWord => format!(r"(?<=\w){escaped}|{escaped}(?=\w)"),
            EntryKind::StartOfWord => format!(r"\b{escaped}(?=\w)"),
            EntryKind::EndOfWord => format!(r"(?<=\w){escaped}\b"),
            EntryKind::Unix => wildcard(&self.pattern, self.case_sensitive),
        }
    }

    /// The entry made ready to apply; an error says why its pattern is no pattern.
    pub fn compile(&self) -> Result<Compiled, String> {
        let regex = RegexBuilder::new(&self.regex_source()).case_insensitive(!self.case_sensitive).build().map_err(|e| e.to_string())?;
        // A group the replacement names and the pattern has not: Python's "invalid group reference".
        if self.kind == EntryKind::Regex {
            let (numbers, names) = named_groups(&self.replacement);
            let known: Vec<&str> = regex.capture_names().flatten().collect();
            if numbers.iter().any(|n| *n >= regex.captures_len()) || names.iter().any(|n| !known.contains(&n.as_str())) {
                return Err("invalid group reference".into());
            }
        }
        Ok(Compiled { regex, replacement: self.replacement.clone(), expands: self.kind == EntryKind::Regex })
    }
}

/// An entry ready to apply.
pub struct Compiled {
    regex: Regex,
    replacement: String,
    /// The replacement names groups of the match (a regular expression's, in Python's syntax).
    expands: bool,
}

/// Python's `re.sub` template: `\1` to `\99` and `\g<n>` / `\g<name>` are
/// groups, `\n`, `\t`, `\\` what they are; another escape stays.
fn expand(caps: &Captures<'_>, template: &str) -> String {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c != '\\' || i + 1 >= chars.len() {
            out.push(c);
            i += 1;
            continue;
        }
        let next = chars[i + 1];
        match next {
            // Python's octal escapes: \0 is the character 0 (made a space when spoken).
            '0' => {
                let digits: String = chars[i + 1..].iter().take(3).take_while(|c| ('0'..='7').contains(c)).collect();
                out.push(char::from_u32(u32::from_str_radix(&digits, 8).unwrap_or(0)).unwrap_or('\0'));
                i += 1 + digits.len();
                continue;
            }
            d if d.is_ascii_digit() => {
                let mut digits = d.to_string();
                if i + 2 < chars.len() && chars[i + 2].is_ascii_digit() {
                    digits.push(chars[i + 2]);
                }
                i += 1 + digits.len();
                let n: usize = digits.parse().unwrap_or(0);
                out.push_str(caps.get(n).map_or("", |m| m.as_str()));
                continue;
            }
            'g' if chars.get(i + 2) == Some(&'<') => {
                if let Some(close) = chars[i + 3..].iter().position(|c| *c == '>') {
                    let name: String = chars[i + 3..i + 3 + close].iter().collect();
                    let group = match name.parse::<usize>() {
                        Ok(n) => caps.get(n),
                        Err(_) => caps.name(&name),
                    };
                    out.push_str(group.map_or("", |m| m.as_str()));
                    i += 4 + close;
                    continue;
                }
                out.push_str("\\g");
            }
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'a' => out.push('\u{7}'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'v' => out.push('\u{b}'),
            '\\' => out.push('\\'),
            other => {
                out.push('\\');
                out.push(other);
            }
        }
        i += 2;
    }
    out
}

impl Compiled {
    /// `text` with every match of the entry replaced.
    pub fn apply(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for caps in self.regex.captures_iter(text) {
            let Ok(caps) = caps else { break };
            let Some(whole) = caps.get(0) else { continue };
            out.push_str(&text[last..whole.start()]);
            if self.expands {
                out.push_str(&expand(&caps, &self.replacement));
            } else {
                out.push_str(&self.replacement);
            }
            last = whole.end();
        }
        out.push_str(&text[last..]);
        out
    }
}

/// A dictionary: its entries, in their order, and the ones ready to apply.
#[derive(Default)]
pub struct Dictionary {
    entries: Vec<Entry>,
    compiled: Vec<Compiled>,
}

impl Dictionary {
    /// A dictionary of `entries`; those whose pattern is no pattern are kept, and not applied.
    pub fn new(entries: Vec<Entry>) -> Dictionary {
        let compiled = entries.iter().filter_map(|e| e.compile().ok()).collect();
        Dictionary { entries, compiled }
    }

    /// Read a file in NVDA's format: comment lines before an entry are its
    /// comment, an empty line ends one; an entry is pattern, replacement,
    /// case sensitive (0 or 1) and kind (a number), split by tabs, `\#` a `#`.
    /// An entry whose pattern is no pattern is left out, as NVDA's loading leaves it out.
    pub fn parse(text: &str) -> Dictionary {
        let mut entries = Vec::new();
        let mut comment = String::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() {
                comment.clear();
                continue;
            }
            if let Some(rest) = line.strip_prefix('#') {
                if !comment.is_empty() {
                    comment.push(' ');
                }
                comment.push_str(rest);
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if let [pattern, replacement, case, kind] = fields.as_slice() {
                let (Ok(case), Some(kind)) = (case.parse::<u8>(), kind.parse::<u8>().ok().and_then(EntryKind::from_number)) else {
                    comment.clear();
                    continue;
                };
                let entry = Entry {
                    pattern: pattern.replace(r"\#", "#"),
                    replacement: replacement.replace(r"\#", "#"),
                    comment: std::mem::take(&mut comment),
                    case_sensitive: case != 0,
                    kind,
                };
                if entry.compile().is_ok() {
                    entries.push(entry);
                }
            }
            comment.clear();
        }
        Dictionary::new(entries)
    }

    /// The file in NVDA's format.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for e in &self.entries {
            if !e.comment.is_empty() {
                out.push_str(&format!("#{}\n", e.comment.replace('\n', " ")));
            }
            let clean = |s: &str| s.replace('#', r"\#").replace(['\t', '\n'], " ");
            out.push_str(&format!("{}\t{}\t{}\t{}\n", clean(&e.pattern), clean(&e.replacement), u8::from(e.case_sensitive), e.kind as u8));
        }
        out
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `text` with every entry applied, in order.
    pub fn apply(&self, text: &str) -> String {
        self.compiled.iter().fold(text.to_string(), |text, entry| entry.apply(&text))
    }
}

/// NVDA's built-in dictionary: words joined by capitals and digits spoken apart.
pub fn builtin() -> Dictionary {
    Dictionary::parse(include_str!("../data/builtin.dic"))
}

#[cfg(test)]
#[path = "dictionary_tests.rs"]
mod tests;
