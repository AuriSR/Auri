//! NVDA's processing of text for its symbols (`SpeechSymbolProcessor`): the
//! symbols of a locale found in the text, complex ones first, and what each
//! match becomes at the symbol level in force.
//!
//! NVDA makes one pattern of all the symbols. With the Unicode Consortium's
//! names those are more than four thousand, and as one pattern they took
//! some 12 MB of memory for each language. Here only the complex symbols
//! are a pattern; the simple ones are looked up. What is found is the same.

use crate::symbols::{Computed, Preserve, SymbolLevel};
use fancy_regex::{Captures, Regex};
use std::collections::HashMap;

/// A character this many times in a row is said by its number (NVDA: "repeated more than three times").
const REPEATED: usize = 4;

/// The symbols of one locale, ready to process text with.
pub struct SymbolProcessor {
    /// The complex symbols, in their order, then the spaces at the end of the text.
    patterns: Regex,
    /// The simple symbols, by identifier.
    simple: HashMap<Box<str>, Said>,
    /// For each character a simple symbol begins with: how many characters the longest of them has.
    longest: HashMap<char, usize>,
    /// The complex symbols, in the order of their groups, with the index of their group.
    complex: Vec<(usize, Said)>,
}

/// How a symbol is said.
struct Said {
    replacement: Box<str>,
    level: SymbolLevel,
    preserve: Preserve,
}

impl From<Computed> for Said {
    fn from(symbol: Computed) -> Said {
        Said { replacement: symbol.replacement.into(), level: symbol.level, preserve: symbol.preserve }
    }
}

/// A simple symbol in a text.
struct Found<'t> {
    start: usize,
    /// The symbol, or the run of one that is repeated.
    text: &'t str,
    said: &'t Said,
    /// How many times the symbol is there in a row, where that is said.
    times: Option<usize>,
}

impl SymbolProcessor {
    /// The processor of `symbols` (as [`crate::symbols::compute`] gives
    /// them). `None` when their patterns do not make a pattern together.
    pub fn new(symbols: Vec<Computed>) -> Option<SymbolProcessor> {
        let mut simple = HashMap::new();
        let mut longest: HashMap<char, usize> = HashMap::new();
        let mut complex_symbols = Vec::new();
        let mut patterns = Vec::new();
        for mut symbol in symbols {
            if let Some(pattern) = symbol.pattern.take() {
                patterns.push(format!("(?P<c{}>{})", patterns.len(), as_python(&pattern)));
                complex_symbols.push(symbol);
                continue;
            }
            let Some(first) = symbol.identifier.chars().next() else { continue };
            let length = longest.entry(first).or_default();
            *length = symbol.identifier.chars().count().max(*length);
            simple.insert(std::mem::take(&mut symbol.identifier).into_boxed_str(), symbol.into());
        }
        // Repeated spaces at the end of the line are taken away, so that they are not "repeated".
        patterns.push(as_python("(?P<rstripSpace>  +$)"));
        let patterns = Regex::new(&patterns.join("|")).ok()?;
        let names: Vec<Option<String>> = patterns.capture_names().map(|n| n.map(str::to_string)).collect();
        let complex = complex_symbols
            .into_iter()
            .enumerate()
            .filter_map(|(i, s)| names.iter().position(|n| n.as_deref() == Some(&format!("c{i}"))).map(|index| (index, s.into())))
            .collect();
        simple.shrink_to_fit();
        longest.shrink_to_fit();
        Some(SymbolProcessor { patterns, simple, longest, complex })
    }

    /// `text` with its symbols as `level` has them spoken.
    pub fn process(&self, text: &str, level: SymbolLevel) -> String {
        let mut out = String::with_capacity(text.len() + 16);
        let mut last = 0;
        // What comes next of each kind, looked for again only once it is passed.
        let mut pattern = self.pattern_from(text, 0);
        let mut simple = self.simple_from(text, 0);
        loop {
            let at = pattern.as_ref().map(|(start, ..)| *start);
            // At one place a complex symbol comes before a simple one. Where this one ends, and where the next pattern may start.
            let (end, on) = match (&pattern, &simple) {
                (Some((start, end, caps)), found) if found.as_ref().is_none_or(|f| *start <= f.start) => {
                    out.push_str(&text[last..*start]);
                    self.say_pattern(&mut out, caps, &text[*start..*end], level);
                    // A pattern can match a place between two characters: it is not found there for ever.
                    let past = if end > start { 0 } else { text[*end..].chars().next().map_or(1, char::len_utf8) };
                    (*end, *end + past)
                }
                (_, Some(found)) => {
                    out.push_str(&text[last..found.start]);
                    say_simple(&mut out, found, level);
                    let end = found.start + found.text.len();
                    (end, end)
                }
                _ => break,
            };
            last = end;
            if at.is_some_and(|start| start < on) {
                pattern = self.pattern_from(text, on);
            }
            if simple.as_ref().is_some_and(|f| f.start < last) {
                simple = self.simple_from(text, last);
            }
        }
        out.push_str(&text[last..]);
        out
    }

    /// The first complex symbol at `from` or after it (or the spaces at the end): where it starts and ends, and its groups.
    fn pattern_from<'t>(&self, text: &'t str, from: usize) -> Option<(usize, usize, Captures<'t>)> {
        if from > text.len() {
            return None;
        }
        let caps = self.patterns.captures_from_pos(text, from).ok()??;
        let (start, end) = caps.get(0).map(|m| (m.start(), m.end()))?;
        Some((start, end, caps))
    }

    /// The first simple symbol at `from` or after it: the longest that is there.
    fn simple_from<'t>(&'t self, text: &'t str, from: usize) -> Option<Found<'t>> {
        text[from..].char_indices().find_map(|(at, c)| {
            let longest = *self.longest.get(&c)?;
            let start = from + at;
            let rest = &text[start..];
            let alone = self.simple.get(&rest[..c.len_utf8()]);
            if let Some(said) = alone {
                let times = rest.chars().take_while(|next| *next == c).count();
                if times >= REPEATED {
                    return Some(Found { start, text: &rest[..times * c.len_utf8()], said, times: Some(times) });
                }
            }
            // The longest beginning of the rest that is a symbol, of two characters and more.
            let ends = rest.char_indices().map(|(i, c)| i + c.len_utf8()).take(longest).skip(1);
            let several = ends.filter_map(|end| Some((end, self.simple.get(&rest[..end])?))).last();
            let (end, said) = several.or_else(|| alone.map(|said| (c.len_utf8(), said)))?;
            Some(Found { start, text: &rest[..end], said, times: None })
        })
    }

    /// The symbol of a character, at every level: how a character spoken by itself is said.
    pub fn character(&self, c: char) -> Option<&str> {
        self.simple.get(c.encode_utf8(&mut [0; 4]) as &str).map(|s| &*s.replacement)
    }

    /// What a symbol is called, by its identifier, whatever its level (NVDA's
    /// `processSpeechSymbol`): how what is spelled is said. A symbol that is
    /// called nothing is said as nothing.
    pub fn symbol(&self, identifier: &str) -> Option<&str> {
        self.simple.get(identifier).map(|s| &*s.replacement)
    }

    /// What is said for a complex symbol, or for the spaces at the end of the text: nothing.
    fn say_pattern(&self, out: &mut String, caps: &Captures<'_>, text: &str, level: SymbolLevel) {
        if let Some((index, said)) = self.complex.iter().find(|(index, _)| caps.get(*index).is_some()) {
            say(out, &groups_replaced(caps, *index, &said.replacement), said, text, level);
        }
    }
}

/// `pattern`, written for Python's `re`, so that it finds here what it finds
/// there: a word character is a letter, a number or `_` (a mark written onto
/// a letter is none), and `$` is the end of the text also before a last line
/// break.
fn as_python(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut in_class = false;
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('w') => out.push_str(r"[\p{L}\p{N}_]"),
                Some('W') => out.push_str(r"[^\p{L}\p{N}_]"),
                escaped => {
                    out.push('\\');
                    out.extend(escaped);
                }
            },
            '$' if !in_class => out.push_str(r"(?=\n?\z)"),
            // A bracket that closes right where a class opens is one of its characters.
            '[' if !in_class => {
                in_class = true;
                out.push(c);
                out.extend(chars.next_if_eq(&'^'));
                out.extend(chars.next_if_eq(&']').map(|_| r"\]").into_iter().flat_map(str::chars));
            }
            _ => {
                in_class &= c != ']';
                out.push(c);
            }
        }
    }
    out
}

/// What is said for a simple symbol.
fn say_simple(out: &mut String, found: &Found<'_>, level: SymbolLevel) {
    let Found { text, said, times, .. } = found;
    match times {
        None => say(out, &said.replacement, said, text, level),
        Some(times) if level >= said.level => out.push_str(&format!("  {times} {} ", said.replacement)),
        Some(_) if matches!(said.preserve, Preserve::Always | Preserve::NoRep) => out.push_str(text),
        Some(_) => out.push(' '),
    }
}

/// The symbol `text` by its `replacement` where the level has it said, then itself where it is kept for its pause.
fn say(out: &mut String, replacement: &str, said: &Said, text: &str, level: SymbolLevel) {
    if level >= said.level && !replacement.is_empty() {
        out.push(' ');
        out.push_str(replacement);
    }
    let kept = said.preserve == Preserve::Always || (said.preserve == Preserve::NoRep && level < said.level);
    out.push_str(if kept { text } else { " " });
}

/// NVDA's `_replaceGroups`: `\1` to `\9` are the groups inside the complex
/// symbol's own, `\\` is a backslash; another escape is kept as it is.
fn groups_replaced(caps: &Captures<'_>, base: usize, replacement: &str) -> String {
    let mut out = String::new();
    let mut chars = replacement.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some(d) if d.is_ascii_digit() => {
                let n = d as usize - '0' as usize;
                out.push_str(caps.get(base + n).map_or("", |m| m.as_str()));
            }
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
#[path = "processor_tests.rs"]
mod tests;
