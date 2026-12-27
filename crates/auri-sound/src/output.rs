//! The audio thread: one output kept open, the sounds made for it once, and
//! each cue played as it is asked for. A beep, whose pitch and length are
//! the asker's, is made when it is asked for.
//!
//! The thread waits for cues; between them the output rests, open. A cue
//! that comes while another plays takes its place, and what was left of the
//! older one fades out under it in a few milliseconds, as a new sound stops
//! the one before in NVDA. When there is no output, or it goes away, the
//! thread looks for one again every few seconds; meanwhile the handle says
//! that nothing can be heard, and the cues are said in words.

use crate::tones;
use auri_rules::Cue;
use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often an output is looked for while there is none.
const RETRY: Duration = Duration::from_secs(3);
/// How often an output that rests is asked whether it is still there.
const CHECK: Duration = Duration::from_secs(2);
/// How long after a cue the output keeps running, for the next one.
const REST_AFTER: Duration = Duration::from_millis(250);
/// What is written at a time, in milliseconds: a newer cue starts after this, and what the output holds.
const CHUNK_MS: u32 = 10;
/// Silence written after a cue, in chunks: the output runs dry only after the cue was heard.
const TAIL_CHUNKS: usize = 5;
/// How long what is left of a cue fades out under a newer one.
const FADE_MS: u32 = 5;

/// An audio output, as the thread uses it.
pub trait Device: Send {
    /// Frames per second.
    fn rate(&self) -> u32;
    /// Play these samples (one channel, -1 to 1) after what was written
    /// before, waiting while the output holds as much as it takes. An error
    /// means the output is gone.
    fn write(&mut self, samples: &[f32]) -> Result<(), String>;
    /// Everything written was heard: stop running until the next write.
    fn rest(&mut self);
    /// False when the output was taken away: unplugged, or its server gone.
    fn present(&mut self) -> bool;
    /// What it is, for the user: its name, rate and channels.
    fn describe(&self) -> String;
}

/// Opens the output; the reason when there is none.
pub type Opener = Box<dyn FnMut() -> Result<Box<dyn Device>, String> + Send>;

/// What the thread tells the handle.
pub struct Shared {
    /// An output is open.
    pub open: AtomicBool,
    /// When the write going on began, in milliseconds since `base`, plus one; 0 when none is.
    writing_since: AtomicU64,
    base: Instant,
    /// The open output, described; or why there is none.
    pub output: Mutex<Result<String, String>>,
}

impl Shared {
    pub fn new() -> Shared {
        let output = Mutex::new(Err("not opened yet".into()));
        Shared { open: AtomicBool::new(false), writing_since: AtomicU64::new(0), base: Instant::now(), output }
    }

    fn now(&self) -> u64 {
        self.base.elapsed().as_millis() as u64 + 1
    }

    /// How long the write going on has been waiting for the output.
    pub fn writing_for(&self) -> Duration {
        match self.writing_since.load(Ordering::Acquire) {
            0 => Duration::ZERO,
            since => Duration::from_millis(self.now().saturating_sub(since)),
        }
    }

    /// An output is open, described; or there is none, and why.
    fn set_open(&self, output: Result<String, String>) {
        self.open.store(output.is_ok(), Ordering::Release);
        *self.output.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = output;
    }
}

/// The sounds made for one rate.
struct Bank {
    rate: u32,
    sounds: Vec<(Cue, Vec<f32>)>,
}

impl Bank {
    fn new(rate: u32) -> Bank {
        Bank { rate, sounds: Cue::ALL.iter().map(|c| (*c, tones::samples(*c, rate))).collect() }
    }

    /// The sound of `cue`: made in advance, or made now (a beep).
    fn get(&self, cue: Cue) -> Cow<'_, [f32]> {
        match self.sounds.iter().find(|(c, _)| *c == cue) {
            Some((_, s)) => Cow::Borrowed(s.as_slice()),
            None => Cow::Owned(tones::samples(cue, self.rate)),
        }
    }
}

/// `newer`, with the first milliseconds of `rest` fading out under it.
fn replaced(rest: &[f32], newer: &[f32], fade: usize) -> Vec<f32> {
    let mut out = newer.to_vec();
    if out.len() < fade.min(rest.len()) {
        out.resize(fade.min(rest.len()), 0.0);
    }
    for (i, s) in rest.iter().take(fade).enumerate() {
        out[i] = (out[i] + s * (1.0 - i as f32 / fade as f32)).clamp(-1.0, 1.0);
    }
    out
}

/// The thread. Returns when the handle is gone.
pub fn run(requests: Receiver<Cue>, shared: Arc<Shared>, mut opener: Opener, started: SyncSender<()>) {
    let mut output: Option<(Box<dyn Device>, Bank)> = None;
    let mut started = Some(started);
    // Said once, until an output is open again.
    let mut told = false;
    let mut resting = true;
    loop {
        if output.is_none() {
            match opener() {
                Ok(device) => {
                    if told {
                        tracing::info!(output = %device.describe(), "an audio output is open: sounds are heard again");
                    }
                    told = false;
                    let bank = Bank::new(device.rate());
                    shared.set_open(Ok(device.describe()));
                    output = Some((device, bank));
                    resting = true;
                }
                Err(e) => {
                    if !told {
                        tracing::warn!(error = %e, "no audio output: sounds are said in words until one can be opened");
                        told = true;
                    }
                    shared.set_open(Err(e));
                }
            }
            if let Some(s) = started.take() {
                let _ = s.send(());
            }
        }
        let Some((device, bank)) = output.as_mut() else {
            match requests.recv_timeout(RETRY) {
                // Asked for before the handle knew: it is not heard, and its words were not said.
                Ok(cue) => tracing::debug!(cue = cue.name(), "a sound asked for while there is no audio output"),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            continue;
        };
        let lost = match requests.recv_timeout(if resting { CHECK } else { REST_AFTER }) {
            Ok(cue) => {
                resting = false;
                play(device.as_mut(), bank, cue, &requests, &shared).err()
            }
            Err(RecvTimeoutError::Timeout) if !resting => {
                device.rest();
                resting = true;
                None
            }
            Err(RecvTimeoutError::Timeout) => (!device.present()).then(|| "it is no longer there".to_string()),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Some(e) = lost {
            tracing::warn!(error = %e, "the audio output was lost: sounds are said in words until it is back");
            told = true;
            shared.set_open(Err(e));
            output = None;
        }
    }
}

/// Play `cue`, and those that come while it plays, then a little silence.
/// The silence is written a chunk at a time too: a cue that comes while
/// it is written starts after that chunk, as it would during a cue.
fn play(device: &mut dyn Device, bank: &Bank, cue: Cue, requests: &Receiver<Cue>, shared: &Shared) -> Result<(), String> {
    let rate = device.rate();
    let chunk = (rate * CHUNK_MS / 1000).max(1) as usize;
    let fade = (rate * FADE_MS / 1000).max(1) as usize;
    let silence = vec![0.0; chunk];
    let mut left = bank.get(cue).to_vec();
    let mut at = 0;
    let mut tail = TAIL_CHUNKS;
    let write = |device: &mut dyn Device, samples: &[f32]| {
        shared.writing_since.store(shared.now(), Ordering::Release);
        let written = device.write(samples);
        shared.writing_since.store(0, Ordering::Release);
        written
    };
    loop {
        loop {
            match requests.try_recv() {
                Ok(newer) => {
                    left = replaced(&left[at..], &bank.get(newer), fade);
                    at = 0;
                    tail = TAIL_CHUNKS;
                }
                Err(TryRecvError::Empty) => break,
                // The handle is gone, and Auri with it: what is playing is finished.
                Err(TryRecvError::Disconnected) => break,
            }
        }
        if at < left.len() {
            let end = (at + chunk).min(left.len());
            write(device, &left[at..end])?;
            at = end;
        } else if tail > 0 {
            write(device, &silence)?;
            tail -= 1;
        } else {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    /// An output that keeps every write apart, and asks for a newer cue
    /// as the silence after the first one begins.
    struct Recorder {
        writes: Vec<Vec<f32>>,
        written: usize,
        /// Where the first cue ends, and the cue asked for there.
        newer: Option<(usize, SyncSender<Cue>, Cue)>,
    }

    impl Device for Recorder {
        fn rate(&self) -> u32 {
            8_000
        }
        fn write(&mut self, samples: &[f32]) -> Result<(), String> {
            if let Some((_, requests, cue)) = self.newer.take_if(|(end, _, _)| self.written >= *end) {
                requests.send(cue).unwrap();
            }
            self.written += samples.len();
            self.writes.push(samples.to_vec());
            Ok(())
        }
        fn rest(&mut self) {}
        fn present(&mut self) -> bool {
            true
        }
        fn describe(&self) -> String {
            "recorder".into()
        }
    }

    #[test]
    fn a_newer_cue_does_not_wait_for_the_silence_after_the_older() {
        let (requests, received) = sync_channel(8);
        let bank = Bank::new(8_000);
        let (tone, beep) = (bank.get(Cue::BrowseMode).to_vec(), bank.get(Cue::KeyTrapped).to_vec());
        let mut output = Recorder { writes: Vec::new(), written: 0, newer: Some((tone.len(), requests, Cue::KeyTrapped)) };
        play(&mut output, &bank, Cue::BrowseMode, &received, &Shared::new()).unwrap();
        let chunk = 80;
        assert!(output.writes.iter().all(|w| w.len() <= chunk), "no write holds more than a chunk");
        let all: Vec<f32> = output.writes.concat();
        // One chunk of silence was written when the beep was asked for: the beep follows it.
        let beep_at = tone.len() + chunk;
        assert!(all[tone.len()..beep_at].iter().all(|s| *s == 0.0));
        assert_eq!(&all[beep_at..beep_at + beep.len()], beep.as_slice(), "the beep follows at once");
        assert_eq!(all.len(), beep_at + beep.len() + chunk * TAIL_CHUNKS, "and the silence after it, whole");
    }

    #[test]
    fn a_beep_that_is_not_made_in_advance_is_made_when_it_is_asked_for() {
        let (_requests, received) = sync_channel(8);
        let bank = Bank::new(8_000);
        let cue = Cue::beep(226.447, 40);
        let beep = tones::samples(cue, 8_000);
        assert!(!beep.is_empty());
        assert_eq!(*bank.get(cue), *beep);
        let mut output = Recorder { writes: Vec::new(), written: 0, newer: None };
        play(&mut output, &bank, cue, &received, &Shared::new()).unwrap();
        let all: Vec<f32> = output.writes.concat();
        assert_eq!(&all[..beep.len()], beep.as_slice(), "heard, not silence");
    }

    #[test]
    fn a_newer_sound_starts_at_once_and_the_older_fades_out_under_it() {
        let rest = [0.5; 10];
        let newer = [0.25; 3];
        let out = replaced(&rest, &newer, 4);
        assert_eq!(out, [0.75, 0.625, 0.5, 0.125], "the older fades over four samples, the newer is there from the first");
        assert_eq!(replaced(&[1.0; 4], &[1.0; 4], 4)[0], 1.0, "never beyond the loudest");
        assert_eq!(replaced(&[], &newer, 4), newer);
        assert_eq!(replaced(&[0.5; 2], &[], 4), [0.5, 0.375]);
    }
}
