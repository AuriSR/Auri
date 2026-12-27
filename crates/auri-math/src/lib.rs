//! Mathematics, read as NVDA reads it: MathML turned into speech and into
//! braille, and moving inside a formula, all with MathCAT, the library NVDA
//! uses.
//!
//! MathCAT keeps everything (its rules, its preferences, the formula and the
//! place in it) for the thread it is called on, and loading its rules takes
//! a while. It is called on threads of its own, started when first asked for
//! something: one reads the formulas of a page, the other holds the formula
//! the user moves in, whose place reading another formula would lose.

use std::collections::HashMap;
use std::sync::{mpsc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::oneshot;

mod worker;
use worker::{run, Job};

/// How long an answer is waited for. What asks goes on without one: the
/// formula is read by its letters and signs then. The rules are loaded for
/// the first formula, which takes most of a second on a slow machine.
const ANSWER: Duration = Duration::from_secs(3);
/// Formulas kept as they were read: reading goes back and forth over the same ones.
const KEPT: usize = 512;
/// The longest formula that is kept, in bytes of its MathML: a page full of
/// long ones does not fill the memory.
const MAX_KEPT: usize = 16_000;
/// The longest formula that is read, in bytes of its MathML.
const MAX_MATHML: usize = 200_000;

/// MathCAT did not give what it was asked for.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MathError {
    #[error("MathCAT did not answer in time")]
    Timeout,
    #[error("the thread of MathCAT is not running")]
    Stopped,
    #[error("the formula is too long")]
    TooLong,
    /// MathCAT's own words, cut short: they may hold the whole formula.
    #[error("MathCAT: {0}")]
    Engine(String),
}

/// MathCAT's preferences that Auri sets, by MathCAT's own names and values.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Preferences {
    /// The language of the words, one of [`language_for`].
    pub language: String,
    /// `ClearSpeak`, `SimpleSpeak`.
    pub speech_style: String,
    /// `Terse`, `Medium`, `Verbose`.
    pub verbosity: String,
    /// `Enhanced`, `Simple`, `Character`.
    pub navigation_mode: String,
    /// `Terse`, `Medium`, `Verbose`.
    pub navigation_verbosity: String,
    pub auto_zoom_out: bool,
    /// `Nemeth`, `UEB`...
    pub braille_code: String,
}

impl Default for Preferences {
    /// NVDA's defaults.
    fn default() -> Self {
        Preferences {
            language: "en".into(),
            speech_style: "ClearSpeak".into(),
            verbosity: "Medium".into(),
            navigation_mode: "Enhanced".into(),
            navigation_verbosity: "Medium".into(),
            auto_zoom_out: true,
            braille_code: "Nemeth".into(),
        }
    }
}

/// A formula, or a part of it, as it is said and shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Read {
    pub speech: String,
    /// Braille as Unicode cells, in the braille code asked for.
    pub braille: String,
}

/// What a formula, or the part of it the user is on, is copied as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyAs {
    MathMl,
    Latex,
    AsciiMath,
    Speech,
}

/// The languages MathCAT has rules for.
const LANGUAGES: [&str; 15] = ["de", "el", "en", "es", "fi", "fr", "hu", "id", "nb", "pl", "pt", "ru", "sv", "vi", "zh"];

/// The language a formula is said in where `wanted` (a tag such as `de` or
/// `de-AT`) is spoken: that one where MathCAT has rules for it, otherwise
/// English, as NVDA has it.
pub fn language_for(wanted: &str) -> &'static str {
    let start = wanted.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    let start = if start == "no" { "nb".to_string() } else { start };
    LANGUAGES.iter().find(|l| **l == start).copied().unwrap_or("en")
}

type Answer = Result<Read, MathError>;
type Asked = (Job, Preferences, oneshot::Sender<Answer>);

/// A thread MathCAT runs on, started when first asked for something.
struct Worker {
    name: &'static str,
    asks: Mutex<Option<mpsc::Sender<Asked>>>,
}

impl Worker {
    fn new(name: &'static str) -> Worker {
        Worker { name, asks: Mutex::new(None) }
    }

    /// One question and its answer, waited for up to [`ANSWER`]. The
    /// questions are answered in the order they are asked.
    async fn ask(&self, job: Job, preferences: &Preferences) -> Answer {
        let (reply, answer) = oneshot::channel();
        {
            let mut asks = self.asks.lock().unwrap_or_else(PoisonError::into_inner);
            if asks.is_none() {
                let (sender, receiver) = mpsc::channel();
                std::thread::Builder::new().name(self.name.into()).spawn(move || run(receiver)).map_err(|error| {
                    tracing::warn!(%error, "no thread for MathCAT");
                    MathError::Stopped
                })?;
                *asks = Some(sender);
            }
            let sent = asks.as_ref().is_some_and(|s| s.send((job, preferences.clone(), reply)).is_ok());
            if !sent {
                // Started again when next asked.
                *asks = None;
                return Err(MathError::Stopped);
            }
        }
        match tokio::time::timeout(ANSWER, answer).await {
            Ok(Ok(read)) => read,
            Ok(Err(_)) => Err(MathError::Stopped),
            Err(_) => Err(MathError::Timeout),
        }
    }
}

/// Reads formulas, and holds the one the user moves in.
pub struct Math {
    reader: Worker,
    mover: Worker,
    kept: Mutex<HashMap<(String, Preferences), Read>>,
}

impl Default for Math {
    fn default() -> Self {
        Math::new()
    }
}

impl Math {
    /// Nothing is started or loaded until something is asked.
    pub fn new() -> Math {
        Math { reader: Worker::new("auri-math"), mover: Worker::new("auri-math-move"), kept: Mutex::default() }
    }

    /// All of the formula `mathml`.
    pub async fn read(&self, mathml: &str, preferences: &Preferences) -> Answer {
        if mathml.len() > MAX_MATHML {
            return Err(MathError::TooLong);
        }
        let key = (mathml.to_string(), preferences.clone());
        if let Some(read) = self.kept.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
            return Ok(read.clone());
        }
        let read = self.reader.ask(Job::Read(mathml.to_string()), preferences).await?;
        if mathml.len() > MAX_KEPT {
            return Ok(read);
        }
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(key, read.clone());
        Ok(read)
    }

    /// The user starts to move in `mathml`: its first part, as NVDA says it.
    pub async fn open(&self, mathml: &str, preferences: &Preferences) -> Answer {
        if mathml.len() > MAX_MATHML {
            return Err(MathError::TooLong);
        }
        self.mover.ask(Job::Open(mathml.to_string()), preferences).await
    }

    /// One of MathCAT's commands of moving (`MoveNext`, `ZoomIn`...) in the formula opened.
    pub async fn navigate(&self, command: &str, preferences: &Preferences) -> Answer {
        self.mover.ask(Job::Navigate(command.to_string()), preferences).await
    }

    /// The part the user is on, to be copied.
    pub async fn copied(&self, copy_as: CopyAs, preferences: &Preferences) -> Result<String, MathError> {
        self.mover.ask(Job::Copy(copy_as), preferences).await.map(|read| read.speech)
    }
}

#[cfg(test)]
mod tests;
