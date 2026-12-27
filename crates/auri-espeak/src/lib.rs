//! Speech that Auri makes itself, with eSpeak NG, as NVDA speaks with the
//! eSpeak NG it carries: no speech server between them, and its sound played
//! through Auri's own audio output (the desktop's audio server, PipeWire or
//! PulseAudio, where one runs). The sound of each message is made in a
//! process of its own: Auri's helper `auri-espeak-voice`, which calls eSpeak
//! NG's library, or the program `espeak-ng` where the helper is missing.
//!
//! The settings are Auri's speech settings, on Speech Dispatcher's scales,
//! and come to what Speech Dispatcher's eSpeak NG module makes of them: a
//! voice set in either speaks the same in both. The parts of an utterance
//! in other languages are spoken by eSpeak NG's voice of each, as the speech
//! server's backend does.

mod espeak;
pub mod helper;
pub mod player;
mod resample;

use auri_speech::languages::voice_for;
use auri_speech::voices::{by_variant, varied_name, VoiceChoice, VoiceInfo};
use auri_speech::{Backend, BackendEvent, Part, SpeechError, SpeechSettings};
pub use player::Made;
use player::{Opener, Player, Synth};

/// Where the sound is kept instead of played, when this names a file: for tests, which are never heard.
pub const OUTPUT_FILE: &str = "AURI_ESPEAK_OUTPUT";
/// The rate a sound kept in a file is at.
const FILE_RATE: u32 = 22050;

/// eSpeak NG's own rate, pitch and volume, which the middle of Auri's scales come to.
const NORMAL_RATE: i32 = 175;
const SLOWEST: i32 = 80;
/// As NVDA has it: faster, eSpeak NG speeds its sound up another way.
const FASTEST: i32 = 449;
/// NVDA's rate boost: the rate three times as fast, which eSpeak NG reaches by speeding its sound up.
const RATE_BOOST: i32 = 3;
/// eSpeak NG's pitch range at its widest (NVDA's inflection of 100).
const WIDEST_RANGE: i32 = 99;

/// How a message is spoken: the voice eSpeak NG sets by name (with its variant
/// after a `+`) and its parameters, as eSpeak NG counts them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    pub name: String,
    /// Words a minute, 80 to 449; three times as many with NVDA's rate boost.
    pub rate: i32,
    /// 0 to 99.
    pub pitch: i32,
    /// How far the pitch rises and falls, 0 to 99 (NVDA's inflection).
    pub range: i32,
    /// 0 to 200; 100 as eSpeak NG speaks.
    pub volume: i32,
    /// 0: no punctuation is said; 1: all of it.
    pub punctuation: i32,
    /// A pause after the last sentence: the message is set apart from the one after it.
    pub pause_at_end: bool,
}

pub struct EspeakBackend {
    player: Player<Voice>,
    settings: SpeechSettings,
    /// The language spoken in where none is set, nor a voice: Auri's own.
    language: String,
    listed: Vec<VoiceInfo>,
    choice: VoiceChoice,
    /// The variants: each by its file, which sets it, and by its name.
    variants: Vec<(String, String)>,
    /// The synthesizer tells where the marks within a message are; else messages are cut at their marks.
    marks_within: bool,
}

impl EspeakBackend {
    /// eSpeak NG, speaking through the default audio output (or into the
    /// file [`OUTPUT_FILE`] names); `language` where none is set. Why it
    /// cannot speak: the library cannot start, or there is no thread for it.
    pub fn start(language: &str) -> Result<EspeakBackend, String> {
        let (voices, variants) = espeak::listed()?;
        EspeakBackend::with(espeak::synth(), output(), voices, variants, language)
    }

    /// Speech made by `synth` and played through what `opener` opens; the
    /// voices (name, language) and variants (file, name) it has.
    pub fn with(
        synth: Box<dyn Synth>,
        opener: Opener,
        voices: Vec<(String, String)>,
        variants: Vec<(String, String)>,
        language: &str,
    ) -> Result<EspeakBackend, String> {
        let marks_within = synth.marks_within();
        let player = Player::start("eSpeak NG", synth, opener)?;
        let listed = with_variants(&voices, &variants);
        let choice = by_variant(listed.clone());
        Ok(EspeakBackend {
            player,
            settings: SpeechSettings::default(),
            language: tag(language),
            listed,
            choice,
            variants,
            marks_within,
        })
    }

    /// The settings as eSpeak NG can speak them: a voice it does not have
    /// (one of another synthesizer of the speech server) is not set, and
    /// neither is a variant it does not have; a variant set by its name is
    /// set by its file. A language where neither a voice nor a language is set.
    fn effective(&self) -> SpeechSettings {
        let mut s = self.settings.clone();
        let named = |v: &Option<String>| v.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
        s.voice = named(&s.voice).filter(|v| self.choice.voices.iter().any(|known| known.name == *v));
        s.variant = named(&s.variant).and_then(|v| {
            let file = |f: &&(String, String)| f.0 == v || f.0.eq_ignore_ascii_case(&v) || f.1.eq_ignore_ascii_case(&v);
            self.variants.iter().find(|f| f.0 == v).or_else(|| self.variants.iter().find(file)).map(|f| f.0.clone())
        });
        if s.voice.is_none() && named(&s.language).is_none() {
            s.language = Some(self.language.clone());
        }
        s
    }

    /// The name eSpeak NG sets its voice by for a part in `language`
    /// (`None`: in the voice set).
    fn voice_name(&self, settings: &SpeechSettings, language: Option<&str>) -> String {
        if let Some(name) = language.filter(|_| settings.auto_language).and_then(|l| voice_for(&self.choice, settings, l)) {
            return name;
        }
        let base = match settings.voice.as_deref() {
            Some(voice) => voice.to_string(),
            None => self.spoken_language(settings.language.as_deref().unwrap_or(&self.language)),
        };
        match settings.variant.as_deref() {
            Some(variant) => varied_name(&base, variant),
            None => base,
        }
    }

    /// A language eSpeak NG has a voice for: `language` itself, or its
    /// language without its region, or English.
    fn spoken_language(&self, language: &str) -> String {
        let wanted = tag(language);
        let has = |t: &str| self.choice.voices.iter().any(|v| tag(&v.language) == t);
        if has(&wanted) {
            return wanted;
        }
        match wanted.split_once('-') {
            Some((main, _)) if has(main) => main.to_string(),
            _ => "en".into(),
        }
    }
}

/// The default audio output, or the file [`OUTPUT_FILE`] names.
pub fn output() -> Opener {
    match std::env::var_os(OUTPUT_FILE) {
        Some(path) => Box::new(move || player::Capture::create(std::path::Path::new(&path), FILE_RATE)),
        None => Box::new(auri_sound::open_output),
    }
}

/// eSpeak NG's voices, each also in each of its variants, as the speech
/// server lists them; why there are none. It may wait while eSpeak NG makes
/// speech: not on an asynchronous runtime's threads.
pub fn voices() -> Result<Vec<VoiceInfo>, String> {
    espeak::listed().map(|(voices, variants)| with_variants(&voices, &variants))
}

/// Whether eSpeak NG is installed: its program is somewhere programs are
/// looked for. It is not run.
pub fn installed() -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|dir| helper::runnable(&dir.join(espeak::PROGRAM))))
}

/// Each voice, then the voice in each variant, as the speech server lists them ("Turkish+max").
fn with_variants(voices: &[(String, String)], variants: &[(String, String)]) -> Vec<VoiceInfo> {
    let mut listed = Vec::with_capacity(voices.len() * (variants.len() + 1));
    for (name, language) in voices {
        listed.push(VoiceInfo { name: name.clone(), language: language.clone(), variant: "none".into() });
        for (file, _) in variants {
            listed.push(VoiceInfo { name: varied_name(name, file), language: language.clone(), variant: file.clone() });
        }
    }
    listed
}

/// A language tag as eSpeak NG names its voices: lower case, `-` between its parts.
fn tag(language: &str) -> String {
    let language = language.split(['.', '@']).next().unwrap_or("");
    language.trim().to_ascii_lowercase().replace('_', "-")
}

/// Auri's settings (Speech Dispatcher's scales, -100 to 100) as eSpeak NG
/// counts them, as Speech Dispatcher's eSpeak NG module makes them.
pub fn voice(name: String, s: &SpeechSettings) -> Voice {
    let rate = match i32::from(s.rate.unwrap_or(0)) {
        r if r < 0 => NORMAL_RATE + (NORMAL_RATE - SLOWEST) * r / 100,
        r => NORMAL_RATE + (FASTEST - NORMAL_RATE) * r / 100,
    };
    let rate = if s.rate_boost { rate * RATE_BOOST } else { rate };
    // NVDA's inflection, 0 to 100, on eSpeak NG's pitch range of 0 to 99.
    let inflection = i32::from(s.inflection.unwrap_or(auri_speech::NVDA_INFLECTION).min(100));
    let range = (inflection * WIDEST_RANGE + 50) / 100;
    let pitch = (i32::from(s.pitch.unwrap_or(0)) + 100) / 2;
    let volume = s.volume.map_or(100, |v| (i32::from(v) + 100) / 2);
    let punctuation = i32::from(s.punctuation.as_deref() == Some("all"));
    Voice { name, rate, pitch: pitch.clamp(0, 99), range, volume: volume.clamp(0, 200), punctuation, pause_at_end: false }
}

impl EspeakBackend {
    /// What it was told to speak by.
    pub fn settings(&self) -> &SpeechSettings {
        &self.settings
    }

    /// Whether it has come to speak nothing at all: another has to.
    pub fn broken(&self) -> bool {
        self.player.broken()
    }

    /// No other can speak: it is tried on.
    pub fn forgive(&self) {
        self.player.forgive();
    }
}

impl Backend for EspeakBackend {
    async fn speak(&mut self, id: u64, text: &str) -> Result<(), SpeechError> {
        self.speak_in(id, text, None).await
    }

    async fn speak_in(&mut self, id: u64, text: &str, language: Option<&str>) -> Result<(), SpeechError> {
        self.speak_parts(id, &[Part::new(text, language)]).await.map(|_| ())
    }

    /// Neighbouring parts that come to the same voice are one message, as
    /// the speech server's backend hands them over; a part set apart is a
    /// message of its own.
    async fn speak_parts(&mut self, id: u64, parts: &[Part]) -> Result<usize, SpeechError> {
        let settings = self.effective();
        // A part with its pitch changed (a capital spelled) is a message of its own, in its voice.
        let voices = parts.iter().map(|part| (self.voice_name(&settings, part.language.as_deref()), part.pitch)).collect();
        let mut joined = auri_speech::languages::join(parts, voices);
        if !self.marks_within {
            joined = joined.into_iter().flat_map(auri_speech::languages::cut_at_marks).collect();
        }
        let handed = joined.len();
        for m in joined {
            // Where another voice takes over the words run on; before a part set apart, a pause.
            // NVDA's pitch change is in steps of its pitch of 0 to 100, which is eSpeak NG's of 0 to 99.
            let (name, change) = m.voice;
            let own = voice(name, &settings);
            let voice = Voice { pause_at_end: m.apart_after, pitch: (own.pitch + i32::from(change)).clamp(0, 99), ..own };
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
        Ok(self.listed.clone())
    }
}

#[cfg(test)]
mod tests;
