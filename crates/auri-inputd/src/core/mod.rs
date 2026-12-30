//! The rules of the key helper, as a machine that does nothing by itself.
//!
//! Everything the protocol says (`auri-inputd-proto`) is decided here, and
//! nothing here touches a socket, a device, a bus or a clock: what happened
//! comes in as an [`Input`] with the time it happened at, and what is to be
//! done goes out as a list of [`Action`]s, which the server carries out. So
//! every rule can be tested with a clock that the test moves.
//!
//! * `clients` — who is connected: the greeting, the admission, the one
//!   client that is served, its silence, and what it asks for.
//! * `capture` — the keyboards: when the virtual keyboard is made, when a
//!   keyboard is taken, and what letting go means.
//! * `keys` — the keys of the keyboards that are held: the order they go out
//!   in, the verdicts, and the keys the client has typed for it.
//! * `pointer` — what the client does with the pointer.

mod bucket;
mod capture;
mod clients;
mod keys;
mod pointer;
#[cfg(test)]
mod tests;

use crate::axes::Turn;
use auri_inputd_proto::{ClientMessage, Features, HelperMessage, KeyValue, Point};
use capture::Capture;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// A connection, by the number the server gave it. Never used twice.
pub type ConnId = u64;
/// An input device, by the number the device layer gave it. Never used twice.
pub type DeviceId = u32;

/// The most connections of users not in front that may be waiting to be
/// served at once. The user in front has room of their own besides, which
/// other users, however many they are, cannot fill.
pub const MAX_WAITING: usize = 16;
/// The most of them that may belong to one user, so that one user's programs
/// cannot keep everybody else's from saying hello.
pub const MAX_WAITING_PER_USER: usize = 4;
/// What a client may say between its `Hello` and the helper's `Welcome`: it
/// is kept and answered after the welcome.
pub const MAX_EARLY: usize = 8;
/// The most input devices the helper keeps account of.
pub const MAX_DEVICES: usize = 64;
/// The most presses and modifier releases that wait for a verdict at once.
/// One more, and the oldest press is passed on as if its time were up.
pub const MAX_QUEUE: usize = 128;

/// The times the rules count with. They are the protocol's own, and here
/// only so that a test bench can make the desktop's second shorter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// The time a connection has to say `Hello`.
    pub hello: Duration,
    /// The time the admission of a client may take.
    pub admission: Duration,
    /// The silence after which the client is dropped.
    pub silence: Duration,
    /// The time a press waits for its verdict.
    pub verdict: Duration,
    /// The span of unanswered presses after which the client is dropped.
    pub unanswered: Duration,
    /// The time the desktop is given to take up the virtual keyboard.
    pub settle: Duration,
    /// How long after a keyboard could not be taken, because one of its keys
    /// was down, it is tried again whatever was read from it since.
    pub grab_retry: Duration,
    /// How long after a keyboard was found held by another program it is
    /// tried again.
    pub busy_retry: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            hello: auri_inputd_proto::HELLO_TIMEOUT,
            admission: Duration::from_secs(10),
            silence: auri_inputd_proto::HEARTBEAT_TIMEOUT,
            verdict: auri_inputd_proto::VERDICT_TIMEOUT,
            unanswered: auri_inputd_proto::UNANSWERED_SPAN,
            settle: auri_inputd_proto::VIRTUAL_SETTLE,
            grab_retry: Duration::from_secs(1),
            busy_retry: Duration::from_secs(2),
        }
    }
}

/// What the device layer makes of an input device that has the keys of a
/// keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A plain keyboard: the helper takes it.
    Keyboard,
    /// It has the keys of one, and is left alone all the same: it is also a
    /// pointer.
    Ignored,
    /// It has the keys of one, and is left alone because another program
    /// made it.
    Program,
}

/// What came of taking a keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrabOutcome {
    /// The helper holds it, none of its keys is down, and whatever is read
    /// from it from now on was typed after it was taken.
    Grabbed,
    /// One of its keys is down: it was not taken.
    KeysDown,
    /// Another program holds it.
    Busy,
    /// It is not there any more.
    Gone,
}

/// What the admission says of a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// It may be served.
    Admitted {
        /// Its session is the one in front.
        front: bool,
    },
    /// It may not, and why (for the client's log).
    Refused(String),
    /// Nobody could be asked, and why.
    Failed(String),
}

/// Something that happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A program connected.
    Connected {
        /// The connection.
        conn: ConnId,
        /// The user it runs as.
        uid: u32,
        /// That user is the one whose session is in front on the seat.
        front: bool,
    },
    /// A connection sent a message.
    Message {
        /// The connection.
        conn: ConnId,
        /// What it said.
        message: ClientMessage,
    },
    /// A connection sent what is no message.
    Malformed {
        /// The connection.
        conn: ConnId,
    },
    /// The admission answered about a connection (see [`Action::Admit`]).
    Admission {
        /// The connection.
        conn: ConnId,
        /// The answer.
        answer: Answer,
    },
    /// A connection is over.
    Disconnected {
        /// The connection.
        conn: ConnId,
    },
    /// The session of a connection came to the front, or left it.
    Session {
        /// The connection.
        conn: ConnId,
        /// It is in front.
        front: bool,
    },
    /// The machine is about to sleep, or has woken.
    Sleep {
        /// It is about to sleep.
        coming: bool,
    },
    /// The device layer found an input device with the keys of a keyboard.
    Appeared {
        /// The device.
        device: DeviceId,
        /// Its name.
        name: String,
        /// What it is.
        kind: Kind,
    },
    /// A device is gone.
    Vanished {
        /// The device.
        device: DeviceId,
    },
    /// What came of [`Action::Grab`].
    Grab {
        /// The device.
        device: DeviceId,
        /// What came of it.
        outcome: GrabOutcome,
    },
    /// A key changed on a keyboard, held or not.
    Key {
        /// The keyboard.
        device: DeviceId,
        /// The key.
        code: u16,
        /// What happened to it.
        value: KeyValue,
    },
    /// A wheel or a slider was turned on a keyboard, held or not.
    Turned {
        /// The keyboard.
        device: DeviceId,
        /// Everything that was turned at that moment.
        turns: Vec<Turn>,
    },
    /// The lock lights of the keyboards.
    Lights {
        /// Num Lock is on.
        num: bool,
        /// Caps Lock is on.
        caps: bool,
        /// Scroll Lock is on.
        scroll: bool,
    },
    /// What came of [`Action::MakeVirtual`], or of a later write to the
    /// virtual keyboard that failed.
    Virtual {
        /// It is there; `false`: it could not be made, or written.
        ready: bool,
    },
    /// What came of [`Action::MakePointer`], or of a later write to the
    /// virtual pointing device that failed.
    Pointer {
        /// It is there; `false`: it could not be made, or written.
        ready: bool,
    },
    /// Time passed: see [`Core::deadline`].
    Tick,
    /// The helper is stopping.
    Shutdown,
}

/// Something to do. The actions of one input are carried out in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Send a message to a connection.
    Send {
        /// The connection.
        conn: ConnId,
        /// The message.
        message: HelperMessage,
    },
    /// End a connection, once what was sent to it is written.
    Close {
        /// The connection.
        conn: ConnId,
    },
    /// Ask the admission whether a connection may be served, and have it
    /// follow the connection's session from then on. The answer comes back
    /// as [`Input::Admission`].
    Admit {
        /// The connection.
        conn: ConnId,
    },
    /// Look for the keyboards of the seat, and keep looking.
    Watch,
    /// Close every input device. The helper has none open while it does not
    /// capture.
    Unwatch,
    /// Take a keyboard. The answer comes back as [`Input::Grab`].
    Grab {
        /// The keyboard.
        device: DeviceId,
    },
    /// Give a keyboard back.
    Ungrab {
        /// The keyboard.
        device: DeviceId,
    },
    /// Make the virtual keyboard. The answer comes back as
    /// [`Input::Virtual`].
    MakeVirtual,
    /// Take the virtual keyboard away.
    DropVirtual,
    /// Press or release a key on the virtual keyboard.
    Write {
        /// The key.
        code: u16,
        /// Down, or up.
        pressed: bool,
    },
    /// Turn wheels and sliders of the virtual keyboard, all at one moment.
    Turn {
        /// Which, and how far.
        turns: Vec<Turn>,
    },
    /// Make the virtual pointing device. The answer comes back as
    /// [`Input::Pointer`].
    MakePointer,
    /// Take the virtual pointing device away.
    DropPointer,
    /// Do something with the virtual pointing device.
    Point {
        /// What.
        act: Point,
    },
}

/// A connection that is not served yet.
#[derive(Debug)]
struct Waiting {
    uid: u32,
    /// Of the user in front when it connected: not counted with the others.
    front: bool,
    /// `true` once it has said `Hello` and the admission is asked.
    greeted: bool,
    /// What it asked for in its `Hello`.
    features: Features,
    /// When it is given up.
    deadline: Instant,
    /// What it said after its `Hello`.
    early: Vec<ClientMessage>,
}

/// The client that is served.
#[derive(Debug)]
struct Client {
    conn: ConnId,
    /// Its session is in front.
    front: bool,
    /// When it last said anything.
    heard: Instant,
    /// Since when the desktop of its session has been reading keyboards
    /// without a break: since it was admitted, came to the front, or the
    /// machine woke.
    since: Instant,
}

/// The helper's whole state.
#[derive(Debug)]
pub struct Core {
    timing: Timing,
    waiting: BTreeMap<ConnId, Waiting>,
    client: Option<Client>,
    capture: Capture,
    /// The machine is about to sleep, or asleep.
    sleeping: bool,
    /// The helper is stopping: nobody new is served.
    stopping: bool,
}

impl Core {
    /// A helper that serves nobody yet.
    pub fn new(timing: Timing) -> Core {
        Core { timing, waiting: BTreeMap::new(), client: None, capture: Capture::new(), sleeping: false, stopping: false }
    }

    /// Takes in what happened at `now`, and says what is to be done about it.
    pub fn handle(&mut self, input: Input, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        match input {
            Input::Connected { conn, uid, front } => self.connected(conn, uid, front, now, &mut out),
            Input::Message { conn, message } => self.message(conn, message, now, &mut out),
            Input::Malformed { conn } => self.malformed(conn, &mut out),
            Input::Admission { conn, answer } => self.admission(conn, answer, now, &mut out),
            Input::Disconnected { conn } => self.disconnected(conn, &mut out),
            Input::Session { conn, front } => self.session(conn, front, now, &mut out),
            Input::Sleep { coming } => self.sleep(coming, now, &mut out),
            Input::Shutdown => self.shutdown(&mut out),
            Input::Tick => self.tick(now, &mut out),
            Input::Appeared { device, name, kind } => {
                if let Some(conn) = self.served() {
                    self.capture.appeared(conn, device, name, kind, &mut out);
                }
            }
            Input::Vanished { device } => {
                if let Some(conn) = self.served() {
                    self.capture.vanished(conn, device, now, &mut out);
                }
            }
            Input::Grab { device, outcome } => match self.served() {
                Some(conn) => self.capture.grabbed(conn, device, outcome, now, &self.timing, &mut out),
                // Nobody is served any more: whatever was taken goes back.
                None if outcome == GrabOutcome::Grabbed => out.push(Action::Ungrab { device }),
                None => {}
            },
            Input::Key { device, code, value } => {
                if let Some(conn) = self.served() {
                    self.capture.key(conn, Stroke { device, code, value }, now, &self.timing, &mut out);
                }
            }
            Input::Turned { device, turns } => {
                if self.served().is_some() {
                    self.capture.turned(device, turns, &mut out);
                }
            }
            Input::Lights { num, caps, scroll } => {
                if let Some(conn) = self.served() {
                    self.capture.lights(conn, (num, caps, scroll), &mut out);
                }
            }
            Input::Virtual { ready } => match &self.client {
                Some(client) => self.capture.virtual_keyboard(client.conn, ready, client.since, now, &self.timing, &mut out),
                // It was made for a client that has left since.
                None if ready => out.push(Action::DropVirtual),
                None => {}
            },
            Input::Pointer { ready } => match &self.client {
                Some(_) => self.capture.pointer(ready, now, &mut out),
                None if ready => out.push(Action::DropPointer),
                None => {}
            },
        }
        out
    }

    /// When [`Input::Tick`] is wanted next, if nothing else happens first.
    pub fn deadline(&self) -> Option<Instant> {
        let waiting = self.waiting.values().map(|w| w.deadline).min();
        let silence = self.client.as_ref().filter(|_| !self.sleeping).map(|c| c.heard + self.timing.silence);
        [waiting, silence, self.capture.deadline()].into_iter().flatten().min()
    }

    /// Whether a keyboard is held, or asked for. While this is so the helper
    /// must not stall: see the server's watchdog.
    pub fn holds_keyboards(&self) -> bool {
        self.capture.holds_keyboards()
    }

    /// Whether anybody is connected.
    pub fn has_connections(&self) -> bool {
        self.client.is_some() || !self.waiting.is_empty()
    }

    fn served(&self) -> Option<ConnId> {
        self.client.as_ref().map(|c| c.conn)
    }
}

/// A key that changed on a keyboard.
#[derive(Clone, Copy, Debug)]
struct Stroke {
    device: DeviceId,
    code: u16,
    value: KeyValue,
}

/// Sends `message` to `conn`.
fn send(out: &mut Vec<Action>, conn: ConnId, message: HelperMessage) {
    out.push(Action::Send { conn, message });
}
