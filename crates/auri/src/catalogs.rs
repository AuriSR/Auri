//! The catalogs of `po/`, written from the source: every text Auri says or
//! shows, with where it stands and what is written there for translators.
//!
//! `AURI_WRITE_CATALOGS=1 cargo test -p auri catalogs` writes them anew
//! after a text was added or changed: the template, and each language with
//! the translations it has. The same tests, without that, fail when a file
//! is out of step or a translation has a fault (docs/developer/translating.md).

use auri_i18n::po::{self, Catalog, Entry, CONTEXT_END};
use auri_i18n::Language;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The sources that hold texts, in the order their texts stand in the
/// catalogs: what is heard all day comes first.
const SOURCES: &[&str] = &[
    "auri-rules/src/lexicon.rs",
    "auri-i18n/src/wording.rs",
    "auri-i18n/src/wording_toggles.rs",
    "auri-i18n/src/wording_cursor.rs",
    "auri-i18n/src/wording_notifications.rs",
    "auri-i18n/src/wording_addons.rs",
    "auri-i18n/src/key_helper.rs",
    "auri-i18n/src/chars.rs",
    "auri-i18n/src/indent.rs",
    "auri-i18n/src/mouse.rs",
    "auri-i18n/src/terminal.rs",
    "auri-i18n/src/office.rs",
    "auri-i18n/src/math.rs",
    "auri-i18n/src/recognition.rs",
    "auri-i18n/src/curtain.rs",
    "auri-i18n/src/resources.rs",
    "auri-i18n/src/ducking.rs",
    "auri-i18n/src/remote.rs",
    "auri-i18n/src/profiles.rs",
    "auri-i18n/src/braille_input.rs",
    "auri-i18n/src/window_text.rs",
    "auri-i18n/src/said.rs",
    "auri-i18n/src/wine_window.rs",
    "auri-i18n/src/keys.rs",
    "auri-i18n/src/ui.rs",
    "auri-i18n/src/updates.rs",
    "auri-i18n/src/addons.rs",
    "auri-i18n/src/agent.rs",
    "auri-i18n/src/wine_prefixes.rs",
    "auri-i18n/src/commands.rs",
    "auri-rules/src/braille.rs",
];

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../po")
}

/// The names of the languages that have a file.
fn languages() -> impl Iterator<Item = Language> {
    Language::ALL.into_iter().filter(|l| *l != Language::English)
}

fn read(name: &str) -> Catalog {
    let path = folder().join(name);
    let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    po::parse(&source).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Every text there is to translate.
fn texts() -> Vec<Entry> {
    let one = |place: &str, explained: &str, context: &str, text: &str| Entry {
        places: vec![place.into()],
        explained: Some(explained.to_string()).filter(|e| !e.is_empty()).into_iter().collect(),
        context: context.into(),
        text: text.into(),
        translations: vec![String::new()],
        ..Entry::default()
    };
    let mut all = Vec::new();
    for place in SOURCES {
        let source = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(place)).unwrap_or_else(|e| panic!("{place}: {e}"));
        let found = found_in(place, &source);
        assert!(!found.is_empty(), "{place} has no texts: is it still one of the sources?");
        all.extend(found);
    }
    all.extend(auri_i18n::template::tables());
    for command in auri_core::COMMANDS {
        all.push(one("auri-core/src/commands_table.rs", "The name of a command, in the Input Gestures window", "command", command.name));
        all.push(one("auri-core/src/commands_table.rs", &format!("What the command \"{}\" does; said in input help", command.name), "", command.description));
    }
    for spec in auri_config::specs() {
        let label = auri_i18n::setting_label(Language::English, spec.key);
        all.push(one("auri-config/src/schema_table.rs", &format!("What the setting \"{label}\" does"), "", spec.description));
    }
    for description in [crate::login_screen::DESCRIPTION, crate::sign_in::DESCRIPTION] {
        all.push(one("auri/src/login_screen.rs", "What a setting does", "", description));
    }
    joined(all)
}

/// Whether two texts are nearly the same: most of their words are.
fn near(one: &str, other: &str) -> bool {
    let words = |text: &str| text.split_whitespace().map(str::to_lowercase).collect::<Vec<_>>();
    let (one, other) = (words(one), words(other));
    let shared = one.iter().filter(|w| other.contains(w)).count();
    shared * 10 >= one.len().max(other.len()) * 7
}

/// The catalog as it is to be: every text of the template in its order,
/// with the translations it had. Where the English text was changed a
/// little, the translation of the old one stays for the translator to look
/// at, marked as unsure.
fn merged(template: &[Entry], old: Catalog, forms: usize) -> Catalog {
    let mut had: HashMap<String, Entry> = old.entries.into_iter().map(|e| (e.key(), e)).collect();
    let known: std::collections::HashSet<String> = template.iter().map(Entry::key).collect();
    let gone: Vec<Entry> = had.values().filter(|e| e.translated() && !known.contains(&e.key())).cloned().collect();
    let entries = template.iter().map(|new| {
        let empty = vec![String::new(); if new.plural.is_some() { forms } else { 1 }];
        match had.remove(&new.key()) {
            Some(e) if e.translations.len() == empty.len() => Entry { notes: e.notes, fuzzy: e.fuzzy, translations: e.translations, ..new.clone() },
            _ => match gone.iter().find(|e| e.translations.len() == empty.len() && e.context == new.context && near(&e.text, &new.text)) {
                Some(e) => Entry { notes: e.notes.clone(), fuzzy: true, translations: e.translations.clone(), ..new.clone() },
                None => Entry { translations: empty, ..new.clone() },
            },
        }
    });
    Catalog { entries: entries.collect(), header: old.header }
}

/// The texts that stand in the calls of a source, before its tests.
fn found_in(place: &str, source: &str) -> Vec<Entry> {
    let code = source.split("#[cfg(test)]").next().unwrap_or_default();
    let mut all: Vec<Entry> = Vec::new();
    let mut note: Option<String> = None;
    let rows = ["lexicon.rs", "commands.rs"].iter().any(|name| place.ends_with(name));
    for (start, line) in code.lines().scan(0, |at, line| {
        let start = *at;
        *at += line.len() + 1;
        Some((start, line))
    }) {
        if let Some(words) = line.trim_start().strip_prefix("// Translators:") {
            note = Some(words.trim().to_string());
            continue;
        }
        if line.trim_start().starts_with("//") {
            continue;
        }
        let before = all.len();
        for (at, _) in line.char_indices() {
            if at > 0 && line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            all.extend(call(&code[start + at..], rows).into_iter().map(|(context, text, plural)| {
                let translations = vec![String::new(); if plural.is_some() { 2 } else { 1 }];
                Entry { places: vec![place.to_string()], explained: note.iter().cloned().collect(), context, text, plural, translations, ..Entry::default() }
            }));
        }
        // A note is for the texts of the next statement.
        if all.len() > before && line.trim_end().ends_with([';', '}', ',']) {
            note = None;
        }
    }
    all
}

type Found = Vec<(String, String, Option<String>)>;

/// The texts of the call `code` begins with, when it is one that says
/// something. `rows`: the source has tables of words (`Button => "button",`).
fn call(code: &str, rows: bool) -> Found {
    let simple = |text: String| (String::new(), text, None);
    if let Some(rest) = ["fixed(", "in_("].iter().find_map(|name| code.strip_prefix(name)) {
        return literals(rest, 1).into_iter().map(simple).collect();
    }
    if let Some(rest) = code.strip_prefix("context!(") {
        // `say!(language, context!(…), …)` comes here too, by its `context!`.
        return match literals(rest, 2).as_slice() {
            [context, text] => vec![(context.clone(), text.clone(), None)],
            _ => Vec::new(),
        };
    }
    if let Some(rest) = code.strip_prefix("either(") {
        return after_commas(rest, 1).map(|rest| literals(rest, 2)).unwrap_or_default().into_iter().map(simple).collect();
    }
    if let Some(rest) = code.strip_prefix("say!(").or_else(|| code.strip_prefix("get(")) {
        return after_commas(rest, 1).map(|rest| literals(rest, 1)).unwrap_or_default().into_iter().map(simple).collect();
    }
    if let Some(rest) = code.strip_prefix("count!(") {
        return match after_commas(rest, 2).map(|rest| literals(rest, 2)).unwrap_or_default().as_slice() {
            [one, many] => vec![(String::new(), one.clone(), Some(many.clone()))],
            _ => Vec::new(),
        };
    }
    if let Some(rest) = code.strip_prefix("=> ").filter(|_| rows) {
        return literal(rest).filter(|(_, after)| after.starts_with(',')).map(|(text, _)| simple(text)).into_iter().collect();
    }
    Vec::new()
}

/// What follows the first `count` commas that separate the arguments of the call.
fn after_commas(code: &str, count: usize) -> Option<&str> {
    let (mut depth, mut seen) = (0, 0);
    for (at, c) in code.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return None,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                seen += 1;
                if seen == count {
                    return Some(&code[at + 1..]);
                }
            }
            _ => {}
        }
    }
    None
}

/// The literals the arguments begin with, one after the other: `count` of them, or none.
fn literals(code: &str, count: usize) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = code.trim_start();
    while found.len() < count {
        let Some((text, after)) = literal(rest) else { return Vec::new() };
        found.push(text);
        rest = after.trim_start().trim_start_matches(',').trim_start();
    }
    found
}

/// A literal at the start of `code`, and what follows it.
fn literal(code: &str) -> Option<(String, &str)> {
    let mut chars = code.strip_prefix('"')?.char_indices();
    let mut text = String::new();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((text, &code[at + 2..])),
            '\\' => text.push(match chars.next()?.1 {
                'n' => '\n',
                't' => '\t',
                other => other,
            }),
            c => text.push(c),
        }
    }
    None
}

/// Put the texts together: one entry for each, with all its places and notes.
fn joined(entries: impl IntoIterator<Item = Entry>) -> Vec<Entry> {
    let mut all: Vec<Entry> = Vec::new();
    let mut at = std::collections::HashMap::new();
    for entry in entries {
        debug_assert!(!entry.text.contains(CONTEXT_END) && !entry.context.contains(CONTEXT_END));
        match at.get(&entry.key()) {
            None => {
                at.insert(entry.key(), all.len());
                all.push(entry);
            }
            Some(&i) => {
                let known: &mut Entry = &mut all[i];
                known.plural = known.plural.take().or(entry.plural);
                for (into, from) in [(&mut known.places, entry.places), (&mut known.explained, entry.explained)] {
                    for line in from {
                        // Three notes tell a translator what a word is for; more only make the file longer.
                        if !into.contains(&line) && into.len() < 3 {
                            into.push(line);
                        }
                    }
                }
            }
        }
    }
    all
}

#[test]
fn the_catalogs_have_every_text_auri_says() {
    let template = texts();
    let write = std::env::var_os("AURI_WRITE_CATALOGS").is_some();
    let mut stale = Vec::new();
    let mut check = |name: String, wanted: Catalog| {
        let wanted = po::write(&wanted);
        let path = folder().join(&name);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(&wanted) {
            if write {
                std::fs::write(&path, &wanted).expect("the catalog is written");
            }
            stale.push(name);
        }
    };
    let header = "# Everything Auri says and shows, in English, to be translated.\n# See docs/developer/translating.md.\nmsgid \"\"\nmsgstr \"\"\n\"Project-Id-Version: Auri\\n\"\n\"Report-Msgid-Bugs-To: https://github.com/whoknowsla/Auri/issues\\n\"\n\"MIME-Version: 1.0\\n\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\"Content-Transfer-Encoding: 8bit\\n\"\n";
    let header = po::parse(header).expect("the header can be read");
    check("auri.pot".into(), Catalog { entries: template.clone(), ..header });
    for language in languages() {
        let name = format!("{}.po", language.code());
        let old = read(&name);
        let forms = forms(&old, &name);
        check(name, merged(&template, old, forms));
    }
    assert!(write || stale.is_empty(), "out of step with the source: {stale:?}. Write them anew with AURI_WRITE_CATALOGS=1 cargo test -p auri catalogs");
}

/// A file that is not among the sources would be heard in English in every language.
#[test]
fn every_source_that_says_something_is_among_the_sources() {
    let mut forgotten = Vec::new();
    for source in ["auri-i18n/src", "auri-rules/src"] {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(source);
        for file in std::fs::read_dir(&folder).expect("the sources").filter_map(|entry| Some(entry.ok()?.path())) {
            let name = file.file_name().and_then(|n| n.to_str()).expect("a name");
            let place = format!("{source}/{name}");
            // Their texts are in `template::tables`, or they are how a text is said.
            let other = ["settings.rs", "catalog.rs", "catalog_tests.rs"].contains(&name);
            if name.ends_with(".rs") && !other && !SOURCES.contains(&place.as_str()) {
                let found = found_in(&place, &std::fs::read_to_string(&file).expect("a source"));
                forgotten.extend(found.first().map(|e| format!("{place}: {:?}", e.text)));
            }
        }
    }
    assert!(forgotten.is_empty(), "add these to SOURCES: {forgotten:#?}");
}

#[test]
fn a_translation_follows_its_text_and_is_unsure_when_the_text_was_changed() {
    let entry = |text: &str, translation: &str| Entry { text: text.into(), translations: vec![translation.into()], ..Entry::default() };
    let old = Catalog { entries: vec![entry("Reads the current line", "Satırı okur"), entry("Gone", "Gitti"), entry("Yes", "Evet")], ..Catalog::default() };
    let new = merged(&[entry("Yes", ""), entry("Reads the current line.", ""), entry("Something new", "")], old, 1);
    let texts: Vec<_> = new.entries.iter().map(|e| (e.text.as_str(), e.translations[0].as_str(), e.fuzzy)).collect();
    assert_eq!(texts, [("Yes", "Evet", false), ("Reads the current line.", "Satırı okur", true), ("Something new", "", false)]);
}

/// How many forms a language has for numbers.
fn forms(catalog: &Catalog, name: &str) -> usize {
    catalog.field("Plural-Forms").and_then(auri_i18n::plural::Plurals::parse).map(|p| p.forms).unwrap_or_else(|| panic!("{name}: Plural-Forms in the header cannot be read"))
}

#[test]
fn no_translation_loses_a_value_or_makes_one_up() {
    let mut wrong = Vec::new();
    for language in languages() {
        let name = format!("{}.po", language.code());
        let catalog = read(&name);
        let forms = forms(&catalog, &name);
        let finished = catalog.entries.iter().filter(|e| e.translated());
        wrong.extend(finished.filter_map(|e| Some(format!("{name}, line {}: {}", e.line, e.fault(forms)?))));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_translation_has_signs_that_are_not_read_as_text() {
    // NVDA marks the access key of a button with `&`; Auri's windows would show and say it.
    let mut wrong = Vec::new();
    for language in languages() {
        let name = format!("{}.po", language.code());
        for entry in read(&name).entries {
            let made_up = ['&', '\\'].into_iter().find(|sign| !entry.text.contains(*sign) && entry.translations.iter().any(|t| t.contains(*sign)));
            wrong.extend(made_up.map(|sign| format!("{name}, line {}: {sign} in the translation of {:?}", entry.line, entry.text)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_marks_of_formatting_on_a_display_can_be_told_apart() {
    for language in languages() {
        let marks = auri_rules::braille_format_letters(&auri_rules::Lexicon::new(language));
        for (at, mark) in marks.iter().enumerate() {
            // With dot 7 the same mark says where it ends.
            let cells = !mark.is_empty() && mark.chars().all(|c| ('\u{2801}'..='\u{283f}').contains(&c));
            assert!(cells, "{}: {mark} is not made of six dots", language.code());
            assert!(!marks[..at].contains(mark), "{}: {mark} marks two things", language.code());
        }
    }
}

#[test]
fn turkish_has_every_text() {
    // The other language Auri is written in: a change brings its Turkish with it.
    let open: Vec<String> = read("tr.po").entries.iter().filter(|e| !e.translated()).map(|e| e.text.clone()).collect();
    assert!(open.is_empty(), "without a Turkish translation: {open:#?}");
}

#[test]
fn a_text_is_found_wherever_the_source_says_it() {
    let source = r##"
        // Translators: said when it starts
        Ready => fixed("Auri ready"),
        Date => say!(language, context!("date", "{day} of {month}"), day, month = in_(MONTHS[1])),
        Gone { count } => count!(
            language,
            count,
            "1 \"item\"",
            "{count} items",
        ),
        On { on } => either(on, "x on", "x off"),
        Name { name } => say!(language, "{name} (a, b)", name = f(1, 2)),
        // fixed("in a comment")
        #[cfg(test)]
        fixed("in a test")
    "##;
    let found: Vec<_> = found_in("wording.rs", source).into_iter().map(|e| (e.context, e.text, e.plural, e.explained)).collect();
    let text = |text: &str| (String::new(), text.to_string(), None, Vec::<String>::new());
    assert_eq!(
        found,
        [
            (String::new(), "Auri ready".into(), None, vec!["said when it starts".into()]),
            ("date".into(), "{day} of {month}".into(), None, vec![]),
            (String::new(), "1 \"item\"".into(), Some("{count} items".into()), vec![]),
            text("x on"),
            text("x off"),
            text("{name} (a, b)"),
        ]
    );
}
