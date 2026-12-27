//! The thread that plays what a synthesizer in Auri itself makes (eSpeak NG,
//! Eloquence): one message after another, each played while it is made,
//! through one audio output kept open between them. A message is stopped
//! within one chunk of being cancelled: what the output holds of it is let
//! go at once (NVDA's eSpeak driver stops its player the same way).

use crate::helper::Health;
use crate::resample::Resampler;
use auri_sound::Device;
use auri_speech::{BackendEvent, Mark, SpeechError};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

/// What is written at a time, in milliseconds: speech cancelled stops after this, and what the output holds.
const CHUNK_MS: u32 = 10;
/// Silence written after the last message, in chunks.
const TAIL_CHUNKS: usize = 5;
/// How long after a message the output keeps running, for the next one.
const REST_AFTER: Duration = Duration::from_millis(250);
/// How often an output is looked for while there is none.
const RETRY: Duration = Duration::from_secs(3);

/// What makes the samples of speech: a synthesizer, or a stand-in in tests.
/// `V` is how it is told to speak a message.
pub trait Synth<V = crate::Voice>: Send + 'static {
    /// `text` spoken in `voice`, with its `marks` (byte offsets in it). It
    /// is not waited for what is made of it once it was `stopped`.
    fn speak(&self, text: &str, marks: &[Mark], voice: &V, stopped: &Stopped) -> Spoken;

    /// How its messages have been going, where it can fail to speak.
    fn health(&self) -> Option<Arc<Health>> {
        None
    }

    /// Whether it tells where marks within a message are. One that does not
    /// is handed messages cut at their marks, each with its marks first.
    fn marks_within(&self) -> bool {
        true
    }
}

/// Tells whether a message is still to be spoken: speech may be cancelled while it is made.
#[derive(Clone)]
pub struct Stopped {
    generation: Arc<AtomicU64>,
    /// The generation the message belongs to.
    of: u64,
}

impl Stopped {
    pub fn now(&self) -> bool {
        self.generation.load(Ordering::Acquire) != self.of
    }

    /// Of a message nothing cancels.
    pub fn never() -> Stopped {
        Stopped { generation: Arc::default(), of: 0 }
    }

    /// Of one that is stopped by what is returned with it.
    #[cfg(test)]
    pub(crate) fn by_hand() -> (Stopped, impl FnOnce() + Send) {
        let generation: Arc<AtomicU64> = Arc::default();
        (Stopped { generation: generation.clone(), of: 0 }, move || generation.store(1, Ordering::Release))
    }

    /// Of one that is over.
    pub(crate) fn already() -> Stopped {
        Stopped { generation: Arc::default(), of: 1 }
    }
}

/// What a message is made of, in order: its samples (one channel), and its
/// marks where they are among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Sample(i16),
    Mark(u32),
}

/// The sound of a message, made while it is taken: once it is let go, the
/// rest is not made.
pub struct Spoken {
    /// Samples a second.
    pub rate: u32,
    pub samples: Box<dyn Iterator<Item = Made> + Send>,
}

/// A message to speak, with the generation of speech it belongs to: it is
/// not spoken once speech has been cancelled after it was handed over.
struct Message<V> {
    id: u64,
    text: String,
    /// Its index marks: byte offsets in its text.
    marks: Vec<Mark>,
    voice: V,
    generation: u64,
}

/// Opens the audio output; the reason when there is none.
pub type Opener = Box<dyn FnMut() -> Result<Box<dyn Device>, String> + Send>;

enum Played {
    Ended,
    Stopped,
    /// The output went away while it played.
    Lost,
}

/// What a synthesizer's backend hands its messages to, and is told by what
/// became of them.
pub struct Player<V> {
    /// The synthesizer, by its name.
    who: &'static str,
    /// To the thread that speaks; `None` once closed.
    messages: Option<Sender<Message<V>>>,
    /// Counted up as speech is cancelled: what was handed over before is not spoken.
    generation: Arc<AtomicU64>,
    events: UnboundedReceiver<BackendEvent>,
    health: Option<Arc<Health>>,
}

impl<V: Send + 'static> Player<V> {
    /// `synth`, whose name is `who`, played through what `opener` opens; why there is no thread for it.
    pub fn start(who: &'static str, synth: Box<dyn Synth<V>>, opener: Opener) -> Result<Player<V>, String> {
        let (messages, received) = std::sync::mpsc::channel();
        let (told, events) = tokio::sync::mpsc::unbounded_channel();
        let generation = Arc::new(AtomicU64::new(0));
        let theirs = generation.clone();
        let health = synth.health();
        std::thread::Builder::new()
            .name("auri-speaks".into())
            .spawn(move || run(who, synth, opener, received, theirs, told))
            .map_err(|e| format!("no thread for {who}: {e}"))?;
        Ok(Player { who, messages: Some(messages), generation, events, health })
    }

    /// Hand over a message of the utterance `id`.
    pub fn hand(&self, id: u64, text: String, marks: Vec<Mark>, voice: V) -> Result<(), SpeechError> {
        let Some(messages) = &self.messages else { return Err(SpeechError::Unavailable(format!("{} was closed", self.who))) };
        let message = Message { id, text, marks, voice, generation: self.generation.load(Ordering::Acquire) };
        messages.send(message).map_err(|_| SpeechError::Unavailable(format!("{} has stopped", self.who)))
    }

    /// Whether it has come to speak nothing at all: another has to.
    pub fn broken(&self) -> bool {
        self.health.as_ref().is_some_and(|h| h.broken())
    }

    /// No other can speak: it is tried on.
    pub fn forgive(&self) {
        if let Some(health) = &self.health {
            health.forgive();
        }
    }

    /// What was handed over is not spoken, and what is being spoken stops.
    pub fn cancel(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    pub async fn next_event(&mut self) -> Option<BackendEvent> {
        self.events.recv().await
    }

    pub fn close(&mut self) {
        self.cancel();
        self.messages = None;
    }
}

/// Play the messages until their sender is gone.
fn run<V: 'static>(
    who: &'static str,
    synth: Box<dyn Synth<V>>,
    mut opener: Opener,
    messages: Receiver<Message<V>>,
    generation: Arc<AtomicU64>,
    events: UnboundedSender<BackendEvent>,
) {
    let mut output: Option<Box<dyn Device>> = None;
    let mut failed: Option<Instant> = None;
    let mut running = false;
    let mut next: Option<Message<V>> = None;
    loop {
        let message = if let Some(m) = next.take() {
            m
        } else if running {
            match messages.recv_timeout(REST_AFTER) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(o) = output.as_mut() {
                        o.rest();
                    }
                    running = false;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match messages.recv() {
                Ok(m) => m,
                Err(_) => break,
            }
        };
        // Cancelled before it began: the queue has let go of it, and nothing is told.
        if message.generation != generation.load(Ordering::Acquire) {
            continue;
        }
        if output.as_mut().is_some_and(|o| !o.present()) {
            output = None;
        }
        if output.is_none() && failed.is_none_or(|at| at.elapsed() >= RETRY) {
            match opener() {
                Ok(o) => {
                    tracing::info!(output = %o.describe(), "{who} speaks through this output");
                    output = Some(o);
                    failed = None;
                }
                Err(e) => {
                    if failed.is_none() {
                        tracing::warn!(error = %e, "no audio output for {who}: speech is not heard");
                    }
                    failed = Some(Instant::now());
                }
            }
        }
        let Some(out) = output.as_mut() else {
            // Nothing can be heard: it counts as spoken, so that what follows is not held up; its marks are reached.
            let _ = events.send(BackendEvent::Began(message.id));
            for (_, mark) in &message.marks {
                let _ = events.send(BackendEvent::Mark(message.id, *mark));
            }
            let _ = events.send(BackendEvent::Ended(message.id));
            continue;
        };
        running = true;
        let told = match play(&*synth, out.as_mut(), &message, &generation, &events) {
            Played::Ended => BackendEvent::Ended(message.id),
            Played::Stopped => {
                out.rest();
                BackendEvent::Cancelled(message.id)
            }
            Played::Lost => {
                tracing::warn!("the audio output went away while {who} spoke");
                output = None;
                BackendEvent::Ended(message.id)
            }
        };
        let _ = events.send(told);
        // With nothing more to say, a little silence: the output runs dry only
        // after the end was heard. What comes meanwhile is not kept waiting.
        if let (Some(out), BackendEvent::Ended(_)) = (output.as_mut(), told) {
            let silence = vec![0.0; (out.rate() * CHUNK_MS / 1000) as usize];
            for _ in 0..TAIL_CHUNKS {
                if let Ok(m) = messages.try_recv() {
                    next = Some(m);
                    break;
                }
                if out.write(&silence).is_err() {
                    break;
                }
            }
        }
    }
    if let Some(o) = output.as_mut() {
        o.rest();
    }
}

/// A message played as it is made. A mark is told once the sound before it
/// has been given to the output (NVDA's eSpeak NG tells it once it has been
/// played: the output's own delay sooner).
fn play<V: 'static>(synth: &dyn Synth<V>, out: &mut dyn Device, message: &Message<V>, generation: &Arc<AtomicU64>, events: &UnboundedSender<BackendEvent>) -> Played {
    let stopped = Stopped { generation: generation.clone(), of: message.generation };
    let Spoken { rate, mut samples } = synth.speak(&message.text, &message.marks, &message.voice, &stopped);
    let mut resampler = Resampler::new(rate, out.rate());
    let per_chunk = (rate * CHUNK_MS / 1000).max(1) as usize;
    let (mut made, mut written) = (Vec::with_capacity(per_chunk), Vec::new());
    let mut began = false;
    loop {
        made.clear();
        let (mut mark, mut ended) = (None, true);
        for item in samples.by_ref() {
            match item {
                Made::Sample(s) => {
                    made.push(f32::from(s) / 32768.0);
                    if made.len() >= per_chunk {
                        ended = false;
                        break;
                    }
                }
                Made::Mark(m) => {
                    (mark, ended) = (Some(m), false);
                    break;
                }
            }
        }
        if stopped.now() {
            return Played::Stopped;
        }
        // Its beginning is told also when it comes to no sound at all.
        if !began {
            began = true;
            let _ = events.send(BackendEvent::Began(message.id));
        }
        written.clear();
        resampler.push(&made, &mut written);
        if ended {
            resampler.finish(&mut written);
        }
        if !written.is_empty() && out.write(&written).is_err() {
            return Played::Lost;
        }
        if let Some(m) = mark {
            let _ = events.send(BackendEvent::Mark(message.id, m));
        }
        if ended {
            return Played::Ended;
        }
    }
}

/// An output that keeps what is played in a file instead (16-bit samples, one
/// channel, at the synthesizer's rate), for tests that must not be heard.
pub struct Capture {
    file: std::fs::File,
    rate: u32,
}

impl Capture {
    pub fn create(path: &std::path::Path, rate: u32) -> Result<Box<dyn Device>, String> {
        let file = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Box::new(Capture { file, rate }))
    }
}

impl Device for Capture {
    fn rate(&self) -> u32 {
        self.rate
    }
    fn write(&mut self, samples: &[f32]) -> Result<(), String> {
        use std::io::Write;
        let bytes: Vec<u8> = samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
        self.file.write_all(&bytes).map_err(|e| e.to_string())
    }
    fn rest(&mut self) {}
    fn present(&mut self) -> bool {
        true
    }
    fn describe(&self) -> String {
        format!("a file, {} Hz", self.rate)
    }
}
