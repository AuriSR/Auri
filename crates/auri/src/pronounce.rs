//! The user's files of pronunciation, beside the configuration file: the
//! speech dictionaries and the symbols, in NVDA's formats.
//!
//! - `dictionaries/default.dic`: NVDA's default dictionary.
//! - `dictionaries/voices/<synthesizer>-<voice>.dic`: NVDA's voice dictionaries.
//! - `dictionaries/applications/<application>.dic`: Auri's application dictionaries.
//! - `symbols-<language>.dic`: the user's symbols of a language (NVDA's name).
//!
//! The temporary dictionary is never written.

use auri_pronounce::{locale_of, Dictionary, Pronouncer, SymbolLevel, SymbolTable, Which};
use std::path::{Path, PathBuf};

/// The language the symbols are said in, as NVDA's `getCurrentLanguage`:
/// with "Trust voice's language when processing characters and symbols" on
/// (NVDA's default) the language of the voice that speaks (`voice`: of the
/// one that is set, as its synthesizer lists it), whatever language is set
/// beside it; where that is not known, the language that is set; else
/// Auri's own (`ui`). The symbols window shows the symbols of this language.
pub fn symbol_language(settings: &auri_config::Settings, voice: Option<&str>, ui: &str) -> String {
    let named = |language: Option<&str>| language.map(str::trim).filter(|l| !l.is_empty()).map(str::to_string);
    let trusted = settings.speech_trust_voice_language.then(|| named(voice).or_else(|| named(settings.speech_language.as_deref())));
    trusted.flatten().unwrap_or_else(|| ui.to_string())
}

/// Whether the language of the symbols is that of a voice, which its
/// synthesizer has to be asked for.
pub fn by_voice(settings: &auri_config::Settings) -> bool {
    settings.speech_trust_voice_language && settings.speech_voice.is_some()
}

/// Whether NVDA's `cldr` symbol dictionary (the Unicode Consortium's names, emoji among them) is in force.
pub fn cldr(settings: &auri_config::Settings) -> bool {
    settings.speech_symbol_dictionaries.iter().any(|d| d == "cldr")
}

/// How a character that is spelled is told, as the settings have it.
pub fn spelling(settings: &auri_config::Settings) -> auri_control::Spelling {
    auri_control::Spelling {
        capital_pitch_change: settings.speech_capital_pitch_change,
        say_cap: settings.speech_say_cap_for_capitals,
        beep_for_capitals: settings.speech_beep_for_capitals,
        report_normalized: settings.speech_report_normalized,
        delayed_descriptions: settings.speech_delayed_character_descriptions,
    }
}

/// The level a setting names; NVDA's default ("some") for anything else.
pub fn level(setting: &str) -> SymbolLevel {
    SymbolLevel::parse(setting).filter(|l| *l != SymbolLevel::Char).unwrap_or(SymbolLevel::Some)
}

/// A name that is a file name, and is the name again when read back:
/// `%` and `/` are written by their codes.
fn file_stem(name: &str) -> String {
    name.replace('%', "%25").replace('/', "%2F").replace('\0', "")
}

fn name_of_stem(stem: &str) -> String {
    stem.replace("%2F", "/").replace("%25", "%")
}

/// Where the file of a dictionary is; `None` for the temporary one.
pub fn dictionary_path(dir: &Path, which: &Which) -> Option<PathBuf> {
    let dictionaries = dir.join("dictionaries");
    match which {
        Which::Default => Some(dictionaries.join("default.dic")),
        Which::Temporary => None,
        Which::Voice(key) => Some(dictionaries.join("voices").join(format!("{}.dic", file_stem(key)))),
        Which::Application(name) => Some(dictionaries.join("applications").join(format!("{}.dic", file_stem(name)))),
    }
}

/// Where the user's symbols of a language are.
pub fn symbols_path(dir: &Path, locale: &str) -> PathBuf {
    dir.join(format!("symbols-{}.dic", file_stem(locale)))
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Every dictionary of a folder, by the name its file has.
fn read_folder(dir: &Path) -> Vec<(String, Dictionary)> {
    let Ok(listed) = std::fs::read_dir(dir) else { return Vec::new() };
    listed
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let stem = path.file_name()?.to_str()?.strip_suffix(".dic")?.to_string();
            Some((name_of_stem(&stem), Dictionary::parse(&read(&path)?)))
        })
        .collect()
}

/// The pronouncer of a start: the symbol level and the language of what has
/// none, and what the user's files in `dir` hold (`None`: no files, as in
/// safe mode).
pub fn load(dir: Option<&Path>, level: SymbolLevel, locale: &str) -> Pronouncer {
    let mut p = Pronouncer::new(level, locale);
    let Some(dir) = dir else { return p };
    if let Some(text) = dictionary_path(dir, &Which::Default).and_then(|path| read(&path)) {
        p.set_dictionary(Which::Default, Dictionary::parse(&text));
    }
    for (key, dictionary) in read_folder(&dir.join("dictionaries").join("voices")) {
        p.set_dictionary(Which::Voice(key), dictionary);
    }
    for (name, dictionary) in read_folder(&dir.join("dictionaries").join("applications")) {
        p.set_dictionary(Which::Application(name), dictionary);
    }
    // The user's symbols of every language they have a file of, whatever language Auri speaks now.
    let listed = std::fs::read_dir(dir).map(|l| l.flatten().collect::<Vec<_>>()).unwrap_or_default();
    let of = |name: &std::ffi::OsStr| Some(name_of_stem(name.to_str()?.strip_prefix("symbols-")?.strip_suffix(".dic")?));
    let mut files: Vec<(String, PathBuf)> = listed.iter().filter_map(|entry| Some((of(&entry.file_name())?, entry.path()))).collect();
    // Of two files of one language (`pt`, `pt_PT`) the one named as Auri writes it comes last, and counts.
    files.sort_by_key(|(locale, _)| (locale_of(locale) == *locale, locale.clone()));
    for (locale, path) in files {
        if let Some(text) = read(&path) {
            p.set_user_symbols(&locale, SymbolTable::parse(&text));
        }
    }
    p
}

/// Take a file away; one that is not there is gone already.
fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Write a dictionary, as its file says it, to its file; an empty one takes its file away.
pub fn write_dictionary(dir: &Path, which: &Which, text: &str) -> std::io::Result<()> {
    let Some(path) = dictionary_path(dir, which) else { return Ok(()) };
    if text.is_empty() {
        return remove(&path);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    auri_config::write_atomically(&path, text.as_bytes())
}

#[cfg(test)]
pub fn save_dictionary(dir: &Path, which: &Which, dictionary: &Dictionary) -> std::io::Result<()> {
    write_dictionary(dir, which, &dictionary.render())
}

/// Write the user's symbols of a language, as their file says them; none (`empty`) takes the file away.
pub fn write_symbols(dir: &Path, locale: &str, text: &str, empty: bool) -> std::io::Result<()> {
    let path = symbols_path(dir, locale);
    if empty {
        return remove(&path);
    }
    std::fs::create_dir_all(dir)?;
    auri_config::write_atomically(&path, text.as_bytes())
}

#[cfg(test)]
pub fn save_symbols(dir: &Path, locale: &str, table: &SymbolTable) -> std::io::Result<()> {
    write_symbols(dir, locale, &table.render(), table.symbols.is_empty() && table.complex.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_pronounce::{Entry, EntryKind};

    fn word(pattern: &str, replacement: &str) -> Dictionary {
        Dictionary::new(vec![Entry { pattern: pattern.into(), replacement: replacement.into(), comment: "c".into(), case_sensitive: true, kind: EntryKind::WholeWord }])
    }

    #[test]
    fn the_user_s_files_are_written_and_read_back() {
        let dir = std::env::temp_dir().join(format!("auri-pronounce-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        save_dictionary(&dir, &Which::Default, &word("Auri", "Ory")).unwrap();
        save_dictionary(&dir, &Which::Voice("espeak-ng-default".into()), &word("a", "b")).unwrap();
        save_dictionary(&dir, &Which::Application("Mozilla Firefox/Nightly".into()), &word("page", "sayfa")).unwrap();
        save_symbols(&dir, "tr", &SymbolTable::parse("symbols:\n\\#\tkare\n")).unwrap();
        // A language Auri has no symbols of: its file is read too.
        save_symbols(&dir, "eo", &SymbolTable::parse("symbols:\n\\#\tkradeto\n")).unwrap();
        let mut p = load(Some(&dir), SymbolLevel::Some, "tr");
        assert_eq!(p.process("#", None), "kare");
        assert_eq!(p.process("Auri", None), "Ory");
        p.set_application(Some("Mozilla Firefox/Nightly".into()));
        assert_eq!(p.process("page", None), "sayfa");
        assert_eq!(p.process("#", Some("eo-XX")), "kradeto");
        // Two files of one language: the one Auri writes counts, whatever the order they are listed in.
        for (locale, said) in [("pt", "older"), ("pt_PT", "mine"), ("pt_AO", "older")] {
            std::fs::write(dir.join(format!("symbols-{locale}.dic")), format!("symbols:\n\\#\t{said}\n")).unwrap();
        }
        assert_eq!(load(Some(&dir), SymbolLevel::Some, "pt").process("#", None), "mine");
        // An empty dictionary takes its file away.
        save_dictionary(&dir, &Which::Default, &Dictionary::default()).unwrap();
        assert!(!dir.join("dictionaries/default.dic").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn symbols_are_in_the_voice_s_language_only_while_it_is_trusted() {
        let mut settings = auri_config::Settings { speech_language: Some("tr".into()), ..auri_config::Settings::default() };
        assert!(settings.speech_trust_voice_language, "NVDA's default: trusted");
        assert_eq!(symbol_language(&settings, None, "en"), "tr");
        // The voice that is set speaks, whatever language is set beside it.
        assert_eq!(symbol_language(&settings, Some("de"), "en"), "de");
        assert_eq!(symbol_language(&settings, Some(" "), "en"), "tr", "a voice that does not say its language");
        settings.speech_trust_voice_language = false;
        assert_eq!(symbol_language(&settings, None, "en"), "en", "Auri's own language");
        assert_eq!(symbol_language(&settings, Some("de"), "en"), "en", "Auri's own language");
        settings.speech_trust_voice_language = true;
        settings.speech_language = None;
        assert_eq!(symbol_language(&settings, None, "en"), "en", "a voice without a language set: Auri's own");
    }

    #[test]
    fn a_setting_that_names_no_level_is_nvda_s_default() {
        assert_eq!(level("most"), SymbolLevel::Most);
        assert_eq!(level("char"), SymbolLevel::Some);
        assert_eq!(level(""), SymbolLevel::Some);
    }
}
