//! The speech backend selected at start-up: the speech in use (the speech
//! server, or a synthesizer in Auri itself), or the recording of silent runs.

use auri_eloquence::EloquenceBackend;
use auri_espeak::EspeakBackend;
use auri_speech::recording::RecordingBackend;
use auri_speech::ssip::{SsipBackend, SsipConfig};
use auri_speech::voices::VoiceInfo;
use auri_speech::{Backend, BackendEvent, Part, SpeechError, SpeechSettings, Synthesizer};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// A synthesizer that could not start is not tried again for this long:
/// starting the speech server can take seconds, in which nothing is said.
const RETRY_AFTER: Duration = Duration::from_secs(60);

/// What speaks now, as it is, not as the settings ask: shared with what
/// lists voices, and with the window a synthesizer is chosen in.
#[derive(Clone)]
pub struct Speaks(Arc<watch::Sender<Speaking>>);

/// What [`Speaks`] tells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Speaking {
    synthesizer: Synthesizer,
    /// The one that is set, where that could not start and this one speaks instead.
    instead_of: Option<Synthesizer>,
    /// The one the user chose and waits for: it is tried also when it has
    /// just failed, and that it cannot start is told where it was chosen.
    asked: Option<Synthesizer>,
}

impl Default for Speaks {
    fn default() -> Self {
        Speaks(Arc::new(watch::channel(Speaking::default()).0))
    }
}

impl Speaks {
    /// The synthesizer that speaks now.
    pub fn now(&self) -> Synthesizer {
        self.0.borrow().synthesizer
    }

    /// The synthesizer that speaks because `set`, which the settings name,
    /// could not start. `None`: `set` speaks, or is not tried yet.
    pub fn instead_of(&self, set: Synthesizer) -> Option<Synthesizer> {
        let now = *self.0.borrow();
        (now.instead_of == Some(set)).then_some(now.synthesizer)
    }

    /// Tells of every change of the synthesizer that speaks from now on.
    pub fn follow(&self) -> Followed {
        Followed { last: self.now(), told: self.0.subscribe() }
    }

    /// `synthesizer` speaks, while the settings name `set`.
    pub(crate) fn engaged(&self, synthesizer: Synthesizer, set: Synthesizer) {
        let instead_of = (synthesizer != set).then_some(set);
        self.0.send_modify(|s| (s.synthesizer, s.instead_of) = (synthesizer, instead_of));
    }

    /// The user chose `synthesizer`: it is tried as soon as the settings that name it are taken.
    pub fn ask(&self, synthesizer: Synthesizer) {
        self.0.send_modify(|s| s.asked = Some(synthesizer));
    }

    /// Whether the user waits for `synthesizer`.
    fn is_asked(&self, synthesizer: Synthesizer) -> bool {
        self.0.borrow().asked == Some(synthesizer)
    }

    /// The one asked for was tried: what speaks now is what came of it.
    fn answered(&self, synthesizer: Synthesizer) {
        self.0.send_if_modified(|s| s.asked.take_if(|asked| *asked == synthesizer).is_some());
    }

    /// Wait until the one asked for was tried, at most `within`; whether it speaks now.
    pub async fn answer(&self, synthesizer: Synthesizer, within: Duration) -> bool {
        let mut told = self.0.subscribe();
        let tried = tokio::time::timeout(within, told.wait_for(|s| s.asked.is_none())).await;
        // Not tried in time: not waited for any more, wherever it comes to.
        if tried.is_err() {
            self.answered(synthesizer);
        }
        tried.is_ok_and(|s| s.is_ok_and(|s| s.synthesizer == synthesizer))
    }

    /// Wait until `synthesizer` speaks, or another instead of it, at most `within`.
    pub async fn wait_for(&self, synthesizer: Synthesizer, within: Duration) {
        let mut told = self.0.subscribe();
        let tried = told.wait_for(|s| s.synthesizer == synthesizer || s.instead_of == Some(synthesizer));
        let _ = tokio::time::timeout(within, tried).await;
    }

    /// Stand in for the backend in tests: `what` came of what was asked for.
    #[cfg(test)]
    pub(crate) async fn stand_in(&self, starts: impl Fn(Synthesizer) -> bool) {
        let mut told = self.0.subscribe();
        loop {
            let Ok(asked) = told.wait_for(|s| s.asked.is_some()).await.map(|s| s.asked) else { return };
            if let Some(asked) = asked {
                if starts(asked) {
                    self.engaged(asked, asked);
                }
                self.answered(asked);
            }
        }
    }
}

/// See [`Speaks::follow`].
pub struct Followed {
    last: Synthesizer,
    told: watch::Receiver<Speaking>,
}

impl Followed {
    /// Wait until another synthesizer speaks. False when nothing speaks any more.
    pub async fn another(&mut self) -> bool {
        let last = self.last;
        let now = self.told.wait_for(|s| s.synthesizer != last).await.map(|s| s.synthesizer);
        self.last = now.as_ref().copied().unwrap_or(last);
        now.is_ok()
    }
}

/// Where a synthesizer the settings changed to and that could not start is told, to be said.
pub type SynthesizerFailed = tokio::sync::mpsc::UnboundedSender<Synthesizer>;

pub enum AnyBackend {
    /// Boxed: it is several times the size of the other.
    Live(Box<Live>),
    Recording(RecordingBackend),
}

/// What speaks: the speech server, or a synthesizer in Auri itself (eSpeak
/// NG, Eloquence), as the settings choose; changed to as they change,
/// between utterances. The one not chosen is let go. As in NVDA, what cannot
/// start leaves the one that speaks as it is, and eSpeak NG speaks where the
/// speech server cannot.
pub struct Live {
    /// How the speech server is reached, with the settings in force.
    config: SsipConfig,
    /// What the synthesizers in Auri itself speak in where no language is set, Auri's own, and the user's dictionaries for them.
    own: Own,
    engine: Engine,
    speaks: Speaks,
    /// The synthesizers that could not start, and when.
    failed: Vec<(Synthesizer, Instant)>,
    /// Where a change that could not be made is told.
    told: Option<SynthesizerFailed>,
}

enum Engine {
    Server(Box<SsipBackend>),
    Espeak(Box<EspeakBackend>),
    Eloquence(Box<EloquenceBackend>),
}

/// What the synthesizers in Auri itself are started with.
#[derive(Clone, Default)]
pub struct Own {
    /// Auri's language: what they speak in where none is set.
    pub language: String,
    /// Where the user's dictionaries for Eloquence are.
    pub dictionaries: Option<PathBuf>,
}

/// The same call to whichever engine speaks.
macro_rules! engine {
    ($live:expr, $b:ident => $call:expr) => {
        match &mut $live.engine {
            Engine::Server($b) => $call,
            Engine::Espeak($b) => $call,
            Engine::Eloquence($b) => $call,
        }
    };
}

impl Live {
    /// What the settings of `config` choose, or, where it cannot start, the
    /// speech server or eSpeak NG; why none of them can.
    pub async fn start(config: SsipConfig, own: Own, speaks: Speaks, told: SynthesizerFailed) -> Result<Live, String> {
        let wanted = config.settings.synthesizer;
        let others = [Synthesizer::SpeechServer, Synthesizer::Espeak].into_iter().filter(|other| *other != wanted);
        let mut why = None;
        for synthesizer in std::iter::once(wanted).chain(others) {
            match Engine::start(synthesizer, &config, &own).await {
                Ok(engine) => {
                    if synthesizer != wanted {
                        tracing::warn!("{} speaks instead", name(synthesizer));
                    }
                    let failed = (synthesizer != wanted).then(|| (wanted, Instant::now())).into_iter().collect();
                    let live = Live { config, own, engine, speaks, failed, told: Some(told) };
                    live.engaged();
                    return Ok(live);
                }
                Err(e) => {
                    tracing::warn!(error = %e, "{} cannot speak", name(synthesizer));
                    // What the speech server says is what helps: the others need nothing that is not theirs.
                    if synthesizer == Synthesizer::SpeechServer || why.is_none() {
                        why = Some(e);
                    }
                }
            }
        }
        Err(why.unwrap_or_default())
    }

    /// Tell what lists and keeps voices which synthesizer speaks now, and instead of which.
    fn engaged(&self) {
        self.speaks.engaged(self.synthesizer(), self.config.settings.synthesizer);
    }

    /// `synthesizer` could not start, or speaks nothing any more.
    fn failed(&mut self, synthesizer: Synthesizer) {
        self.forget_failure(synthesizer);
        self.failed.push((synthesizer, Instant::now()));
    }

    fn forget_failure(&mut self, synthesizer: Synthesizer) {
        self.failed.retain(|(which, _)| *which != synthesizer);
    }

    fn synthesizer(&self) -> Synthesizer {
        match self.engine {
            Engine::Server(_) => Synthesizer::SpeechServer,
            Engine::Espeak(_) => Synthesizer::Espeak,
            Engine::Eloquence(_) => Synthesizer::Eloquence,
        }
    }

    /// Change to the synthesizer `settings` choose, where it is another and
    /// can start. `asked`: the user waits for it, and is told where it was
    /// chosen that it cannot.
    async fn change_to(&mut self, settings: &SpeechSettings, asked: bool) {
        match Engine::start(settings.synthesizer, &self.config, &self.own).await {
            Ok(engine) => {
                engine!(self, b => b.close().await);
                self.engine = engine;
                self.forget_failure(settings.synthesizer);
                tracing::info!(synthesizer = ?settings.synthesizer, "speech changed synthesizer");
            }
            Err(e) => {
                tracing::warn!(error = %e, wanted = ?settings.synthesizer, "the synthesizer could not start: the one before speaks");
                self.failed(settings.synthesizer);
                // As NVDA does, the user hears it: the settings say one thing and another speaks.
                if let Some(told) = self.told.as_ref().filter(|_| !asked) {
                    let _ = told.send(settings.synthesizer);
                }
            }
        }
    }

    /// Where the synthesizer in Auri itself speaks nothing any more,
    /// whatever it is handed, another speaks: eSpeak NG or the speech server.
    /// The user hears which one it is not. Where no other can, it goes on.
    async fn speak_otherwise(&mut self) {
        let broken = self.synthesizer();
        for other in [Synthesizer::Espeak, Synthesizer::SpeechServer].into_iter().filter(|other| *other != broken) {
            match Engine::start(other, &self.config, &self.own).await {
                Ok(engine) => {
                    tracing::warn!("{} speaks nothing any more: {} speaks instead", name(broken), name(other));
                    engine!(self, b => b.close().await);
                    self.engine = engine;
                    self.failed(broken);
                    self.engaged();
                    if let Some(told) = &self.told {
                        let _ = told.send(broken);
                    }
                    return;
                }
                Err(e) => tracing::warn!(error = %e, "{} cannot speak instead", name(other)),
            }
        }
        match &self.engine {
            Engine::Espeak(b) => b.forgive(),
            Engine::Eloquence(b) => b.forgive(),
            Engine::Server(_) => {}
        }
    }

    /// Whether the synthesizer in Auri itself has come to speak nothing.
    fn broken(&self) -> bool {
        match &self.engine {
            Engine::Server(_) => false,
            Engine::Espeak(b) => b.broken(),
            Engine::Eloquence(b) => b.broken(),
        }
    }

    /// Whether `wanted` is to be started now: it is not the one that
    /// speaks, and it did not just fail to start.
    fn to_change(&self, wanted: Synthesizer) -> bool {
        let recently_failed = self.failed.iter().any(|(which, at)| *which == wanted && at.elapsed() < RETRY_AFTER);
        wanted != self.synthesizer() && !recently_failed
    }
}

/// The synthesizer by its name, for the log.
fn name(synthesizer: Synthesizer) -> &'static str {
    match synthesizer {
        Synthesizer::SpeechServer => "the speech server",
        Synthesizer::Espeak => "eSpeak NG",
        Synthesizer::Eloquence => "Eloquence",
    }
}

impl Engine {
    /// `synthesizer`, started, speaking as the settings of `config` say; why it cannot.
    async fn start(synthesizer: Synthesizer, config: &SsipConfig, own: &Own) -> Result<Engine, String> {
        let settings = &config.settings.for_synthesizer(synthesizer);
        let own = own.clone();
        // Listing their voices runs their programs: not on the runtime's threads.
        Ok(match synthesizer {
            Synthesizer::SpeechServer => {
                let config = SsipConfig { settings: settings.clone(), ..config.clone() };
                Engine::Server(Box::new(SsipBackend::connect(config).await.map_err(|e| e.to_string())?))
            }
            Synthesizer::Espeak => {
                let started = tokio::task::spawn_blocking(move || EspeakBackend::start(&own.language)).await;
                let mut b = started.map_err(|e| e.to_string())??;
                b.configure(settings).await.map_err(|e| e.to_string())?;
                Engine::Espeak(Box::new(b))
            }
            Synthesizer::Eloquence => {
                let started = tokio::task::spawn_blocking(move || EloquenceBackend::start(&own.language, own.dictionaries)).await;
                let mut b = started.map_err(|e| e.to_string())??;
                b.configure(settings).await.map_err(|e| e.to_string())?;
                Engine::Eloquence(Box::new(b))
            }
        })
    }
}

impl Backend for Live {
    async fn speak(&mut self, id: u64, text: &str) -> Result<(), SpeechError> {
        self.speak_in(id, text, None).await
    }
    async fn speak_in(&mut self, id: u64, text: &str, language: Option<&str>) -> Result<(), SpeechError> {
        self.speak_parts(id, &[Part::new(text, language)]).await.map(|_| ())
    }
    async fn speak_parts(&mut self, id: u64, parts: &[Part]) -> Result<usize, SpeechError> {
        if self.broken() {
            self.speak_otherwise().await;
        }
        engine!(self, b => b.speak_parts(id, parts).await)
    }
    async fn cancel(&mut self) -> Result<(), SpeechError> {
        engine!(self, b => b.cancel().await)
    }
    async fn next_event(&mut self) -> Option<BackendEvent> {
        engine!(self, b => b.next_event().await)
    }
    async fn configure(&mut self, settings: &SpeechSettings) -> Result<(), SpeechError> {
        self.config.settings = settings.clone();
        let asked = self.speaks.is_asked(settings.synthesizer);
        if asked {
            self.forget_failure(settings.synthesizer);
        }
        if self.to_change(settings.synthesizer) {
            self.change_to(settings, asked).await;
        }
        let spoken_by = settings.for_synthesizer(self.synthesizer());
        let configured = engine!(self, b => b.configure(&spoken_by).await);
        self.engaged();
        self.speaks.answered(settings.synthesizer);
        configured
    }
    async fn close(&mut self) {
        engine!(self, b => b.close().await)
    }
    async fn voices(&mut self, module: Option<&str>) -> Result<Vec<VoiceInfo>, SpeechError> {
        engine!(self, b => b.voices(module).await)
    }
}

impl Backend for AnyBackend {
    async fn speak(&mut self, id: u64, text: &str) -> Result<(), SpeechError> {
        match self {
            AnyBackend::Live(b) => b.speak(id, text).await,
            AnyBackend::Recording(b) => b.speak(id, text).await,
        }
    }
    async fn speak_in(&mut self, id: u64, text: &str, language: Option<&str>) -> Result<(), SpeechError> {
        match self {
            AnyBackend::Live(b) => b.speak_in(id, text, language).await,
            AnyBackend::Recording(b) => b.speak_in(id, text, language).await,
        }
    }
    // Speech Dispatcher is handed the parts as its backend joins them: one
    // message for neighbours in one voice, one for each part set apart.
    async fn speak_parts(&mut self, id: u64, parts: &[Part]) -> Result<usize, SpeechError> {
        match self {
            AnyBackend::Live(b) => b.speak_parts(id, parts).await,
            AnyBackend::Recording(b) => b.speak_parts(id, parts).await,
        }
    }
    async fn cancel(&mut self) -> Result<(), SpeechError> {
        match self {
            AnyBackend::Live(b) => b.cancel().await,
            AnyBackend::Recording(b) => b.cancel().await,
        }
    }
    async fn next_event(&mut self) -> Option<BackendEvent> {
        match self {
            AnyBackend::Live(b) => b.next_event().await,
            AnyBackend::Recording(b) => b.next_event().await,
        }
    }
    async fn configure(&mut self, settings: &SpeechSettings) -> Result<(), SpeechError> {
        match self {
            AnyBackend::Live(b) => b.configure(settings).await,
            AnyBackend::Recording(b) => b.configure(settings).await,
        }
    }
    async fn close(&mut self) {
        match self {
            AnyBackend::Live(b) => b.close().await,
            AnyBackend::Recording(b) => b.close().await,
        }
    }
    async fn voices(&mut self, module: Option<&str>) -> Result<Vec<VoiceInfo>, SpeechError> {
        match self {
            AnyBackend::Live(b) => b.voices(module).await,
            AnyBackend::Recording(b) => b.voices(module).await,
        }
    }
}

#[cfg(test)]
#[path = "backend_tests.rs"]
mod tests;
