//! NVDA's line indentation reporting (`getIndentationSpeech`): what tells
//! the indentation a line begins with, in words, by a tone, or both, as the
//! setting says; and NVDA's two commands that change its settings.
//!
//! Which lines it is said of, and when (only where it changed), is in
//! `lines` (the rule and the caret's lines) and `places` (focus, the
//! paragraphs of LibreOffice, browse mode and the Auri Cursor).

use super::*;
use auri_control::{LineIndentation, SettingValue};
use auri_i18n::{indent_text, whitespace_name, IndentMessage, Language};
use auri_text::indent::{pitch, quarter_tones, runs, BASE_HZ};

#[path = "line_indent_lines.rs"]
mod lines;
#[path = "line_indent_places.rs"]
mod places;
pub(super) use lines::{indented, IndentState};

/// What tells one indentation: its tone, played first, then its words.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct IndentSpeech {
    pub tone: Option<Cue>,
    /// One for each run of one character ("4 space", "tab"), or "no
    /// indent": each is a chunk of speech of its own, as NVDA's are.
    pub words: Vec<String>,
}

/// NVDA's `getIndentationSpeech` of `indentation` (the white space a line
/// begins with, as it is written) by `mode`. A tone, `tone_ms` long, only
/// while `talking` (NVDA's speech mode "talk"); deeper than a tone tells,
/// the words are said even when only tones are asked for. `name` names a
/// character from the symbols; one without a name is not said, and still
/// raises the tone.
pub(crate) fn indentation_report(
    indentation: &str,
    mode: LineIndentation,
    tone_ms: u16,
    talking: bool,
    language: Language,
    name: impl Fn(char) -> Option<String>,
) -> IndentSpeech {
    let tones = mode.tones() && talking;
    let mut said = IndentSpeech::default();
    if indentation.is_empty() {
        said.tone = tones.then(|| Cue::beep(BASE_HZ, u32::from(tone_ms)));
        if mode.speech() {
            said.words.push(indent_text(language, &IndentMessage::NoIndent));
        }
        return said;
    }
    let mut speak = mode.speech();
    if tones {
        match pitch(quarter_tones(indentation)) {
            Some(hz) => said.tone = Some(Cue::beep(hz, u32::from(tone_ms))),
            None => speak = true,
        }
    }
    if speak {
        said.words = runs(indentation)
            .into_iter()
            .filter_map(|(c, count)| name(c).map(|name| indent_text(language, &IndentMessage::Run { count, name: &name })))
            .collect();
    }
    said
}

impl<P: Provider> Core<P> {
    /// How the settings tell the indentation of a line read now: its tone
    /// and its words, in Auri's language (NVDA says it in its own language,
    /// not in the line's).
    pub(crate) fn indentation_speech(&self, indentation: &str) -> IndentSpeech {
        let f = &self.cfg.formatting;
        let talking = self.speech_mode == speech_ring::SpeechMode::Talk;
        indentation_report(indentation, f.line_indentation, f.indent_tone_duration, talking, self.cfg.language, |c| self.indent_char_name(c))
    }

    /// The indentation in words whatever the setting, never a tone, and
    /// nothing for none: as NVDA's report of formatting (NVDA+F) says it.
    pub(crate) fn indentation_words(&self, indentation: &str) -> Vec<String> {
        if indentation.is_empty() {
            return Vec::new();
        }
        indentation_report(indentation, LineIndentation::Speech, 0, false, self.cfg.language, |c| self.indent_char_name(c)).words
    }

    /// The name of a character of indentation in Auri's language, from the
    /// symbols, the user's first (NVDA's `processSpeechSymbol` with its
    /// interface language); without them, the names NVDA's symbols give.
    fn indent_char_name(&self, c: char) -> Option<String> {
        match self.speech.pronouncer() {
            Some(p) => p.read().unwrap_or_else(std::sync::PoisonError::into_inner).character_name(c, Some(self.cfg.language.code())),
            None => whitespace_name(self.cfg.language, c).map(str::to_string),
        }
    }

    /// NVDA's `toggleReportLineIndentation`: the next way of reporting line indentation, said and kept.
    pub(super) fn cycle_line_indentation(&mut self, at: Instant) {
        let next = self.cfg.formatting.line_indentation.next();
        self.cfg.formatting.line_indentation = next;
        let said = indent_text(self.cfg.language, &IndentMessage::Reporting(next.key()));
        self.say_result(&said, Some(at));
        self.keep_setting("formatting.line_indentation", SettingValue::Text(next.key().to_string()));
    }

    /// NVDA's `toggleignoreBlankLinesForReportLineIndentation`: blank lines
    /// ignored or not, said and kept; also while indentation is not reported.
    pub(super) fn toggle_ignore_blank_lines(&mut self, at: Instant) {
        let on = !self.cfg.formatting.ignore_blank_lines;
        self.cfg.formatting.ignore_blank_lines = on;
        let said = indent_text(self.cfg.language, &IndentMessage::IgnoreBlankLines(on));
        self.say_result(&said, Some(at));
        self.keep_setting("formatting.ignore_blank_lines", SettingValue::Bool(on));
    }
}

#[cfg(test)]
#[path = "line_indent_tests.rs"]
mod tests;
