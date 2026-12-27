//! Speaking the parts of an utterance in their languages over Speech
//! Dispatcher. All the parts are handed over at once, one message each,
//! and the server speaks them in order with the voice each was handed
//! with, as Orca hands over the chunks of what it says. Neighbouring
//! parts that come to the same voice are one message: the voice does not
//! change, and neither does the flow of the sentence. A part set apart
//! from the one before (a break) is a message of its own all the same:
//! the synthesizer ends the clause there, and pauses a little.
//!
//! With a voice set, another language is spoken by a voice of the
//! synthesizer that speaks it (`SET SELF SYNTHESIS_VOICE`), and the voice
//! set comes back the same way. With only a language set, the language
//! changes (`SET SELF LANGUAGE`) and the synthesizer chooses its voice for
//! it, as it does for the language set. With neither, the voice set cannot
//! be told and nothing changes.

use super::*;
use crate::languages::{language_for, voice_for};

/// A synthesizer whose voices could not be listed is not asked again for this long.
const LIST_AGAIN: Duration = Duration::from_secs(60);

/// What a part is spoken in instead of the voice set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SpokenAs {
    /// A voice of the synthesizer, by name.
    Voice(String),
    /// A language, whose voice the synthesizer chooses.
    Language(String),
}

impl SsipBackend {
    /// Hand over the parts of utterance `id`, each in its language: the
    /// number of messages the server took.
    pub(super) async fn speak_all(&mut self, id: u64, parts: &[crate::Part]) -> Result<usize, SpeechError> {
        // A part with its pitch changed (a capital spelled) is a message of its own, in its voice.
        let mut voices: Vec<(Option<SpokenAs>, i8)> = Vec::with_capacity(parts.len());
        for part in parts {
            let voice = match part.language.as_deref().filter(|_| self.config.settings.auto_language) {
                Some(language) => self.spoken_as(language).await,
                None => None,
            };
            voices.push((voice, part.pitch));
        }
        let mut messages = crate::languages::join(parts, voices);
        // A synthesizer that reports no marks has its messages cut at each: each is reached as what follows it begins.
        if self.markless.contains(&self.config.settings.output_module) {
            messages = messages.into_iter().flat_map(crate::languages::cut_at_marks).collect();
        }
        let mut handed = 0;
        for m in &messages {
            match self.speak_one(id, &m.text, m.voice.0.as_ref(), m.voice.1, &m.marks).await {
                Ok(()) => handed += 1,
                Err(e) if handed == 0 => return Err(e),
                Err(e) => {
                    tracing::warn!(error = %e, "the speech server did not take a part of an utterance");
                    break;
                }
            }
        }
        Ok(handed)
    }

    /// One message, in the voice or language `to` (`None`: the voice set),
    /// its pitch changed by `pitch` of NVDA's scale of 0 to 100.
    async fn speak_one(&mut self, id: u64, text: &str, to: Option<&SpokenAs>, pitch: i8, marks: &[crate::Mark]) -> Result<(), SpeechError> {
        self.switch(to).await;
        match self.speak_pitched(id, text, pitch, marks).await {
            Ok(()) => Ok(()),
            // One reconnect: the server may have been restarted. The voice
            // for the language is set again on the new connection.
            Err(SpeechError::Unavailable(_)) | Err(SpeechError::Timeout) => {
                self.link = None;
                self.switch(to).await;
                self.speak_pitched(id, text, pitch, marks).await
            }
            Err(e) => Err(e),
        }
    }

    /// [`Self::speak_once`], the pitch of the voice changed by `pitch` for
    /// this message alone (NVDA's `PitchCommand` around a capital that is
    /// spelled). The server's scale is -100 to 100 and NVDA's 0 to 100: a
    /// step of NVDA's is two of the server's. A pitch that cannot be set
    /// leaves the message spoken as it is.
    async fn speak_pitched(&mut self, id: u64, text: &str, pitch: i8, marks: &[crate::Mark]) -> Result<(), SpeechError> {
        if pitch == 0 {
            return self.speak_once(id, text, marks).await;
        }
        self.ensure_link().await?;
        let own = i32::from(self.config.settings.pitch.unwrap_or(0));
        let changed = self.command(&format!("SET SELF PITCH {}", (own + 2 * i32::from(pitch)).clamp(-100, 100))).await.is_ok();
        let sent = self.speak_once(id, text, marks).await;
        if changed {
            // Back as it was, whatever became of the message.
            let back = self.command(&format!("SET SELF PITCH {}", own.clamp(-100, 100))).await;
            if let (Ok(()), Err(e)) = (&sent, back) {
                return Err(e);
            }
        }
        sent
    }

    /// From the next message on, speak in `to` (`None`: in the voice set).
    /// What cannot be changed leaves the voice that speaks as it is: the
    /// words are spoken all the same, and going back is tried again with
    /// the next message in the voice set.
    async fn switch(&mut self, to: Option<&SpokenAs>) {
        // A connection made anew speaks in the voice set.
        if self.ensure_link().await.is_err() || self.speaking_as.as_ref() == to {
            return;
        }
        let command = match to {
            Some(SpokenAs::Voice(name)) => format!("SET SELF SYNTHESIS_VOICE {}", sanitize_name(name)),
            Some(SpokenAs::Language(tag)) => format!("SET SELF LANGUAGE {}", sanitize_token(tag)),
            None => match (voice_name(&self.config.settings), self.config.settings.language.as_deref()) {
                (Some(voice), _) => format!("SET SELF SYNTHESIS_VOICE {voice}"),
                (None, Some(language)) => format!("SET SELF LANGUAGE {}", sanitize_token(language)),
                // Nothing was set that could have been changed.
                (None, None) => {
                    self.speaking_as = None;
                    return;
                }
            },
        };
        match self.command(&command).await {
            Ok(_) => self.speaking_as = to.cloned(),
            Err(e) => tracing::debug!(error = %e, "the voice for the language could not be set"),
        }
    }

    /// What `language` is spoken in, when the voice set is not for it (see
    /// [`voice_for`]): with a voice set, the voice of the synthesizer for
    /// it; with only a language set, the language of that voice. The voices
    /// are asked for once for each synthesizer, and not again for a while
    /// when they could not be listed.
    async fn spoken_as(&mut self, language: &str) -> Option<SpokenAs> {
        let by_name = voice_name(&self.config.settings).is_some();
        if !by_name && self.config.settings.language.is_none() {
            return None;
        }
        let module = self.config.settings.output_module.clone();
        if self.voices.as_ref().is_none_or(|(known, _)| *known != module) {
            if self.unlisted.as_ref().is_some_and(|(failed, at)| *failed == module && at.elapsed() < LIST_AGAIN) {
                return None;
            }
            match list_voices(&self.config, module.as_deref()).await {
                Ok(listed) => {
                    self.voices = Some((module, by_variant(listed)));
                    self.unlisted = None;
                }
                Err(e) => {
                    tracing::debug!(error = %e, "the voices for speaking in other languages could not be listed");
                    self.unlisted = Some((module, std::time::Instant::now()));
                    return None;
                }
            }
        }
        let (_, choice) = self.voices.as_ref()?;
        if by_name {
            voice_for(choice, &self.config.settings, language).map(SpokenAs::Voice)
        } else {
            language_for(choice, &self.config.settings, language).map(SpokenAs::Language)
        }
    }
}

#[cfg(test)]
#[path = "ssip_language_tests.rs"]
mod tests;

