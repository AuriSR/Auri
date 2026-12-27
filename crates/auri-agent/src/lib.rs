//! Auri Agent: a language model that works in the window in front for the
//! user. It reads the window as Auri reads it, and acts in it through Auri.
//!
//! This crate is the part that knows models and nothing of the screen
//! reader: the providers ([`anthropic`], [`openai`], [`gemini`], [`ollama`]),
//! the tools a model is given ([`tools`]), the window as a model is told of
//! it ([`screen`]), when the user is asked first ([`policy`]), the task
//! itself ([`engine`]), and where the API keys are kept ([`keyring`]). What
//! the tools are done with is behind [`host::Host`]; Auri is that host.
//!
//! Nothing here speaks to the user: the words are Auri's (`auri-i18n`).
//! Nothing here writes a key, a request or what is on the screen to a log.

pub mod anthropic;
pub mod compact;
pub mod engine;
pub mod error;
pub mod gemini;
pub mod host;
pub mod http;
pub mod keyring;
pub mod message;
pub mod model;
pub mod ollama;
pub mod openai;
pub mod policy;
pub mod prompt;
pub mod provider;
pub mod screen;
pub mod tools;

pub use engine::{run, Conversation, Outcome, Settings};
pub use error::{ErrorKind, ModelError};
pub use host::{Blocked, Cancel, Focused, Host, Line, Pending, Shot, Verdict, With};
pub use message::{Effort, Image, Message, Usage};
pub use model::{Model, Remote};
pub use policy::{Permission, Reason};
pub use provider::Provider;
pub use screen::{Element, Screen};
pub use tools::{Abilities, Action, Button, Place};
