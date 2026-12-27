//! Characters said by themselves and text that is spelled, as NVDA says
//! them (`speech.getSpellingSpeech`): each character by the name its
//! symbol has whatever the symbol level, in the language the symbols are
//! said in; a capital told by a change of the pitch, by "cap" before it
//! and by a beep, as the user chose (in what is spelled only: running
//! text tells no capital); a character that is another way of writing
//! something said as that, and told "normalized". Each character is an
//! utterance of its own.
//!
//! What is made here is text with the marks of `auri_rules::marks` in it:
//! it is said as any text is, and the marks become what they stand for
//! where it is handed to speech.

use super::*;
use auri_i18n::Language;
use auri_pronounce::{Pronouncer, Spelled, SymbolLevel};
use auri_rules::marks;
use std::sync::{Mutex, OnceLock};

/// The symbols as NVDA has them, for speech that goes through no pronouncer of its own.
fn symbols(language: Language) -> &'static Pronouncer {
    static ENGLISH: OnceLock<Pronouncer> = OnceLock::new();
    static TURKISH: OnceLock<Pronouncer> = OnceLock::new();
    match language {
        Language::English => ENGLISH.get_or_init(|| Pronouncer::new(SymbolLevel::Some, "en")),
        Language::Turkish => TURKISH.get_or_init(|| Pronouncer::new(SymbolLevel::Some, "tr")),
    }
}

/// NVDA's beep for a capital that is spelled: 2000 Hz for 50 ms.
pub(super) const CAPITAL_BEEP: Cue = Cue::Beep { millihertz: 2_000_000, ms: 50, volume: 50 };
/// The index marks of an utterance that stand for the beeps of its capitals
/// are these and above: each is reached as speech comes to its capital.
pub(super) const BEEP_MARKS: u32 = 0xC000_0000;

/// How long after a letter the word that stands for it is said (NVDA's delayed character description).
const DESCRIPTION_DELAY: Duration = Duration::from_millis(1000);

/// NVDA's delayed character description: the word that stands for the
/// letter the cursor moved onto, said a second after the letter, unless
/// a key was pressed or anything else was said by then.
#[derive(Default)]
pub(super) struct Described {
    /// The word of the letter that is about to be said.
    next: Mutex<Option<String>>,
    /// The utterance of the letter, and its word, while the letter is spoken.
    waiting: Option<(u64, String)>,
    /// The word to say, and when.
    pub(super) due: Option<Tick>,
    word: Option<String>,
}

impl Described {
    /// The letter that is about to be said has this word.
    fn of_next(&self, word: Option<String>) {
        *self.next.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = word;
    }

    /// Something is about to be said: no word waits any more. Returns the word of what is about to be said.
    pub(super) fn next(&mut self) -> Option<String> {
        let word = self.next.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        self.forget();
        word
    }

    /// The letter went to speech as utterance `id`.
    pub(super) fn after(&mut self, id: u64, word: Option<String>) {
        self.waiting = word.map(|word| (id, word));
    }

    /// An utterance ended: after the letter spoken to its end, its word is said in a second.
    pub(super) fn finished(&mut self, id: u64, spoken: bool) {
        if self.waiting.as_ref().is_some_and(|(letter, _)| *letter == id) {
            let (_, word) = self.waiting.take().expect("checked");
            if spoken {
                self.word = Some(word);
                self.due = Some(Tick::now() + DESCRIPTION_DELAY);
            }
        }
    }

    /// A key was pressed, or something else is said: no word is said.
    pub(super) fn forget(&mut self) {
        self.waiting = None;
        self.word = None;
        self.due = None;
        self.next.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner).take();
    }
}

impl<P: Provider> Core<P> {
    /// `text` spelled, each character by its name. "blank" for no text at all.
    pub(super) fn spelled(&self, text: &str) -> String {
        self.spelling(text, false)
    }

    /// Ask the symbols speech goes through, in the language of the voice.
    fn with_symbols<T>(&self, ask: impl FnOnce(&Pronouncer) -> T) -> T {
        match self.speech.pronouncer() {
            Some(p) => ask(&p.read().unwrap_or_else(std::sync::PoisonError::into_inner)),
            None => ask(symbols(self.cfg.language)),
        }
    }

    /// `text` spelled, each letter by the word that stands for it (NVDA's
    /// character descriptions: Alfa, Bravo), everything else by its name.
    pub(super) fn spelled_in_words(&self, text: &str) -> String {
        self.spelling(text, true)
    }

    fn spelling(&self, text: &str, descriptions: bool) -> String {
        let items = self.with_symbols(|p| p.spell(text, None, descriptions));
        let said: Vec<String> = items.into_iter().filter(|item| !item.text.is_empty()).map(|item| self.told(item)).collect();
        if said.is_empty() {
            return self.msg(Message::Blank);
        }
        said.join(&marks::apart().to_string())
    }

    /// A character said by itself.
    pub(super) fn char_name(&self, c: char) -> String {
        self.spelling(c.encode_utf8(&mut [0; 4]), false)
    }

    /// What a hidden character is said as: the star NVDA spells in its
    /// place, by its name in the language of the voice. A box that holds a
    /// star and nothing else says the same.
    pub(super) fn star(&self) -> String {
        self.char_name('*')
    }

    /// The character the cursor moved onto, said by itself; with NVDA's
    /// delayed character descriptions on, the word that stands for it is
    /// said a second after it.
    pub(super) fn char_moved_onto(&self, c: char) -> String {
        if self.cfg.spelling.delayed_descriptions {
            self.described.of_next(self.char_description(c));
        }
        self.char_name(c)
    }

    /// NVDA's toggleDelayedCharacterDescriptions: said and kept.
    pub(super) fn toggle_delayed_descriptions(&mut self, at: Instant) {
        let on = !self.cfg.spelling.delayed_descriptions;
        self.cfg.spelling.delayed_descriptions = on;
        self.say_result(&self.msg(Message::DelayedDescriptions { on }), Some(at));
        self.keep_setting("speech.delayed_character_descriptions", auri_control::SettingValue::Bool(on));
    }

    /// The second after the letter is over: its word is said, after whatever is being said.
    pub(super) fn say_description(&mut self) {
        self.described.due = None;
        if let Some(word) = self.described.word.take() {
            self.say_spoken(auri_rules::Spoken { text: word, ..Default::default() }, Vec::new(), None, None, None, Priority::Normal, false);
        }
    }

    /// The word that stands for a character, said by itself as NVDA's
    /// delayed character description says it: a capital by the pitch only.
    /// `None`: it has no word.
    fn char_description(&self, c: char) -> Option<String> {
        let word = self.with_symbols(|p| p.description(c.encode_utf8(&mut [0; 4])))?;
        Some(if c.is_uppercase() { marks::pitched(&word, self.cfg.spelling.capital_pitch_change) } else { word })
    }

    /// One character that is spelled, as it is said: NVDA's order is the
    /// pitch changed, the beep, "cap", the character, "normalized", the
    /// pitch as it was.
    fn told(&self, item: Spelled) -> String {
        let how = self.cfg.spelling;
        let mut said = item.text;
        if item.capital && how.say_cap {
            said = auri_i18n::capital(self.cfg.language, &said);
        }
        if item.normalized && how.report_normalized {
            said = auri_i18n::normalized(self.cfg.language, &said);
        }
        if !item.capital {
            return said;
        }
        let said = marks::pitched(&said, how.capital_pitch_change);
        if how.beep_for_capitals {
            format!("{}{said}", marks::beep())
        } else {
            said
        }
    }
}
