//! The key helper backend: Auri's keys where no X server gives them, in a
//! Wayland session (docs/developer/keyboard-input.md).
//!
//! The helper, `auri-inputd`, holds the keyboards of the seat and asks about
//! every key that is pressed (see `auri-inputd-proto` for the conversation).
//! This backend is its client. It answers each press from what it knows
//! already, without waiting for the rest of Auri: an Auri key and the keys
//! pressed while one is held, a plain key of a group that is on, and every
//! key while a shortcut is asked for, are kept; everything else is passed
//! on, and reaches the application through the helper's virtual keyboard.
//! What it reports is what the X11 backend reports, by the same
//! [`InputEvent`]s.
//!
//! * `machine` decides: a key in, the verdict and what to report out, with
//!   `plain` for the keys of the groups, `capture` for a shortcut that is
//!   asked for and `passing` for the keys that go on to the application.
//! * `keyboard` says what a key is in the layout in use: the helper gives
//!   the codes of the kernel, and no X server names them.
//! * `pointer` moves and clicks the pointer, where the helper does that.
//! * `link` is the connection, `worker` the two threads that serve it (one
//!   reads, the other answers the keys and keeps time: the heartbeat, and
//!   `repeat` for a kept key that is held down), and `shared` what they and
//!   the handles below have in common.
//!
//! Which key was typed is never logged and never kept: a key Auri took for
//! a command is remembered for a few seconds, for the command to pass it on,
//! and a log says "a key", never which.

mod keyboard;
mod link;
mod machine;
mod passing;
mod pointer;
mod shared;
mod typist;
mod worker;

/// The codes the kernel gives the keys the tests press.
#[cfg(test)]
mod codes;

use crate::x11::Captured;
use crate::{AuriKey, InputError, InputEvent, KeyLayer, Keymap};
use auri_inputd_proto::{ClientMessage, Features};
pub use auri_inputd_proto::{Button, Direction};
pub use pointer::{Pointer, PointerAct, PointerRefused};
pub use auri_inputd_proto::VIRTUAL_NAME;
use shared::Shared;
pub use typist::{Remote, Typist};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A keyboard layout, by the names its description is made from (the names
/// of the X keyboard extension's rules: `evdev`, `pc105`, `tr`, `f`,
/// `caps:escape`). An empty name is the default of the system.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct XkbNames {
    pub rules: String,
    pub model: String,
    /// One layout: the one in use.
    pub layout: String,
    pub variant: String,
    pub options: String,
    /// The description itself, where the compositor gave it: it goes before the names.
    pub given: Option<GivenKeymap>,
}

/// The description of the keyboard a compositor hands to every program.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GivenKeymap {
    /// In the text format of the X keyboard extension.
    pub text: Arc<str>,
    /// Which of its layouts is in use, counted from zero.
    pub in_use: u32,
}

/// Why the key helper does not serve Auri.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotServed {
    /// It is not installed, or not running.
    Absent,
    /// It does not serve this session or this program: the session is not
    /// the one in front, or the policy of the computer does not allow it.
    Refused,
    /// It serves another program.
    Busy,
    /// It and Auri do not understand each other: one of them is too old.
    Version,
    /// Something failed, in it or on the way to it.
    Failed,
}

/// Something about the keyboards that the user should know: Auri's keys do
/// not work as they should. A keyboard's name may be empty.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Trouble {
    /// This layout is not known to the system, and the keys are read by the
    /// default one. The name is empty when the desktop gave none.
    Layout(String),
    /// The helper leaves this keyboard alone.
    LeftAlone(String),
    /// Another program holds this keyboard.
    Busy(String),
    /// There is no keyboard but this, and another program makes it.
    Made(String),
}

pub struct HelperConfig {
    /// The helper's socket; `None` is where it usually listens
    /// (`auri_inputd_proto::socket_path`).
    pub socket: Option<PathBuf>,
    pub auri_keys: Vec<AuriKey>,
    pub keymap: Keymap,
    /// Groups of plain keys, as [`X11Config::layers`](crate::x11::X11Config::layers).
    pub layers: Vec<KeyLayer>,
    /// Longest gap that counts as a double press or a repeated chord.
    pub double_press: Duration,
    /// The layout in use when Auri starts.
    pub layout: XkbNames,
}

/// A running key helper backend. Dropping it lets go of the keyboards.
pub struct HelperBackend {
    shared: Arc<Shared>,
    /// The helper moves and clicks the pointer too.
    points: bool,
    threads: Vec<JoinHandle<()>>,
}

/// Lets go of the keyboards from another thread (for a guardian).
#[derive(Clone)]
pub struct Releaser(Arc<Shared>);

impl Releaser {
    pub fn release(&self) {
        self.0.release();
    }
}

/// A shortcut that is being asked for (see [`HelperBackend::capture`]).
/// Dropping it stops asking.
pub struct Capture {
    shared: Arc<Shared>,
    /// The number of this asking: a handle dropped late leaves one asked for after it alone.
    asking: u64,
    received: Receiver<Captured>,
}

impl Capture {
    /// Wait for the shortcut, at most `timeout`. `None` when none came in
    /// that time; `Ended` once the keyboards were let go of.
    pub fn wait(&self, timeout: Duration) -> Option<Captured> {
        match self.received.recv_timeout(timeout) {
            Ok(captured) => Some(captured),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Some(Captured::Ended),
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.shared.machine().give_up_capture(self.asking);
    }
}

/// Switches the groups of plain keys on and off, from any thread.
#[derive(Clone)]
pub struct Layer(Arc<Shared>);

impl Layer {
    /// The groups whose bit is set on, the others off; zero is all off. A
    /// group that stands alone is on alone, whatever else is set with it.
    /// Always true: no key has to be taken from anyone for it.
    pub fn set_mask(&self, mask: u32) -> bool {
        self.0.machine().set_mask(mask);
        true
    }

    /// The groups in front of the others go off now, before Auri types.
    pub fn drop_front(&self) {
        self.0.machine().drop_front();
    }
}

/// Passes keys on to the application, from any thread.
#[derive(Clone)]
pub struct Passer(Arc<Shared>);

impl Passer {
    /// The plain key that ran the command reported at `at` goes on to the
    /// application after all: typed for it by the helper, with the
    /// modifiers it was pressed with, exactly once. False when no key ran
    /// a command at that time, or it was passed on already.
    pub fn pass_taken(&self, at: Instant) -> bool {
        self.0.pass_taken(at)
    }

    /// The next key the user presses goes to the application whatever Auri
    /// would do with it.
    pub fn pass_next(&self) {
        self.0.machine().pass_next();
    }
}

impl HelperBackend {
    /// Connect to the helper, be admitted, and ask it to capture. `sink` is
    /// called from the backend's own thread.
    pub fn start(cfg: HelperConfig, sink: impl Fn(InputEvent) + Send + 'static) -> Result<HelperBackend, InputError> {
        let HelperConfig { socket, auri_keys, keymap, layers, double_press, layout } = cfg;
        let path = socket.unwrap_or_else(auri_inputd_proto::socket_path);
        // The helper first: without it there is nothing to read a layout for.
        let (stream, frames, welcome) = link::enter(&path)?;
        let (keyboard, unknown_layout) = shared::keyboard_for(&layout).ok_or_else(|| {
            let text = "Auri cannot read its keys: this system describes no keyboard layout (is xkeyboard-config installed?)";
            InputError::Helper(NotServed::Failed, text.into())
        })?;
        let failed = |what: &str, e: std::io::Error| InputError::Helper(NotServed::Failed, format!("Auri cannot {what}: {e}"));
        let link = link::Link::new(&stream).map_err(|e| failed("use the connection to it from its threads", e))?;
        let machine = machine::Machine::new(auri_keys, keymap, layers, double_press, Arc::new(keyboard));
        let (to_keys, inbox) = channel();
        let shared = Arc::new(Shared::new(machine, link, unknown_layout, to_keys.clone()));

        // Something is said twice in every interval the helper asks for: one
        // heartbeat that is late is not yet a silence.
        let every = (welcome.heartbeat / 2).max(Duration::from_millis(10));
        let thread = |name: &str| std::thread::Builder::new().name(name.into());
        let for_keys = shared.clone();
        let started = thread("auri-keys").spawn(move || worker::run(for_keys, inbox, every, welcome.silence, sink)).and_then(|keys| {
            match thread("auri-keys-read").spawn(move || worker::read(stream, frames, to_keys)) {
                Ok(reading) => Ok(vec![keys, reading]),
                Err(e) => {
                    // Nothing would hand the keys on: the key thread is told to end.
                    shared.stop.store(true, Ordering::SeqCst);
                    shared.wake();
                    let _ = keys.join();
                    Err(e)
                }
            }
        });
        let points = welcome.features.has(Features::POINTER);
        let mut backend = HelperBackend { shared, points, threads: started.map_err(|e| failed("start the threads that read its keys", e))? };
        if !backend.shared.link.send(&ClientMessage::Start) {
            backend.shutdown();
            return Err(InputError::Helper(NotServed::Failed, "it ended the connection before Auri could ask for the keys".into()));
        }
        Ok(backend)
    }

    /// What the user should be told about the keyboards as they are now:
    /// one the helper could not take, for instance. The helper tells of them
    /// a moment after the start, and whenever one comes or goes.
    pub fn troubles(&self) -> Vec<Trouble> {
        self.shared.troubles()
    }

    /// Whether the helper holds a keyboard for Auri now. The first is held a
    /// moment after the start.
    pub fn holds_a_keyboard(&self) -> bool {
        self.shared.holds_a_keyboard()
    }

    /// What moves and clicks the pointer; `None` when the helper does not
    /// do that (it is older than Auri).
    pub fn pointer(&self) -> Option<Pointer> {
        self.points.then(|| Pointer::new(self.shared.clone()))
    }

    pub fn set_keymap(&self, keymap: Keymap) {
        self.shared.machine().set_keymap(keymap);
    }

    /// Always true: see [`Layer::set_mask`].
    pub fn set_layers(&self, layers: Vec<KeyLayer>) -> bool {
        self.shared.machine().set_groups(layers);
        true
    }

    pub fn set_double_press(&self, gap: Duration) {
        self.shared.machine().set_window(gap);
    }

    /// Report the character a key types for the application
    /// ([`InputEvent::TypedThrough`]), or stop. Off until asked for.
    pub fn set_typed_characters(&self, on: bool) {
        self.shared.machine().set_typed_characters(on);
    }

    /// The layout in use changed.
    pub fn set_layout(&self, layout: XkbNames) {
        self.shared.set_layout(&layout);
    }

    /// How long a key Auri keeps is held before it repeats, and how long
    /// it is from one repetition to the next: what the desktop has for the
    /// keys it repeats itself. Until this is called, half a second and a
    /// thirtieth of one. An interval of zero: such a key does not repeat.
    pub fn set_repeat(&self, delay: Duration, interval: Duration) {
        self.shared.set_repeat(delay, interval);
    }

    /// Ask for the next shortcut the user presses: until it has come, every
    /// key is Auri's and none runs a command.
    pub fn capture(&self) -> Result<Capture, InputError> {
        if !self.shared.captures() {
            return Err(InputError::Helper(NotServed::Failed, "it does not hold the keyboards now: no shortcut can be asked for".into()));
        }
        let already = || InputError::Helper(NotServed::Failed, "a shortcut is being asked for already".into());
        let (asking, received) = self.shared.machine().start_capture().ok_or_else(already)?;
        Ok(Capture { shared: self.shared.clone(), asking, received })
    }

    pub fn layer(&self) -> Layer {
        Layer(self.shared.clone())
    }

    /// What types for Auri (braille input).
    pub fn typist(&self) -> Typist {
        Typist(self.shared.clone())
    }

    /// What sends the keys to another computer, and types those it sends (Remote Access).
    pub fn remote(&self) -> Remote {
        Remote(self.shared.clone())
    }

    pub fn releaser(&self) -> Releaser {
        Releaser(self.shared.clone())
    }

    pub fn passer(&self) -> Passer {
        Passer(self.shared.clone())
    }

    /// Capture again after the emergency chord, which only the user asks for.
    pub fn resume(&self) {
        self.shared.resume();
    }

    /// Let go of the keyboards and end the connection.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        // Asked to let go first; it lets go as well when the connection ends.
        self.shared.link.send(&ClientMessage::Stop);
        self.shared.link.close();
        self.shared.wake();
        let this = std::thread::current().id();
        for thread in self.threads.drain(..).filter(|t| t.thread().id() != this) {
            let _ = thread.join();
        }
    }
}

impl Drop for HelperBackend {
    fn drop(&mut self) {
        if !self.threads.is_empty() {
            self.shutdown();
        }
    }
}
