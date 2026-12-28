//! The X11 keyboard backend.
//!
//! One thread, one connection. It
//!
//! * **observes** every key press through raw input events, to report that a
//!   key was pressed (never which);
//! * **consumes** chords typed with the Auri modifier: the modifier keys are
//!   grabbed, and while one is held the server sends every key to Auri only;
//! * **passes through** a quick second press of the modifier by replaying it
//!   to the application;
//! * **passes on**, when asked, a plain key it took for a command, and the
//!   next key the user presses (see `passing`);
//! * **releases** everything at once on the emergency chord (both Shift keys
//!   and Escape), without involving the rest of Auri.
//!
//! Grabs disappear with the connection, so a crashed Auri never holds keys.

mod capture;
mod keypad;
mod layers;
mod passing;
mod remote;
mod typist;
mod shared;
mod tables;
mod worker;

use crate::modifier::Modifier;
use crate::taps::Taps;
use crate::{capslock, AuriKey, InputError, InputEvent, KeyLayer, Keymap};
pub use remote::Remote;
pub use typist::Typist;
pub use shared::Captured;
use shared::{grab, Shared};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tables::Tables;
use worker::Worker;
use x11rb::connection::Connection;
use x11rb::protocol::xinput::{self, XIEventMask};
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{ConnectionExt as _, *};

/// Every master keyboard (an XInput 2 constant).
const ALL_MASTER_DEVICES: u16 = 1;
/// The core keyboard (an XKB constant).
const USE_CORE_KBD: u16 = 0x100;

pub struct X11Config {
    /// Display to connect to; `None` uses `DISPLAY`.
    pub display: Option<String>,
    pub auri_keys: Vec<AuriKey>,
    pub keymap: Keymap,
    /// Groups of plain keys (no Auri modifier) that are commands only while
    /// their group is switched on: the keys of browse mode, of focus mode,
    /// and of Auri's own lists. All off at start. A group is named by its
    /// place here: the first is bit 0 of the mask that switches them. While
    /// a group that stands alone (`KeyLayer::exclusive`) is on, no other is.
    pub layers: Vec<KeyLayer>,
    /// Longest gap that counts as a double press or a repeated chord.
    pub double_press: Duration,
}

impl Default for X11Config {
    fn default() -> Self {
        X11Config {
            display: None,
            auri_keys: vec![AuriKey::Insert, AuriKey::KeypadInsert],
            keymap: Keymap::defaults(),
            layers: Vec::new(),
            double_press: Duration::from_millis(500),
        }
    }
}

/// A running X11 keyboard backend. Dropping it releases every key.
pub struct X11Backend {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    warnings: Vec<String>,
}

/// Releases the keyboard from another thread (for a guardian).
#[derive(Clone)]
pub struct Releaser(Arc<Shared>);

impl Releaser {
    pub fn release(&self) {
        self.0.release();
    }
}

/// Reads the time of the key pressed last, from any thread.
#[derive(Clone)]
pub struct KeyTime(Arc<Shared>);

impl KeyTime {
    pub fn get(&self) -> Option<u32> {
        Some(self.0.key_time.load(Ordering::Relaxed)).filter(|t| *t != 0)
    }
}

/// A shortcut that is being asked for (see [`X11Backend::capture`]).
/// Dropping it stops asking and gives the keyboard back.
pub struct Capture {
    shared: Arc<Shared>,
    /// The number of this asking: a handle dropped late leaves one asked for after it alone.
    asking: u64,
    received: std::sync::mpsc::Receiver<Captured>,
}

impl Capture {
    /// Wait for the shortcut, at most `timeout`. `None` when none came in
    /// that time; `Ended` once the keyboard was given back, which is then
    /// no longer held.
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
        self.shared.give_up_capture(self.asking);
    }
}

/// Puts text on the clipboard through the backend's connection.
#[derive(Clone)]
pub struct Clipboard(Arc<Shared>);

/// Switches the groups of plain keys on and off, from any thread.
#[derive(Clone)]
pub struct Layer(Arc<Shared>);

impl Layer {
    /// The groups whose bit is set on, the others off; zero is all off. A
    /// group that stands alone is on alone, whatever else is set with it.
    /// Returns false when not every key could be taken.
    pub fn set_mask(&self, mask: u32) -> bool {
        self.0.set_layers(mask)
    }

    /// The groups in front of the others go off now, before Auri types.
    pub fn drop_front(&self) {
        self.0.drop_front();
    }
}

/// Passes keys on to the application, from any thread. Neither ever says
/// which key it was.
#[derive(Clone)]
pub struct Passer(Arc<Shared>);

impl Passer {
    /// The plain key that ran the command reported at `at` (the time of its
    /// [`InputEvent::Command`]) goes on to the application, as if Auri had
    /// not taken it: once it is up, with the modifiers it was pressed with,
    /// exactly once, and not as a command again. False when no key ran a
    /// command at that time, or it was passed on already.
    pub fn pass_taken(&self, at: std::time::Instant) -> bool {
        self.0.pass_taken(at)
    }

    /// The next key the user presses goes to the application whatever Auri
    /// would do with it: the keys of the groups are given back, and an Auri
    /// key is replayed, until every key pressed from then on is up again.
    pub fn pass_next(&self) {
        self.0.pass_next();
    }
}

impl Clipboard {
    /// Returns false when the clipboard could not be taken.
    pub fn set(&self, text: &str) -> bool {
        self.0.offer(text)
    }
}

impl X11Backend {
    /// Connect, grab the Auri modifier keys, and start reporting to `sink`
    /// (called on the backend's thread; it must not block).
    pub fn start(cfg: X11Config, sink: impl Fn(InputEvent) + Send + 'static) -> Result<X11Backend, InputError> {
        let display = match cfg.display.clone().or_else(|| std::env::var("DISPLAY").ok()).filter(|d| !d.is_empty()) {
            Some(d) => d,
            None => return Err(InputError::NoDisplay("DISPLAY is not set".into())),
        };
        let (conn, screen) = x11rb::connect(Some(&display)).map_err(|e| InputError::NoDisplay(e.to_string()))?;
        let x = |e: &dyn std::fmt::Display| InputError::X11(e.to_string());
        let root = conn.setup().roots[screen].root;

        // 2.1 or later: raw events keep arriving while another program holds a grab.
        xinput::ConnectionExt::xinput_xi_query_version(&conn, 2, 2)
            .map_err(|e| x(&e))?
            .reply()
            .map_err(|_| InputError::MissingExtension("XInput 2"))?;
        xinput::ConnectionExt::xinput_xi_select_events(
            &conn,
            root,
            &[xinput::EventMask { deviceid: ALL_MASTER_DEVICES, mask: vec![XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_KEY_RELEASE] }],
        )
        .map_err(|e| x(&e))?
        .check()
        .map_err(|e| x(&e))?;

        // Without detectable auto-repeat a held chord key would look like many presses.
        let detectable = conn.xkb_use_extension(1, 0).ok().and_then(|c| c.reply().ok()).is_some_and(|r| r.supported)
            && conn
                .xkb_per_client_flags(
                    USE_CORE_KBD,
                    xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT,
                    xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT,
                    xkb::BoolCtrl::from(0u32),
                    xkb::BoolCtrl::from(0u32),
                    xkb::BoolCtrl::from(0u32),
                )
                .ok()
                .and_then(|c| c.reply().ok())
                .is_some();

        // A client that uses the keyboard extension is told about new keyboard
        // descriptions only through the extension's own events.
        let no_events = xkb::EventType::from(0u16);
        let wanted = xkb::EventType::NEW_KEYBOARD_NOTIFY | xkb::EventType::MAP_NOTIFY;
        let all_parts = xkb::MapPart::from(0xffu16);
        let told_of_changes = conn
            .xkb_select_events(USE_CORE_KBD, no_events, wanted, all_parts, all_parts, &xkb::SelectEventsAux::new())
            .map_err(|e| e.to_string())
            .and_then(|c| c.check().map_err(|e| e.to_string()))
            .inspect_err(|e| tracing::warn!(error = %e, "keyboard layout changes will not be noticed"))
            .is_ok();
        // And of every lock that is switched, to say it as its key goes down.
        let no_parts = xkb::MapPart::from(0u16);
        let locks_told = conn
            .xkb_select_events(USE_CORE_KBD, no_events, no_events, no_parts, no_parts, &worker::changes_of_the_locks())
            .map_err(|e| e.to_string())
            .and_then(|c| c.check().map_err(|e| e.to_string()))
            .inspect_err(|e| tracing::warn!(error = %e, "Caps Lock and Num Lock are said when their keys are let go of"))
            .is_ok();

        let wake = conn.generate_id().map_err(|e| x(&e))?;
        conn.create_window(0, wake, root, -1, -1, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &CreateWindowAux::new())
            .map_err(|e| x(&e))?
            .check()
            .map_err(|e| x(&e))?;
        let atom =
            |name: &[u8]| -> Result<Atom, InputError> { Ok(conn.intern_atom(false, name).map_err(|e| x(&e))?.reply().map_err(|e| x(&e))?.atom) };
        let wake_atom = atom(b"_AURI_WAKE")?;
        let (clipboard_atom, utf8_atom, targets_atom) = (atom(b"CLIPBOARD")?, atom(b"UTF8_STRING")?, atom(b"TARGETS")?);

        let mut warnings = Vec::new();
        let mut keys = cfg.auri_keys.clone();
        keys.dedup();
        let mut caps_neutralized = false;
        if keys.contains(&AuriKey::CapsLock) {
            match capslock::neutralize(&display) {
                Ok(()) => caps_neutralized = true,
                Err(e) => {
                    tracing::warn!(error = %e, "Caps Lock is not used as the Auri modifier");
                    warnings.push("Caps Lock cannot be used as the Auri key".to_string());
                    keys.retain(|k| *k != AuriKey::CapsLock);
                }
            }
        }

        let shared = Arc::new(Shared {
            conn,
            root,
            wake,
            wake_atom,
            display,
            grabs: Mutex::new(Vec::new()),
            keymap: Mutex::new(Arc::new(cfg.keymap)),
            layers: layers::Layers::new(cfg.layers, keys.iter().map(|k| k.keysym()).collect(), told_of_changes),
            locks_told,
            released: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            caps_neutralized: AtomicBool::new(caps_neutralized),
            clipboard: Mutex::new(None),
            double_press_ms: AtomicU64::new(cfg.double_press.as_millis().min(u128::from(u64::MAX)) as u64),
            key_time: AtomicU32::new(0),
            capture: Mutex::new(None),
            captures: AtomicU64::new(0),
            capture_ignored: Mutex::new(Vec::new()),
            clipboard_atom,
            utf8_atom,
            targets_atom,
            passing: passing::Passing::default(),
            remote: AtomicBool::new(false),
            typed_characters: AtomicBool::new(false),
            remote_layout: Mutex::new(None),
            auri_syms: keys.iter().map(|k| k.keysym()).collect(),
        });

        let tables = match Tables::load(&shared.conn, &keys) {
            Ok(t) => t,
            Err(e) => {
                shared.release();
                return Err(e);
            }
        };
        let mut granted = 0;
        let mut caps_granted = false;
        for (&code, &key) in &tables.auri_codes {
            match grab(&shared, code) {
                Ok(()) => {
                    granted += 1;
                    caps_granted |= key == AuriKey::CapsLock;
                }
                Err(e) => {
                    tracing::warn!(error = %e, "an Auri modifier key could not be grabbed");
                    warnings.push(format!("{} is used by another program and cannot be the Auri key", key_name(key)));
                }
            }
        }
        if granted == 0 {
            shared.release();
            return Err(InputError::GrabRefused("every Auri modifier key".into()));
        }
        // Caps Lock that did not become an Auri key (another program holds it,
        // or no key of this keyboard is Caps Lock) must go on locking: without
        // the grab there is no double press to switch the lock either.
        if !caps_granted && shared.caps_neutralized.load(Ordering::SeqCst) {
            shared.restore_caps_lock();
            if !tables.auri_codes.values().any(|k| *k == AuriKey::CapsLock) {
                tracing::warn!("no key of this keyboard is Caps Lock");
                warnings.push("Caps Lock cannot be used as the Auri key".to_string());
            }
        }

        let worker = Worker::new(shared.clone(), tables, keys, Modifier::new(cfg.double_press), Taps::new(cfg.double_press), detectable);
        let thread = match std::thread::Builder::new().name("auri-keys".into()).spawn(move || worker.run(sink)) {
            Ok(t) => t,
            Err(e) => {
                // Nothing would answer the grabbed keys: give them back.
                shared.release();
                return Err(InputError::X11(format!("cannot start the key thread: {e}")));
            }
        };
        Ok(X11Backend { shared, thread: Some(thread), warnings })
    }

    /// Things the user should be told (a key that could not be used, for example).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Replace the keymap. Takes effect for the next key.
    pub fn set_keymap(&self, keymap: Keymap) {
        *self.shared.keymap.lock().unwrap_or_else(PoisonError::into_inner) = Arc::new(keymap);
    }

    /// Replace the bindings of the groups of plain keys: the same groups in
    /// the same order as the backend was started with. Returns false when
    /// not every key of the groups that are on could be taken.
    pub fn set_layers(&self, layers: Vec<KeyLayer>) -> bool {
        self.shared.replace_layers(layers)
    }

    /// Change the longest gap that counts as a double press of the Auri key,
    /// as a repeated shortcut, or as a repeated press of a plain key that is
    /// a command. Takes effect for the next key.
    pub fn set_double_press(&self, gap: Duration) {
        self.shared.double_press_ms.store(gap.as_millis().min(u128::from(u64::MAX)) as u64, Ordering::Relaxed);
    }

    /// Report the character a key types for the application
    /// ([`InputEvent::TypedThrough`]), or stop. Off until asked for.
    pub fn set_typed_characters(&self, on: bool) {
        self.shared.typed_characters.store(on, Ordering::SeqCst);
    }

    /// The X server's time of the key that was pressed last, by anyone:
    /// what a window that opens because of that key shows to be let in
    /// front. `None` before the first key.
    pub fn key_time(&self) -> KeyTime {
        KeyTime(self.shared.clone())
    }

    /// Ask for the next shortcut the user presses. Until it comes, or
    /// [`Capture::wait`] gives up, or the [`Capture`] is dropped, the whole
    /// keyboard is Auri's: no key runs a command and none reaches an
    /// application. Keys that only modify are waited through; Escape alone
    /// cancels. Fails when another program holds the keyboard, Auri has
    /// given its keys back, or a shortcut is being asked for already.
    pub fn capture(&self) -> Result<Capture, InputError> {
        let (asking, received) = self.shared.start_capture()?;
        Ok(Capture { shared: self.shared.clone(), asking, received })
    }

    /// The switch of the layer of plain keys.
    pub fn layer(&self) -> Layer {
        Layer(self.shared.clone())
    }

    pub fn releaser(&self) -> Releaser {
        Releaser(self.shared.clone())
    }

    pub fn clipboard(&self) -> Clipboard {
        Clipboard(self.shared.clone())
    }

    /// Where the pointer is on the screen, in pixels from its top left
    /// corner: one question to the X server. `None` when it does not
    /// answer, or the pointer is on another screen.
    pub fn pointer_position(&self) -> Option<(i32, i32)> {
        let reply = self.shared.conn.query_pointer(self.shared.root).ok()?.reply().ok()?;
        reply.same_screen.then_some((i32::from(reply.root_x), i32::from(reply.root_y)))
    }

    /// The size of the screen, in pixels: what NVDA's reports of locations
    /// are percents of. `None` when the X server does not answer.
    pub fn screen_size(&self) -> Option<(i32, i32)> {
        let reply = self.shared.conn.get_geometry(self.shared.root).ok()?.reply().ok()?;
        (reply.width > 0 && reply.height > 0).then_some((i32::from(reply.width), i32::from(reply.height)))
    }

    /// What sends every key to another computer, and types keys that came from one.
    pub fn remote(&self) -> Remote {
        Remote(self.shared.clone())
    }

    /// What types for Auri (braille input).
    pub fn typist(&self) -> Typist {
        Typist(self.shared.clone())
    }

    /// What passes keys on to the application.
    pub fn passer(&self) -> Passer {
        Passer(self.shared.clone())
    }

    /// Release every key and stop the backend.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.release();
        self.shared.wake();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for X11Backend {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.shutdown();
        }
    }
}

fn key_name(key: AuriKey) -> &'static str {
    match key {
        AuriKey::Insert => "Insert",
        AuriKey::KeypadInsert => "Keypad Insert",
        AuriKey::CapsLock => "Caps Lock",
    }
}
