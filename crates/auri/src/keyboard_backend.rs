//! The keyboard backend in use: the X server's or the key helper's, as one
//! thing to the rest of this module.

use auri_input::helper::{self, HelperBackend, XkbNames};
use auri_input::x11::{self, Captured, X11Backend};
use auri_input::{KeyLayer, Keymap};
use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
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

/// How long `wl-copy` is waited for. A text it has taken by then counts as
/// copied, whatever it does with it later.
const CLIPBOARD_TAKEN: Duration = Duration::from_millis(250);

/// Put text on the clipboard of a Wayland session. A compositor takes the
/// clipboard only from a window that has the keyboard, which Auri has
/// none of; the program `wl-copy` (of the package wl-clipboard) knows how
/// to give it text all the same, on every compositor, and stays to hand
/// the text out. False without that program, and when it could not do it.
pub(super) fn wayland_clipboard(text: &str) -> bool {
    hand_over(Command::new("wl-copy"), text)
}

/// Give `text` to a program that puts it on the clipboard. The program is
/// waited for on a thread of its own: one that does not read keeps whoever
/// copies no longer than one that does.
fn hand_over(mut program: Command, text: &str) -> bool {
    let started = program.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = started else {
        tracing::warn!("nothing was put on the clipboard: the program wl-copy (package wl-clipboard) is not installed");
        return false;
    };
    let text = text.to_owned();
    let (tell, told) = channel();
    let waiting = std::thread::Builder::new().name("auri-clipboard".into()).spawn(move || {
        // The pipe is closed right after, which is the end of the text.
        let _ = tell.send(child.stdin.take().is_some_and(|mut pipe| pipe.write_all(text.as_bytes()).is_ok()));
        // It goes on in a process of its own once it has the clipboard; the one started here ends then.
        let _ = tell.send(child.wait().is_ok_and(|ended| ended.success()));
    });
    if let Err(e) = waiting {
        tracing::warn!(error = %e, "nothing was put on the clipboard");
        return false;
    }
    let until = Instant::now() + CLIPBOARD_TAKEN;
    let in_time = || told.recv_timeout(until.saturating_duration_since(Instant::now()));
    in_time().unwrap_or(false) && in_time().unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut shell = Command::new("sh");
        shell.args(["-c", script]);
        shell
    }

    #[test]
    fn a_text_counts_as_copied_once_the_program_took_it() {
        assert!(hand_over(shell("cat >/dev/null"), "text"));
        // One that stays in front with the clipboard is not waited for.
        assert!(hand_over(shell("cat >/dev/null; exec sleep 2"), "text"));
        assert!(!hand_over(shell("cat >/dev/null; exit 1"), "text"));
        assert!(!hand_over(Command::new("/no/such/program"), "text"));
    }

    #[test]
    fn a_program_that_does_not_read_keeps_nobody_waiting() {
        let started = Instant::now();
        // More than a pipe holds.
        assert!(!hand_over(shell("exec sleep 5"), &"text".repeat(100_000)));
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
