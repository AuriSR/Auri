//! Wiring the keyboard backend to the rest of Auri, and keeping the user's
//! keyboard safe when something goes wrong.
//!
//! Where the keys come from is the session's: the X server in an X11
//! session, Auri's key helper in a Wayland session (see `session`). The
//! rest of Auri does not know which.

#[path = "keyboard_backend.rs"]
mod backend;
#[path = "keyboard_events.rs"]
mod events;
#[path = "keyboard_guard.rs"]
mod guard;
#[path = "keyboard_watch.rs"]
mod watch;

use crate::session::{Display, Session};
use auri_core::{HostNews, KeyCause, KeyPass, UserInput};
use auri_i18n::{key_helper_text, KeyHelperMessage, Language, Message};
use auri_input::capslock::{self, Restored, Who};
use auri_input::helper::{HelperBackend, HelperConfig, NotServed, Pointer, XkbNames};
use auri_input::user::Bindings;
use auri_input::x11::{Captured, X11Backend, X11Config};
use auri_input::{AuriKey, InputError, InputEvent, KeyClass};
use auri_speech::SpeechHandle;
use backend::Backend;
pub use guard::{keymap_guardian, recover, Guardian};
use std::path::PathBuf;
use std::process::ChildStdin;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// What the keyboard backend is started with. All of it can be changed
/// while Auri runs: the keys of the commands at once, the Auri keys by
/// starting the backend anew.
#[derive(Clone, Debug)]
pub struct Setup {
    /// The names of the Auri keys, as the configuration has them.
    pub auri_keys: Vec<String>,
    /// The keys of the commands: the built-in ones of the layout with the user's changes.
    pub bindings: Bindings,
    /// The longest gap that counts as a double press or a repeated shortcut.
    pub double_press: Duration,
}

/// Auri's keyboard: the backend when it runs, and what keeps it safe.
/// Cheap to clone; every clone is the same keyboard.
#[derive(Clone)]
pub struct Keyboard(Arc<Inner>);

/// Where the keys of the session come from.
enum Route {
    /// The X server of this display.
    X11(String),
    /// Auri's key helper, at this socket or where it usually is.
    Helper(Option<PathBuf>),
}

/// What the key thread leaves for the others to see.
#[derive(Default)]
struct Flags {
    /// The backend stopped by itself: keys are no longer captured.
    lost: AtomicBool,
    /// The emergency chord was pressed: keys are captured again only when the user asks.
    released: AtomicBool,
    /// When the backend stopped by itself, the last few times.
    losses: Mutex<Vec<Instant>>,
}

struct Inner {
    route: Route,
    /// The running backend; `None` while keys are not captured.
    backend: Mutex<Option<Backend>>,
    /// What keys are captured with, for as long as capturing them is
    /// wanted: the key helper may serve Auri later than now.
    wanted: Mutex<Option<Setup>>,
    flags: Arc<Flags>,
    /// The keyboard layout in use, where the desktop and not an X server says it.
    layout: Mutex<XkbNames>,
    /// How a held key repeats there, when the desktop says.
    repeat: Mutex<Option<(Duration, Duration)>>,
    /// Held open for as long as Auri lives; the keymap guardian acts when it closes.
    guardian_pipe: Mutex<Option<ChildStdin>>,
    speech: SpeechHandle,
    commands: mpsc::UnboundedSender<UserInput>,
    /// How the user hears of the key helper, once Auri speaks.
    voice: Mutex<Option<watch::Voice>>,
    /// The groups of plain keys asked for last: a backend that is started
    /// anew takes them again.
    mask: AtomicU32,
    /// The state owner asks for the characters keys type for the application.
    typed_characters: AtomicBool,
}

/// What came of asking the user for a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureOutcome {
    Gesture(auri_input::Gesture),
    /// A key of the braille display, by its name (BRLTTY's).
    DisplayKey(&'static str),
    Cancelled,
    TimedOut,
    /// The keyboard could not be held: keys are not captured, or another program holds it.
    Unavailable,
}

impl Keyboard {
    /// How the desktop repeats a held key: a key Auri keeps repeats so
    /// too. Kept for a backend started later.
    pub fn set_repeat(&self, delay: Duration, interval: Duration) {
        *self.0.repeat.lock().unwrap_or_else(PoisonError::into_inner) = Some((delay, interval));
        if let Some(backend) = self.backend().as_ref() {
            backend.set_repeat(delay, interval);
        }
    }

    /// The keyboard of this session, not yet capturing. `None` in a session
    /// without a display.
    pub fn open(session: &Session, speech: SpeechHandle, commands: mpsc::UnboundedSender<UserInput>) -> Option<Keyboard> {
        let route = match &session.display {
            Display::X11(display) => {
                // An earlier Auri may have died with the keyboard description modified.
                match capslock::restore(display, Who::IfOwnerGone) {
                    Ok(Restored::Done) => tracing::warn!("restored the keyboard description left by an earlier Auri"),
                    Ok(_) => {}
                    Err(e) => tracing::warn!(error = %e, "could not restore the keyboard description"),
                }
                Route::X11(display.clone())
            }
            Display::Wayland => Route::Helper(None),
            Display::None => return None,
        };
        let keyboard = Keyboard::by(route, speech, commands);
        if keyboard.by_helper() {
            watch::watch(Arc::downgrade(&keyboard.0));
        }
        Some(keyboard)
    }

    fn by(route: Route, speech: SpeechHandle, commands: mpsc::UnboundedSender<UserInput>) -> Keyboard {
        Keyboard(Arc::new(Inner {
            route,
            backend: Mutex::new(None),
            wanted: Mutex::new(None),
            flags: Arc::new(Flags::default()),
            layout: Mutex::new(XkbNames::default()),
            repeat: Mutex::new(None),
            guardian_pipe: Mutex::new(None),
            speech,
            commands,
            voice: Mutex::new(None),
            mask: AtomicU32::new(0),
            typed_characters: AtomicBool::new(false),
        }))
    }

    /// What the user should know of the key helper is told through `news`
    /// from now on. What is told once and for all is remembered in `kept`,
    /// a directory; without one it is not told.
    pub fn tell_through(&self, news: mpsc::UnboundedSender<HostNews>, language: Language, kept: Option<PathBuf>) {
        *self.0.voice.lock().unwrap_or_else(PoisonError::into_inner) = Some(watch::Voice { news, language, kept });
    }

    /// Why there are no commands, in words for the user, after `start` failed.
    pub fn unavailable(&self, language: Language, why: &InputError) -> String {
        let message = match (&self.0.route, why) {
            (Route::X11(_), _) => return auri_i18n::text(language, &Message::KeyboardUnavailable),
            (Route::Helper(_), InputError::Helper(NotServed::Absent, _)) => KeyHelperMessage::Absent,
            (Route::Helper(_), InputError::Helper(NotServed::Refused, _)) => KeyHelperMessage::Refused,
            (Route::Helper(_), InputError::Helper(NotServed::Busy, _)) => KeyHelperMessage::Busy,
            (Route::Helper(_), InputError::Helper(NotServed::Version, _)) => KeyHelperMessage::Version,
            (Route::Helper(_), _) => KeyHelperMessage::Failed,
        };
        key_helper_text(language, message)
    }

    /// What moves and clicks the pointer, in a Wayland session whose key
    /// helper does that and serves Auri now. Asked for each time it is
    /// needed: a helper that is started anew gives another.
    pub fn pointer(&self) -> Option<Pointer> {
        self.backend().as_ref().and_then(Backend::pointer)
    }

    fn backend(&self) -> std::sync::MutexGuard<'_, Option<Backend>> {
        self.0.backend.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the keys come from the key helper (a Wayland session).
    pub fn by_helper(&self) -> bool {
        matches!(self.0.route, Route::Helper(_))
    }

    /// The keyboard layout in use, as the desktop says it: what a key
    /// types, where no X server says. Kept for a backend started later.
    pub fn set_layout(&self, layout: XkbNames) {
        *self.0.layout.lock().unwrap_or_else(PoisonError::into_inner) = layout.clone();
        if let Some(backend) = self.backend().as_ref() {
            backend.set_layout(layout);
        }
    }

    /// Start capturing keys, or start anew with another setup. A backend
    /// that runs is stopped first: its keys are given back and Caps Lock
    /// locks again before the new one takes what it needs, so the keyboard
    /// is never left between two states. Returns what the user should be
    /// told (a key that could not be used); an error when no key is
    /// captured afterwards. Of the key helper, what there is to tell comes
    /// later, by itself (see `watch`).
    pub fn start(&self, setup: &Setup) -> Result<Vec<String>, InputError> {
        let mut auri_keys = Vec::new();
        for k in &setup.auri_keys {
            match AuriKey::parse(k) {
                Some(key) if !auri_keys.contains(&key) => auri_keys.push(key),
                Some(_) => {}
                None => tracing::warn!(key = %k, "unknown Auri key; ignored"),
            }
        }
        if auri_keys.is_empty() {
            auri_keys = vec![AuriKey::Insert, AuriKey::KeypadInsert];
        }
        let mut slot = self.backend();
        if let Some(old) = slot.take() {
            old.stop();
        }
        // Asked for by the user: what stopped the keys before is over.
        *self.0.wanted.lock().unwrap_or_else(PoisonError::into_inner) = Some(setup.clone());
        self.0.flags.lost.store(false, Ordering::SeqCst);
        self.0.flags.released.store(false, Ordering::SeqCst);
        let sink = events::sink(self.0.speech.clone(), self.0.commands.clone(), self.0.flags.clone());
        let backend = match &self.0.route {
            Route::X11(display) => {
                // Started before the keyboard is modified, so that even an immediate kill is covered.
                if auri_keys.contains(&AuriKey::CapsLock) {
                    let mut pipe = self.0.guardian_pipe.lock().unwrap_or_else(PoisonError::into_inner);
                    if pipe.is_none() {
                        *pipe = guard::spawn_keymap_guardian(display);
                    }
                }
                let cfg = X11Config {
                    display: Some(display.clone()),
                    auri_keys,
                    keymap: setup.bindings.chords.clone(),
                    layers: setup.bindings.layers.clone(),
                    double_press: setup.double_press,
                };
                Backend::X11(X11Backend::start(cfg, sink)?)
            }
            Route::Helper(socket) => {
                let cfg = HelperConfig {
                    socket: socket.clone(),
                    auri_keys,
                    keymap: setup.bindings.chords.clone(),
                    layers: setup.bindings.layers.clone(),
                    double_press: setup.double_press,
                    layout: self.0.layout.lock().unwrap_or_else(PoisonError::into_inner).clone(),
                };
                Backend::Helper(HelperBackend::start(cfg, sink)?)
            }
        };
        if let Some((delay, interval)) = *self.0.repeat.lock().unwrap_or_else(PoisonError::into_inner) {
            backend.set_repeat(delay, interval);
        }
        let warnings = backend.warnings();
        let mask = self.0.mask.load(Ordering::SeqCst);
        if mask != 0 && !backend.set_mask(mask) {
            tracing::warn!("some keys of browse mode are held by another program");
        }
        backend.set_typed_characters(self.0.typed_characters.load(Ordering::SeqCst));
        *slot = Some(backend);
        Ok(warnings)
    }

    /// Stop capturing keys: every key is the applications' again.
    pub fn stop(&self) {
        *self.0.wanted.lock().unwrap_or_else(PoisonError::into_inner) = None;
        if let Some(backend) = self.backend().take() {
            backend.stop();
        }
    }

    /// The groups of plain keys that are Auri's now, a bit for each.
    pub fn layer_mask(&self) -> u32 {
        self.0.mask.load(Ordering::SeqCst)
    }

    /// Whether keys are captured.
    pub fn is_running(&self) -> bool {
        self.backend().is_some() && !self.0.flags.lost.load(Ordering::SeqCst)
    }

    /// Give every key back at once, from any thread (for the guardian).
    pub fn release(&self) {
        if let Some(backend) = self.backend().as_ref() {
            backend.release();
        }
    }

    /// Where the pointer is on the screen; `None` in a Wayland session.
    pub fn pointer_position(&self) -> Option<(i32, i32)> {
        self.backend().as_ref().and_then(|b| b.pointer_position())
    }

    /// The size of the screen; `None` in a Wayland session.
    pub fn screen_size(&self) -> Option<(i32, i32)> {
        self.backend().as_ref().and_then(|b| b.screen_size())
    }

    /// Put text on the clipboard; false when it could not be taken.
    pub fn clipboard_set(&self, text: &str) -> bool {
        match self.0.route {
            Route::X11(_) => self.backend().as_ref().is_some_and(|b| b.clipboard_set(text)),
            // The clipboard of a Wayland session is not the key helper's.
            Route::Helper(_) => backend::wayland_clipboard(text),
        }
    }

    /// Every key goes to another computer (`true`), or to this one again
    /// (Remote Access). False when the keyboard cannot be held.
    pub fn remote_keys(&self, on: bool) -> bool {
        self.backend().as_ref().is_some_and(|b| b.remote_keys(on)) || !on
    }

    /// Type for braille input, as the keyboard would.
    pub fn typing(&self, typing: auri_core::Typing) -> bool {
        self.backend().as_ref().is_some_and(|b| b.typing(typing))
    }

    /// What the keys of the letter block type on their first level in the
    /// layout in use now, by evdev code; `None` when the keyboard is not read.
    pub fn layout_letters(&self) -> Option<std::collections::HashMap<u16, char>> {
        self.backend().as_ref().and_then(|b| b.layout_letters())
    }

    /// Press or release a key another computer sent, by its evdev code.
    pub fn remote_type(&self, code: u16, pressed: bool) -> bool {
        self.backend().as_ref().is_some_and(|b| b.remote_type(code, pressed))
    }

    /// The keys of the commands from now on.
    pub fn set_bindings(&self, bindings: &Bindings) {
        // Also for a keyboard that is started later, or again (the key helper may
        // come and go): keys that came since the start, as those of add-ons do, stay.
        if let Some(setup) = self.0.wanted.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
            setup.bindings = bindings.clone();
        }
        if let Some(backend) = self.backend().as_ref() {
            backend.set_keymap(bindings.chords.clone());
            if !backend.set_layers(bindings.layers.clone()) {
                tracing::warn!("some keys of browse mode are held by another program");
            }
        }
    }

    pub fn set_double_press(&self, gap: Duration) {
        if let Some(backend) = self.backend().as_ref() {
            backend.set_double_press(gap);
        }
    }

    /// The X server's time of the key pressed last.
    pub fn key_time(&self) -> Option<u32> {
        self.backend().as_ref().and_then(Backend::key_time)
    }

    /// Wait for the next shortcut the user presses, or a key of the braille
    /// display that comes through `display`, at most `timeout`. The
    /// whole keyboard is held meanwhile; applications report that as their
    /// window losing the focus, which the state owner is told to expect,
    /// as it is for the Auri key.
    pub fn capture(&self, timeout: Duration, display: &std::sync::mpsc::Receiver<&'static str>) -> CaptureOutcome {
        /// How often a key of the braille display is looked for meanwhile.
        const LOOK: Duration = Duration::from_millis(50);
        let Some(capture) = self.backend().as_ref().and_then(Backend::capture) else { return CaptureOutcome::Unavailable };
        let _ = self.0.commands.send(UserInput::AuriModifier { held: true, at: Instant::now() });
        let deadline = Instant::now() + timeout;
        let outcome = loop {
            if let Ok(name) = display.try_recv() {
                break CaptureOutcome::DisplayKey(name);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break CaptureOutcome::TimedOut;
            }
            match capture.wait(left.min(LOOK)) {
                Some(Captured::Gesture(gesture)) => break CaptureOutcome::Gesture(gesture),
                Some(Captured::Cancelled) => break CaptureOutcome::Cancelled,
                // The backend is gone: no shortcut comes any more.
                Some(Captured::Ended) => break CaptureOutcome::Unavailable,
                None => {}
            }
        };
        drop(capture);
        let _ = self.0.commands.send(UserInput::AuriModifier { held: false, at: Instant::now() });
        outcome
    }

    /// A switch for the characters keys type for the application: reported
    /// while it is on, never otherwise. It makes its caller wait for nothing.
    pub fn typed_switch(&self) -> impl Fn(bool) + Send + Sync + 'static {
        let keyboard = self.clone();
        move |on| {
            keyboard.0.typed_characters.store(on, Ordering::SeqCst);
            if let Some(backend) = keyboard.backend().as_ref() {
                backend.set_typed_characters(on);
            }
        }
    }

    /// A switch for the groups of plain keys that are Auri's (a bit for each
    /// group, in the order of `Keymap::layers`, which is the order of
    /// `auri_core::layers`). It never makes its caller wait: taking and
    /// giving back keys is done on a thread of its own, in the order asked for.
    pub fn layer_switch(&self) -> impl Fn(u32) + Send + Sync + 'static {
        let keyboard = self.clone();
        let (tx, rx) = std::sync::mpsc::channel::<u32>();
        let spawned = std::thread::Builder::new().name("auri-layer".into()).spawn(move || {
            while let Ok(mut on) = rx.recv() {
                // Only the newest wish counts.
                while let Ok(newer) = rx.try_recv() {
                    on = newer;
                }
                keyboard.0.mask.store(on, Ordering::SeqCst);
                let complete = keyboard.backend().as_ref().is_none_or(|b| b.set_mask(on));
                if !complete {
                    tracing::warn!("some keys of browse mode are held by another program");
                }
            }
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "the keys of browse mode are not available");
        }
        let tx = std::sync::Mutex::new(tx);
        move |on| {
            let _ = tx.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send(on);
        }
    }
}

impl Keyboard {
    /// Passes keys on to the application when the state owner asks (see
    /// [`KeyPass`]). It never makes its caller wait: the keys are typed on
    /// a thread of their own, in the order asked for.
    pub fn key_passer(&self) -> impl Fn(KeyPass) + Send + Sync + 'static {
        let keyboard = self.clone();
        let (tx, rx) = std::sync::mpsc::channel::<KeyPass>();
        let spawned = std::thread::Builder::new().name("auri-pass".into()).spawn(move || {
            while let Ok(pass) = rx.recv() {
                let Some(passer) = keyboard.backend().as_ref().map(Backend::passer) else { continue };
                match pass {
                    KeyPass::Taken { at } => {
                        if !passer.pass_taken(at) {
                            tracing::debug!("no key to pass on to the application");
                        }
                    }
                    KeyPass::Next => passer.pass_next(),
                }
            }
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "keys cannot be passed on to applications");
        }
        let tx = Mutex::new(tx);
        move |pass| {
            let _ = tx.lock().unwrap_or_else(PoisonError::into_inner).send(pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use auri_input::{Keymap, Layout};

    #[test]
    fn the_groups_of_keys_are_in_the_order_the_state_owner_names_them() {
        use auri_core::layers;
        let groups = Keymap::layers();
        let has = |bit: u32, key: &str| groups[bit.trailing_zeros() as usize].keymap.command(&auri_input::Gesture::parse(key).unwrap()).is_some();
        assert!(has(layers::MOVE, "down") && has(layers::LETTERS, "h") && has(layers::TAB, "tab"));
        assert!(has(layers::ESCAPE, "escape") && has(layers::MODAL, "enter") && has(layers::REVIEW, "kp7"));
        assert!(has(layers::OPEN, "alt+down") && has(layers::OPEN, "alt+up"));
        assert!(has(layers::TOUCH, "right") && has(layers::TOUCH, "kpplus"));
        assert!(has(layers::OFFICE_TABLE, "control+alt+down") && has(layers::OFFICE_TABLE, "control+alt+home"));
        assert!(has(layers::RESULT, "down") && has(layers::RESULT, "escape"));
        assert!(has(layers::MATH, "down") && has(layers::MATH, "control+shift+9"));
        assert!(has(layers::OFFICE_BROWSE, "enter") && has(layers::OFFICE_BROWSE, "control+backspace"));
        assert!(has(layers::RESOURCES, "space") && has(layers::RESOURCES, "shift+g"));
        assert_eq!(groups.len(), 13);
        // Every key of every group runs a command that exists.
        for (gesture, command) in groups.iter().flat_map(|g| g.keymap.bindings()) {
            assert!(auri_core::lookup_command(command).is_some(), "{gesture} runs {command}, which does not exist");
        }
        for layout in [Layout::Desktop, Layout::Laptop] {
            for (gesture, command) in Keymap::for_layout(layout).bindings() {
                assert!(auri_core::lookup_command(command).is_some(), "{gesture} runs {command}, which does not exist");
            }
        }
    }
}
