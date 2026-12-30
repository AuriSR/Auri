//! What came to the protocol after its first conversation: the features a
//! client asks for by name, and the pointer, which is one of them.
//!
//! The version of the protocol stays as it is, because either side may be
//! the older one: Auri updates itself, and the helper belongs to the
//! system. A helper from before the features takes a `Hello` that asks for
//! any for malformed and ends the connection. The client then says `Hello`
//! again on a new connection and asks for nothing, which is the message
//! that helper knows. A helper that knows the features never speaks of them
//! to a client that did not ask.

use std::time::Duration;

/// A set of features, a bit for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Features(u32);

impl Features {
    /// None of them: the conversation as it first was.
    pub const NONE: Features = Features(0);
    /// The helper moves and clicks the pointer for the client
    /// ([`ClientMessage::Point`](crate::ClientMessage::Point)).
    pub const POINTER: Features = Features(1);
    /// The helper tells the keyboards other programs made from those that
    /// are left alone for another reason
    /// ([`DeviceState::Program`](crate::DeviceState::Program)).
    pub const PROGRAMS: Features = Features(2);
    /// Every feature there is.
    pub const ALL: Features = Features(3);

    /// The set with these bits, known or not: a newer client may ask for
    /// what this helper has never heard of.
    pub const fn from_bits(bits: u32) -> Features {
        Features(bits)
    }

    /// Its bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// What is in both sets.
    #[must_use]
    pub const fn and(self, other: Features) -> Features {
        Features(self.0 & other.0)
    }

    /// Whether everything in `other` is in this set.
    pub const fn has(self, other: Features) -> bool {
        self.0 & other.0 == other.0
    }
}

/// The name of the helper's virtual pointing device.
pub const POINTER_NAME: &str = "Auri virtual pointer";
/// The far end of both axes of the virtual pointing device: 0 is the left
/// and the upper edge of the whole desktop, this the right and the lower.
pub const POINTER_MAX: u16 = u16::MAX;
/// What the client may do with the pointer in a second, over time. Letting
/// go of a button is not counted.
pub const POINT_PER_SECOND: u32 = 100;
/// What it may do with it at once.
pub const POINT_BURST: u32 = 200;
/// The time between two changes of the buttons that a client keeps: the
/// desktop takes a button that changes again within 25 milliseconds for a
/// worn switch, and drops the change.
pub const BUTTON_GAP: Duration = Duration::from_millis(35);

/// A button of the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Button {
    /// The left one.
    Left,
    /// The right one.
    Right,
    /// The middle one.
    Middle,
}

/// A direction the wheel is turned in, by one notch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Away from the user: what is above comes into view.
    Up,
    /// Towards the user.
    Down,
    /// What is to the left comes into view.
    Left,
    /// What is to the right comes into view.
    Right,
}

/// Something to do with the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Point {
    /// Put it at a place of the whole desktop.
    MoveTo {
        /// From the left edge (0) to the right one ([`POINTER_MAX`]).
        x: u16,
        /// From the upper edge (0) to the lower one ([`POINTER_MAX`]).
        y: u16,
    },
    /// Press or release a button.
    Button {
        /// Which.
        button: Button,
        /// Down, or up.
        pressed: bool,
    },
    /// Turn the wheel by one notch.
    Wheel {
        /// Where to.
        direction: Direction,
    },
}

/// What became of something the client wanted done with the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pointed {
    /// It is done.
    Done,
    /// The helper is not capturing for the client.
    NotCapturing,
    /// The desktop is still being given time to take up the pointing device.
    NotReady,
    /// There is no pointing device: the client did not ask for the feature,
    /// or the device could not be made or written.
    Unavailable,
    /// Too much came too fast.
    TooMany,
    /// The button is down already, or up already.
    Refused,
}
