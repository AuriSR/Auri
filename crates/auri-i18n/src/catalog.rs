//! The texts in the language that is spoken.
//!
//! English stands in the code, and it is what a text is found by. The other
//! languages are in `po/`, one file for each, which `build.rs` puts into the
//! program. A text that a language does not have yet is said in English. A
//! translator can also put a file of their own beside the configuration and
//! hear it without building anything (see [`use_translations`]).

use crate::plural::Plurals;
use crate::po::{self, CONTEXT_END};
use crate::Language;
use std::collections::HashMap;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// A language as `build.rs` writes it: its code, the forms it has for
/// numbers, and its texts in the order of [`KEYS`]. A `\0` ends each text,
/// and a `\x01` stands between the forms of one.
type Built = (&'static str, &'static str, &'static str);

include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

/// The largest file of a translator that is read.
const LARGEST_FILE: u64 = 8 * 1024 * 1024;

/// The texts of one language.
struct Texts {
    plurals: Plurals,
    /// By the place of the English text among the keys; empty where there is none.
    built: Vec<&'static str>,
    /// From the translator's file: these go before the built ones.
    own: Option<(Plurals, HashMap<String, String>)>,
}

/// The English texts, sorted, each with its context.
fn keys() -> &'static [&'static str] {
    static SORTED: OnceLock<Vec<&'static str>> = OnceLock::new();
    SORTED.get_or_init(|| KEYS.split_terminator('\0').collect())
}

/// Where a translator's own files are.
static OWN_FILES: OnceLock<PathBuf> = OnceLock::new();

/// Tells the program of Auri's windows where they are.
pub const TRANSLATIONS_ENV: &str = "AURI_TRANSLATIONS";

/// Read translations from this folder too: `de.po` there is said before what
/// the program has in German. To be called before anything is said.
pub fn use_translations(folder: &Path) {
    let _ = OWN_FILES.set(folder.to_path_buf());
}

/// The folder [`use_translations`] was given.
pub fn translations() -> Option<&'static Path> {
    OWN_FILES.get().map(PathBuf::as_path)
}

/// What is wrong with the translators' files in `folder`: each file, with
/// its faults.
pub fn faults(folder: &Path) -> Vec<(PathBuf, Vec<String>)> {
    let Ok(files) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut files: Vec<PathBuf> = files.filter_map(|entry| Some(entry.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "po")).collect();
    files.sort();
    let of = |path: &Path| match path.file_stem().and_then(|s| s.to_str()).and_then(Language::from_code) {
        None | Some(Language::English) => vec!["the name of the file is not the code of a language Auri is translated into".to_string()],
        Some(language) => read_own(folder, language).map_or_else(|| vec!["the file cannot be read, or is too large".into()], |(_, _, faults)| faults),
    };
    files.into_iter().map(|path| (path.clone(), of(&path))).collect()
}

/// The texts of a language, made ready the first time they are asked for.
fn texts(language: Language) -> Option<&'static Texts> {
    static ALL: [OnceLock<Option<Texts>>; Language::ALL.len()] = [const { OnceLock::new() }; Language::ALL.len()];
    ALL[language as usize]
        .get_or_init(|| {
            let (_, plurals, texts) = BUILT.iter().find(|(code, _, _)| *code == language.code())?;
            let own = OWN_FILES.get().and_then(|folder| read_own(folder, language)).map(|(plurals, texts, _)| (plurals, texts));
            Some(Texts { plurals: Plurals::parse(plurals)?, built: texts.split_terminator('\0').collect(), own })
        })
        .as_ref()
}

type Own = (Plurals, HashMap<String, String>, Vec<String>);

/// A translator's own file; `None` when there is none that can be read.
fn read_own(folder: &Path, language: Language) -> Option<Own> {
    let path = folder.join(format!("{}.po", language.code()));
    if std::fs::metadata(&path).ok()?.len() > LARGEST_FILE {
        return None;
    }
    Some(from_source(&std::fs::read_to_string(&path).ok()?, language))
}

/// The texts of a file, without those that are not finished, and what is wrong with it.
fn from_source(source: &str, language: Language) -> Own {
    let nothing = |why: String| (Plurals::one(), HashMap::new(), vec![why]);
    let catalog = match po::parse(source) {
        Ok(catalog) => catalog,
        Err(why) => return nothing(why),
    };
    // A file without the field has the forms of the program's own.
    let built = BUILT.iter().find(|(code, _, _)| *code == language.code()).map_or("", |(_, plurals, _)| plurals);
    let Some(plurals) = Plurals::parse(catalog.field("Plural-Forms").unwrap_or(built)) else {
        return nothing("Plural-Forms in the header cannot be read".into());
    };
    let (mut texts, mut faults) = (HashMap::new(), Vec::new());
    for entry in catalog.entries.iter().filter(|e| e.translated()) {
        match entry.fault(plurals.forms) {
            Some(why) => faults.push(format!("line {}: {why}", entry.line)),
            None => {
                texts.insert(entry.key(), entry.translations.join("\u{1}"));
            }
        }
    }
    (plurals, texts, faults)
}

/// The translation of a key with its rule for numbers, when the language has one.
fn find(language: Language, key: &str) -> Option<(&'static Plurals, &'static str)> {
    if language == Language::English {
        return None;
    }
    let texts = texts(language)?;
    if let Some((plurals, text)) = texts.own.as_ref().and_then(|(plurals, own)| Some((plurals, own.get(key)?))) {
        return Some((plurals, text));
    }
    let place = keys().binary_search(&key).ok()?;
    texts.built.get(place).filter(|text| !text.is_empty()).map(|text| (&texts.plurals, *text))
}

/// The English text of a key: what follows its context.
fn english(key: &str) -> &str {
    key.split_once(CONTEXT_END).map_or(key, |(_, text)| text)
}

/// `text`, which is written in English, in the language. One that means
/// several things has a context before it: [`context!`](crate::context).
pub fn get(language: Language, text: &'static str) -> &'static str {
    find(language, text).map_or_else(|| english(text), |(_, translation)| translation)
}

/// The same for a text from one of the tables, with the context its table has.
pub fn get_in(language: Language, context: &str, text: &'static str) -> &'static str {
    find(language, &format!("{context}{CONTEXT_END}{text}")).map_or(text, |(_, translation)| translation)
}

/// The same for a text that is not known before the program runs, such as
/// the description of a command: itself when there is no translation.
pub fn translated(language: Language, text: &str) -> &str {
    find(language, text).map_or(text, |(_, translation)| translation)
}

/// The same with a context.
pub fn translated_in<'a>(language: Language, context: &str, text: &'a str) -> &'a str {
    find(language, &format!("{context}{CONTEXT_END}{text}")).map_or(text, |(_, translation)| translation)
}

/// Whether the language has a translation of the text.
pub fn has(language: Language, key: &str) -> bool {
    find(language, key).is_some()
}

/// A text in the form the language has for `count`: `one` is the English
/// text for one, `many` for any other number.
pub fn counted(language: Language, count: u64, one: &'static str, many: &'static str) -> &'static str {
    match find(language, one) {
        Some((plurals, forms)) => forms.split('\u{1}').nth(plurals.form(count)).unwrap_or(forms),
        None if count == 1 => english(one),
        None => many,
    }
}

/// Put values into a text, each where its name stands between braces. A
/// value that has braces in it is not looked into.
pub fn filled(text: &str, values: &[(&str, &dyn Display)]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let (before, from) = rest.split_at(open);
        out.push_str(before);
        let value = from.find('}').and_then(|close| Some((close, values.iter().find(|(name, _)| *name == &from[1..close])?)));
        match value {
            Some((close, (_, value))) => {
                let _ = write!(out, "{value}");
                rest = &from[close + 1..];
            }
            None => {
                out.push('{');
                rest = &from[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A text that means several things in English, with the one it means here:
/// `context!("date", "May")`. Translators see both.
#[macro_export]
macro_rules! context {
    ($context:literal, $text:literal) => {
        concat!($context, "\u{4}", $text)
    };
}

/// A text with values in it, in the language:
/// `say!(language, "{name} is not responding", name)`. The text is a
/// literal, for the catalogs are made from the source.
#[macro_export]
macro_rules! say {
    ($language:expr, $text:expr $(, $name:ident $(= $value:expr)?)* $(,)?) => {
        $crate::catalog::filled($crate::catalog::get($language, $text), &[$((stringify!($name), &$crate::value!($name $(= $value)?))),*])
    };
}

/// A text that counts something, in the form the language has for the
/// number: `count!(language, n, "1 item", "{count} items")`.
#[macro_export]
macro_rules! count {
    ($language:expr, $count:expr, $one:expr, $many:expr $(, $name:ident $(= $value:expr)?)* $(,)?) => {{
        let count = $count;
        $crate::catalog::filled(
            $crate::catalog::counted($language, u64::try_from(count).unwrap_or(0), $one, $many),
            &[("count", &count), $((stringify!($name), &$crate::value!($name $(= $value)?))),*],
        )
    }};
}

/// The value of a name in [`say!`] and [`count!`]: the one given, or the variable of that name.
#[doc(hidden)]
#[macro_export]
macro_rules! value {
    ($name:ident = $value:expr) => {
        $value
    };
    ($name:ident) => {
        $name
    };
}

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
