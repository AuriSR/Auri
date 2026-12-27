//! Write add-ons for the Auri screen reader.
//!
//! An add-on is a small program. Auri starts it, tells it when one of its
//! commands is asked for and when something it listens for happens, and the
//! add-on answers by asking Auri to speak, to show braille, to play a tone,
//! or to tell it what has the focus. The add-on never touches the screen or
//! the keyboard itself, and when it fails Auri goes on without it.
//!
//! ```no_run
//! use auri_addon::{Addon, Command};
//!
//! fn main() -> std::process::ExitCode {
//!     // The state every handler is given: here, how often the key was pressed.
//!     Addon::new(0u32)
//!         .command(Command::new("hello", "Say hello").gesture("auri+shift+h"), |count, auri, _press| {
//!             *count += 1;
//!             auri.say(&format!("Hello, {} times", count));
//!         })
//!         .run()
//! }
//! ```
//!
//! Beside the program an add-on has a manifest, `addon.toml`, which names it
//! and says what it asks to be allowed (see [`proto::permission`]). `auri
//! addon new` makes both, `auri addon pack` makes the file others install.
//!
//! Standard output belongs to the conversation with Auri: write what you
//! want to see while developing with [`Auri::log`] or to standard error,
//! which Auri puts into its log.

mod auri;
mod builder;
mod listen;
mod more;
mod reach;
pub mod proto;
mod runtime;

pub use auri::{Auri, Error};
pub use builder::{Addon, Command, Press, Setting};
pub use builder::{Installing, Speech};
pub use proto::{Bounds, DialogAnswer, Object, SayPriority, SpeechRule, Status, TextAnswer, TextPart};

#[cfg(test)]
mod tests;
