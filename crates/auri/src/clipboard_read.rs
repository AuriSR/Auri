//! The text on the clipboard (NVDA+C). In a Wayland session it is read by
//! the program wl-paste (package wl-clipboard, whose wl-copy puts text on
//! it for Auri); where that cannot, and in an X11 session, it is asked for
//! as an X11 program asks for it, on a connection of its own (through
//! Xwayland in a Wayland session, which hands over the clipboard).
//!
//! Never logged: what is on the clipboard is the user's.

use auri_core::ClipboardUnread;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, Property, WindowClass};
use x11rb::protocol::Event;

/// How long the program that holds the clipboard may take to hand it over.
const ANSWER: Duration = Duration::from_secs(2);
/// The most of it that is read: far more than is ever said.
const MAX_BYTES: usize = 8 << 20;

/// The text on the clipboard; `Ok(None)` when there is none, or it is not text.
pub(crate) async fn text() -> Result<Option<String>, ClipboardUnread> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|d| !d.is_empty());
    if wayland {
        if let Ok(text) = wl_paste("wl-paste").await {
            return Ok(text);
        }
    }
    let display = std::env::var("DISPLAY").ok().filter(|d| !d.is_empty()).ok_or(ClipboardUnread)?;
    tokio::task::spawn_blocking(move || x11_text(&display, ANSWER)).await.map_err(|_| ClipboardUnread)?
}

/// `program` is wl-paste. That there is no text it says in words alone: it
/// ends with the same number when it could not reach the compositor.
async fn wl_paste(program: impl AsRef<std::ffi::OsStr>) -> Result<Option<String>, ClipboardUnread> {
    use tokio::io::AsyncReadExt;
    let mut child = tokio::process::Command::new(program)
        .args(["--no-newline", "--type", "text"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| ClipboardUnread)?;
    let (mut stdout, stderr) = (child.stdout.take().ok_or(ClipboardUnread)?, child.stderr.take().ok_or(ClipboardUnread)?);
    // No more than is kept is read: what is copied may be far larger.
    let reading = async {
        let (mut bytes, mut complaint) = (Vec::new(), Vec::new());
        (&mut stdout).take(MAX_BYTES as u64).read_to_end(&mut bytes).await.ok()?;
        if bytes.len() < MAX_BYTES {
            stderr.take(4096).read_to_end(&mut complaint).await.ok()?;
            if !child.wait().await.ok()?.success() {
                let complaint = String::from_utf8_lossy(&complaint);
                let nothing = ["Nothing is copied", "No selection", "not available as requested type"];
                return nothing.iter().any(|said| complaint.contains(said)).then_some(None);
            }
        }
        Some(Some(String::from_utf8_lossy(&bytes).into_owned()))
    };
    tokio::time::timeout(ANSWER, reading).await.ok().flatten().ok_or(ClipboardUnread)
}

/// Ask the program that holds the clipboard of `display` for its text, as UTF-8.
fn x11_text(display: &str, within: Duration) -> Result<Option<String>, ClipboardUnread> {
    held_text(display, within).ok_or(ClipboardUnread)
}

/// `None` when the X server or that program did not answer.
fn held_text(display: &str, within: Duration) -> Option<Option<String>> {
    let (conn, screen) = x11rb::connect(Some(display)).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let atom = |name: &[u8]| conn.intern_atom(false, name).ok()?.reply().ok().map(|r| r.atom);
    let (clipboard, utf8, property, incr) = (atom(b"CLIPBOARD")?, atom(b"UTF8_STRING")?, atom(b"_AURI_CLIPBOARD")?, atom(b"INCR")?);
    if conn.get_selection_owner(clipboard).ok()?.reply().ok()?.owner == x11rb::NONE {
        return Some(None);
    }
    let window = conn.generate_id().ok()?;
    let aux = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    conn.create_window(0, window, root, -1, -1, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &aux).ok()?.check().ok()?;
    conn.convert_selection(window, clipboard, utf8, property, x11rb::CURRENT_TIME).ok()?;
    conn.flush().ok()?;
    let deadline = Instant::now() + within;
    let refused = match next_event(&conn, deadline, |e| matches!(e, Event::SelectionNotify(n) if n.requestor == window))? {
        Event::SelectionNotify(n) => n.property == x11rb::NONE,
        _ => true,
    };
    if refused {
        return Some(None);
    }
    let longest = (MAX_BYTES / 4) as u32;
    let first = conn.get_property(true, window, property, AtomEnum::ANY, 0, longest).ok()?.reply().ok()?;
    conn.flush().ok()?;
    let bytes = if first.type_ == incr {
        // A long text comes in pieces: each one is asked for by deleting the one before.
        let mut bytes = Vec::new();
        loop {
            next_event(&conn, deadline, |e| matches!(e, Event::PropertyNotify(p) if p.window == window && p.atom == property && p.state == Property::NEW_VALUE))?;
            let piece = conn.get_property(true, window, property, AtomEnum::ANY, 0, longest).ok()?.reply().ok()?;
            conn.flush().ok()?;
            if piece.value.is_empty() {
                break bytes;
            }
            bytes.extend_from_slice(&piece.value);
            if bytes.len() >= MAX_BYTES {
                bytes.truncate(MAX_BYTES);
                break bytes;
            }
        }
    } else if first.type_ == utf8 {
        first.value
    } else {
        return Some(None);
    };
    Some(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

/// The next event that `wanted` takes, before `deadline`.
fn next_event(conn: &impl Connection, deadline: Instant, wanted: impl Fn(&Event) -> bool) -> Option<Event> {
    loop {
        match conn.poll_for_event().ok()? {
            Some(event) if wanted(&event) => return Some(event),
            Some(_) => {}
            None if Instant::now() >= deadline => return None,
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

#[cfg(test)]
#[path = "clipboard_read_tests.rs"]
mod tests;
