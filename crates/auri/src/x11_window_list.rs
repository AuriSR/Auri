//! The open windows, as a taskbar shows them, and going to one: what the
//! window manager of an X11 session tells (Extended Window Manager Hints).

use super::sayable;
use crate::x11_pointer::numbers;
use crate::x11_windows::{title, Atoms};
use auri_protocol::OpenWindow;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, Window};
use x11rb::rust_connection::RustConnection;

/// How long the window manager may take to go to a window.
const ACTIVE_WITHIN: Duration = Duration::from_secs(1);
/// The most dialogs that are followed from one to the window it was opened for.
const MOST_DIALOGS: usize = 8;
/// The most windows that are listed.
const MOST: u32 = 512;
/// Who asks for a window: a program the user chooses windows with, which is always heard.
const FROM_A_PAGER: u32 = 2;

fn connect(display: Option<&str>) -> Option<(RustConnection, Window)> {
    let (conn, screen) = x11rb::connect(display).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    Some((conn, root))
}

fn atom(conn: &RustConnection, name: &str) -> Option<Atom> {
    Some(conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom)
}

/// The windows the window manager lists; `None` when it lists none at all, or there is no window manager.
fn listed(conn: &RustConnection, root: Window) -> Option<Vec<Window>> {
    let list = conn.get_property(false, root, atom(conn, "_NET_CLIENT_LIST")?, AtomEnum::WINDOW, 0, MOST).ok()?.reply().ok()?;
    let windows: Vec<Window> = list.value32()?.collect();
    Some(windows)
}

pub(super) fn windows(display: Option<&str>) -> Option<Vec<OpenWindow>> {
    let (conn, root) = connect(display)?;
    let atoms = Atoms::intern(&conn)?;
    let (kind, state) = (atom(&conn, "_NET_WM_WINDOW_TYPE")?, atom(&conn, "_NET_WM_STATE")?);
    let not_shown =
        [atom(&conn, "_NET_WM_WINDOW_TYPE_DESKTOP")?, atom(&conn, "_NET_WM_WINDOW_TYPE_DOCK")?, atom(&conn, "_NET_WM_STATE_SKIP_TASKBAR")?];
    let shown = |window: &Window| {
        let said = [kind, state].map(|property| numbers(&conn, *window, property, AtomEnum::ATOM, 32));
        !said.iter().flatten().any(|atom| not_shown.contains(atom))
    };
    let class = |window: Window| {
        let class = conn.get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256).ok()?.reply().ok()?.value;
        sayable(&String::from_utf8_lossy(class.split(|b| *b == 0).nth(1)?))
    };
    let windows = listed(&conn, root)?.into_iter().filter(shown);
    Some(windows.filter_map(|id| Some(OpenWindow { id, title: sayable(&title(&conn, id, &atoms)).or_else(|| class(id))? })).collect())
}

/// Whether a window is of the same program as `window`, or was opened for it by another one, as some file dialogs are.
fn belongs_to(conn: &RustConnection, dialog: Window, window: Window) -> bool {
    let program = |window: Window| window & !conn.setup().resource_id_mask;
    let opened_for = |dialog: &Window| numbers(conn, *dialog, AtomEnum::WM_TRANSIENT_FOR.into(), AtomEnum::WINDOW, 1).first().copied();
    program(dialog) == program(window) || std::iter::successors(Some(dialog), opened_for).take(MOST_DIALOGS).any(|of| of == window)
}

/// Go to a window, wherever it is. False when there is none like that, and when the window manager does not go to it.
/// It is not asked to after `until`.
pub(super) fn activate(display: Option<&str>, window: Window, until: Instant) -> bool {
    let asked = || -> Option<()> {
        let (conn, root) = connect(display)?;
        listed(&conn, root)?.contains(&window).then_some(())?;
        let active = atom(&conn, "_NET_ACTIVE_WINDOW")?;
        let is = || numbers(&conn, root, active, AtomEnum::WINDOW, 1).first().copied().unwrap_or(0);
        let before = is();
        let message = ClientMessageEvent::new(32, window, active, [FROM_A_PAGER, x11rb::CURRENT_TIME, before, 0, 0]);
        (Instant::now() < until).then_some(())?;
        conn.send_event(false, root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, message).ok()?;
        conn.flush().ok()?;
        // The window of the list closes after this: by then the keyboard is to be where the user goes.
        let until = Instant::now() + ACTIVE_WITHIN;
        loop {
            let now = is();
            if now == window {
                return Some(());
            }
            if Instant::now() >= until {
                // One that waits for an answer to a question of its own gives the keyboard to the question.
                return (now != 0 && now != before && belongs_to(&conn, now, window)).then_some(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    asked().is_some()
}

#[cfg(test)]
#[path = "x11_window_list_tests.rs"]
mod tests;
