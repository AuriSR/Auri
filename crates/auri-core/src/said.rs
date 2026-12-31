//! What Auri said, kept to go back through it: each thing said can be said
//! again, one before the other, and copied; all of it is shown in a window;
//! and what is said from one moment to another can be copied together.
//! Behaves as the add-on for NVDA users know, on the same keys.
//!
//! Nothing is kept beyond the run, nor written anywhere. What this module
//! says itself (what was said before, said again) is not kept: that would
//! bring the place in it back to the newest at every key. Neither are the
//! names of the keys pressed.

use super::*;
use auri_i18n::Said as Words;
use auri_rules::Spoken;
use std::collections::VecDeque;

/// Bytes of text kept at most, whatever the setting allows in number.
const MOST_BYTES: usize = 4 * 1024 * 1024;
/// Characters put on the clipboard at most, so also those of a recording.
const MOST_COPIED: usize = 100_000;
/// There is nothing further that way: the add-on's beep.
const EDGE_BEEP: (f64, u32) = (200.0, 100);
/// Something was copied: the add-on's beep.
const COPY_BEEP: (f64, u32) = (1500.0, 120);

/// One thing said, as it was given to speech.
struct Kept {
    spoken: Spoken,
    symbol_level: Option<auri_pronounce::SymbolLevel>,
}

/// What is said while it is recorded.
#[derive(Default)]
struct Recording {
    texts: VecDeque<String>,
    characters: usize,
}

impl Recording {
    /// The oldest goes when there is too much.
    fn add(&mut self, text: &str) {
        self.characters += text.chars().count() + 1;
        self.texts.push_back(text.to_string());
        while self.characters > MOST_COPIED && self.texts.len() > 1 {
            let gone = self.texts.pop_front().unwrap_or_default();
            self.characters -= gone.chars().count() + 1;
        }
    }
}

#[derive(Default)]
pub(super) struct Said {
    /// The oldest first.
    kept: VecDeque<Kept>,
    bytes: usize,
    /// The one the commands are at, counted from the newest, 0.
    from_newest: usize,
    recording: Option<Recording>,
    /// What is said now is not kept.
    pub(super) aside: bool,
}

impl Said {
    /// This was said; `most`: how many are kept.
    pub(super) fn heard(&mut self, spoken: &Spoken, symbol_level: Option<auri_pronounce::SymbolLevel>, most: usize) {
        if self.aside {
            return;
        }
        if let Some(recording) = &mut self.recording {
            recording.add(&spoken.text);
        }
        self.from_newest = 0;
        self.bytes += spoken.text.len();
        self.kept.push_back(Kept { spoken: spoken.clone(), symbol_level });
        self.keep_at_most(most);
    }

    fn keep_at_most(&mut self, most: usize) {
        while self.kept.len() > most.max(1) || (self.bytes > MOST_BYTES && self.kept.len() > 1) {
            let gone = self.kept.pop_front().map_or(0, |k| k.spoken.text.len());
            self.bytes -= gone;
        }
        self.from_newest = self.from_newest.min(self.kept.len().saturating_sub(1));
    }

    /// The one the commands are at.
    fn here(&self) -> Option<&Kept> {
        self.kept.get(self.kept.len().checked_sub(self.from_newest + 1)?)
    }
}

impl<P: Provider> Core<P> {
    /// Run a command of what was said. False when `id` is none of those.
    pub(super) fn said_command(&mut self, id: &str, at: Instant) -> bool {
        match id {
            "said.before" => self.say_said(true, at),
            "said.after" => self.say_said(false, at),
            "said.copy" => self.copy_said(at),
            "said.start-recording" => self.record_said(at),
            "said.stop-recording" => self.copy_recorded(at),
            "said.list" => self.show_said(at),
            _ => return false,
        }
        true
    }

    /// The settings came: fewer may be kept now.
    pub(super) fn said_configured(&mut self) {
        self.said.keep_at_most(self.cfg.said.kept);
    }

    /// A result that is not kept among what was said.
    fn say_aside(&mut self, text: &str, at: Instant) {
        self.said.aside = true;
        self.say_result(text, Some(at));
        self.said.aside = false;
    }

    fn said_words(&self, words: Words) -> &'static str {
        auri_i18n::said_text(self.cfg.language, words)
    }

    /// The one before (or after) the one the commands are at, said again as
    /// it was. At the end a beep, and the one that is there again.
    fn say_said(&mut self, before: bool, at: Instant) {
        if self.said.kept.is_empty() {
            return self.say_aside(&self.msg(Message::NothingToRepeat), at);
        }
        let there = match before {
            true => (self.said.from_newest + 1 < self.said.kept.len()).then_some(self.said.from_newest + 1),
            false => self.said.from_newest.checked_sub(1),
        };
        match there {
            Some(place) => self.said.from_newest = place,
            None => {
                self.said_beep(EDGE_BEEP, at);
            }
        }
        let Some((spoken, level)) = self.said.here().map(|k| (k.spoken.clone(), k.symbol_level)) else { return };
        self.braille_result(&spoken.text);
        let keep = self.last_said.take();
        self.said.aside = true;
        self.symbol_level = level;
        self.say_spoken(spoken, Vec::new(), None, Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
        self.said.aside = false;
        // With speech off nothing took it.
        self.symbol_level = None;
        self.last_said = keep;
    }

    /// True when it was heard.
    fn said_beep(&mut self, (hz, ms): (f64, u32), at: Instant) -> bool {
        let mut beep = Presentation { fragments: vec![auri_rules::Fragment::Cue(Cue::beep(hz, ms))] };
        self.play_cues(&mut beep, None, Some(at))
    }

    /// The one the commands are at, on the clipboard.
    fn copy_said(&mut self, at: Instant) {
        let cfg = self.cfg.said;
        let text = self.said.here().map(|k| k.spoken.text.as_str()).unwrap_or_default();
        let text = if cfg.trim_start { text.trim_start() } else { text };
        let text = if cfg.trim_end { text.trim_end() } else { text };
        let text: String = text.chars().take(MOST_COPIED).collect();
        if text.is_empty() {
            return self.say_aside(&self.msg(Message::NoTextToCopy), at);
        }
        if !self.clipboard.as_ref().is_some_and(|set| set(&text)) {
            return self.say_aside(&self.msg(Message::ClipboardUnavailable), at);
        }
        // A beep that cannot be heard is said in words: that it was copied has to be known.
        let beeped = cfg.after_copying.beeps() && self.said_beep(COPY_BEEP, at);
        if cfg.after_copying.speaks() || (cfg.after_copying.beeps() && !beeped) {
            self.say_aside(self.said_words(Words::Copied), at);
        }
    }

    fn record_said(&mut self, at: Instant) {
        if self.said.recording.is_some() {
            return self.say_aside(self.said_words(Words::AlreadyRecording), at);
        }
        self.said.recording = Some(Recording::default());
        self.say_aside(self.said_words(Words::RecordingStarted), at);
    }

    /// The recording ends, and is on the clipboard. It goes on when it could not be put there.
    fn copy_recorded(&mut self, at: Instant) {
        let Some(recording) = &self.said.recording else {
            return self.say_aside(self.said_words(Words::NotRecording), at);
        };
        let text = recording.texts.iter().map(String::as_str).collect::<Vec<_>>().join("\n");
        if text.is_empty() {
            self.said.recording = None;
            return self.say_aside(&self.msg(Message::NoTextToCopy), at);
        }
        let text: String = text.chars().take(MOST_COPIED).collect();
        if !self.clipboard.as_ref().is_some_and(|set| set(&text)) {
            return self.say_aside(&self.msg(Message::ClipboardUnavailable), at);
        }
        self.said.recording = None;
        self.say_aside(self.said_words(Words::RecordingCopied), at);
    }

    /// All of it in a window, the newest first, a line for each: the oldest
    /// that do not fit are left out, and the last line says so.
    fn show_said(&mut self, at: Instant) {
        if self.said.kept.is_empty() {
            return self.say_aside(&self.msg(Message::NothingToRepeat), at);
        }
        let more = self.said_words(Words::Older);
        let most = auri_protocol::MAX_MESSAGE - more.chars().count() - 1;
        let (mut text, mut length, mut all) = (String::new(), 0, true);
        for kept in self.said.kept.iter().rev() {
            let line = kept.spoken.text.trim();
            length += line.chars().count() + 1;
            if length > most {
                all = false;
                break;
            }
            text.push_str(line);
            text.push('\n');
        }
        if !all {
            text.push_str(more);
        }
        let title = self.said_words(Words::Title).to_string();
        if !self.show_message_window(title, text.trim_end().to_string()) {
            self.say_aside(&self.msg(Message::InterfaceNotStarted), at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(said: &mut Said, text: &str, most: usize) {
        said.heard(&Spoken { text: text.into(), ..Spoken::default() }, None, most);
    }

    #[test]
    fn what_is_kept_has_a_limit_in_number_and_in_size() {
        let mut said = Said::default();
        for i in 0..10 {
            heard(&mut said, &format!("text {i}"), 3);
        }
        assert_eq!(said.kept.iter().map(|k| k.spoken.text.as_str()).collect::<Vec<_>>(), ["text 7", "text 8", "text 9"]);
        assert_eq!(said.bytes, 18);
        // Fewer from now on, while the commands are at the oldest: they are at the oldest that is left.
        said.from_newest = 2;
        said.keep_at_most(2);
        assert_eq!((said.kept.len(), said.from_newest), (2, 1));
        let long = "x".repeat(MOST_BYTES / 2);
        for _ in 0..5 {
            heard(&mut said, &long, 100);
        }
        assert_eq!(said.kept.len(), 2);
        // One that is too long by itself is kept all the same.
        heard(&mut said, &"x".repeat(MOST_BYTES + 1), 100);
        assert_eq!(said.kept.len(), 1);
    }

    #[test]
    fn a_long_recording_loses_its_start() {
        let mut recording = Recording::default();
        for i in 0..5 {
            recording.add(&format!("{i}{}", "x".repeat(MOST_COPIED / 3)));
        }
        assert_eq!(recording.texts.iter().map(|t| &t[..1]).collect::<Vec<_>>(), ["3", "4"]);
        assert_eq!(recording.characters, recording.texts.iter().map(|t| t.chars().count() + 1).sum::<usize>());
    }
}
