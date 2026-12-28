//! Reading and writing the catalogs of translations: files of gettext's
//! PO format, which translators' programs (Poedit and others) open.
//!
//! The same code is part of `build.rs`, which makes the catalogs ready for
//! the program, of the program, which reads a translator's own file, and of
//! the test that keeps the files in step with the source. It understands
//! what these files hold: a context, a text, its plural and their
//! translations. Obsolete entries (`#~`) are left out.

use std::fmt::Write;

/// What stands between a context and its text in a key (gettext's own convention).
pub const CONTEXT_END: char = '\u{4}';

/// One text and its translation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// What the translator wrote (`# …`).
    pub notes: Vec<String>,
    /// What the source says to the translator (`#. …`).
    pub explained: Vec<String>,
    /// Where the text is (`#: …`).
    pub places: Vec<String>,
    /// Marked as unsure (`#, fuzzy`): not used.
    pub fuzzy: bool,
    pub context: String,
    pub text: String,
    /// The English text for more than one, when the text counts something.
    pub plural: Option<String>,
    /// The translation, or its form for each number.
    pub translations: Vec<String>,
    /// The line the entry begins on.
    pub line: usize,
}

impl Entry {
    /// What the entry is found by: its context, when it has one, and its text.
    pub fn key(&self) -> String {
        match self.context.as_str() {
            "" => self.text.clone(),
            context => format!("{context}{CONTEXT_END}{}", self.text),
        }
    }

    /// Whether there is a translation, and in every form.
    pub fn translated(&self) -> bool {
        !self.fuzzy && !self.translations.is_empty() && self.translations.iter().all(|t| !t.is_empty())
    }

    /// What is wrong with the translation; `None` when it can be used. A
    /// value that is lost would leave the listener without what they asked
    /// for, and one that is made up would be read as it is written.
    pub fn fault(&self, forms: usize) -> Option<String> {
        let wanted = if self.plural.is_some() { forms } else { 1 };
        if self.translations.len() != wanted {
            return Some(format!("{} forms are written, and the language has {wanted}", self.translations.len()));
        }
        let english = self.plural.as_ref().unwrap_or(&self.text);
        let values = values(english);
        for translation in &self.translations {
            let written = self::values(translation);
            if let Some(unknown) = written.iter().find(|v| !values.contains(v) && !same_hour(v, &values)) {
                return Some(format!("{{{unknown}}} is not in the English text"));
            }
            // A form for one number may say it as a word.
            if let Some(lost) = values.iter().find(|v| !written.contains(v) && !same_hour(v, &written) && !(self.plural.is_some() && **v == "count")) {
                return Some(format!("{{{lost}}} is missing"));
            }
            if access_keys(english) != access_keys(translation) && access_keys(english) > 0 {
                return Some("the letter to reach it with is marked with one _ where the English text has one, and nowhere else".into());
            }
        }
        None
    }
}

/// The hour can be said by a clock of 12 or of 24 hours.
fn same_hour(value: &str, among: &[&str]) -> bool {
    matches!(value, "hour12" | "hour24") && among.iter().any(|v| matches!(*v, "hour12" | "hour24"))
}

/// The names of the values in a text: `{name}`.
pub fn values(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else { break };
        let name = &rest[..close];
        if is_name(name) {
            if !found.contains(&name) {
                found.push(name);
            }
            rest = &rest[close + 1..];
        }
    }
    found
}

/// Whether what stands between braces is the name of a value.
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// How many letters are marked as access keys: `_` outside the name of a
/// value. A sentence has none: there it is part of a name.
fn access_keys(text: &str) -> usize {
    if text.ends_with('.') && !text.ends_with("...") {
        return 0;
    }
    let mut inside = false;
    text.chars()
        .filter(|c| {
            match c {
                '{' => inside = true,
                '}' => inside = false,
                _ => {}
            }
            *c == '_' && !inside
        })
        .count()
}

/// A catalog: the entry of the header, whose text is empty, and the others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    pub header: Entry,
    pub entries: Vec<Entry>,
}

impl Catalog {
    /// A field of the header, such as `Plural-Forms`.
    pub fn field(&self, name: &str) -> Option<&str> {
        self.header.translations.first()?.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':')).map(str::trim)
    }
}

/// Which of the lines of an entry the text that follows belongs to.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Nothing,
    Context,
    Text,
    Plural,
    Translation,
}

/// Read a catalog. The error names the line.
pub fn parse(source: &str) -> Result<Catalog, String> {
    let mut catalog = Catalog::default();
    let mut entry = Entry::default();
    let mut part = Part::Nothing;
    let mut finish = |entry: &mut Entry, part: &mut Part, line: usize| -> Result<(), String> {
        let done = std::mem::take(entry);
        match std::mem::replace(part, Part::Nothing) {
            Part::Nothing => {}
            Part::Translation if done.text.is_empty() && done.context.is_empty() => catalog.header = done,
            Part::Translation => catalog.entries.push(done),
            _ => return Err(format!("line {line}: a text without msgstr")),
        }
        Ok(())
    };
    let mut last = 0;
    for (number, line) in source.trim_start_matches('\u{feff}').lines().enumerate() {
        let (number, line) = (number + 1, line.trim());
        last = number;
        if line.is_empty() || line.starts_with("#~") {
            finish(&mut entry, &mut part, number)?;
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            if part == Part::Translation {
                finish(&mut entry, &mut part, number)?;
            }
            match comment.chars().next() {
                Some('.') => entry.explained.push(comment[1..].trim().to_string()),
                Some(':') => entry.places.push(comment[1..].trim().to_string()),
                Some(',') => entry.fuzzy |= comment[1..].split(',').any(|flag| flag.trim() == "fuzzy"),
                Some('|') => {}
                _ => entry.notes.push(comment.trim().to_string()),
            }
            continue;
        }
        let quoted = |rest: &str| unquoted(rest).ok_or_else(|| format!("line {number}: a text stands between quotation marks"));
        if line.starts_with('"') {
            let more = quoted(line)?;
            match part {
                Part::Nothing => return Err(format!("line {number}: a text without msgid")),
                Part::Context => entry.context.push_str(&more),
                Part::Text => entry.text.push_str(&more),
                Part::Plural => entry.plural.get_or_insert_with(String::new).push_str(&more),
                Part::Translation => entry.translations.last_mut().ok_or("no translation")?.push_str(&more),
            }
            continue;
        }
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        if part == Part::Translation && matches!(word, "msgctxt" | "msgid") {
            finish(&mut entry, &mut part, number)?;
        }
        match word {
            "msgctxt" => (entry.context, part, entry.line) = (quoted(rest)?, Part::Context, number),
            "msgid" => {
                if part != Part::Context {
                    entry.line = number;
                }
                (entry.text, part) = (quoted(rest)?, Part::Text);
            }
            "msgid_plural" => (entry.plural, part) = (Some(quoted(rest)?), Part::Plural),
            "msgstr" => {
                entry.translations.push(quoted(rest)?);
                part = Part::Translation;
            }
            form if form.starts_with("msgstr[") => {
                if form != format!("msgstr[{}]", entry.translations.len()) {
                    return Err(format!("line {number}: the forms are numbered from 0, in order"));
                }
                entry.translations.push(quoted(rest)?);
                part = Part::Translation;
            }
            other => return Err(format!("line {number}: {other} is not known")),
        }
    }
    finish(&mut entry, &mut part, last)?;
    Ok(catalog)
}

/// The text between quotation marks, without its escapes.
fn unquoted(text: &str) -> Option<String> {
    let inner = text.trim().strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next()? {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                other => other,
            },
            '"' => return None,
            c => c,
        });
    }
    Some(out)
}

/// A text as it is written in a catalog; one of several lines, line by line.
fn quoted(text: &str) -> String {
    let escaped = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t").replace('\r', "\\r");
    if !text.trim_end_matches('\n').contains('\n') {
        return format!("\"{}\"", escaped(text));
    }
    text.split_inclusive('\n').fold("\"\"".to_string(), |all, line| all + "\n\"" + &escaped(line) + "\"")
}

/// The catalog as a file.
pub fn write(catalog: &Catalog) -> String {
    let mut out = String::new();
    for entry in std::iter::once(&catalog.header).chain(&catalog.entries) {
        if !out.is_empty() {
            out.push('\n');
        }
        for note in &entry.notes {
            let _ = writeln!(out, "{}", format!("# {note}").trim_end());
        }
        for line in &entry.explained {
            let _ = writeln!(out, "#. {line}");
        }
        for place in &entry.places {
            let _ = writeln!(out, "#: {place}");
        }
        if entry.fuzzy {
            out.push_str("#, fuzzy\n");
        }
        if !entry.context.is_empty() {
            let _ = writeln!(out, "msgctxt {}", quoted(&entry.context));
        }
        let _ = writeln!(out, "msgid {}", quoted(&entry.text));
        match &entry.plural {
            Some(plural) => {
                let _ = writeln!(out, "msgid_plural {}", quoted(plural));
                for (i, form) in entry.translations.iter().enumerate() {
                    let _ = writeln!(out, "msgstr[{i}] {}", quoted(form));
                }
            }
            None => {
                let _ = writeln!(out, "msgstr {}", quoted(entry.translations.first().map_or("", String::as_str)));
            }
        }
    }
    out
}
