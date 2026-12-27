//! A user-invoked, real-audio smoke test of Auri's sounds.
//!
//! Opens the audio output as the screen reader does, on a thread of its
//! own, and plays each cue in turn with a pause between them. It does not
//! start the screen reader and does not touch a running one: both are heard.
//! Whether the sounds were *heard* is for the user to judge.

use auri_sound::{Cue, Sounds};
use clap::Args;
use std::time::Duration;

#[derive(Args, Clone, Debug)]
pub struct SoundTestArgs {
    /// Play only this cue, for example browse-mode; a name that is none lists them all.
    #[arg(long)]
    cue: Option<String>,
}

/// Between two cues.
const PAUSE: Duration = Duration::from_millis(900);

pub fn sound_test(a: SoundTestArgs) -> u8 {
    let cues: Vec<Cue> = match &a.cue {
        None => Cue::ALL.to_vec(),
        Some(name) => match Cue::ALL.iter().find(|c| c.name() == name) {
            Some(c) => vec![*c],
            None => {
                let names: Vec<&str> = Cue::ALL.iter().map(|c| c.name()).collect();
                eprintln!("auri: there is no cue {name:?}; the cues are {}", names.join(", "));
                return crate::run::EXIT_USAGE;
            }
        },
    };
    let sounds = Sounds::start();
    match sounds.output() {
        Ok(output) => println!("audio output open: {output}"),
        Err(why) => {
            eprintln!("auri: no audio output could be opened ({why}); Auri says its sounds in words while there is none");
            return crate::cli::EXIT_FAILURE;
        }
    }
    for cue in cues {
        if sounds.play(cue) {
            println!("playing {}", cue.name());
        } else {
            println!("{} could not be played", cue.name());
        }
        std::thread::sleep(PAUSE);
    }
    println!("Did you hear them? Whether a sound was heard cannot be told by this command.");
    crate::run::EXIT_OK
}
