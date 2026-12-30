//! The protocol between Auri and its key helper, `auri-inputd`
//! (docs/developer/keyboard-input.md). This crate is the whole of it: both sides are written from
//! what is here.
//!
//! # Why a helper
//!
//! In a Wayland session no program may see the keys typed into another, and
//! the compositors' own keyboard interfaces for screen readers admit one
//! named screen reader only. What works everywhere is below the compositor:
//! the helper, a small system service that is not root, takes the keyboards
//! of the seat for itself (an exclusive grab of each input device), asks
//! Auri about every key that is pressed, and types the keys that are not
//! Auri's on a virtual keyboard of its own, which the compositor reads as
//! any keyboard. A key Auri keeps never reaches the compositor.
//!
//! # The connection
//!
//! The helper listens on a Unix stream socket, [`SOCKET_PATH`]. A message is
//! one frame: a byte that says how many bytes follow (1 to 255), then the
//! type of the message in one byte, then its fields, integers little-endian
//! and packed. A message that ends in text has the text, UTF-8, in the rest
//! of the frame. Types below 0x80 are the client's, the others the helper's.
//! A frame that is not a message of the side that sent it is malformed: the
//! helper ends the connection over one, and lets go of everything.
//!
//! # The conversation
//!
//! 1. The client connects and sends [`ClientMessage::Hello`] within
//!    [`HELLO_TIMEOUT`]. The helper checks who is calling (the credentials
//!    of the peer, the login manager's word that its session is the one in
//!    front on the seat, and the policy for [`POLKIT_ACTION`]) and answers
//!    [`HelperMessage::Welcome`], or [`HelperMessage::Goodbye`] and closes.
//!    One client is served at a time.
//! 2. From then on the client sends something at least every
//!    [`HEARTBEAT_INTERVAL`], a `Heartbeat` when it has nothing else to
//!    say, which the helper answers with the same count. After
//!    [`HEARTBEAT_TIMEOUT`] of silence the helper lets go of everything and
//!    says `Goodbye` ([`Goodbye::Silent`]).
//! 3. `Start` asks the helper to capture. It makes its virtual keyboard,
//!    gives the desktop [`VIRTUAL_SETTLE`] to take it up, and then takes
//!    every keyboard of the seat as soon as none of its keys is down,
//!    telling the client of each with `Device`. `Locks` says which lock
//!    lights are on, at once and whenever they change: the lights of the
//!    keyboards that are held, which the desktop sets as it sets them
//!    without the helper.
//! 4. Every press, release and repeat read from a keyboard that is held
//!    comes to the client as `Key`, in the order read. A press asks for a
//!    verdict ([`HelperMessage::Key::asks`]): the client answers `Verdict`,
//!    keep or pass. A release and a repeat ask nothing: they are kept when
//!    their press was kept and passed when it was passed. A press goes on
//!    the virtual keyboard only once every press read before it is decided,
//!    so what the application gets is in the order typed. The release of a
//!    modifier keeps its place in that order too; any other release goes
//!    out as soon as its own press has, so that a key that is let go of is
//!    never held down for the desktop to repeat. A press not answered
//!    within [`VERDICT_TIMEOUT`] is passed on and `Expired` says so; a
//!    client that leaves presses unanswered for [`UNANSWERED_SPAN`] is
//!    dropped ([`Goodbye::Unanswered`]).
//! 5. `Emit` asks the helper to type a key on its virtual keyboard: for a
//!    key that Auri kept for a command and that is the application's after
//!    all. The helper types only while it captures for the client, only
//!    keys of a keyboard ([`keys::may_be_typed`]), and no faster than
//!    [`EMIT_PER_SECOND`]. `Emitted` answers each.
//! 6. `Point` asks the helper to do something with the pointer, on a
//!    virtual pointing device beside the virtual keyboard. The device is
//!    there only for a client that asked for it in its `Hello` (see
//!    [`Features`]), and works from [`VIRTUAL_SETTLE`] after it was made.
//!    The same holds as for `Emit`: only while the helper captures for the
//!    client, and no faster than [`POINT_PER_SECOND`]. `Pointed` answers
//!    each. A button that is down goes up whenever the helper lets go.
//! 7. `Stop` asks the helper to let go, which `Released`
//!    ([`Released::Stopped`]) confirms. `Released`, for whatever reason,
//!    means that the helper holds no keyboard any more and that every key
//!    it had down on its virtual keyboard is up, and every button of the
//!    pointer: the client takes every key as up. After [`Released::Background`] and [`Released::Sleep`] the
//!    helper captures again by itself when the session is in front again;
//!    after any other reason only on a new `Start`.
//!
//! # What keeps the keyboard the user's
//!
//! * The emergency chord, both Shift keys and Escape held together
//!   ([`keys::EMERGENCY`]), is read by the helper itself before anything
//!   else is done with a key. It lets go of every keyboard and says
//!   `Released` ([`Released::Emergency`]). A client must not ask it to
//!   start again by itself: only when the user asks for it.
//! * The helper lets go when the client is gone, silent, wrong or does not
//!   answer, when the session is no longer in front (another console, the
//!   login screen, a lock that takes the seat), before the machine sleeps,
//!   and when its virtual keyboard fails.
//! * Whenever it lets go, the presses still waiting for a verdict are
//!   passed on first, in the order typed, each as a press and its release,
//!   while the modifiers held with them are still down (a modifier that
//!   waits itself goes down and stays down for the keys typed under it),
//!   so that nothing typed is lost and Control+C does not arrive as a c;
//!   after the emergency chord they are dropped instead. Then every key
//!   that is down on the virtual keyboard is released, and only then are
//!   the keyboards given back.
//! * The kernel gives the keyboards back when the helper's process ends,
//!   however it ends.

#![deny(missing_docs)]

use std::time::Duration;

mod features;
pub mod keys;

pub use features::{Button, Direction, Features, Point, Pointed, BUTTON_GAP, POINTER_MAX, POINTER_NAME, POINT_BURST, POINT_PER_SECOND};

/// Where the helper listens.
pub const SOCKET_PATH: &str = "/run/auri-inputd/socket";
/// The environment variable that names another socket, for tests.
pub const SOCKET_ENV: &str = "AURI_INPUTD_SOCKET";
/// The one version of the protocol there is.
pub const PROTOCOL_VERSION: u16 = 1;
/// The action the policy is asked about before a client is served. The
/// policy file must name the helper's user as the owner of the action: the
/// helper is not root, and is told about another user's process only then.
pub const POLKIT_ACTION: &str = "org.auri.inputd.capture";
/// The name of the helper's virtual keyboard.
pub const VIRTUAL_NAME: &str = "Auri virtual keyboard";

/// How long a client has to say `Hello` after it connects.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a press waits for its verdict before it is passed on. Auri
/// answers from what it already knows, in well under a millisecond: this
/// is for a client that hangs, and short enough that typing through one is
/// still typing.
pub const VERDICT_TIMEOUT: Duration = Duration::from_millis(100);
/// How often the client says something.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(500);
/// The silence after which the helper lets go.
pub const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(2);
/// A client is dropped when presses went unanswered over this long: from
/// the first press that was passed on at its bound to the latest, with no
/// press answered in time in between.
pub const UNANSWERED_SPAN: Duration = Duration::from_secs(1);
/// The time the desktop is given to take up the virtual keyboard before
/// any keyboard is taken.
pub const VIRTUAL_SETTLE: Duration = Duration::from_secs(1);
/// Keys the client may have typed for it in a second, over time.
pub const EMIT_PER_SECOND: u32 = 100;
/// Keys it may have typed at once.
pub const EMIT_BURST: u32 = 200;

/// The most bytes after the length byte of a frame.
pub const MAX_FRAME: usize = 255;
/// The most bytes of text in a message.
pub const MAX_TEXT: usize = 200;

/// What the client says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientMessage {
    /// The first message: the version of the protocol the client speaks.
    Hello {
        /// [`PROTOCOL_VERSION`].
        version: u16,
        /// What it asks for. With [`Features::NONE`] the message is the one
        /// that every helper knows.
        features: Features,
    },
    /// Capture the keyboards.
    Start,
    /// Let go of them.
    Stop,
    /// The answer to a press.
    Verdict {
        /// The press it answers.
        seq: u32,
        /// The key is Auri's: it does not reach the application.
        keep: bool,
    },
    /// The client is alive.
    Heartbeat {
        /// Sent back as it is.
        count: u32,
    },
    /// Type a key on the virtual keyboard.
    Emit {
        /// Sent back in the answer.
        tag: u32,
        /// The key, by its code in the kernel.
        code: u16,
        /// Down, or up.
        pressed: bool,
    },
    /// Do something with the pointer ([`Features::POINTER`]).
    Point {
        /// Sent back in the answer.
        tag: u32,
        /// What.
        act: Point,
    },
}

/// What the helper says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelperMessage {
    /// The client is served.
    Welcome {
        /// The version the helper speaks.
        version: u16,
        /// [`VERDICT_TIMEOUT`], in milliseconds.
        verdict_ms: u16,
        /// [`HEARTBEAT_INTERVAL`], in milliseconds.
        heartbeat_ms: u16,
        /// [`HEARTBEAT_TIMEOUT`], in milliseconds.
        silence_ms: u16,
        /// What it grants of the features the client asked for. A client
        /// that asked for none is told of none.
        features: Features,
    },
    /// The helper ends the connection.
    Goodbye {
        /// Why.
        reason: Goodbye,
        /// More about it, for a log: never a key.
        text: String,
    },
    /// A keyboard of the seat, and what the helper does with it.
    Device {
        /// The number the helper gave it, in every `Key` read from it.
        id: u32,
        /// What became of it.
        state: DeviceState,
        /// Its name.
        name: String,
    },
    /// A key changed on a keyboard that is held.
    Key {
        /// Counts the keys sent to this client, from 1.
        seq: u32,
        /// The keyboard it was read from.
        device: u32,
        /// The key, by its code in the kernel.
        code: u16,
        /// What happened to it.
        value: KeyValue,
        /// A press that waits for a verdict.
        asks: bool,
    },
    /// The lock lights.
    Locks {
        /// Num Lock is on.
        num: bool,
        /// Caps Lock is on.
        caps: bool,
        /// Scroll Lock is on.
        scroll: bool,
    },
    /// A press was passed on unanswered, at its bound.
    Expired {
        /// The press.
        seq: u32,
    },
    /// The helper holds no keyboard any more.
    Released {
        /// Why.
        reason: Released,
    },
    /// The answer to the client's heartbeat.
    Heartbeat {
        /// As it came.
        count: u32,
    },
    /// The answer to `Emit`.
    Emitted {
        /// As it came.
        tag: u32,
        /// What became of the key.
        outcome: Emitted,
    },
    /// The answer to `Point`.
    Pointed {
        /// As it came.
        tag: u32,
        /// What became of it.
        outcome: Pointed,
    },
}

/// What happened to a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyValue {
    /// It went up.
    Release,
    /// It went down.
    Press,
    /// It is held down, and the keyboard repeats it.
    Repeat,
}

/// What the helper does with a keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceState {
    /// Its keys come to the client.
    Held,
    /// The helper leaves it alone (it is no plain keyboard, or it is made
    /// by another program): keys typed on it do not come to the client.
    Ignored,
    /// Another program holds it.
    Busy,
    /// It is gone, or let go of.
    Gone,
    /// The helper leaves it alone because another program made it. Said
    /// only to a client that asked for [`Features::PROGRAMS`], `Ignored` to
    /// any other.
    Program,
}

/// Why the helper ends the connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Goodbye {
    /// The client speaks a version the helper does not.
    Version,
    /// The client may not be served: its session is not the one in front,
    /// or the policy says no.
    Refused,
    /// Another client is served.
    Busy,
    /// A client of the session in front took this one's place.
    Replaced,
    /// The client said nothing for [`HEARTBEAT_TIMEOUT`].
    Silent,
    /// The client sent what is no message.
    Malformed,
    /// The client left presses unanswered for [`UNANSWERED_SPAN`].
    Unanswered,
    /// The helper is stopping.
    Shutdown,
    /// Something failed in the helper.
    Failed,
}

/// Why the helper let go of the keyboards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Released {
    /// The client asked it to.
    Stopped,
    /// The emergency chord was pressed.
    Emergency,
    /// The session is not in front. Capture comes back with it.
    Background,
    /// The machine is going to sleep. Capture comes back after it.
    Sleep,
    /// The virtual keyboard could not be made or written.
    VirtualKeyboard,
    /// Something failed in the helper.
    Failed,
}

/// What became of a key the client asked to have typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Emitted {
    /// It is on the virtual keyboard.
    Out,
    /// The helper is not capturing for the client.
    NotCapturing,
    /// The helper does not type that key, or not now.
    RefusedKey,
    /// Too many came too fast.
    TooMany,
}

/// A frame that is no message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not a message of the key helper's protocol")
    }
}

impl std::error::Error for Malformed {}

#[path = "frame.rs"]
mod frame;
pub use frame::Frames;

/// The socket the helper listens on: [`SOCKET_PATH`], or what
/// [`SOCKET_ENV`] names.
pub fn socket_path() -> std::path::PathBuf {
    std::env::var_os(SOCKET_ENV).filter(|p| !p.is_empty()).map_or_else(|| SOCKET_PATH.into(), Into::into)
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
