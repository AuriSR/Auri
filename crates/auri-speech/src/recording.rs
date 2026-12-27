//! A backend that produces no audio and records what would have been spoken.

use crate::{Backend, BackendEvent, SpeechError, SpeechSettings};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

/// One recorded utterance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub id: u64,
    pub text: String,
    /// The language it was to be spoken in; `None`: the voice set.
    pub language: Option<String>,
    /// By how much its pitch was changed (a capital spelled); 0: not at all.
    pub pitch: i8,
}

/// Shared view of what a [`RecordingBackend`] received.
#[derive(Clone, Default)]
pub struct Recording {
    inner: Arc<Mutex<Vec<Recorded>>>,
    cancels: Arc<std::sync::atomic::AtomicU64>,
    settings: Arc<Mutex<Vec<SpeechSettings>>>,
}

/// Utterances kept. A silent run of the real program speaks without end and
/// nobody reads its recording: beyond this the oldest are dropped.
const MAX_RECORDED: usize = 100_000;
/// Sets of speech settings kept; beyond this the oldest is dropped.
const MAX_SETTINGS_RECORDED: usize = 1000;

impl Recording {
    pub fn utterances(&self) -> Vec<Recorded> {
        self.inner.lock().expect("recording lock").clone()
    }
    /// How often the backend was told to stop speaking.
    pub fn cancels(&self) -> u64 {
        self.cancels.load(std::sync::atomic::Ordering::Relaxed)
    }
    /// Every set of speech settings the backend was given, oldest first.
    pub fn settings(&self) -> Vec<SpeechSettings> {
        self.settings.lock().expect("recording lock").clone()
    }
    pub fn texts(&self) -> Vec<String> {
        self.utterances().into_iter().map(|r| r.text).collect()
    }
}

pub struct RecordingBackend {
    recording: Recording,
    /// Simulated speaking time per utterance.
    duration: Duration,
    tx: mpsc::UnboundedSender<BackendEvent>,
    rx: mpsc::UnboundedReceiver<BackendEvent>,
    /// The messages handed over and not yet ended, in order: each speaks
    /// after the one before, as a speech server speaks them.
    current: Vec<(u64, tokio::task::JoinHandle<()>)>,
    /// When the last of them ends.
    busy_until: tokio::time::Instant,
}

impl RecordingBackend {
    /// `duration` is how long each utterance "speaks" before it ends.
    pub fn new(duration: Duration) -> (Self, Recording) {
        let recording = Recording::default();
        let (tx, rx) = mpsc::unbounded_channel();
        (RecordingBackend { recording: recording.clone(), duration, tx, rx, current: Vec::new(), busy_until: tokio::time::Instant::now() }, recording)
    }
}

impl RecordingBackend {
    /// One message: kept, and spoken after those before it; its marks are reached as far into its time as they
    /// are into its text.
    fn speak_marked(&mut self, id: u64, text: &str, language: Option<&str>, pitch: i8, marks: Vec<crate::Mark>) -> Result<(), SpeechError> {
        {
            let mut kept = self.recording.inner.lock().expect("recording lock");
            if kept.len() >= MAX_RECORDED {
                kept.drain(..MAX_RECORDED / 10);
            }
            kept.push(Recorded { id, text: text.to_string(), language: language.map(str::to_string), pitch });
        }
        let now = tokio::time::Instant::now();
        let start = self.busy_until.max(now);
        let end = start + self.duration;
        self.busy_until = end;
        let length = text.len().max(1) as u32;
        let marks: Vec<(tokio::time::Instant, u32)> =
            marks.into_iter().map(|(at, mark)| (start + self.duration * (at.min(text.len()) as u32) / length, mark)).collect();
        if start <= now {
            let _ = self.tx.send(BackendEvent::Began(id));
        }
        let tx = self.tx.clone();
        let timer = tokio::spawn(async move {
            if start > now {
                tokio::time::sleep_until(start).await;
                let _ = tx.send(BackendEvent::Began(id));
            }
            for (at, mark) in marks {
                tokio::time::sleep_until(at).await;
                let _ = tx.send(BackendEvent::Mark(id, mark));
            }
            tokio::time::sleep_until(end).await;
            let _ = tx.send(BackendEvent::Ended(id));
        });
        self.current.retain(|(_, t)| !t.is_finished());
        self.current.push((id, timer));
        Ok(())
    }
}

impl Backend for RecordingBackend {
    async fn speak(&mut self, id: u64, text: &str) -> Result<(), SpeechError> {
        self.speak_in(id, text, None).await
    }

    async fn speak_in(&mut self, id: u64, text: &str, language: Option<&str>) -> Result<(), SpeechError> {
        self.speak_marked(id, text, language, 0, Vec::new())
    }

    /// Parts in one language and at one pitch are one message, as a speech server takes them.
    async fn speak_parts(&mut self, id: u64, parts: &[crate::Part]) -> Result<usize, SpeechError> {
        let voices = parts.iter().map(|p| (p.language.clone(), p.pitch)).collect();
        let messages = crate::languages::join(parts, voices);
        let handed = messages.len();
        for m in messages {
            self.speak_marked(id, &m.text, m.voice.0.as_deref(), m.voice.1, m.marks)?;
        }
        Ok(handed)
    }

    async fn cancel(&mut self) -> Result<(), SpeechError> {
        self.recording.cancels.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Everything handed over stops; the stop is told once.
        let mut stopped = None;
        for (id, timer) in self.current.drain(..) {
            if !timer.is_finished() {
                timer.abort();
                stopped = Some(id);
            }
        }
        if let Some(id) = stopped {
            let _ = self.tx.send(BackendEvent::Cancelled(id));
        }
        self.busy_until = tokio::time::Instant::now();
        Ok(())
    }

    async fn next_event(&mut self) -> Option<BackendEvent> {
        self.rx.recv().await
    }

    async fn configure(&mut self, settings: &SpeechSettings) -> Result<(), SpeechError> {
        let mut kept = self.recording.settings.lock().expect("recording lock");
        if kept.len() >= MAX_SETTINGS_RECORDED {
            kept.remove(0);
        }
        kept.push(settings.clone());
        Ok(())
    }

    async fn close(&mut self) {
        for (_, timer) in self.current.drain(..) {
            timer.abort();
        }
    }
}
