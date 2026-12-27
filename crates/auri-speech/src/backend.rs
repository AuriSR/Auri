use std::future::Future;

#[derive(Debug, thiserror::Error)]
pub enum SpeechError {
    #[error("speech server unavailable: {0}")]
    Unavailable(String),
    #[error("speech server protocol error: {0}")]
    Protocol(String),
    #[error("speech server did not answer in time")]
    Timeout,
}

/// The inflection NVDA's eSpeak NG speaks with (its own default), 0 to 100.
pub const NVDA_INFLECTION: u8 = 75;

/// What speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Synthesizer {
    /// The speech server (Speech Dispatcher), with the synthesizer it is set to.
    #[default]
    SpeechServer,
    /// eSpeak NG in Auri itself, as NVDA has it: no speech server.
    Espeak,
    /// Eloquence, through OpenEVV's library where it is installed: no speech server.
    Eloquence,
}

impl Synthesizer {
    pub const ALL: [Synthesizer; 3] = [Synthesizer::SpeechServer, Synthesizer::Espeak, Synthesizer::Eloquence];

    /// Each, by the value of the setting that chooses it (`speech.synthesizer`).
    const KEYS: [(Synthesizer, &'static str); 3] =
        [(Synthesizer::SpeechServer, "speech_dispatcher"), (Synthesizer::Espeak, "espeak"), (Synthesizer::Eloquence, "eloquence")];

    /// The value of the setting that chooses it.
    pub fn key(self) -> &'static str {
        Self::KEYS.iter().find(|(s, _)| *s == self).map_or("", |(_, key)| key)
    }

    /// The one this value of the setting chooses; the speech server for any other.
    pub fn from_key(key: &str) -> Synthesizer {
        Self::KEYS.iter().find(|(_, k)| *k == key).map_or(Synthesizer::SpeechServer, |(s, _)| *s)
    }

    /// Whether it has a rate boost and an inflection (NVDA's): those in Auri itself.
    pub fn boosts_and_inflects(self) -> bool {
        !matches!(self, Synthesizer::SpeechServer)
    }
}

/// Which of the pauses at the end of a text and at its punctuation Eloquence makes short.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShortenPauses {
    Never,
    /// That at the end of a text, where it ends in no punctuation mark.
    #[default]
    AtEnd,
    Always,
}

/// What Eloquence alone has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EloquenceSettings {
    /// How large the head is that it sounds like, -100..=100; 0: as the voice has it.
    pub head_size: i8,
    /// How rough and how breathy it sounds, on the same scale.
    pub roughness: i8,
    pub breathiness: i8,
    /// Abbreviations are spoken as what they stand for.
    pub abbreviations: bool,
    /// Its own pauses between the phrases of a sentence.
    pub phrase_prediction: bool,
    pub shorten_pauses: ShortenPauses,
    /// A backquote in a text begins one of its own commands.
    pub voice_tags: bool,
    /// Samples a second.
    pub sample_rate: u32,
    /// Above 11025 samples a second, the sound has a top of its own.
    pub wideband: bool,
}

impl Default for EloquenceSettings {
    fn default() -> Self {
        EloquenceSettings {
            head_size: 0,
            roughness: 0,
            breathiness: 0,
            abbreviations: false,
            phrase_prediction: false,
            shorten_pauses: ShortenPauses::AtEnd,
            voice_tags: false,
            sample_rate: 11025,
            wideband: false,
        }
    }
}

/// How Auri wants to be spoken. `None` leaves a parameter as the speech
/// engine is set up.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeechSettings {
    pub synthesizer: Synthesizer,
    /// The speech server's synthesizer (output module) to speak with.
    pub output_module: Option<String>,
    pub language: Option<String>,
    /// One of the synthesizer's voices, by the name it lists it with.
    pub voice: Option<String>,
    /// The variant the voice is spoken in, where the synthesizer has variants.
    pub variant: Option<String>,
    /// -100..=100, the engine's scale.
    pub rate: Option<i8>,
    pub pitch: Option<i8>,
    pub volume: Option<i8>,
    /// A synthesizer in Auri itself speaks faster than its fastest: eSpeak NG up to three times (NVDA's rate boost).
    pub rate_boost: bool,
    /// How much a synthesizer in Auri itself raises and lowers its pitch, 0
    /// to 100 (NVDA's inflection); `None`: NVDA's 75.
    pub inflection: Option<u8>,
    /// What Eloquence alone has.
    pub eloquence: EloquenceSettings,
    /// How much punctuation is spoken: `none`, `some`, `most` or `all`.
    pub punctuation: Option<String>,
    /// What is in another language is spoken by a voice of it (NVDA's
    /// automatic language switching).
    pub auto_language: bool,
    /// Another dialect of the voice's own language counts as another
    /// language (NVDA's automatic dialect switching).
    pub auto_dialect: bool,
    /// How the other synthesizers are to speak where one of them stands in
    /// for this one: those that have voice settings of their own. One that
    /// is not among them speaks by these.
    pub stand_ins: Vec<SpeechSettings>,
}

impl SpeechSettings {
    /// How `synthesizer` is to speak, whichever is set.
    pub fn for_synthesizer(&self, synthesizer: Synthesizer) -> SpeechSettings {
        let own = self.stand_ins.iter().find(|own| own.synthesizer == synthesizer && synthesizer != self.synthesizer);
        own.unwrap_or(self).clone()
    }

    /// These settings, with `new` for what [`Self::for_synthesizer`] gives for `synthesizer`.
    pub fn with_synthesizer(&self, synthesizer: Synthesizer, new: SpeechSettings) -> SpeechSettings {
        let mut all = self.clone();
        match all.stand_ins.iter_mut().find(|own| own.synthesizer == synthesizer && synthesizer != self.synthesizer) {
            Some(own) => *own = new,
            None => all = new,
        }
        all
    }
}

/// What a backend reports about an utterance it was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendEvent {
    Began(u64),
    /// One of the index marks of the utterance was reached (see [`crate::Part::marks`]).
    Mark(u64, u32),
    Ended(u64),
    Cancelled(u64),
}

/// A speech engine connection. One utterance is in flight at a time; the
/// queue owns all ordering and interruption decisions.
pub trait Backend: Send + 'static {
    /// Hand one utterance to the engine. Returns once the engine accepted it.
    fn speak(&mut self, id: u64, text: &str) -> impl Future<Output = Result<(), SpeechError>> + Send;

    /// Hand one part of an utterance to the engine, spoken in `language` (a
    /// tag such as `en` or `en-US`) by a voice of the synthesizer set that
    /// speaks it, where the voice set is not for it; `None`: by the voice
    /// set. Returns once the engine accepted it. An engine that cannot
    /// change its voice speaks it as `speak` does.
    fn speak_in(&mut self, id: u64, text: &str, language: Option<&str>) -> impl Future<Output = Result<(), SpeechError>> + Send {
        let _ = language;
        self.speak(id, text)
    }

    /// Hand all the parts of an utterance to the engine at once, to be
    /// spoken one after the other, in order, each in its language (see
    /// `speak_in`); a part set apart from the one before is never spoken
    /// as one with it. Returns how many messages the engine took: each
    /// reports its own end under `id`. When a part after the first is not
    /// taken, the rest are dropped and the parts taken are still spoken.
    fn speak_parts(&mut self, id: u64, parts: &[crate::languages::Part]) -> impl Future<Output = Result<usize, SpeechError>> + Send {
        async move {
            let mut handed = 0;
            for part in parts {
                match self.speak_in(id, &part.text, part.language.as_deref()).await {
                    Ok(()) => handed += 1,
                    Err(e) if handed == 0 => return Err(e),
                    Err(e) => {
                        tracing::warn!(error = %e, "speech backend rejected a part of an utterance");
                        break;
                    }
                }
            }
            Ok(handed)
        }
    }

    /// Stop the utterance in flight, if any.
    fn cancel(&mut self) -> impl Future<Output = Result<(), SpeechError>> + Send;

    /// The next progress event. Pending forever when there is none; `None`
    /// only when the backend has shut down for good.
    fn next_event(&mut self) -> impl Future<Output = Option<BackendEvent>> + Send;

    /// Speak as `settings` say from the next utterance on. The queue calls
    /// it only when no utterance is in flight.
    fn configure(&mut self, settings: &SpeechSettings) -> impl Future<Output = Result<(), SpeechError>> + Send;

    /// Release the engine.
    fn close(&mut self) -> impl Future<Output = ()> + Send;

    /// The voices of the synthesizer `module` (`None`: of the one the engine
    /// uses by default), with every variant it lists them in. The queue
    /// asks for them, and never while it hands an utterance over (see
    /// `queue`). None where the engine lists no voices.
    fn voices(&mut self, _module: Option<&str>) -> impl Future<Output = Result<Vec<crate::voices::VoiceInfo>, SpeechError>> + Send {
        async { Ok(Vec::new()) }
    }
}
