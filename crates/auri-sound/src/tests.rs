//! The audio thread against outputs made up for the test: none at all, one
//! that plays, one that goes away and comes back, one that stops taking sound.

use super::*;
use crate::output::Device;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::Mutex;

/// What the made-up output was given, and how it behaves.
#[derive(Default)]
struct Bench {
    /// Every sample written, in order.
    written: Mutex<Vec<f32>>,
    rests: AtomicUsize,
    opened: AtomicUsize,
    /// No output can be opened.
    missing: AtomicBool,
    /// The open output fails its next write.
    unplug: AtomicBool,
    /// Writes never return.
    hang: AtomicBool,
}

struct Fake(Arc<Bench>);

impl Device for Fake {
    fn rate(&self) -> u32 {
        8_000
    }
    fn write(&mut self, samples: &[f32]) -> Result<(), String> {
        while self.0.hang.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        if self.0.unplug.swap(false, Ordering::SeqCst) {
            return Err("unplugged".into());
        }
        self.0.written.lock().unwrap().extend_from_slice(samples);
        Ok(())
    }
    fn rest(&mut self) {
        self.0.rests.fetch_add(1, Ordering::SeqCst);
    }
    fn present(&mut self) -> bool {
        true
    }
    fn describe(&self) -> String {
        "made up, 8000 Hz, 1 channel".into()
    }
}

fn bench(missing: bool) -> (Sounds, Arc<Bench>) {
    let bench = Arc::new(Bench::default());
    bench.missing.store(missing, Ordering::SeqCst);
    let theirs = bench.clone();
    let sounds = Sounds::with(Box::new(move || {
        if theirs.missing.load(Ordering::SeqCst) {
            return Err("no such device".into());
        }
        theirs.opened.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(Fake(theirs.clone())) as Box<dyn Device>)
    }));
    (sounds, bench)
}

/// Wait until `done`, at most two seconds.
fn until(done: impl Fn() -> bool) -> bool {
    for _ in 0..400 {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    done()
}

#[test]
fn without_an_audio_output_every_cue_is_to_be_said() {
    let (sounds, bench) = bench(true);
    assert!(Cue::ALL.iter().all(|c| !sounds.play(*c)), "nothing can be heard");
    assert_eq!(sounds.output(), Err("no such device".into()));
    assert_eq!(bench.opened.load(Ordering::SeqCst), 0);
    // Silent sounds count as heard, and nothing is opened for them.
    assert!(Sounds::silent().play(Cue::BrowseMode));
    assert!(!Sounds::none().play(Cue::BrowseMode));
}

#[test]
fn a_cue_is_played_whole_and_followed_by_silence_then_the_output_rests() {
    let (sounds, bench) = bench(false);
    assert_eq!(sounds.output(), Ok("made up, 8000 Hz, 1 channel".into()));
    assert!(sounds.play(Cue::KeyTrapped));
    let beep = tones::samples(Cue::KeyTrapped, 8_000);
    assert!(until(|| bench.rests.load(Ordering::SeqCst) == 1), "it rests after the cue");
    let written = bench.written.lock().unwrap().clone();
    assert_eq!(&written[..beep.len()], beep.as_slice());
    assert!(written.len() > beep.len() && written[beep.len()..].iter().all(|s| *s == 0.0), "silence after it");
}

#[test]
fn a_lost_output_is_said_in_words_until_it_is_back() {
    let (sounds, bench) = bench(false);
    bench.unplug.store(true, Ordering::SeqCst);
    bench.missing.store(true, Ordering::SeqCst);
    assert!(sounds.play(Cue::FocusMode), "the loss is found when the cue is written");
    assert!(until(|| !sounds.play(Cue::FocusMode)), "then cues are to be said");
    assert!(sounds.output().is_err());
    // The output is back: it is found within a few seconds.
    bench.missing.store(false, Ordering::SeqCst);
    let back = (0..80).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        sounds.play(Cue::BrowseMode)
    });
    assert!(back, "the output was opened again");
    assert_eq!(bench.opened.load(Ordering::SeqCst), 2);
}

#[test]
fn an_output_that_stops_taking_sound_is_not_waited_for() {
    let (sounds, bench) = bench(false);
    bench.hang.store(true, Ordering::SeqCst);
    assert!(sounds.play(Cue::BrowseMode));
    std::thread::sleep(STUCK + Duration::from_millis(100));
    assert!(!sounds.play(Cue::KeyTrapped), "a write that does not return means nothing is heard");
    // Asking never waited meanwhile; once the output takes sound again, so are cues.
    bench.hang.store(false, Ordering::SeqCst);
    assert!(until(|| sounds.play(Cue::KeyTrapped)));
}

#[test]
fn a_newer_cue_takes_the_place_of_what_is_left_of_the_older() {
    let (sounds, bench) = bench(false);
    bench.hang.store(true, Ordering::SeqCst);
    // The first chunk of the browse mode sound waits; the beep comes meanwhile.
    assert!(sounds.play(Cue::BrowseMode));
    std::thread::sleep(Duration::from_millis(50));
    assert!(sounds.play(Cue::KeyTrapped));
    bench.hang.store(false, Ordering::SeqCst);
    assert!(until(|| bench.rests.load(Ordering::SeqCst) == 1));
    let written = bench.written.lock().unwrap().clone();
    let (tone, beep) = (tones::samples(Cue::BrowseMode, 8_000), tones::samples(Cue::KeyTrapped, 8_000));
    let chunk = 80;
    assert_eq!(&written[..chunk], &tone[..chunk], "the chunk that was being written is heard");
    let heard = written.iter().filter(|s| **s != 0.0).count();
    assert!(heard < chunk + beep.len() + 1, "the rest of the tone is not: {heard}");
    // After the fade, the beep as it is.
    let fade = 40;
    assert_eq!(&written[chunk + fade..chunk + beep.len()], &beep[fade..]);
}
