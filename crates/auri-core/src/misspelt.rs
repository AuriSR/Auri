//! A sound for a word that is misspelt, as it is typed (NVDA's "Play sound
//! for spelling errors while typing"). The application marks the word, a
//! moment after the character that ends it: the last letter of the word is
//! looked at then, and once or twice more for a checker that takes its time.

use super::*;

/// When the word is looked at, after the character that ended it and after
/// each look before (NVDA looks once, after 50 ms; Firefox marks the first
/// word of a page later than that, for it reads its dictionary then, and
/// LibreOffice checks when it has nothing else to do).
const LOOKS: [Duration; 3] = [Duration::from_millis(60), Duration::from_millis(300), Duration::from_millis(900)];
/// Words waited for at once: more were typed faster than anyone types.
const MOST: usize = 4;

/// A word that was typed.
struct Typed {
    node: NodeId,
    /// Where its last letter is.
    last: i32,
    due: Tick,
    /// The looks it had.
    looks: usize,
}

#[derive(Default)]
pub(super) struct Misspelt {
    words: Vec<Typed>,
}

impl Misspelt {
    pub(super) fn deadline(&self) -> Option<Tick> {
        self.words.iter().map(|w| w.due).min()
    }

    /// Text was put in at `start`: the words after it are further on.
    pub(super) fn moved_on(&mut self, start: i32, length: i32) {
        self.words.iter_mut().filter(|w| w.last >= start).for_each(|w| w.last = w.last.saturating_add(length));
    }

    /// Text was taken away, or the user went elsewhere: where the words are is not known any more.
    pub(super) fn forget(&mut self) {
        self.words.clear();
    }
}

/// A character that is not of a word, and ends the one before it.
pub(super) fn ends_word(c: char) -> bool {
    !(c.is_alphanumeric() || c == '\'' || c == '_')
}

impl<P: Provider> Core<P> {
    /// A character that ends a word was typed at `at` of `node`.
    pub(super) fn word_typed(&mut self, node: &NodeId, at: i32) {
        if !self.cfg.misspelt_sound || !self.cfg.formatting.spelling_errors || at <= 0 {
            return;
        }
        if self.misspelt.words.len() >= MOST {
            self.misspelt.words.remove(0);
        }
        self.misspelt.words.push(Typed { node: node.clone(), last: at - 1, due: Tick::now() + LOOKS[0], looks: 1 });
    }

    /// Look at the words that are due.
    pub(super) async fn look_at_words(&mut self) {
        let now = Tick::now();
        let words = std::mem::take(&mut self.misspelt.words);
        let (due, mut waiting): (Vec<Typed>, Vec<Typed>) = words.into_iter().partition(|w| w.due <= now);
        for mut word in due {
            // Of a field the user left nothing is told.
            if self.text.as_ref().is_none_or(|t| t.node != word.node) || self.is_protected() {
                continue;
            }
            let Ok(format) = self.provider.text_format(&word.node, word.last).await else { continue };
            if format.spelling_error {
                self.misspelt_sound(&word.node);
            } else if let Some(after) = LOOKS.get(word.looks) {
                word.due = now + *after;
                word.looks += 1;
                waiting.push(word);
            }
        }
        self.misspelt.words = waiting;
    }

    fn misspelt_sound(&mut self, node: &NodeId) {
        if matches!(self.speech_mode, speech_ring::SpeechMode::Talk | speech_ring::SpeechMode::Beeps) {
            // The sound alone: where it cannot be heard, nothing is said in its place.
            let mut sound = Presentation { fragments: vec![auri_rules::Fragment::Cue(Cue::Misspelt)] };
            self.play_cues(&mut sound, Some(node), None);
        }
    }
}
