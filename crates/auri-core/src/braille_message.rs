//! What is shown over the buffer for a while, and in place of it: Auri's
//! messages, what a page or the desktop announces by itself, and, in the
//! mode that shows speech, everything Auri says.

use super::super::*;
use super::{options, Tag};
use auri_braille::{Buffer, Region};
use auri_control::BrailleMessages;

/// The most characters of speech that are kept for the display, as NVDA keeps them.
const MOST_SPEECH: usize = 100_000;

/// A message over the buffer, until it is dismissed.
pub(super) struct Flash {
    pub(super) buffer: Buffer<Tag>,
    pub(super) until: Option<Tick>,
    /// The keys pressed when it was shown: one pressed after it, and then new text, dismisses it.
    pub(super) keys: u64,
}

/// What was said since the last key, while the display shows speech.
#[derive(Default)]
pub(super) struct Speech {
    text: String,
    /// The keys pressed when it began: what is said after another is shown from its start.
    keys: u64,
    /// The text shown has grown, or is another.
    changed: bool,
    /// It is to be shown from its start.
    anew: bool,
}

impl<P: Provider> Core<P> {
    /// The result of a command, spoken: held while the command runs.
    pub(in crate::core) fn braille_result(&mut self, text: &str) {
        // Marks of how the words are spoken are not shown.
        let text = &auri_rules::marks::unmarked(text);
        match self.braille.command.as_mut() {
            // A newer result replaces it, as in speech.
            Some(said) => *said = Some(text.to_string()),
            None => self.braille_message(text),
        }
    }

    /// A message for the display, as NVDA's `ui.message` shows it.
    pub(in crate::core) fn braille_message(&mut self, text: &str) {
        let text = &auri_rules::marks::unmarked(text);
        // While the display shows speech, the message is shown as it is said.
        if self.braille.size == 0 || text.trim().is_empty() || self.cfg.braille.speech_output {
            return;
        }
        let until = match self.cfg.braille.messages {
            BrailleMessages::Off => return,
            BrailleMessages::Timeout(seconds) => Some(Tick::now() + Duration::from_secs(u64::from(seconds))),
            BrailleMessages::Indefinitely => None,
        };
        let translator = self.braille_translator();
        let mut buffer = Buffer::new(self.braille.size, options(&self.cfg.braille)).with_columns(self.braille.columns);
        buffer.set(vec![Region::new(text.trim(), Tag::Message)], &translator);
        self.braille.translator = Some(translator);
        self.braille.flash = Some(Flash { buffer, until, keys: self.braille.keys });
        self.braille_show();
    }

    /// What is announced without being asked for, `source` as add-ons are
    /// told it: the desktop's notifications are always shown, what a page
    /// says by itself unless the user does not want it.
    pub(in crate::core) fn braille_announced(&mut self, text: &str, source: &str) {
        if source == "notification" || self.cfg.braille.live_regions {
            self.braille_message(text);
        }
    }

    /// The message goes, and what it covered is shown again.
    pub(super) fn braille_dismiss(&mut self) -> bool {
        let shown = self.braille.flash.take().is_some();
        if shown {
            // What was covered was not read meanwhile.
            self.braille_scroll_anew();
        }
        shown
    }

    /// Something was said, while the display shows speech.
    pub(in crate::core) fn braille_spoken(&mut self, text: &str) {
        if !self.cfg.braille.speech_output || self.braille.size == 0 {
            return;
        }
        let keys = self.braille.keys;
        let speech = &mut self.braille.speech;
        if speech.keys != keys || speech.text.is_empty() {
            (speech.text, speech.keys, speech.anew) = (String::new(), keys, true);
        }
        if speech.text.len() + text.len() > MOST_SPEECH {
            return;
        }
        if !speech.text.is_empty() {
            speech.text.push(' ');
        }
        speech.text.push_str(text.trim());
        speech.changed = true;
    }

    /// The display shows speech: what was said since the last key, from its start.
    pub(super) fn braille_speech_sync(&mut self) {
        // A message from before the display showed speech.
        if self.braille.flash.take().is_some() {
            self.braille.shown_for = None;
        }
        let speech = &mut self.braille.speech;
        if !std::mem::take(&mut speech.changed) && self.braille.shown_for.is_some() {
            return;
        }
        let region = Region::new(speech.text.clone(), Tag::Message);
        if std::mem::take(&mut speech.anew) || self.braille.shown_for.is_none() {
            self.braille.main.clear();
        }
        let translator = self.braille_translator();
        self.braille.main.set(vec![region], &translator);
        self.braille.translator = Some(translator);
        self.braille.shown_for = Some((false, None));
        self.braille.line = None;
        self.braille_show();
    }
}
