//! Auri's program that speaks with Eloquence's library
//! (auri-eloquence-voice, built beside Auri), and where that library is.
//! It is not Auri's to give: whoever wants it installs it.
//!
//! Each message is spoken by a program of its own, so that speech stops the
//! moment it is let go, whatever the library is doing, and a text that
//! crashes the library costs that message only. One is kept started for the
//! next message, with the language and the user's dictionaries loaded: it
//! speaks some 3 milliseconds after it is told what.

use crate::languages::{self, Language, PRESETS};
use crate::scale::{self, engine, Params, Presets, Voice, PARAMS};
use crate::text::{pieces, Piece};
use auri_espeak::helper::{self, Health};
use auri_espeak::player::{Spoken, Stopped, Synth};
use auri_speech::Mark;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

const PROGRAM: &str = "auri-eloquence-voice";
/// Its name in the log.
const WHO: &str = "Eloquence";
/// Names the library, where it is none of the places it is looked for in.
pub const LIBRARY: &str = "AURI_ELOQUENCE_LIBRARY";
/// The names the library is installed by.
const NAMES: [&str; 2] = ["libeci.so.1", "libeci.so"];
/// Where a system keeps its libraries.
const SYSTEM: [&str; 7] = [
    "/usr/local/lib",
    "/usr/local/lib64",
    "/usr/lib",
    "/usr/lib64",
    "/usr/lib/x86_64-linux-gnu",
    "/usr/lib/aarch64-linux-gnu",
    "/run/current-system/sw/lib",
];

/// That it did not start was said, and it has not started since: said once, not for every message.
static NOT_STARTED: AtomicBool = AtomicBool::new(false);

/// Eloquence's library: the one [`LIBRARY`] names, or else the first there is
/// in the user's own folder (`~/.local/share/auri/eloquence`), beside Auri,
/// and where the system keeps libraries.
fn library() -> Option<PathBuf> {
    let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(named) = env(LIBRARY) {
        return Some(named).filter(|p| p.is_file());
    }
    let data = env("XDG_DATA_HOME").filter(|d| d.is_absolute()).or_else(|| env("HOME").map(|home| home.join(".local/share")));
    let own = data.map(|d| d.join("auri/eloquence"));
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("../lib/auri")));
    let paths = std::env::var_os("LD_LIBRARY_PATH").map(|p| std::env::split_paths(&p).filter(|d| d.is_absolute()).collect::<Vec<_>>());
    let places = own.into_iter().chain(beside).chain(paths.into_iter().flatten()).chain(SYSTEM.map(PathBuf::from));
    places.flat_map(|dir| NAMES.map(|name| dir.join(name))).find(|p| p.is_file())
}

/// The program and the library; why Eloquence cannot speak without one of them.
fn found() -> Result<(PathBuf, PathBuf), String> {
    let program = helper::program(PROGRAM, env!("AURI_ELOQUENCE_VOICE_BUILT")).ok_or(format!("Auri's program {PROGRAM} is not installed"))?;
    let library = library().ok_or("Eloquence's library (libeci.so.1) is not installed")?;
    Ok((program, library))
}

/// Whether Eloquence is installed. Nothing of it is run.
pub(crate) fn installed() -> bool {
    found().is_ok()
}

/// The voices of the library, as it tells them; why there are none.
pub(crate) fn listed() -> Result<Presets, String> {
    let (program, library) = found()?;
    let done = helper::output(Command::new(&program).arg(&library).arg("list"), helper::LISTED_WITHIN);
    let done = done.map_err(|e| format!("{} could not list the voices of {}: {e}", program.display(), library.display()))?;
    if !done.status.success() {
        let why = String::from_utf8_lossy(&done.stderr);
        return Err(format!("Eloquence's library {} cannot be used ({}): {}", library.display(), done.status, why.trim()));
    }
    let presets = parsed(&String::from_utf8_lossy(&done.stdout));
    if presets.languages().next().is_none() {
        return Err(format!("Eloquence's library {} has none of the languages Auri knows", library.display()));
    }
    Ok(presets)
}

/// A line for each voice: its language, its number, its parameters.
fn parsed(listed: &str) -> Presets {
    let mut presets = Presets::default();
    for line in listed.lines() {
        let numbers: Vec<i64> = line.split_whitespace().map_while(|n| n.parse().ok()).collect();
        let [language, preset, params @ ..] = numbers.as_slice() else { continue };
        let Some(language) = u32::try_from(*language).ok().and_then(languages::by_id) else { continue };
        let (Ok(preset @ 1..=PRESETS_LAST), true) = (usize::try_from(*preset), params.len() == PARAMS) else { continue };
        let mut own: Params = [0; PARAMS];
        for (to, from) in own.iter_mut().zip(params) {
            *to = i32::try_from(*from).unwrap_or(0).clamp(0, 250);
        }
        let at = presets.0.iter().position(|(id, _)| *id == language.id).unwrap_or_else(|| {
            presets.0.push((language.id, [own; PRESETS.len()]));
            presets.0.len() - 1
        });
        presets.0[at].1[preset - 1] = own;
    }
    presets
}
const PRESETS_LAST: usize = PRESETS.len();

/// A dictionary of the user's: which of the three kinds the library has, the
/// file, and its time and size, by which one that changed is told.
type Dictionary = (u32, PathBuf, Option<SystemTime>, u64);

/// The dictionaries of `language` in `folder`, by the names Eloquence's users
/// give them, whatever their case: `enumain.dic` (words), `enuroot.dic`
/// (roots of words) and `enuabbr.dic` (abbreviations) for US English.
fn dictionaries(folder: Option<&Path>, language: &Language) -> Vec<Dictionary> {
    let Some(entries) = folder.and_then(|f| std::fs::read_dir(f).ok()) else { return Vec::new() };
    let wanted = [("main", 0), ("root", 1), ("abbr", 2)].map(|(kind, volume)| (format!("{}{kind}.dic", language.code), volume));
    let volume = |name: &str| wanted.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, volume)| *volume);
    let mut found: Vec<Dictionary> = entries
        .flatten()
        .filter_map(|entry| {
            let volume = volume(entry.file_name().to_str()?)?;
            let about = std::fs::metadata(entry.path()).ok().filter(|m| m.is_file())?;
            Some((volume, entry.path(), about.modified().ok(), about.len()))
        })
        .collect();
    found.sort();
    found.dedup_by_key(|(volume, ..)| *volume);
    found
}

/// What the program is told before there is a message.
#[derive(Clone, PartialEq, Eq)]
struct Ready {
    language: u32,
    dictionaries: Vec<Dictionary>,
}

/// Eloquence's library, through Auri's program for it.
pub(crate) struct Library {
    program: PathBuf,
    library: PathBuf,
    /// Where the user's dictionaries are.
    folder: Option<PathBuf>,
    /// The one started for the next message.
    next: Mutex<Option<(Ready, Waiting)>>,
    /// Dictionaries nothing could be spoken with: left out until one of them changes.
    left_out: Mutex<Vec<Dictionary>>,
    health: Arc<Health>,
}

/// A program that waits for its message; let go, it is stopped.
struct Waiting(Option<Child>);

impl Drop for Waiting {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Library {
    pub(crate) fn find(folder: Option<PathBuf>) -> Result<Library, String> {
        let (program, library) = found()?;
        tracing::info!(library = %library.display(), "Eloquence speaks through this library");
        Ok(Library { program, library, folder, next: Mutex::default(), left_out: Mutex::default(), health: Arc::default() })
    }

    /// The program started, told what `ready` says.
    fn start(&self, ready: &Ready) -> Option<Waiting> {
        let mut command = Command::new(&self.program);
        command.arg(&self.library).arg("speak");
        let mut child = helper::started(command, &NOT_STARTED, WHO)?;
        let mut told = Told::default();
        told.set(engine::ANNOTATIONS, 1);
        told.set(engine::LANGUAGE, ready.language);
        for (volume, path, ..) in &ready.dictionaries {
            told.dictionary(*volume, path);
        }
        child.stdin.as_mut()?.write_all(&told.0).ok()?;
        Some(Waiting(Some(child)))
    }

    /// The program that waits, where it is ready for this message and still there.
    fn waiting(&self, ready: &Ready) -> Option<Waiting> {
        let kept = self.next.lock().ok()?.take();
        let (_, mut waiting) = kept.filter(|(its, _)| its == ready)?;
        waiting.0.as_mut()?.try_wait().ok()?.is_none().then_some(waiting)
    }

    /// The program that speaks the message `told`: the one that waits, or one started for it.
    fn speaking(&self, ready: &Ready, told: &[u8]) -> Option<Child> {
        // Its input closed, it speaks.
        let hand = |mut waiting: Waiting| {
            let input = waiting.0.as_mut()?.stdin.take()?;
            helper::hand(input, told.to_vec()).then(|| waiting.0.take()).flatten()
        };
        self.waiting(ready).and_then(hand).or_else(|| self.start(ready).and_then(hand))
    }

    /// The user's dictionaries of `language`, but for those nothing could be spoken with.
    fn dictionaries(&self, language: &Language) -> Vec<Dictionary> {
        let found = dictionaries(self.folder.as_deref(), language);
        let left_out = self.left_out.lock().is_ok_and(|out| !found.is_empty() && *out == found);
        if left_out { Vec::new() } else { found }
    }

    /// The message `told` spoken without the dictionaries of `ready`, with
    /// which no sound came of it. Where some comes now, they are at fault.
    fn without(&self, mut ready: Ready, told: &[u8], stopped: &Stopped) -> Option<Spoken> {
        let at_fault = std::mem::take(&mut ready.dictionaries);
        let spoken = helper::spoken(WHO, self.speaking(&ready, told)?, stopped, &self.health)?;
        tracing::warn!("Eloquence does not speak with the user's dictionaries, and leaves them out until they change");
        if let Ok(mut left_out) = self.left_out.lock() {
            *left_out = at_fault;
        }
        Some(spoken)
    }
}

impl Synth<Voice> for Library {
    fn speak(&self, text: &str, marks: &[Mark], voice: &Voice, stopped: &Stopped) -> Spoken {
        let ready = Ready { language: voice.language.id, dictionaries: self.dictionaries(voice.language) };
        let told = message(text, marks, voice);
        let child = self.speaking(&ready, &told);
        if let Ok(mut next) = self.next.lock() {
            *next = self.start(&ready).map(|waiting| (ready.clone(), waiting));
        }
        let spoken = child.and_then(|c| helper::spoken(WHO, c, stopped, &self.health));
        let again = || (!ready.dictionaries.is_empty() && !stopped.now()).then(|| self.without(ready, &told, stopped)).flatten();
        spoken.or_else(again).unwrap_or_else(|| Spoken { rate: 11025, samples: Box::new(std::iter::empty()) })
    }

    fn health(&self) -> Option<Arc<Health>> {
        Some(self.health.clone())
    }
}

/// What the program is told for a message.
fn message(text: &str, marks: &[Mark], voice: &Voice) -> Vec<u8> {
    let own = &voice.own;
    let mut told = Told::default();
    told.set(engine::RATE, scale::sample_rate(own.sample_rate));
    told.set(engine::WIDEBAND, own.wideband.into());
    told.set(engine::ABBREVIATIONS_OFF, (!own.abbreviations).into());
    told.set(engine::PAUSES, scale::pauses(own.shorten_pauses));
    told.preset(voice.preset);
    // Its gender (0) stays its own.
    for (which, value) in voice.params.iter().enumerate().skip(1) {
        told.parameter(which as u32, *value);
    }
    // On its own, before the text: an annotation takes effect with what follows it.
    told.text(if own.phrase_prediction { b"`pp1 " } else { b"`pp0 " });
    for piece in pieces(text, marks, voice.language.written, own.voice_tags) {
        match piece {
            Piece::Text(text) => told.text(&text),
            Piece::Mark(mark) => told.mark(mark),
        }
    }
    told.0
}

/// What the program is told, as it reads it (see its source).
#[derive(Default)]
struct Told(Vec<u8>);

impl Told {
    fn number(&mut self, n: u32) {
        self.0.extend(n.to_le_bytes());
    }
    fn tagged(&mut self, tag: u8, numbers: &[u32]) {
        self.0.push(tag);
        numbers.iter().for_each(|n| self.number(*n));
    }
    fn set(&mut self, which: u32, value: u32) {
        self.tagged(b'P', &[which, value]);
    }
    fn preset(&mut self, preset: u32) {
        self.tagged(b'C', &[preset]);
    }
    fn parameter(&mut self, which: u32, value: i32) {
        self.tagged(b'V', &[which, value as u32]);
    }
    fn mark(&mut self, mark: u32) {
        self.tagged(b'M', &[mark]);
    }
    fn text(&mut self, text: &[u8]) {
        self.tagged(b'T', &[text.len() as u32]);
        self.0.extend(text);
    }
    fn dictionary(&mut self, volume: u32, path: &Path) {
        use std::os::unix::ffi::OsStrExt;
        let path = path.as_os_str().as_bytes();
        self.tagged(b'D', &[volume, path.len() as u32]);
        self.0.extend(path);
    }
}

#[cfg(test)]
#[path = "program_tests.rs"]
mod tests;
