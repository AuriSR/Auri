//! eSpeak NG itself: Auri's program that speaks with its library and tells
//! where the marks of a message are (auri-espeak-voice, built beside Auri),
//! or else eSpeak NG's own program, which tells none. Either is run for each
//! message and its sound read as it is made; it starts in a few
//! milliseconds. The text is handed over on its standard input, never on
//! its command line, where any program of the computer could read it.

use crate::helper::{self, Health, Written};
use crate::player::{Made, Spoken, Stopped, Synth};
use crate::Voice;
use auri_speech::Mark;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Arc;

/// eSpeak NG's program.
pub(crate) const PROGRAM: &str = "espeak-ng";
/// Auri's program that speaks with eSpeak NG's library.
const VOICE_PROGRAM: &str = "auri-espeak-voice";

/// That it did not start was said, and it has not started since: said once, not for every message.
static NOT_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Its name in the log.
const WHO: &str = "eSpeak NG";
/// The header eSpeak NG writes before its sound: a WAV file's.
const HEADER: usize = 44;
/// The rate eSpeak NG speaks at, where its header does not say.
const RATE: u32 = 22050;

/// What speaks: Auri's program for eSpeak NG's library where it is there, else eSpeak NG's own program.
pub fn synth() -> Box<dyn Synth> {
    match helper::program(VOICE_PROGRAM, env!("AURI_ESPEAK_VOICE_BUILT")) {
        Some(program) => {
            tracing::info!(program = %program.display(), "eSpeak NG speaks through its library, with marks");
            Box::new(Library { program, health: Arc::default() })
        }
        None => {
            tracing::info!("eSpeak NG speaks through its own program, without marks");
            Box::new(Espeak::default())
        }
    }
}

/// Whether eSpeak NG's own program can be told the range of the pitch: from
/// version 1.52 on. An older one (Ubuntu 24.04 has 1.51) says nothing at all
/// when it is told.
fn takes_range() -> bool {
    static TAKES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TAKES.get_or_init(|| {
        let help = helper::output(Command::new(PROGRAM).arg("--help"), helper::LISTED_WITHIN);
        help.is_ok_and(|done| String::from_utf8_lossy(&done.stdout).lines().any(|line| line.starts_with("-P ")))
    })
}

/// The settings of a message, by the letters both programs take.
fn settings(command: &mut Command, voice: &Voice) {
    command.args(["-v", &voice.name]);
    command.args(["-s", &voice.rate.to_string(), "-p", &voice.pitch.to_string(), "-a", &voice.volume.to_string()]);
    // Capitals are told by Auri itself where a character is spelled, as NVDA tells them: eSpeak NG tells none.
    command.args(["-k", "0"]);
    if voice.punctuation == 1 {
        command.arg("--punct");
    }
    // As NVDA has it: no pause after the last sentence, which would hold up what is said next.
    if !voice.pause_at_end {
        command.arg("-z");
    }
}

/// The program started with the message on its standard input, written whole and closed (it reads all of it
/// before it speaks).
fn started(command: Command, text: &str) -> Option<Child> {
    let mut child = helper::started(command, &NOT_STARTED, WHO)?;
    let text: String = text.chars().filter(|c| *c != '\0').collect();
    if let Some(input) = child.stdin.take() {
        helper::hand(input, text.into_bytes());
    }
    Some(child)
}

/// What eSpeak NG would take for its own commands made words, as NVDA's
/// eSpeak NG has it: a control character (the character 1 begins a command
/// inside the text, to change the rate or the volume, or to raise a mark) is
/// a blank, and `[` is set apart (`[[` begins phonemes). Auri writes neither
/// itself: whatever holds one is text from somewhere else. Line ends and
/// tabs stay; SSML's marks hold neither.
pub(crate) fn neutral(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' | '\t' => out.push(c),
            '[' => out.push_str(" ["),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn silent() -> Spoken {
    Spoken { rate: RATE, samples: Box::new(std::iter::empty()) }
}

/// eSpeak NG's own program. It tells no marks: it is handed messages cut at
/// them, each with its marks at its beginning (or, the last, at its end).
#[derive(Default)]
pub struct Espeak {
    health: Arc<Health>,
}

impl Synth for Espeak {
    fn speak(&self, text: &str, marks: &[Mark], voice: &Voice, stopped: &Stopped) -> Spoken {
        let (first, last): (Vec<Made>, Vec<Made>) = {
            let (first, last): (Vec<&Mark>, Vec<&Mark>) = marks.iter().partition(|(at, _)| *at == 0 && !text.is_empty());
            (first.into_iter().map(|(_, m)| Made::Mark(*m)).collect(), last.into_iter().map(|(_, m)| Made::Mark(*m)).collect())
        };
        let mut command = Command::new(PROGRAM);
        command.args(["--stdout", "--stdin", "-b", "1"]);
        settings(&mut command, voice);
        if takes_range() {
            command.args(["-P", &voice.range.to_string()]);
        }
        let child = started(command, &neutral(text));
        let Some(mut written) = child.and_then(|c| Written::by(WHO, c, stopped.clone(), self.health.clone())) else { return silent() };
        let mut header = [0u8; HEADER];
        if written.read_exact(&mut header).is_err() {
            // Nothing to say comes to no sound at all; its marks are reached all the same.
            return Spoken { rate: RATE, samples: Box::new(first.into_iter().chain(last)) };
        }
        let rate = match &header {
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => u32::from_le_bytes([header[24], header[25], header[26], header[27]]),
            _ => RATE,
        };
        let sound = Samples(written).map(Made::Sample);
        Spoken { rate: rate.clamp(8000, 96000), samples: Box::new(first.into_iter().chain(sound).chain(last)) }
    }

    fn marks_within(&self) -> bool {
        false
    }

    fn health(&self) -> Option<Arc<Health>> {
        Some(self.health.clone())
    }
}

/// The samples of a message as eSpeak NG's program makes them.
struct Samples(Written);

impl Iterator for Samples {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        let mut sample = [0u8; 2];
        self.0.read_exact(&mut sample).ok().map(|_| i16::from_le_bytes(sample))
    }
}

/// Auri's program for eSpeak NG's library: the message in SSML, its marks
/// SSML's, told back among the sound where eSpeak NG reached them.
pub struct Library {
    program: PathBuf,
    health: Arc<Health>,
}

impl Synth for Library {
    fn speak(&self, text: &str, marks: &[Mark], voice: &Voice, stopped: &Stopped) -> Spoken {
        let mut command = Command::new(&self.program);
        settings(&mut command, voice);
        command.args(["-P", &voice.range.to_string()]);
        let Some(child) = started(command, &neutral(&auri_speech::languages::ssml(text, marks))) else { return silent() };
        helper::spoken(WHO, child, stopped, &self.health).unwrap_or_else(silent)
    }

    fn health(&self) -> Option<Arc<Health>> {
        Some(self.health.clone())
    }
}

/// Each voice by its name and language; each variant by its file and name.
pub type Listed = (Vec<(String, String)>, Vec<(String, String)>);

/// eSpeak NG's voices and its variants, as its program lists them; why
/// there are none.
pub fn listed() -> Result<Listed, String> {
    let voices = list("--voices")?;
    if voices.is_empty() {
        return Err("eSpeak NG lists no voices: is its data installed?".into());
    }
    let voices = voices.into_iter().map(|(language, name, _)| (name, language)).collect();
    let mut variants: Vec<(String, String)> = list("--voices=variant")
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(_, name, file)| Some((file.strip_prefix("!v/")?.to_string(), name)))
        .filter(|(file, _)| !file.is_empty() && file.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')))
        .collect();
    variants.sort_by_key(|(file, _)| file.to_lowercase());
    Ok((voices, variants))
}

/// The lines of a list eSpeak NG's program writes: the language, the name
/// and the file of each voice. Its names have `_` where they have a blank.
fn list(which: &str) -> Result<Vec<(String, String, String)>, String> {
    let done = helper::output(Command::new(PROGRAM).arg(which), helper::LISTED_WITHIN);
    let done = done.map_err(|e| format!("eSpeak NG's program ({PROGRAM}) cannot be run: {e}"))?;
    if !done.status.success() {
        return Err(format!("eSpeak NG's program could not list its voices ({})", done.status));
    }
    let text = String::from_utf8_lossy(&done.stdout);
    Ok(text
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split_whitespace().skip(1);
            let (language, _, name, file) = (fields.next()?, fields.next()?, fields.next()?, fields.next()?);
            Some((language.to_string(), name.replace('_', " "), file.to_string()))
        })
        .collect())
}
