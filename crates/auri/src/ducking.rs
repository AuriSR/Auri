//! NVDA's audio ducking on the desktop's sound server: the sound of other
//! programs is made lower so that Auri is heard over it, never, while Auri
//! speaks, or as long as it runs (NVDA's `AudioDuckingMode`).
//!
//! NVDA has Windows do it, which lowers other sounds by 80 percent while
//! NVDA's audio is active. Here each stream of another program is set to a
//! fifth of its loudness (-14 dB) and given back its own volume after; a
//! stream that comes while they are lower is made lower too. As NVDA does,
//! they stay lower a second after speech ends, so that they do not go up
//! and down between one thing said and the next. Speech is what is
//! followed: a sound of Auri's alone does not lower them.
//!
//! What a stream was is written down while it is lower: a run of Auri that
//! ended before it could give the volumes back has the next one do it. A
//! volume the user changed meanwhile is left as it is. Streams that speak
//! (Speech Dispatcher, screen readers), and the short sounds of events, are
//! never made lower.
//!
//! The server keeps the last volume a program's stream had for its next
//! stream (PulseAudio's stream-restore, WirePlumber's restore-stream), so a
//! volume made lower must not be the one it keeps: a stream that comes while
//! another of its program is lower, starting where that one was put, is given
//! back what that one had; one that ends while lower leaves its volume before
//! written down, and the next stream of its program that starts lower is
//! given it, in this run or the next.

use auri_control::AudioDucking;
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};

/// How loud a stream of another program is while it is lower: Windows'
/// default, 80 percent lower.
const DUCKED_AMPLITUDE: f64 = 0.2;
/// How long the streams stay lower after speech ends (NVDA's `_unensureDucked`).
const HOLD: Duration = Duration::from_secs(1);
/// How far the server may round a volume it was given, in its units
/// (65536 is full); a step of the desktop's volume keys is 3277.
const ROUNDING: u32 = 128;
/// How long Auri waits, as it ends, for the volumes to be given back.
const GIVE_BACK_WITHIN: Duration = Duration::from_secs(3);
/// Programs whose stream ended while lower, remembered at most.
const MOST_GONE: usize = 64;
/// How long after the sound server stopped telling of new streams it is asked again.
const SUBSCRIBE_AGAIN: Duration = Duration::from_secs(2);

/// A stream of sound of the sound server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stream {
    pub index: u32,
    /// Its volume, channel by channel, in the server's units.
    pub volume: Vec<u32>,
    /// Never made lower: it speaks (Auri's own, Speech Dispatcher's, a screen
    /// reader's), or it is the short sound of an event.
    pub spared: bool,
    /// What the server keeps its volume by for the next stream: its role, or its
    /// program (`name=value`); empty when it has none.
    pub key: String,
}

/// The sound server.
pub trait Mixer: Send + Sync + 'static {
    /// Whether one answers.
    fn available(&self) -> BoxFuture<'static, bool>;
    /// The streams it plays.
    fn streams(&self) -> BoxFuture<'static, Result<Vec<Stream>, String>>;
    fn set_volume(&self, index: u32, volume: Vec<u32>) -> BoxFuture<'static, Result<(), String>>;
    /// Told when a stream may have come, until the receiver is dropped.
    fn new_streams(&self) -> mpsc::Receiver<()>;
}

/// A stream made lower: its volume before, and the one it was given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Lowered {
    before: Vec<u32>,
    set: Vec<u32>,
    /// The stream's [`Stream::key`].
    #[serde(default)]
    key: String,
}

/// What is written down: the streams lower now, by index, and the volume before
/// of programs whose stream ended while lower, by [`Stream::key`].
#[derive(Default, Serialize, Deserialize)]
struct Record {
    #[serde(default)]
    lowered: BTreeMap<u32, Lowered>,
    #[serde(default)]
    gone: BTreeMap<String, Lowered>,
}

/// What a volume is made while the streams are lower.
fn lowered(volume: &[u32]) -> Vec<u32> {
    // The server's units are the cube root of the loudness.
    volume.iter().map(|v| (f64::from(*v) * DUCKED_AMPLITUDE.cbrt()).round() as u32).collect()
}

/// The mode Auri's core sets; what is done follows it.
pub struct Ducker {
    mode: watch::Sender<AudioDucking>,
    supported: Arc<AtomicBool>,
    close: std::sync::Mutex<Option<oneshot::Sender<oneshot::Sender<()>>>>,
}

impl auri_core::Ducking for Ducker {
    fn supported(&self) -> bool {
        self.supported.load(Ordering::Relaxed)
    }

    fn set_mode(&self, mode: AudioDucking) {
        self.mode.send_replace(mode);
    }
}

impl Ducker {
    /// Follow `speaking` with `mixer`; `record` is where what was made lower is written down.
    pub fn start(mixer: Arc<dyn Mixer>, speaking: watch::Receiver<bool>, record: Option<PathBuf>) -> Arc<Ducker> {
        let (mode, modes) = watch::channel(AudioDucking::None);
        // Taken to be there until a look found none: the command then says so.
        let supported = Arc::new(AtomicBool::new(true));
        let (close, closing) = oneshot::channel();
        let run = Run { mixer, record, lowered: BTreeMap::new(), gone: BTreeMap::new(), ducked: false };
        tokio::spawn(run.run(modes, speaking, closing, supported.clone()));
        Arc::new(Ducker { mode, supported, close: std::sync::Mutex::new(Some(close)) })
    }

    /// Auri ends: the streams get their volumes back.
    pub async fn close(&self) {
        let Some(close) = self.close.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() else { return };
        let (done, given_back) = oneshot::channel();
        if close.send(done).is_ok() {
            let _ = tokio::time::timeout(GIVE_BACK_WITHIN, given_back).await;
        }
    }
}

struct Run {
    mixer: Arc<dyn Mixer>,
    record: Option<PathBuf>,
    /// The streams made lower, by index.
    lowered: BTreeMap<u32, Lowered>,
    /// Programs whose stream ended while lower, by [`Stream::key`]: the server
    /// keeps the lower volume for their next stream.
    gone: BTreeMap<String, Lowered>,
    /// The streams are lower now.
    ducked: bool,
}

impl Run {
    async fn run(
        mut self,
        mut modes: watch::Receiver<AudioDucking>,
        mut speaking: watch::Receiver<bool>,
        mut closing: oneshot::Receiver<oneshot::Sender<()>>,
        supported: Arc<AtomicBool>,
    ) {
        if !self.mixer.available().await {
            supported.store(false, Ordering::Relaxed);
            tracing::info!("no sound server answers: other programs cannot be made quieter (audio ducking)");
            if let Ok(done) = closing.await {
                let _ = done.send(());
            }
            return;
        }
        self.give_back_stale().await;
        let mut news: Option<mpsc::Receiver<()>> = None;
        loop {
            let mode = *modes.borrow_and_update();
            let want = match mode {
                AudioDucking::None => false,
                AudioDucking::Outputting => *speaking.borrow_and_update(),
                AudioDucking::Always => true,
            };
            // Told of streams that come while they are lower, and while a program's is to be put right.
            if (want || !self.gone.is_empty()) && news.is_none() {
                news = Some(self.mixer.new_streams());
            }
            if want && !self.ducked {
                self.ducked = true;
                self.lower_all().await;
            } else if !want && self.ducked {
                // Lower a second more while speech may go on, as NVDA keeps it.
                if mode == AudioDucking::Outputting {
                    tokio::select! {
                        _ = tokio::time::sleep(HOLD) => {}
                        changed = modes.changed() => if changed.is_err() { break } else { continue },
                        changed = speaking.changed() => if changed.is_err() { break } else { continue },
                        done = &mut closing => return self.closed(done).await,
                    }
                }
                self.ducked = false;
                self.give_back().await;
            }
            if !self.ducked && self.gone.is_empty() {
                news = None;
            }
            let came = async {
                match news.as_mut() {
                    Some(news) => news.recv().await,
                    None => std::future::pending().await,
                }
            };
            let mut ended = false;
            tokio::select! {
                changed = modes.changed() => if changed.is_err() { break },
                changed = speaking.changed() => if changed.is_err() { break },
                // A stream that comes while they are lower is made lower too; one of a
                // program whose stream ended while lower gets the volume it had.
                came = came => match came {
                    Some(()) => if self.ducked { self.lower_all().await } else { self.put_right().await },
                    None => ended = true,
                },
                done = &mut closing => return self.closed(done).await,
            }
            // The sound server stopped telling (it was started anew): told again by a new subscription, a little
            // later, so that one that cannot be made is not tried at once over and over.
            if ended {
                news = None;
                tokio::select! {
                    _ = tokio::time::sleep(SUBSCRIBE_AGAIN) => {}
                    done = &mut closing => return self.closed(done).await,
                }
            }
        }
        self.give_back().await;
    }

    /// Auri ends (or the one that set the mode is gone): the volumes are given back.
    async fn closed(&mut self, done: Result<oneshot::Sender<()>, oneshot::error::RecvError>) {
        self.give_back().await;
        if let Ok(done) = done {
            let _ = done.send(());
        }
    }

    /// Every stream of another program that is not lower yet.
    async fn lower_all(&mut self) {
        let streams = match self.mixer.streams().await {
            Ok(streams) => streams,
            Err(e) => return tracing::debug!(error = %e, "the streams of sound could not be listed"),
        };
        let fresh: Vec<Stream> = streams.into_iter().filter(|s| !s.spared && !self.lowered.contains_key(&s.index)).collect();
        for stream in fresh {
            // Started where the server kept a stream of its program that is (or was) lower: that
            // is no volume of its own, and the one before is what it gets back.
            if let Some(kept) = self.kept_lower(&stream) {
                self.gone.remove(&stream.key);
                self.lowered.insert(stream.index, Lowered { before: kept, set: stream.volume, key: stream.key });
                continue;
            }
            let set = lowered(&stream.volume);
            // Written down before it is changed: a run that ends now leaves it to the next.
            self.lowered.insert(stream.index, Lowered { before: stream.volume, set: set.clone(), key: stream.key });
            self.write_down();
            if let Err(e) = self.mixer.set_volume(stream.index, set).await {
                tracing::debug!(error = %e, index = stream.index, "a stream could not be made quieter");
                self.lowered.remove(&stream.index);
            }
        }
        self.write_down();
    }

    /// The volume before of a stream of the same program made lower, when `stream` starts at
    /// the volume that one was given.
    fn kept_lower(&self, stream: &Stream) -> Option<Vec<u32>> {
        if stream.key.is_empty() {
            return None;
        }
        let same = |l: &&Lowered| l.key == stream.key && unchanged(&l.set, &stream.volume);
        self.gone.get(&stream.key).filter(same).or_else(|| self.lowered.values().find(same)).map(|l| l.before.clone())
    }

    /// The streams made lower get their volumes back, but one whose volume was changed meanwhile.
    async fn give_back(&mut self) {
        if self.lowered.is_empty() {
            return self.write_down();
        }
        let lowered = std::mem::take(&mut self.lowered);
        self.take_back(lowered).await;
        self.write_down();
    }

    /// What `lowered` had given back; what could not be is kept, for the next time and the next
    /// run, and the programs whose stream is gone are remembered.
    async fn take_back(&mut self, lowered: BTreeMap<u32, Lowered>) {
        let restored = restore(self.mixer.as_ref(), lowered).await;
        self.lowered.extend(restored.left);
        for key in &restored.settled {
            self.gone.remove(key);
        }
        for l in restored.gone {
            if !l.key.is_empty() && !restored.settled.contains(&l.key) {
                self.gone.insert(l.key.clone(), l);
            }
        }
        while self.gone.len() > MOST_GONE {
            self.gone.pop_first();
        }
    }

    /// A stream of a program whose stream ended while lower: started at that lower volume (the
    /// server kept it), it is given the one before; at any other, the server keeps that.
    async fn put_right(&mut self) {
        if self.gone.is_empty() {
            return;
        }
        let Ok(streams) = self.mixer.streams().await else { return };
        for stream in streams {
            if stream.spared || self.lowered.contains_key(&stream.index) {
                continue;
            }
            let Some(kept) = self.gone.remove(&stream.key) else { continue };
            if unchanged(&kept.set, &stream.volume) && self.mixer.set_volume(stream.index, kept.before.clone()).await.is_err() {
                self.gone.insert(stream.key, kept);
            }
        }
        self.write_down();
    }

    /// What a run before this one made lower and did not give back.
    async fn give_back_stale(&mut self) {
        let Some(record) = &self.record else { return };
        let Ok(text) = std::fs::read_to_string(record) else { return };
        // As written now, or as the streams alone were written before.
        let stale = serde_json::from_str::<Record>(&text)
            .or_else(|_| serde_json::from_str::<BTreeMap<u32, Lowered>>(&text).map(|lowered| Record { lowered, gone: BTreeMap::new() }));
        let Ok(stale) = stale else {
            let _ = std::fs::remove_file(record);
            return;
        };
        tracing::info!(streams = stale.lowered.len(), "giving other programs back the volume a run before this one lowered");
        self.gone = stale.gone;
        self.take_back(stale.lowered).await;
        self.put_right().await;
        self.write_down();
    }

    /// What is lower now, where a later run finds it; nothing there when nothing is.
    fn write_down(&self) {
        let Some(record) = &self.record else { return };
        if self.lowered.is_empty() && self.gone.is_empty() {
            let _ = std::fs::remove_file(record);
            return;
        }
        // Written beside it and put in its place: a run that ends meanwhile leaves the record before.
        let fresh = record.with_extension("json.new");
        let now = Record { lowered: self.lowered.clone(), gone: self.gone.clone() };
        let written = serde_json::to_string(&now).map_err(|e| e.to_string()).and_then(|text| {
            if let Some(dir) = record.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&fresh, text).and_then(|()| std::fs::rename(&fresh, record)).map_err(|e| e.to_string())
        });
        if let Err(e) = written {
            tracing::debug!(error = %e, "what was made quieter could not be written down");
        }
    }
}

/// What giving the volumes back came to.
#[derive(Default)]
struct Restored {
    /// What could not be given back.
    left: BTreeMap<u32, Lowered>,
    /// Streams that are gone.
    gone: Vec<Lowered>,
    /// Programs a stream of which was given its volume back, or set another: the
    /// server keeps that one now.
    settled: BTreeSet<String>,
}

/// The volumes before, given back where the stream is still there with the
/// volume it was given.
async fn restore(mixer: &dyn Mixer, mut lowered: BTreeMap<u32, Lowered>) -> Restored {
    let streams = match mixer.streams().await {
        Ok(streams) => streams,
        Err(e) => {
            tracing::debug!(error = %e, "the streams of sound could not be listed to give their volumes back");
            return Restored { left: lowered, ..Restored::default() };
        }
    };
    let mut restored = Restored::default();
    for stream in streams {
        let Some(l) = lowered.remove(&stream.index) else { continue };
        // One whose volume the user changed is done with.
        if unchanged(&l.set, &stream.volume) {
            if let Err(e) = mixer.set_volume(stream.index, l.before.clone()).await {
                tracing::debug!(error = %e, index = stream.index, "a stream could not be given its volume back");
                restored.left.insert(stream.index, l);
                continue;
            }
        }
        restored.settled.insert(l.key);
    }
    restored.gone = lowered.into_values().collect();
    restored
}

/// Whether a volume is still the one it was given: the server may round
/// it a little (PipeWire keeps it as a fraction), the user changes it by more.
fn unchanged(set: &[u32], now: &[u32]) -> bool {
    set.len() == now.len() && set.iter().zip(now).all(|(a, b)| a.abs_diff(*b) <= ROUNDING)
}

/// Where what is lower is written down: `$XDG_RUNTIME_DIR/auri/ducked.json`.
pub fn record_path() -> Option<PathBuf> {
    let run = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?;
    Some(PathBuf::from(run).join("auri").join("ducked.json"))
}

#[cfg(test)]
#[path = "ducking_tests.rs"]
mod tests;
