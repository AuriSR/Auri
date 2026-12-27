//! Auri's sounds (docs/developer/speech-and-sound.md), and the audio output that speech Auri makes
//! itself plays through ([`open_output`]).
//!
//! A thread of its own keeps one audio output open, with every sound made
//! for it in advance, and plays a cue the moment it is asked for: asking
//! never waits. Speech goes its own way, through the speech server or an
//! output of its own; a cue does not wait for it, nor speech for a cue.
//!
//! Without an audio output (none is set up, the audio server is not
//! running, or a test runs), Auri runs all the same: [`Sounds::play`] says
//! that the cue cannot be heard, and its words are said instead. That an
//! output could not be opened is said once in the log. One that goes away
//! while Auri runs, or appears later, is looked for again every few seconds.

mod alsa_output;
mod output;
mod tones;

pub use auri_rules::Cue;

pub use output::Device;
use output::{Opener, Shared};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::Arc;
use std::time::Duration;

/// How long starting waits for the output to open.
const OPEN_WAIT: Duration = Duration::from_millis(1000);
/// A write that has waited this long for the output means it does not play:
/// what is asked for meanwhile is said in words.
const STUCK: Duration = Duration::from_millis(600);
/// Cues waiting for the thread at most.
const WAITING: usize = 8;

/// The handle to Auri's sounds. Dropping it ends the thread.
pub struct Sounds {
    /// To the thread; `None` for sounds that are never heard.
    requests: Option<SyncSender<Cue>>,
    shared: Arc<Shared>,
}

impl Sounds {
    /// Open the default audio output on a thread of its own. Waits a moment
    /// for it, never long.
    pub fn start() -> Sounds {
        Sounds::with(Box::new(alsa_output::open))
    }

    /// Sounds that count as played and are never heard: for tests and runs
    /// that must be silent. What is played is still recorded in the output log.
    pub fn silent() -> Sounds {
        let shared = Shared::new();
        *shared.output.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Err("the sounds are recorded, not played".into());
        Sounds { requests: None, shared: Arc::new(shared) }
    }

    /// No audio output at all: every cue is to be said in words.
    pub fn none() -> Sounds {
        Sounds { requests: Some(mpsc::sync_channel(0).0), shared: Arc::new(Shared::new()) }
    }

    fn with(opener: Opener) -> Sounds {
        let (requests, received) = mpsc::sync_channel(WAITING);
        let (started, began) = mpsc::sync_channel(1);
        let shared = Arc::new(Shared::new());
        let theirs = shared.clone();
        match std::thread::Builder::new().name("auri-sound".into()).spawn(move || output::run(received, theirs, opener, started)) {
            Ok(_) => {
                let _ = began.recv_timeout(OPEN_WAIT);
            }
            Err(e) => tracing::warn!(error = %e, "no thread for sounds: they are said in words"),
        }
        Sounds { requests: Some(requests), shared }
    }

    /// Play `cue` and return at once. False when it cannot be heard now:
    /// there is no audio output, or the one there is does not play. Its
    /// words are to be said instead.
    pub fn play(&self, cue: Cue) -> bool {
        let Some(requests) = &self.requests else { return true };
        if !self.shared.open.load(Ordering::Acquire) || self.shared.writing_for() > STUCK {
            return false;
        }
        match requests.try_send(cue) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => false,
            Err(TrySendError::Disconnected(_)) => {
                self.shared.open.store(false, Ordering::Release);
                false
            }
        }
    }

    /// The audio output that is open, described (its device, rate and
    /// channels); or why there is none.
    pub fn output(&self) -> Result<String, String> {
        self.shared.output.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
}

/// Open the audio output (see [`choose_output`]) for a stream of its own (speech that Auri
/// makes itself): one channel of samples from -1 to 1 at the device's rate.
/// What the audio library says on the way is kept from the standard error
/// output and given with the reason when there is none.
pub fn open_output() -> Result<Box<dyn Device>, String> {
    alsa_output::open()
}

/// Play through this audio output from the next sound and the next words on:
/// one of the desktop's outputs, by its name in PipeWire; `None`: the default.
pub fn choose_output(name: Option<&str>) {
    alsa_output::choose(name);
}

#[cfg(test)]
mod tests;
