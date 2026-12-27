//! Speech with Eloquence, through the library of OpenEVV (`libeci.so`, the
//! interface IBM published for it), where it is installed: it is not part of
//! Auri. As eSpeak NG in Auri itself, it needs no speech server, and its
//! sound is played through Auri's own audio output.
//!
//! A voice is one of its languages, and its variants are the eight voices
//! each language has (Reed, Shelley, …): a part in another language is
//! spoken by the same one. What the settings leave alone is as the voice has
//! it.

mod languages;
mod program;
mod scale;
mod text;

use auri_espeak::player::{Opener, Player, Synth};
use auri_speech::languages::voice_for;
use auri_speech::voices::{by_variant, varied_name, VoiceChoice, VoiceInfo};
use auri_speech::{Backend, BackendEvent, Part, SpeechError, SpeechSettings};
use languages::{Language, LANGUAGES, PRESETS};
pub use program::LIBRARY;
pub use scale::{Presets, Voice};
use std::path::PathBuf;

pub struct EloquenceBackend {
    player: Player<Voice>,
    settings: SpeechSettings,
    /// The language spoken in where none is set, nor a voice: Auri's own.
    language: String,
    presets: Presets,
    choice: VoiceChoice,
}

impl EloquenceBackend {
    /// Eloquence, speaking through the default audio output; `language` where
    /// none is set, and the user's dictionaries in `dictionaries`. Why it
    /// cannot speak: it is not installed, or its library cannot be used.
    pub fn start(language: &str, dictionaries: Option<PathBuf>) -> Result<EloquenceBackend, String> {
        let presets = program::listed()?;
        EloquenceBackend::with(Box::new(program::Library::find(dictionaries)?), auri_espeak::output(), presets, language)
    }

    /// Speech made by `synth` and played through what `opener` opens, with the voices of `presets`.
    pub fn with(synth: Box<dyn Synth<Voice>>, opener: Opener, presets: Presets, language: &str) -> Result<EloquenceBackend, String> {
        let player = Player::start("Eloquence", synth, opener)?;
        let choice = by_variant(listed(&presets));
        Ok(EloquenceBackend { player, settings: SpeechSettings::default(), language: language.to_string(), presets, choice })
    }

    /// The settings as Eloquence can speak them: a voice it does not have
    /// (one of another synthesizer) is not set. A language where neither a
    /// voice nor a language is set.
    fn effective(&self) -> SpeechSettings {
        let mut s = self.settings.clone();
        let named = |v: &Option<String>| v.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
        s.voice = named(&s.voice).filter(|v| self.choice.voices.iter().any(|known| known.name == *v));
        s.variant = named(&s.variant);
        if s.voice.is_none() {
            // What it speaks in then: a language it does not have is none it could change from.
            s.voice = Some(self.spoken_language(named(&s.language).as_deref().unwrap_or(&self.language)).name.to_string());
        }
        s
    }

    /// The language `tag` as Eloquence speaks it: its dialect, or another of
    /// the language, or else the first there is (US English, in every library so far).
    fn spoken_language(&self, tag: &str) -> &'static Language {
        let wanted = tag.split(['.', '@']).next().unwrap_or("").trim().replace('_', "-");
        let main = |tag: &str| tag.split('-').next().unwrap_or("").to_ascii_lowercase();
        let dialect = self.presets.languages().find(|l| l.tag.eq_ignore_ascii_case(&wanted));
        dialect
            .or_else(|| self.presets.languages().find(|l| main(l.tag) == main(&wanted)))
            .or_else(|| self.presets.languages().next())
            .unwrap_or(&LANGUAGES[0])
    }

    /// The language a part in `language` is spoken in (`None`: in that of the voice set).
    fn language_of(&self, settings: &SpeechSettings, language: Option<&str>) -> &'static Language {
        let other = language.filter(|_| settings.auto_language).and_then(|l| voice_for(&self.choice, settings, l));
        let name = other.as_deref().or(settings.voice.as_deref()).unwrap_or("");
        let base = name.split('+').next().unwrap_or("");
        self.presets.languages().find(|l| l.name == base).unwrap_or(&LANGUAGES[0])
    }
}

/// Eloquence's voices, each also in each of its variants; why there are
/// none. Its library is loaded: not on an asynchronous runtime's threads.
pub fn voices() -> Result<Vec<VoiceInfo>, String> {
    program::listed().map(|presets| listed(&presets))
}

/// Whether Eloquence is installed: its library is where libraries are looked for. It is not loaded.
pub fn installed() -> bool {
    program::installed()
}

fn listed(presets: &Presets) -> Vec<VoiceInfo> {
    let voice = |l: &Language, name: String, variant: &str| VoiceInfo { name, language: l.tag.into(), variant: variant.into() };
    let of = |l: &'static Language| {
        let varied = PRESETS.map(|preset| voice(l, varied_name(l.name, preset), preset));
        std::iter::once(voice(l, l.name.into(), "none")).chain(varied)
    };
    presets.languages().flat_map(of).collect()
}

impl EloquenceBackend {
    /// Whether it has come to speak nothing at all: another has to.
    pub fn broken(&self) -> bool {
        self.player.broken()
    }

    /// No other can speak: it is tried on.
    pub fn forgive(&self) {
        self.player.forgive();
    }
}

impl Backend for EloquenceBackend {
    async fn speak(&mut self, id: u64, text: &str) -> Result<(), SpeechError> {
        self.speak_in(id, text, None).await
    }

    async fn speak_in(&mut self, id: u64, text: &str, language: Option<&str>) -> Result<(), SpeechError> {
        self.speak_parts(id, &[Part::new(text, language)]).await.map(|_| ())
    }

    /// Neighbouring parts that come to the same voice are one message; a part set apart is a message of its own.
    async fn speak_parts(&mut self, id: u64, parts: &[Part]) -> Result<usize, SpeechError> {
        let settings = self.effective();
        let preset = languages::preset(settings.variant.as_deref());
        // A part with its pitch changed (a capital spelled) is a message of its own, in its voice.
        let voices = parts.iter().map(|part| (self.language_of(&settings, part.language.as_deref()).id, part.pitch)).collect();
        let joined = auri_speech::languages::join(parts, voices);
        let handed = joined.len();
        for m in joined {
            let (language, change) = m.voice;
            let language = languages::by_id(language).unwrap_or(&LANGUAGES[0]);
            let mut voice = scale::voice(&self.presets, language, preset, &settings, change);
            if m.apart_after {
                // Before a part set apart, the pause Eloquence makes where a text ends.
                voice.own.shorten_pauses = auri_speech::ShortenPauses::Never;
            }
            self.player.hand(id, m.text, m.marks, voice)?;
        }
        Ok(handed)
    }

    async fn cancel(&mut self) -> Result<(), SpeechError> {
        self.player.cancel();
        Ok(())
    }

    async fn next_event(&mut self) -> Option<BackendEvent> {
        self.player.next_event().await
    }

    async fn configure(&mut self, settings: &SpeechSettings) -> Result<(), SpeechError> {
        self.settings = settings.clone();
        Ok(())
    }

    async fn close(&mut self) {
        self.player.close();
    }

    async fn voices(&mut self, _module: Option<&str>) -> Result<Vec<VoiceInfo>, SpeechError> {
        Ok(listed(&self.presets))
    }
}

#[cfg(test)]
mod tests;
