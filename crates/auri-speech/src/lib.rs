//! Auri's speech output.
//!
//! * [`queue`] — Auri's own queue: priorities, supersession, cancellation.
//!   Policy lives here, never in the speech server (see docs/developer/speech-and-sound.md).
//! * [`ssip`] — a backend that talks to Speech Dispatcher over its socket
//!   protocol.
//! * [`voices`] — the voices a synthesizer lists, and the variants taken
//!   out of them.
//! * [`languages`] — an utterance spoken in parts, each in its language.
//! * [`recording`] — a backend that produces no audio and records what would
//!   have been spoken; used by tests and by silent runs.
//!
//! Deciding *what* to say is not done here.

mod backend;
pub mod languages;
pub mod queue;
pub mod recording;
pub mod ssip;
pub mod voices;

pub use backend::{Backend, BackendEvent, EloquenceSettings, ShortenPauses, SpeechError, SpeechSettings, Synthesizer, NVDA_INFLECTION};
pub use languages::{LanguageRun, Mark, Part, PitchRun};
pub use queue::{spawn, voice_key, Fate, Group, Mirrored, Priority, Pronouncing, SpeechEvent, SpeechHandle, Utterance};
