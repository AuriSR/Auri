//! Auri's key helper (docs/developer/keyboard-input.md), as a library so that all of it can be
//! tested: the binaries only put the parts together.
//!
//! * [`core`] — the rules of the protocol, with no I/O in them.
//! * [`devices`] — the keyboards of the seat and the virtual keyboard.
//! * [`admission`] — who may be served, and whether their session is in
//!   front.
//! * [`server`] — the socket and the one loop that carries out what the
//!   core decides.
//! * [`bench`] — a device layer made of a socket instead of keyboards, for
//!   tests on a machine whose keyboards may not be touched.
//! * [`service`] — what the helper owes the service manager, and the watch
//!   kept on its own loop.
//! * [`cli`] — what the two binaries have in common.

pub mod admission;
pub mod axes;
pub mod bench;
pub mod cli;
pub mod core;
pub mod devices;
pub mod server;
pub mod service;
