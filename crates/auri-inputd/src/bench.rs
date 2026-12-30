//! A device layer without devices, for tests on a machine whose keyboards
//! may not be touched: instead of a keyboard and a virtual keyboard there is
//! a socket, and a test script at the other end of it plays both.
//!
//! The script writes lines, and reads lines:
//!
//! * `key CODE 1|0|2` (in) — the key was pressed, released, repeated on the
//!   bench keyboard;
//! * `leds N` (in) — the lock lights: 1 for Num, 2 for Caps, 4 for Scroll,
//!   added up;
//! * `turn AXIS N` (in) — a wheel or the volume was turned on the bench
//!   keyboard: `wheel`, `wheel-fine`, `side-wheel`, `side-wheel-fine` and
//!   `dial` by N, `volume` to N;
//! * `out CODE 1|0` (out) — the helper pressed, released the key on its
//!   virtual keyboard;
//! * `turn AXIS N` (out) — it turned the axis there;
//! * `point X Y` (out) — it put the pointer at this place of the desktop,
//!   each from 0 to 65535;
//! * `button left|right|middle 1|0` (out) — it pressed, released a button
//!   of the pointer;
//! * `wheel up|down|left|right` (out) — it turned the pointer's wheel by one
//!   notch;
//! * `grabbed`, `ungrabbed` (out) — the helper took the bench keyboard, gave
//!   it back. A script is told which of the two holds when it connects.
//!
//! Several scripts may be connected at once (`MAX_SCRIPTS` at most): one
//! that stays and reads what is typed, say, and others that come, press a
//! few keys and go. Every script reads every line the bench writes from the
//! moment it connects, and the keys and lights of all of them are taken in
//! the order they arrive. There is one keyboard, whoever types on it: a key
//! that a script leaves down when it goes stays down until some script
//! releases it. A script that does not read what it is sent is dropped.
//!
//! This is not the helper: it reads no key of anybody, and what it "types"
//! goes nowhere but to the script.

mod lines;

use crate::axes::Turn;
use crate::core::{DeviceId, GrabOutcome, Kind};
use crate::devices::{DeviceEvent, Devices};
use auri_inputd_proto::{KeyValue, Point};
use lines::{parse, Said};
use std::collections::{BTreeSet, VecDeque};
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tracing::{debug, warn};

/// The name of the bench keyboard, as the client is told it.
pub const KEYBOARD_NAME: &str = "Auri bench keyboard";
/// The lines that may wait for a script that does not read.
const LINES_WAITING: usize = 4096;
/// The most scripts that are written to at once.
pub const MAX_SCRIPTS: usize = 8;

/// A script that is written to.
struct Script {
    lines: mpsc::Sender<String>,
    task: AbortHandle,
}

/// The scripts that are connected, and what a new one is told first.
#[derive(Default)]
struct Scripts {
    grabbed: bool,
    connected: Vec<Script>,
}

/// One keyboard that a script types on, and a virtual keyboard that a
/// script reads.
pub struct Bench {
    said: mpsc::Receiver<Said>,
    scripts: Arc<Mutex<Scripts>>,
    watching: bool,
    /// The number of the bench keyboard since it was last watched.
    id: DeviceId,
    /// The keys that are down on the bench keyboard.
    down: BTreeSet<u16>,
    lights: u8,
    has_virtual: bool,
    has_pointer: bool,
    ready: VecDeque<DeviceEvent>,
}

impl Bench {
    /// Listens for scripts at `path`. Must be called on the runtime the
    /// server runs on.
    pub fn bind(path: &Path) -> io::Result<Bench> {
        let _ = std::fs::remove_file(path);
        let listener = UnixListener::bind(path)?;
        let (tell, said) = mpsc::channel(LINES_WAITING);
        let scripts = Arc::new(Mutex::new(Scripts::default()));
        tokio::spawn(accept(listener, tell, scripts.clone()));
        Ok(Bench {
            said,
            scripts,
            watching: false,
            id: 0,
            down: BTreeSet::new(),
            lights: 0,
            has_virtual: false,
            has_pointer: false,
            ready: VecDeque::new(),
        })
    }

    /// Writes a line to every script. One that does not read is dropped:
    /// the helper waits for no script.
    fn line(&self, line: String, grabbed: Option<bool>) {
        let mut scripts = self.scripts.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(grabbed) = grabbed {
            scripts.grabbed = grabbed;
        }
        scripts.connected.retain(|script| match script.lines.try_send(line.clone()) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => {
                warn!("a bench script does not read: it is dropped");
                script.task.abort();
                false
            }
            // It left, or cannot be written to any more: there is nothing
            // to end, and it may still have keys on their way.
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        });
    }

    fn tell_lights(&mut self) {
        let lights = self.lights;
        self.ready.push_back(DeviceEvent::Lights { num: lights & 1 != 0, caps: lights & 2 != 0, scroll: lights & 4 != 0 });
    }
}

impl Devices for Bench {
    fn poll_event(&mut self, cx: &mut Context<'_>) -> Poll<DeviceEvent> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Poll::Ready(event);
            }
            match self.said.poll_recv(cx) {
                Poll::Ready(Some(Said::Key(code, value))) => {
                    match value {
                        KeyValue::Press => self.down.insert(code),
                        KeyValue::Release => self.down.remove(&code),
                        KeyValue::Repeat => false,
                    };
                    // A keyboard that nobody watches is typed on all the
                    // same: the helper just does not read it.
                    if self.watching {
                        self.ready.push_back(DeviceEvent::Key { device: self.id, code, value });
                    }
                }
                Poll::Ready(Some(Said::Turn(turn))) => {
                    if self.watching {
                        self.ready.push_back(DeviceEvent::Turned { device: self.id, turns: vec![turn] });
                    }
                }
                Poll::Ready(Some(Said::Leds(lights))) => {
                    self.lights = lights;
                    if self.watching {
                        self.tell_lights();
                    }
                }
                Poll::Ready(None) | Poll::Pending => return Poll::Pending,
            }
        }
    }

    fn watch(&mut self) {
        if !self.watching {
            self.watching = true;
            self.id += 1;
            self.ready.push_back(DeviceEvent::Appeared { device: self.id, name: KEYBOARD_NAME.into(), kind: Kind::Keyboard });
            self.tell_lights();
        }
    }

    fn unwatch(&mut self) {
        let held = self.id;
        self.ungrab(held);
        self.watching = false;
        self.ready.clear();
    }

    fn grab(&mut self, device: DeviceId) -> GrabOutcome {
        if !self.watching || device != self.id {
            return GrabOutcome::Gone;
        }
        if !self.down.is_empty() {
            return GrabOutcome::KeysDown;
        }
        if !self.scripts.lock().unwrap_or_else(PoisonError::into_inner).grabbed {
            self.line("grabbed".into(), Some(true));
        }
        GrabOutcome::Grabbed
    }

    fn ungrab(&mut self, device: DeviceId) {
        if device == self.id && self.scripts.lock().unwrap_or_else(PoisonError::into_inner).grabbed {
            self.line("ungrabbed".into(), Some(false));
        }
    }

    fn make_virtual(&mut self) -> io::Result<()> {
        self.has_virtual = true;
        Ok(())
    }

    fn drop_virtual(&mut self) {
        self.has_virtual = false;
    }

    fn write_key(&mut self, code: u16, pressed: bool) -> io::Result<()> {
        if !self.has_virtual {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "there is no virtual keyboard"));
        }
        self.line(format!("out {code} {}", u8::from(pressed)), None);
        Ok(())
    }

    fn turn(&mut self, turns: &[Turn]) -> io::Result<()> {
        for turn in turns {
            self.line(lines::turned(turn), None);
        }
        Ok(())
    }

    fn make_pointer(&mut self) -> io::Result<()> {
        self.has_pointer = true;
        Ok(())
    }

    fn drop_pointer(&mut self) {
        self.has_pointer = false;
    }

    fn point(&mut self, act: Point) -> io::Result<()> {
        if !self.has_pointer {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "there is no virtual pointing device"));
        }
        self.line(lines::pointed(act), None);
        Ok(())
    }
}

async fn accept(listener: UnixListener, tell: mpsc::Sender<Said>, scripts: Arc<Mutex<Scripts>>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let mut scripts = scripts.lock().unwrap_or_else(PoisonError::into_inner);
                scripts.connected.retain(|script| !script.lines.is_closed());
                if scripts.connected.len() >= MAX_SCRIPTS {
                    warn!("a bench script is turned away: {MAX_SCRIPTS} are connected already");
                    continue;
                }
                // Told and added in one go, so that it misses no line and
                // reads none from before its time.
                let first = if scripts.grabbed { "grabbed" } else { "ungrabbed" };
                let (lines, waiting) = mpsc::channel(LINES_WAITING);
                let task = tokio::spawn(script(stream, first, tell.clone(), waiting)).abort_handle();
                scripts.connected.push(Script { lines, task });
            }
            Err(e) => {
                warn!("the bench socket: {e}");
                return;
            }
        }
    }
}

/// One script: its lines in, the helper's lines out.
async fn script(stream: UnixStream, first: &'static str, tell: mpsc::Sender<Said>, mut waiting: mpsc::Receiver<String>) {
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read).lines();
    // A script that came only to press a few keys may have gone before it
    // is written to. Its keys are in the socket all the same, and are read:
    // only the writing stops.
    let mut writing = write.write_all(format!("{first}\n").as_bytes()).await.is_ok();
    if !writing {
        waiting.close();
    }
    loop {
        tokio::select! {
            line = read.next_line() => match line {
                Ok(Some(line)) => match parse(&line) {
                    Some(said) => {
                        if tell.send(said).await.is_err() {
                            return;
                        }
                    }
                    None => warn!("the bench does not know this line: {line:?}"),
                },
                Ok(None) | Err(_) => {
                    debug!("a bench script left");
                    return;
                }
            },
            line = waiting.recv(), if writing => match line {
                Some(line) => {
                    if write.write_all(format!("{line}\n").as_bytes()).await.is_err() {
                        writing = false;
                        waiting.close();
                    }
                }
                None => return,
            },
        }
    }
}

#[cfg(test)]
mod tests;
