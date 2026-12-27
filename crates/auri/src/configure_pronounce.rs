//! The speech dictionaries and the symbols, as Auri's windows ask for and
//! change them: NVDA's dictionary dialogs (default, voice, temporary) and
//! Auri's application dictionary, and NVDA's "Punctuation/symbol
//! pronunciation" dialog. What is changed is in force at once and written
//! to the user's files (never in safe mode, never the temporary dictionary).
//!
//! What comes from a window is checked before anything is changed: a field
//! that would break a line of NVDA's files (a tab, a line break) or is too
//! long is refused, and so is a pattern that is no pattern. A dictionary or
//! a list of symbols that does not fit a message comes, and goes, in pieces.

use super::Configure;
use crate::pronounce;
use auri_pronounce::{locale_of, Computed, Dictionary, Entry, EntryKind, Preserve, Pronouncer, Symbol, SymbolLevel, Which};
use auri_protocol::{
    DictionaryDescribe, DictionaryDescription, DictionaryEntryInfo, DictionarySet, DictionarySetResult, ErrorKind, RpcError, SymbolInfo, SymbolsDescribe,
    SymbolsDescription, SymbolsSet, SymbolsSetResult, MAX_LINE,
};
use std::path::{Path, PathBuf};

/// Room the items of one piece may take on a line of the protocol.
const DESCRIBE_BUDGET: usize = MAX_LINE * 3 / 4;
/// Entries a dictionary may have, symbols a change may hold.
const MAX_ENTRIES: usize = 20_000;
/// Characters a pattern, a replacement or a comment may have; a symbol and its name.
const MAX_FIELD: usize = 1_000;
const MAX_SYMBOL: usize = 100;

const NO_PRONOUNCER: &str = "Auri pronounces nothing itself here";
const SAFE_MODE: &str = "Auri was started without a configuration file: the change is in force but not saved";

/// A dictionary that is being sent in pieces: what came so far.
#[derive(Default)]
pub(crate) struct Pending {
    which: String,
    owner: Option<String>,
    entries: Vec<DictionaryEntryInfo>,
}

/// The dictionary a window names, with whose it is: the voice in use, or
/// the application the user was in last outside Auri's windows.
fn which(name: &str, owner: Option<String>, p: &Pronouncer) -> Result<(Which, Option<String>), RpcError> {
    let missing = |what: &str| ErrorKind::InvalidParams.error(format!("there is no {what} to have a dictionary of"));
    match name {
        "default" => Ok((Which::Default, None)),
        "temporary" => Ok((Which::Temporary, None)),
        "voice" => {
            let key = owner.or_else(|| p.voice().map(str::to_string)).ok_or_else(|| missing("voice"))?;
            Ok((Which::Voice(key.clone()), Some(key)))
        }
        "application" => {
            let name = owner.or_else(|| p.user_application().map(str::to_string)).ok_or_else(|| missing("application"))?;
            Ok((Which::Application(name.clone()), Some(name)))
        }
        other => Err(ErrorKind::InvalidParams.error(format!("{other:?} is no dictionary"))),
    }
}

fn info(e: &Entry) -> DictionaryEntryInfo {
    DictionaryEntryInfo {
        pattern: e.pattern.clone(),
        replacement: e.replacement.clone(),
        comment: e.comment.clone(),
        case_sensitive: e.case_sensitive,
        kind: e.kind.key().to_string(),
    }
}

fn symbol_info(s: &Computed, builtin: bool) -> SymbolInfo {
    SymbolInfo {
        identifier: s.identifier.clone(),
        display_name: s.display_name.clone(),
        replacement: s.replacement.clone(),
        level: s.level.key().to_string(),
        preserve: s.preserve.key().to_string(),
        builtin,
    }
}

/// Why a field cannot be written to a line of NVDA's files, if it cannot.
fn field_problem(what: &str, text: &str, most: usize, tab_allowed: bool) -> Option<String> {
    if text.chars().count() > most {
        return Some(format!("the {what} is longer than {most} characters"));
    }
    let breaks = |c: char| c == '\n' || c == '\r' || (c == '\t' && !tab_allowed);
    text.contains(breaks).then(|| format!("the {what} holds a tab or a line break"))
}

/// The entry a window gave, or why it is none.
fn entry_of(e: &DictionaryEntryInfo) -> Result<Entry, String> {
    let kind = EntryKind::parse(&e.kind).ok_or_else(|| format!("{:?} is no kind of entry", e.kind))?;
    if e.pattern.is_empty() {
        return Err("the pattern is empty".into());
    }
    let problem = field_problem("pattern", &e.pattern, MAX_FIELD, false)
        .or_else(|| field_problem("replacement", &e.replacement, MAX_FIELD, false))
        .or_else(|| field_problem("comment", &e.comment, MAX_FIELD, true));
    if let Some(problem) = problem {
        return Err(problem);
    }
    let entry = Entry { pattern: e.pattern.clone(), replacement: e.replacement.clone(), comment: e.comment.clone(), case_sensitive: e.case_sensitive, kind };
    entry.compile().map_err(|why| format!("{} ({})", why, e.pattern))?;
    Ok(entry)
}

/// Why a symbol from a window cannot be kept, if it cannot. A tab may only
/// be the symbol itself (NVDA's files escape its first character alone).
fn symbol_problem(s: &SymbolInfo) -> Option<String> {
    if s.identifier.is_empty() {
        return Some("a symbol is empty".into());
    }
    let rest: String = s.identifier.chars().skip(1).collect();
    field_problem("symbol", &s.identifier, MAX_SYMBOL, true)
        .or_else(|| rest.contains('\t').then(|| "the symbol holds a tab".into()))
        .or_else(|| field_problem("replacement", &s.replacement, MAX_FIELD, false))
        .or_else(|| field_problem("name", &s.display_name, MAX_SYMBOL, false))
        // In NVDA's files "-" is a field left to the file below.
        .or_else(|| (s.replacement.is_empty() || s.replacement == "-").then(|| format!("{:?} has no replacement", s.identifier)))
        .map(|problem| format!("{:?}: {problem}", s.identifier))
}

/// Write a file of pronunciation, away from the threads that serve others: writing waits for the disk.
async fn written(write: impl FnOnce() -> std::io::Result<()> + Send + 'static) -> Result<(), String> {
    match tokio::task::spawn_blocking(write).await {
        Ok(result) => result.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    }
}

impl Configure {
    /// The folder of the user's files of pronunciation; `None` in safe mode.
    async fn pronounce_dir(&self) -> Option<PathBuf> {
        self.state.lock().await.config_path.as_deref().and_then(Path::parent).map(Path::to_path_buf)
    }

    pub(super) async fn dictionary_describe(&self, asked: DictionaryDescribe) -> Result<DictionaryDescription, RpcError> {
        let pronouncer = self.speech.pronouncer().ok_or_else(|| ErrorKind::Unavailable.error(NO_PRONOUNCER))?;
        let p = pronouncer.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (which, owner) = which(&asked.which, None, &p)?;
        let all: Vec<DictionaryEntryInfo> = p.dictionary(&which).map(|d| d.entries().iter().map(info).collect()).unwrap_or_default();
        let (mut entries, mut used, mut next) = (Vec::new(), 0, None);
        for (i, e) in all.into_iter().enumerate().skip(asked.offset) {
            let size = serde_json::to_string(&e).map_or(0, |t| t.len()) + 1;
            if used + size > DESCRIBE_BUDGET && !entries.is_empty() {
                next = Some(i);
                break;
            }
            used += size;
            entries.push(e);
        }
        Ok(DictionaryDescription { which: asked.which, owner, entries, next })
    }

    pub(super) async fn dictionary_set(&self, wanted: DictionarySet) -> DictionarySetResult {
        let refused = |problems: Vec<String>| DictionarySetResult { applied: false, saved: false, problems };
        let Some(pronouncer) = self.speech.pronouncer() else { return refused(vec![NO_PRONOUNCER.into()]) };
        // The pieces of one dictionary, in their order; the last one changes it.
        let all = {
            let mut pending = self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if wanted.offset == 0 {
                *pending = Some(Pending { which: wanted.which.clone(), owner: wanted.owner.clone(), entries: Vec::new() });
            }
            let Some(so_far) = pending.as_mut().filter(|p| p.which == wanted.which && p.owner == wanted.owner && p.entries.len() == wanted.offset) else {
                *pending = None;
                return refused(vec!["the pieces of the dictionary came out of order".into()]);
            };
            if so_far.entries.len() + wanted.entries.len() > MAX_ENTRIES {
                *pending = None;
                return refused(vec![format!("a dictionary has at most {MAX_ENTRIES} entries")]);
            }
            so_far.entries.extend(wanted.entries);
            if !wanted.done {
                return DictionarySetResult { applied: false, saved: false, problems: Vec::new() };
            }
            pending.take().map(|p| p.entries).unwrap_or_default()
        };
        let mut problems = Vec::new();
        let mut entries = Vec::new();
        for (i, e) in all.iter().enumerate() {
            match entry_of(e) {
                Ok(entry) => entries.push(entry),
                Err(problem) => problems.push(format!("entry {}: {problem}", i + 1)),
            }
        }
        let which = {
            let p = pronouncer.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            match which(&wanted.which, wanted.owner.clone(), &p) {
                Ok((which, _)) => which,
                Err(e) => return refused(vec![e.message]),
            }
        };
        if !problems.is_empty() {
            return refused(problems);
        }
        let dictionary = Dictionary::new(entries);
        let saved = match (self.pronounce_dir().await, &which) {
            (_, Which::Temporary) => true,
            (Some(dir), _) => {
                let (to, text) = (which.clone(), dictionary.render());
                match written(move || pronounce::write_dictionary(&dir, &to, &text)).await {
                    Ok(()) => true,
                    Err(e) => {
                        problems.push(format!("The dictionary is in force but was not saved: {e}"));
                        false
                    }
                }
            }
            (None, _) => {
                problems.push(SAFE_MODE.into());
                false
            }
        };
        pronouncer.write().unwrap_or_else(std::sync::PoisonError::into_inner).set_dictionary(which, dictionary);
        DictionarySetResult { applied: true, saved, problems }
    }

    pub(super) async fn symbols_describe(&self, asked: SymbolsDescribe) -> Result<SymbolsDescription, RpcError> {
        let pronouncer = self.speech.pronouncer().ok_or_else(|| ErrorKind::Unavailable.error(NO_PRONOUNCER))?;
        let p = pronouncer.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        let locale = p.default_locale().to_string();
        let builtin = p.builtin_symbols(&locale);
        let builtin: std::collections::HashSet<&str> = builtin.iter().map(|b| b.identifier.as_str()).collect();
        let mut all = p.computed_symbols(&locale);
        // In the order of their names, as NVDA's dialog lists them.
        all.sort_by_cached_key(|s| s.display_name.to_lowercase());
        let mut symbols = Vec::new();
        let mut used = 0;
        let mut next = None;
        for (i, s) in all.iter().enumerate().skip(asked.offset) {
            let shown = symbol_info(s, builtin.contains(s.identifier.as_str()));
            let size = serde_json::to_string(&shown).map_or(0, |t| t.len()) + 1;
            if used + size > DESCRIBE_BUDGET && !symbols.is_empty() {
                next = Some(i);
                break;
            }
            used += size;
            symbols.push(shown);
        }
        Ok(SymbolsDescription { locale, symbols, next })
    }

    pub(super) async fn symbols_set(&self, wanted: SymbolsSet) -> SymbolsSetResult {
        let refused = |problems: Vec<String>| SymbolsSetResult { applied: false, saved: false, problems };
        let Some(pronouncer) = self.speech.pronouncer() else { return refused(vec![NO_PRONOUNCER.into()]) };
        if wanted.changed.len() + wanted.removed.len() > MAX_ENTRIES {
            return refused(vec![format!("a change holds at most {MAX_ENTRIES} symbols")]);
        }
        let problems: Vec<String> = wanted.changed.iter().filter_map(symbol_problem).collect();
        if !problems.is_empty() {
            return refused(problems);
        }
        // The language as the files of symbols are named: `tr`, not `tr-TR`.
        let locale = locale_of(&wanted.locale);
        let table = {
            let p = pronouncer.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            let builtin = p.builtin_symbols(&locale);
            let mut table = p.user_symbols(&locale);
            table.symbols.retain(|s| !wanted.removed.contains(&s.identifier));
            for changed in &wanted.changed {
                let (Some(level), Some(preserve)) = (SymbolLevel::parse(&changed.level), Preserve::parse(&changed.preserve)) else {
                    return refused(vec![format!("{:?}: no such level or preserve", changed.identifier)]);
                };
                let own = builtin.iter().find(|b| b.identifier == changed.identifier);
                // Only what differs from the language's own is the user's (NVDA's updateSymbol).
                let symbol = match own {
                    Some(b) => Symbol {
                        identifier: changed.identifier.clone(),
                        replacement: (b.replacement != changed.replacement).then(|| changed.replacement.clone()),
                        level: (b.level != level).then_some(level),
                        preserve: (b.preserve != preserve).then_some(preserve),
                        display_name: None,
                    },
                    None => Symbol {
                        identifier: changed.identifier.clone(),
                        replacement: Some(changed.replacement.clone()),
                        level: Some(level),
                        preserve: Some(preserve),
                        display_name: (!changed.display_name.is_empty() && changed.display_name != changed.identifier).then(|| changed.display_name.clone()),
                    },
                };
                table.symbols.retain(|s| s.identifier != changed.identifier);
                if own.is_none() || symbol.replacement.is_some() || symbol.level.is_some() || symbol.preserve.is_some() {
                    table.symbols.push(symbol);
                }
            }
            table
        };
        let mut problems = Vec::new();
        let saved = match self.pronounce_dir().await {
            Some(dir) => {
                let (of, text, empty) = (locale.clone(), table.render(), table.symbols.is_empty() && table.complex.is_empty());
                match written(move || pronounce::write_symbols(&dir, &of, &text, empty)).await {
                    Ok(()) => true,
                    Err(e) => {
                        problems.push(format!("The symbols are in force but were not saved: {e}"));
                        false
                    }
                }
            }
            None => {
                problems.push(SAFE_MODE.into());
                false
            }
        };
        {
            let mut p = pronouncer.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            p.set_user_symbols(&locale, table);
            // Made ready now, not when the next words are said.
            p.process(" ", Some(&locale));
        }
        SymbolsSetResult { applied: true, saved, problems }
    }
}
