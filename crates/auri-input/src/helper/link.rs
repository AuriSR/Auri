//! The connection to the key helper: finding it, being admitted, and
//! writing to it.
//!
//! What goes wrong before Auri is served is told as a [`NotServed`], from
//! which the user hears what to do, and as a sentence for the log.

use super::NotServed;
use crate::InputError;
use auri_inputd_proto::{ClientMessage, Features, Frames, Goodbye, HelperMessage, PROTOCOL_VERSION};
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long the helper has to answer Auri's greeting.
const ADMITTED_WITHIN: Duration = Duration::from_secs(3);
/// How long a write may wait for a helper that does not read: after it the
/// connection counts as lost, and nothing of Auri waits for it any longer.
const WRITTEN_WITHIN: Duration = Duration::from_secs(1);

/// What the helper said when it admitted Auri.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Welcome {
    /// How often Auri is to say something.
    pub(super) heartbeat: Duration,
    /// The silence after which the helper lets go.
    pub(super) silence: Duration,
    /// What it does besides the keys, of what it was asked for.
    pub(super) features: Features,
}

fn failed(text: impl Into<String>) -> InputError {
    InputError::Helper(NotServed::Failed, text.into())
}

/// Connect to the helper's socket.
fn connect(path: &Path) -> Result<UnixStream, InputError> {
    let at = path.display();
    UnixStream::connect(path).map_err(|e| {
        let (why, text) = match e.kind() {
            ErrorKind::NotFound => (NotServed::Absent, format!("it is not installed or not running (there is no socket at {at})")),
            ErrorKind::ConnectionRefused => (NotServed::Absent, format!("it is not running (nothing listens at {at})")),
            ErrorKind::PermissionDenied => (NotServed::Refused, format!("this user may not use it (the socket at {at} cannot be opened)")),
            _ => (NotServed::Failed, format!("it cannot be reached at {at}: {e}")),
        };
        InputError::Helper(why, text)
    })
}

/// Connect to the helper and be admitted: the connection, what the helper
/// said when it admitted Auri, and what was read of it after that.
///
/// A helper from before the features does not understand a greeting that
/// asks for some, and says so. It is greeted again as it knows it: the keys
/// it gives are the same.
pub(super) fn enter(path: &Path) -> Result<(UnixStream, Frames, Welcome), InputError> {
    let greeted = |features: Features| {
        let mut stream = connect(path)?;
        let mut frames = Frames::default();
        Ok(admit(&mut stream, &mut frames, features)?.map(|welcome| (stream, frames, welcome)))
    };
    for features in [Features::ALL, Features::NONE] {
        if let Some(entered) = greeted(features)? {
            return Ok(entered);
        }
        tracing::info!("the key helper is older than Auri: it only gives the keys");
    }
    Err(failed(goodbye(Goodbye::Malformed, "")))
}

/// What a goodbye before the welcome means for the user.
fn not_served(reason: Goodbye) -> NotServed {
    match reason {
        Goodbye::Version => NotServed::Version,
        Goodbye::Refused => NotServed::Refused,
        Goodbye::Busy | Goodbye::Replaced => NotServed::Busy,
        Goodbye::Shutdown => NotServed::Absent,
        Goodbye::Silent | Goodbye::Malformed | Goodbye::Unanswered | Goodbye::Failed => NotServed::Failed,
    }
}

/// Why the helper ended the connection, in a sentence about "it".
pub(super) fn goodbye(reason: Goodbye, text: &str) -> String {
    let why = match reason {
        Goodbye::Version => "it speaks another version of its protocol than Auri: update both together",
        Goodbye::Refused => "it does not serve this session: only the session in front on the seat is served, and only when the policy allows it",
        Goodbye::Busy => "it is serving another program",
        Goodbye::Replaced => "another program of this session took Auri's place",
        Goodbye::Silent => "it heard nothing from Auri for too long",
        Goodbye::Malformed => "it did not understand what Auri sent",
        Goodbye::Unanswered => "Auri left keys unanswered for too long",
        Goodbye::Shutdown => "it is stopping",
        Goodbye::Failed => "something failed in it",
    };
    if text.is_empty() {
        why.to_string()
    } else {
        format!("{why} ({text})")
    }
}

/// Greet the helper and wait until it admits Auri. Whatever came after its
/// answer stays in `frames`, for whoever reads on. `None` when it did not
/// understand the greeting.
fn admit(stream: &mut UnixStream, frames: &mut Frames, features: Features) -> Result<Option<Welcome>, InputError> {
    let _ = stream.set_write_timeout(Some(WRITTEN_WITHIN));
    stream
        .write_all(&ClientMessage::Hello { version: PROTOCOL_VERSION, features }.encode())
        .map_err(|e| failed(format!("it did not take Auri's greeting: {e}")))?;
    let deadline = Instant::now() + ADMITTED_WITHIN;
    let mut buffer = [0u8; 512];
    let welcome = loop {
        if let Some(frame) = frames.next_frame() {
            break match frame.and_then(|f| HelperMessage::decode(&f)) {
                Ok(HelperMessage::Welcome { version, heartbeat_ms, silence_ms, features: granted, .. }) if version == PROTOCOL_VERSION => {
                    Welcome {
                        heartbeat: Duration::from_millis(heartbeat_ms.into()),
                        silence: Duration::from_millis(silence_ms.into()),
                        features: granted.and(features),
                    }
                }
                Ok(HelperMessage::Welcome { version, .. }) => {
                    let text = format!("it speaks version {version} of its protocol and Auri version {PROTOCOL_VERSION}: update both together");
                    return Err(InputError::Helper(NotServed::Version, text));
                }
                Ok(HelperMessage::Goodbye { reason: Goodbye::Malformed, .. }) => return Ok(None),
                Ok(HelperMessage::Goodbye { reason, text }) => return Err(InputError::Helper(not_served(reason), goodbye(reason, &text))),
                Ok(_) | Err(_) => {
                    return Err(failed("it answered Auri's greeting with something else: another program may be listening in its place"))
                }
            };
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(failed(format!("it did not answer within {} seconds", ADMITTED_WITHIN.as_secs())));
        }
        let _ = stream.set_read_timeout(Some(left));
        match stream.read(&mut buffer) {
            Ok(0) => return Err(failed("it closed the connection without a word")),
            Ok(n) => frames.push(&buffer[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(failed(format!("the connection to it failed: {e}"))),
        }
    };
    // From here on the key thread waits for keys as long as it takes.
    let _ = stream.set_read_timeout(None);
    Ok(Some(welcome))
}

/// The way to the helper, for every thread that says something to it.
pub(super) struct Link {
    /// One writer at a time: a frame is never cut by another.
    writer: Mutex<UnixStream>,
    /// The same socket, for ending the connection without waiting for a writer.
    closer: UnixStream,
    /// Numbers what Auri asks to have typed, and done with the pointer.
    tags: AtomicU32,
}

impl Link {
    pub(super) fn new(stream: &UnixStream) -> std::io::Result<Link> {
        Ok(Link { writer: Mutex::new(stream.try_clone()?), closer: stream.try_clone()?, tags: AtomicU32::new(0) })
    }

    /// Say something to the helper. False when it could not be said: the
    /// connection is gone, which the key thread finds out by itself.
    pub(super) fn send(&self, message: &ClientMessage) -> bool {
        let mut writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        writer.write_all(&message.encode()).is_ok()
    }

    /// A number nothing else was asked with lately.
    pub(super) fn tag(&self) -> u32 {
        self.tags.fetch_add(1, Ordering::Relaxed)
    }

    /// Have these key events typed on the helper's virtual keyboard, in this order.
    pub(super) fn emit(&self, events: &[(u16, bool)]) {
        for (code, pressed) in events {
            let tag = self.tag();
            self.send(&ClientMessage::Emit { tag, code: *code, pressed: *pressed });
        }
    }

    /// End the connection: the helper lets go of everything when its client
    /// is gone, and whoever reads from it wakes.
    pub(super) fn close(&self) {
        let _ = self.closer.shutdown(Shutdown::Both);
    }
}
