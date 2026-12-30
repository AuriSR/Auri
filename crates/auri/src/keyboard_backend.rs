//! The keyboard backend in use: the X server's or the key helper's, as one
//! thing to the rest of this module.

use auri_input::helper::{self, HelperBackend, XkbNames};
use auri_input::x11::{self, Captured, X11Backend};
use auri_input::{KeyLayer, Keymap};
use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(super) enum Backend {
    X11(X11Backend),
    Helper(HelperBackend),
}

/// A shortcut that is being asked for.
pub(super) enum Waiting {
    X11(x11::Capture),
    Helper(helper::Capture),
}

impl Waiting {
    pub(super) fn wait(&self, timeout: Duration) -> Option<Captured> {
        match self {
            Waiting::X11(capture) => capture.wait(timeout),
            Waiting::Helper(capture) => capture.wait(timeout),
        }
    }
}

/// Passes keys on to the application.
pub(super) enum Passer {
    X11(x11::Passer),
    Helper(helper::Passer),
}

impl Passer {
    pub(super) fn pass_taken(&self, at: Instant) -> bool {
        match self {
            Passer::X11(passer) => passer.pass_taken(at),
            Passer::Helper(passer) => passer.pass_taken(at),
        }
    }

    pub(super) fn pass_next(&self) {
        match self {
            Passer::X11(passer) => passer.pass_next(),
            Passer::Helper(passer) => passer.pass_next(),
        }
    }
}

impl Backend {
    pub(super) fn warnings(&self) -> Vec<String> {
        match self {
            Backend::X11(b) => b.warnings().to_vec(),
            // The helper tells of its keyboards a moment later (see `watch`).
            Backend::Helper(_) => Vec::new(),
        }
    }

    /// What moves and clicks the pointer in a Wayland session.
    pub(super) fn pointer(&self) -> Option<helper::Pointer> {
        match self {
            Backend::X11(_) => None,
            Backend::Helper(b) => b.pointer(),
        }
    }

    pub(super) fn stop(self) {
        match self {
            Backend::X11(b) => b.stop(),
            Backend::Helper(b) => b.stop(),
        }
    }

    pub(super) fn set_mask(&self, mask: u32) -> bool {
        match self {
            Backend::X11(b) => b.layer().set_mask(mask),
            Backend::Helper(b) => b.layer().set_mask(mask),
        }
    }

    pub(super) fn set_typed_characters(&self, on: bool) {
        match self {
            Backend::X11(b) => b.set_typed_characters(on),
            Backend::Helper(b) => b.set_typed_characters(on),
        }
    }

    pub(super) fn release(&self) {
        match self {
            Backend::X11(b) => b.releaser().release(),
            Backend::Helper(b) => b.releaser().release(),
        }
    }

    pub(super) fn set_keymap(&self, keymap: Keymap) {
        match self {
            Backend::X11(b) => b.set_keymap(keymap),
            Backend::Helper(b) => b.set_keymap(keymap),
        }
    }

    pub(super) fn set_layers(&self, layers: Vec<KeyLayer>) -> bool {
        match self {
            Backend::X11(b) => b.set_layers(layers),
            Backend::Helper(b) => b.set_layers(layers),
        }
    }

    pub(super) fn set_double_press(&self, gap: Duration) {
        match self {
            Backend::X11(b) => b.set_double_press(gap),
            Backend::Helper(b) => b.set_double_press(gap),
        }
    }

    /// The layout in use, where the backend is not told by an X server.
    pub(super) fn set_layout(&self, layout: XkbNames) {
        if let Backend::Helper(b) = self {
            b.set_layout(layout);
        }
    }

    /// How a key that Auri keeps repeats while it is held, where the
    /// backend repeats it itself (an X server repeats every key).
    pub(super) fn set_repeat(&self, delay: Duration, interval: Duration) {
        if let Backend::Helper(b) = self {
            b.set_repeat(delay, interval);
        }
    }

    /// The X server's time of the key pressed last; the key helper has no such time.
    pub(super) fn key_time(&self) -> Option<u32> {
        match self {
            Backend::X11(b) => b.key_time().get(),
            Backend::Helper(_) => None,
        }
    }

    /// Where the pointer is on the screen, in an X11 session; a Wayland
    /// session tells no program where the pointer is.
    pub(super) fn pointer_position(&self) -> Option<(i32, i32)> {
        match self {
            Backend::X11(b) => b.pointer_position(),
            Backend::Helper(_) => None,
        }
    }

    /// The size of the screen, in an X11 session.
    pub(super) fn screen_size(&self) -> Option<(i32, i32)> {
        match self {
            Backend::X11(b) => b.screen_size(),
            Backend::Helper(_) => None,
        }
    }

    /// The clipboard of an X11 session, through the backend's connection.
    pub(super) fn clipboard_set(&self, text: &str) -> bool {
        match self {
            Backend::X11(b) => b.clipboard().set(text),
            Backend::Helper(_) => wayland_clipboard(text),
        }
    }

    pub(super) fn capture(&self) -> Option<Waiting> {
        match self {
            Backend::X11(b) => b.capture().ok().map(Waiting::X11),
            Backend::Helper(b) => b.capture().ok().map(Waiting::Helper),
        }
    }

    /// Every key goes to another computer, or comes back here (Remote
    /// Access). The key helper of a Wayland session cannot do this yet.
    pub(super) fn remote_keys(&self, on: bool) -> bool {
        match self {
            Backend::X11(b) => b.remote().send_keys(on),
            Backend::Helper(b) => b.remote().send_keys(on),
        }
    }

    /// Type for braille input: text where the caret is, or a key with its modifiers.
    pub(super) fn typing(&self, typing: auri_core::Typing) -> bool {
        // What Auri types is no key of the Resource Monitor. The state owner
        // switched its keys off already, on a thread that may not have come to it.
        match self {
            Backend::X11(b) => b.layer().drop_front(),
            Backend::Helper(b) => b.layer().drop_front(),
        }
        match (self, typing) {
            (Backend::X11(b), auri_core::Typing::Text(text)) => b.typist().text(&text),
            (Backend::X11(b), auri_core::Typing::Key { key, modifiers }) => b.typist().key(&key, &modifiers),
            // A key of the agent's that is bound to a command it may not run is not pressed.
            (Backend::X11(b), auri_core::Typing::AgentKey { key, modifiers }) => b.typist().key_when(&key, &modifiers, &auri_core::agent_runs),
            (Backend::Helper(b), auri_core::Typing::Text(text)) => b.typist().text(&text),
            (Backend::Helper(b), auri_core::Typing::Key { key, modifiers }) => b.typist().key(&key, &modifiers),
            (Backend::Helper(b), auri_core::Typing::AgentKey { key, modifiers }) => b.typist().key_when(&key, &modifiers, &auri_core::agent_runs),
        }
    }

    /// What the keys of the letter block type in the layout in use now (Remote Access).
    pub(super) fn layout_letters(&self) -> Option<HashMap<u16, char>> {
        match self {
            Backend::X11(b) => b.remote().letters(),
            Backend::Helper(b) => Some(b.remote().letters()),
        }
    }

    /// Type a key another computer sent (Remote Access), by its evdev code.
    pub(super) fn remote_type(&self, code: u16, pressed: bool) -> bool {
        match self {
            Backend::X11(b) => b.remote().type_key(code, pressed),
            Backend::Helper(b) => b.remote().type_key(code, pressed),
        }
    }

    pub(super) fn passer(&self) -> Passer {
        match self {
            Backend::X11(b) => Passer::X11(b.passer()),
            Backend::Helper(b) => Passer::Helper(b.passer()),
        }
    }
}

/// How long `wl-copy` may take before the text counts as copied all the same.
const CLIPBOARD_TAKEN: std::time::Duration = std::time::Duration::from_millis(250);

/// Put text on the clipboard of a Wayland session. A compositor takes the
/// clipboard only from a window that has the keyboard, which Auri has
/// none of; the program `wl-copy` (of the package wl-clipboard) knows how
/// to give it text all the same, on every compositor, and stays to hand
/// the text out. False without that program, and when it could not do it.
pub(super) fn wayland_clipboard(text: &str) -> bool {
    let started = Command::new("wl-copy").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = started else {
        tracing::warn!("nothing was put on the clipboard: the program wl-copy (package wl-clipboard) is not installed");
        return false;
    };
    let written = child.stdin.take().is_some_and(|mut pipe| pipe.write_all(text.as_bytes()).is_ok());
    // It goes on in a process of its own once it has the clipboard; the one started here ends then.
    let until = std::time::Instant::now() + CLIPBOARD_TAKEN;
    while std::time::Instant::now() < until {
        match child.try_wait() {
            Ok(Some(ended)) => return written && ended.success(),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(3)),
            Err(_) => break,
        }
    }
    let _ = std::thread::Builder::new().name("auri-clipboard".into()).spawn(move || {
        let _ = child.wait();
    });
    written
}
