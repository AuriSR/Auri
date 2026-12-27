//! What Auri's speech goes through before it reaches the synthesizer, as
//! NVDA's `speech.processText`: the speech dictionaries, then the symbols
//! at the symbol level in force, then line breaks made spaces, then
//! Unicode normalization.
//!
//! The dictionaries are NVDA's (temporary, voice, default, built-in) and
//! one of Auri's own, which NVDA does not have: the application
//! dictionary, applied only while its application has the focus.

use crate::dictionary::{self, Dictionary};
use crate::locale::{self, locale_of};
use crate::processor::SymbolProcessor;
use crate::symbols::{self, Computed, SymbolLevel, SymbolTable};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// Which dictionary is meant.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Which {
    /// NVDA's default dictionary: for every voice.
    Default,
    /// NVDA's voice dictionary: for one voice of one synthesizer, by its key.
    Voice(String),
    /// NVDA's temporary dictionary: until Auri stops.
    Temporary,
    /// Auri's application dictionary: for one application, by its name.
    Application(String),
}

/// Languages whose symbols are kept ready, each a megabyte and a half: a
/// page can name every language there is.
const KEPT_READY: usize = 6;

/// What Auri's speech is pronounced with.
pub struct Pronouncer {
    level: SymbolLevel,
    /// The language of what has no language of its own: the voice's.
    default_locale: String,
    user_symbols: HashMap<String, SymbolTable>,
    /// The symbols of the languages spoken last made ready, the one spoken last at the end.
    processors: Mutex<Vec<(String, Option<Arc<SymbolProcessor>>)>>,
    /// NVDA's `cldr` symbol dictionary in force: the Unicode Consortium's names of emoji and other characters.
    cldr: bool,
    /// NVDA's Unicode normalization of what is spoken in force.
    normalization: bool,
    builtin: Dictionary,
    default: Dictionary,
    temporary: Dictionary,
    voices: HashMap<String, Dictionary>,
    voice: Option<String>,
    applications: HashMap<String, Dictionary>,
    application: Option<String>,
    /// What each add-on that runs has said otherwise, by the add-on's name.
    addons: std::collections::BTreeMap<String, Dictionary>,
    /// The application the user was in last outside Auri's own windows:
    /// the one an application dictionary is shown for.
    user_application: Option<String>,
}

impl Default for Pronouncer {
    fn default() -> Self {
        Pronouncer::new(SymbolLevel::Some, "en")
    }
}

impl Pronouncer {
    pub fn new(level: SymbolLevel, default_locale: &str) -> Pronouncer {
        Pronouncer {
            level,
            default_locale: locale_of(default_locale),
            user_symbols: HashMap::new(),
            processors: Mutex::new(Vec::new()),
            cldr: true,
            normalization: true,
            builtin: dictionary::builtin(),
            default: Dictionary::default(),
            temporary: Dictionary::default(),
            voices: HashMap::new(),
            voice: None,
            applications: HashMap::new(),
            application: None,
            addons: std::collections::BTreeMap::new(),
            user_application: None,
        }
    }

    pub fn level(&self) -> SymbolLevel {
        self.level
    }

    pub fn set_level(&mut self, level: SymbolLevel) {
        self.level = level;
    }

    pub fn set_default_locale(&mut self, tag: &str) {
        self.default_locale = locale_of(tag);
    }

    /// The language of what has no language of its own: the voice's.
    pub fn default_locale(&self) -> &str {
        &self.default_locale
    }

    /// The voice in use, by its key: its dictionary is applied.
    pub fn set_voice(&mut self, key: Option<String>) {
        self.voice = key;
    }

    pub fn voice(&self) -> Option<&str> {
        self.voice.as_deref()
    }

    /// The application that has the focus, by its name: its dictionary is applied.
    pub fn set_application(&mut self, name: Option<String>) {
        self.application = name;
    }

    pub fn application(&self) -> Option<&str> {
        self.application.as_deref()
    }

    /// The application the user was in last outside Auri's own windows.
    pub fn set_user_application(&mut self, name: Option<String>) {
        self.user_application = name;
    }

    pub fn user_application(&self) -> Option<&str> {
        self.user_application.as_deref()
    }

    /// The user's own symbols of a language (NVDA's `symbols-<locale>.dic`).
    /// Complex symbols are the language's own: NVDA reads the user's file without them.
    pub fn set_user_symbols(&mut self, locale: &str, mut table: SymbolTable) {
        table.complex.clear();
        let locale = locale_of(locale);
        self.processors.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
        self.user_symbols.insert(locale, table);
    }

    pub fn user_symbols(&self, locale: &str) -> SymbolTable {
        self.user_symbols.get(&locale_of(locale)).cloned().unwrap_or_default()
    }

    /// Whether NVDA's `cldr` symbol dictionary is in force.
    pub fn cldr(&self) -> bool {
        self.cldr
    }

    /// Put NVDA's `cldr` symbol dictionary in force, or take it out.
    pub fn set_cldr(&mut self, on: bool) {
        if self.cldr != on {
            self.cldr = on;
            self.processors.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
        }
    }

    /// Whether NVDA's Unicode normalization of what is spoken is in force.
    pub fn normalization(&self) -> bool {
        self.normalization
    }

    /// Put NVDA's Unicode normalization of what is spoken in force, or take it out.
    pub fn set_normalization(&mut self, on: bool) {
        self.normalization = on;
    }

    /// The built-in sources of a language's symbols, first to last, as
    /// NVDA orders them: the language's, its CLDR names, English's,
    /// English's CLDR names; then Auri's own English names, which NVDA has
    /// not, for what none of them names. Of letters and digits only in
    /// English: in Arabic or Persian they are the language's own, and the
    /// voice's to say, as NVDA leaves them to it.
    fn builtin_sources(&self, locale: &str) -> Vec<SymbolTable> {
        let own = symbols::builtin;
        let cldr = |l: &str| self.cldr.then(|| symbols::cldr(l)).flatten();
        let mut sources: Vec<SymbolTable> = own(locale).into_iter().chain(cldr(locale)).collect();
        if locale != "en" {
            sources.extend(own("en").into_iter().chain(cldr("en")));
        }
        // Whole, or not at all: no field of it for a symbol another file names.
        let mut unnamed = symbols::english_supplement();
        let named: HashSet<&str> = sources.iter().flat_map(|t| &t.symbols).map(|s| s.identifier.as_str()).collect();
        let written = |s: &str| s.chars().any(char::is_alphanumeric);
        unnamed.symbols.retain(|s| !named.contains(s.identifier.as_str()) && (locale == "en" || !written(&s.identifier)));
        sources.push(unnamed);
        sources
    }

    /// The symbols of a language with every field known: the user's over the language's over English's.
    pub fn computed_symbols(&self, locale: &str) -> Vec<Computed> {
        let locale = locale_of(locale);
        let user = self.user_symbols.get(&locale).cloned().unwrap_or_default();
        let builtin = self.builtin_sources(&locale);
        symbols::compute(&std::iter::once(&user).chain(&builtin).collect::<Vec<_>>())
    }

    /// The symbols of a language as the language (and English) has them, without the user's.
    pub fn builtin_symbols(&self, locale: &str) -> Vec<Computed> {
        let builtin = self.builtin_sources(&locale_of(locale));
        symbols::compute(&builtin.iter().collect::<Vec<_>>())
    }

    pub fn set_dictionary(&mut self, which: Which, dictionary: Dictionary) {
        match which {
            Which::Default => self.default = dictionary,
            Which::Temporary => self.temporary = dictionary,
            Which::Voice(key) => {
                self.voices.insert(key, dictionary);
            }
            Which::Application(name) => {
                self.applications.insert(name, dictionary);
            }
        }
    }

    /// The dictionary meant; an empty one where there is none yet.
    pub fn dictionary(&self, which: &Which) -> Option<&Dictionary> {
        match which {
            Which::Default => Some(&self.default),
            Which::Temporary => Some(&self.temporary),
            Which::Voice(key) => self.voices.get(key),
            Which::Application(name) => self.applications.get(name),
        }
    }

    /// The processor of a language's symbols, made the first time it is needed.
    fn processor(&self, locale: &str) -> Option<Arc<SymbolProcessor>> {
        let mut processors = self.processors.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(at) = processors.iter().position(|(of, _)| of == locale) {
            processors[at..].rotate_left(1);
            return processors.last().and_then(|(_, made)| made.clone());
        }
        // A language without symbols of its own is spoken with English's (NVDA's fallback).
        if !locale::has(locale) && !self.user_symbols.contains_key(locale) {
            return None;
        }
        // A symbol of the user's that cannot be matched leaves the language's own in force.
        let made = SymbolProcessor::new(self.computed_symbols(locale)).or_else(|| SymbolProcessor::new(self.builtin_symbols(locale))).map(Arc::new);
        if processors.len() == KEPT_READY {
            processors.remove(0);
        }
        processors.push((locale.to_string(), made.clone()));
        made
    }

    /// These are the ways the add-on `addon` has things said otherwise
    /// from now on; an empty dictionary takes them away.
    pub fn set_addon_rules(&mut self, addon: &str, dictionary: Dictionary) {
        if dictionary.is_empty() {
            self.addons.remove(addon);
        } else {
            self.addons.insert(addon.to_string(), dictionary);
        }
    }

    /// The dictionaries applied to `text`: those of the add-ons, the
    /// temporary one, the one of the application that has the focus, the
    /// voice's, the default and the built-in one.
    pub fn apply_dictionaries(&self, text: &str) -> String {
        let application = self.application.as_ref().and_then(|a| self.applications.get(a));
        let voice = self.voice.as_ref().and_then(|v| self.voices.get(v));
        self.addons
            .values()
            .map(Some)
            .chain([Some(&self.temporary), application, voice, Some(&self.default), Some(&self.builtin)])
            .flatten()
            .fold(text.to_string(), |text, dictionary| dictionary.apply(&text))
    }

    /// `text`, in the language `tag` (`None`: the voice's), as it is to be spoken.
    pub fn process(&self, text: &str, tag: Option<&str>) -> String {
        self.process_at(text, tag, None)
    }

    /// As [`Pronouncer::process`], at the symbol level `level` (`None`: the
    /// user's), as NVDA speaks a sequence given a level of its own.
    pub fn process_at(&self, text: &str, tag: Option<&str>, level: Option<SymbolLevel>) -> String {
        // The selectors of text or emoji presentation are never heard, and
        // the CLDR names its sequences without them ("🏳️‍🌈" is "🏳‍🌈" there).
        let text = self.apply_dictionaries(&text.replace(['\u{fe0e}', '\u{fe0f}'], ""));
        let locale = tag.map_or_else(|| self.default_locale.clone(), locale_of);
        // A text of one character is said at the level too (a line that is only a bracket): what
        // is read by character is spelled, by its name whatever the level (`spell`).
        let level = level.unwrap_or(self.level);
        let processor = self.processor(&locale).or_else(|| self.processor("en"));
        let text = match processor {
            Some(p) => p.process(&text, level),
            None => text,
        };
        let text = text.replace(['\0', '\r', '\n'], " ");
        // After the dictionaries and the symbols, as NVDA's `processText` has it: a symbol that
        // is another way of writing something keeps its own name.
        if self.normalization {
            return crate::spelling::normalized(&text).trim().to_string();
        }
        text.trim().to_string()
    }

    /// What a symbol is called in the language `tag` (`None`: the voice's), by its identifier,
    /// whatever its level (NVDA's `processSpeechSymbol`); `None`: it is no symbol there.
    pub fn symbol_name(&self, identifier: &str, tag: Option<&str>) -> Option<String> {
        let locale = tag.map_or_else(|| self.default_locale.clone(), locale_of);
        let processor = self.processor(&locale).or_else(|| self.processor("en"))?;
        processor.symbol(identifier).map(str::to_string)
    }

    /// The name of a character spoken by itself, from the symbols of the language.
    pub fn character_name(&self, c: char, tag: Option<&str>) -> Option<String> {
        let locale = tag.map_or_else(|| self.default_locale.clone(), locale_of);
        let processor = self.processor(&locale).or_else(|| self.processor("en"))?;
        processor.character(c).filter(|name| !name.is_empty()).map(str::to_string)
    }
}

#[cfg(test)]
#[path = "pronouncer_tests.rs"]
mod tests;
