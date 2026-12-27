//! Remote Access: controlling another computer, or being controlled, with
//! NVDA's protocol, so that Auri and NVDA (on Windows, or on Linux) control
//! each other and Auri controls Auri.
//!
//! * [`protocol`]: kinds of message, roles, addresses, links, keys.
//! * [`message`]: messages as lines, written and read.
//! * [`speech`]: speech sequences between computers.
//! * [`keys`]: keys as the Windows keyboard hook names them, and evdev codes.
//! * [`tls`]: certificates checked, trusted by fingerprint, made for a server.
//! * [`client`]: a connection to a server, kept.
//! * [`relay`]: a server hosted on this computer.
//! * [`session`]: what a computer of a session does, without the network.
//! * [`braille`]: braille shared: cells one way, the display's keys the other.

pub mod braille;
pub mod client;
pub mod keys;
mod lines;
pub mod message;
pub mod protocol;
pub mod relay;
pub mod session;
pub mod speech;
pub mod tls;

pub use braille::BrailleGesture;
pub use client::{Connection, Event, Target};
pub use message::{Incoming, Peer};
pub use protocol::{Link, Mode, SERVER_PORT};
pub use session::{Action, Cue, Notice, Session};
pub use tls::{Identity, Trust};
