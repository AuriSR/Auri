//! Auri's AT-SPI platform integration.
//!
//! Owns the connection to the accessibility bus, announces Auri as an active
//! assistive technology by registering event listeners, receives and
//! normalizes events, and answers the provider trait with deadline-bounded,
//! pipelined queries. All D-Bus and AT-SPI wire details stay inside this
//! crate.
//!
//! Rules this crate enforces (see docs/developer/accessibility-bus.md):
//! * a dedicated task drains the connection at all times;
//! * every call has a deadline, and an application that misses one is failed
//!   fast for a short time instead of being waited on again;
//! * the desktop's "screen reader enabled" setting is never written, and the
//!   enabled flag is never cleared;
//! * text content is fetched only by the text queries of the provider trait,
//!   for the object the caller names, and for the copy of the web page browse
//!   mode is in, which holds the text of its objects in memory and never the
//!   text of a password field. Whether an object's content may be read at all
//!   is the caller's decision: the state owner never asks for a protected one.
//!   Snapshots and events carry no text content.

mod calls;
mod hidden_fields;
pub mod lock;
mod platform;
mod provider;
mod wire;

pub use calls::error_name;
pub use platform::{start, Platform, PlatformConfig, PlatformCounters, PlatformError};
pub use provider::wayland::WaylandDesktop;
pub use provider::AtspiProvider;
