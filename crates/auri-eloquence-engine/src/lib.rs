//! The engine of Eloquence, in safe Rust: a text in, samples and marks out.
//!
//! It is a translation of [OpenEVV](https://github.com/Mudb0y/openevv), which wrote IBM's Embedded ViaVoice again in C and
//! is under the MIT licence (`LICENSE-OpenEVV` beside this crate). The names are those of the C source, and so is the order
//! of what is done: a function here is best read beside the one its comment names. An oddity of the original may be part of
//! how it sounds, and stays.
//!
//! The languages and the tables of the synthesizer are data, not in this crate: `eloquence/build.sh` makes them.
//! [`Engine`] is what to use; the memory the rules work in is one checked array of bytes ([`mem::Mem`]).

#![forbid(unsafe_code)]
#![allow(
    non_snake_case,
    clippy::too_many_arguments,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::needless_range_loop,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::manual_range_contains,
    clippy::identity_op
)]

pub mod api;
pub mod bridge;
pub mod delta;
pub mod eci;
pub mod engine;
pub mod flags;
pub mod interp;
pub mod klatt;
pub mod lang;
pub mod machine;
pub mod mem;
pub mod prim;
#[cfg(test)]
mod testing;

pub use api::{Callback, CallbackReturn, Dict, Engine, EngineError, Message};
pub use eci::env_defaults::Defaults;
