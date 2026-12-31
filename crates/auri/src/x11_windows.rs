//! The X server's own windows, for a window that says nothing of itself
//! through AT-SPI.
//!
//! mpv, games, SDL and other programs that draw their windows themselves
//! register nothing on the accessibility bus, so no window is reported
//! active as one of them becomes active, and Auri stayed where the user had
//! been. On Windows NVDA gives the focus to such a window itself, and says
//! its title. Here the window manager's `_NET_ACTIVE_WINDOW` says which
//! window is active, and the title, process and type are the window's own
//! properties. A thread of this module's own, on an X connection of its
//! own, follows that property and the title of the window it names.
//!
//! A window is told to the state owner as one with nothing to say of itself
//! when it is an application's own (not the desktop or a panel), it is on
//! the screen, and no application on the accessibility bus is of its
//! process. That is looked at a moment after it became active: an
//! application that is on the bus reports its window within some tens of
//! milliseconds, even one in a sandbox whose process the X server and the
//! bus do not agree on, and the state owner then goes by that report.
//!
//! Under gamescope (a game session, as on the Steam Deck) there is no window
//! manager: gamescope names the window it shows in `GAMESCOPE_FOCUSED_WINDOW`
//! on the root window, and the processes of the windows it may show in
//! `GAMESCOPE_FOCUSABLE_WINDOWS` (window, application, process), which are
//! followed instead.
//!
//! Only in an X session: a Wayland compositor tells no client which window
//! is active.

use auri_core::{HostNews, PlainWindow};
use futures_util::future::BoxFuture;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use x11rb::connection::Connection;
use x11rb::protocol::res::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, MapState, Window};
use x11rb::protocol::Event;

/// How long after a window became active its process is looked for on the accessibility bus.
pub const GRACE: Duration = Duration::from_millis(200);
/// How long the watcher waits, once the X server has told it something, before it reads: the changes of a switch come together.
const GATHER: Duration = Duration::from_millis(50);
/// The longest title read, in bytes.
const TITLE_LENGTH: u32 = 1024;

/// A window the X server says is active.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Active {
    pub id: u32,
    pub title: String,
    /// The process the window says it is of (`_NET_WM_PID`).
    pub pid: Option<u32>,
    /// The process that made it, as the X server knows it: a program in a
    /// sandbox says the number it has in there.
    pub client: Option<u32>,
}

/// What the watcher tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XNews {
    /// Another window is active: one of an application's own on the screen,
    /// or none of those (the desktop, a panel, nothing). With when it was read.
    Active(Option<Active>, Instant),
    /// The title of the active window changed.
    Title { id: u32, title: String },
}

pub(crate) struct Atoms {
    active: Atom,
    name: Atom,
    utf8: Atom,
    pid: Atom,
    kind: Atom,
    desktop: Atom,
    dock: Atom,
    focused: Atom,
    focusable: Atom,
}

impl Atoms {
    pub(crate) fn intern(conn: &impl Connection) -> Option<Atoms> {
        let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
        Some(Atoms {
            active: atom("_NET_ACTIVE_WINDOW")?,
            name: atom("_NET_WM_NAME")?,
            utf8: atom("UTF8_STRING")?,
            pid: atom("_NET_WM_PID")?,
            kind: atom("_NET_WM_WINDOW_TYPE")?,
            desktop: atom("_NET_WM_WINDOW_TYPE_DESKTOP")?,
            dock: atom("_NET_WM_WINDOW_TYPE_DOCK")?,
            focused: atom("GAMESCOPE_FOCUSED_WINDOW")?,
            focusable: atom("GAMESCOPE_FOCUSABLE_WINDOWS")?,
        })
    }
}

/// The numbers of a property of the root window; `None` when it has none.
fn root_numbers(conn: &impl Connection, root: Window, property: Atom, most: u32) -> Option<Vec<u32>> {
    let reply = conn.get_property(false, root, property, AtomEnum::ANY, 0, most).ok()?.reply().ok()?;
    let numbers: Vec<u32> = reply.value32()?.collect();
    (reply.type_ != u32::from(AtomEnum::NONE)).then_some(numbers)
}

fn active_window(conn: &impl Connection, root: Window, atoms: &Atoms) -> Option<Window> {
    // Gamescope's window shown, where gamescope says (0: none).
    if let Some(focused) = root_numbers(conn, root, atoms.focused, 1) {
        return focused.first().copied().filter(|w| *w != 0);
    }
    let reply = conn.get_property(false, root, atoms.active, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?;
    let window = reply.value32()?.next();
    window.filter(|w| *w != 0)
}

pub(crate) fn title(conn: &impl Connection, window: Window, atoms: &Atoms) -> String {
    let read = |property: Atom, kind: Atom| {
        conn.get_property(false, window, property, kind, 0, TITLE_LENGTH / 4).ok()?.reply().ok().filter(|r| !r.value.is_empty()).map(|r| r.value)
    };
    if let Some(name) = read(atoms.name, atoms.utf8) {
        return String::from_utf8_lossy(&name).into_owned();
    }
    // The title of the ICCCM, in Latin-1.
    read(AtomEnum::WM_NAME.into(), AtomEnum::STRING.into()).map(|n| n.iter().map(|b| char::from(*b)).collect()).unwrap_or_default()
}

/// The window, when it is one of an application's own on the screen: not
/// the desktop or a panel, and mapped (some window managers leave
/// `_NET_ACTIVE_WINDOW` naming the last window after it closed).
fn application_window(conn: &impl Connection, root: Window, window: Window, atoms: &Atoms) -> Option<Active> {
    let attributes = conn.get_window_attributes(window).ok()?.reply().ok()?;
    if attributes.map_state != MapState::VIEWABLE {
        return None;
    }
    let kinds: Vec<Atom> = conn
        .get_property(false, window, atoms.kind, AtomEnum::ATOM, 0, 32)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|r| r.value32().map(|v| v.collect()))
        .unwrap_or_default();
    if kinds.iter().any(|k| *k == atoms.desktop || *k == atoms.dock) {
        return None;
    }
    let pid = conn
        .get_property(false, window, atoms.pid, AtomEnum::CARDINAL, 0, 1)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|r| r.value32().and_then(|mut v| v.next()))
        .or_else(|| root_numbers(conn, root, atoms.focusable, 3 * 256).and_then(|triples| gamescope_process(&triples, window)));
    Some(Active { id: window, title: title(conn, window, atoms), pid, client: maker_of(conn, window) })
}

/// The program that made a window, as the X server knows it.
pub(crate) fn maker_of(conn: &impl Connection, window: Window) -> Option<u32> {
    conn.extension_information(res::X11_EXTENSION_NAME).ok().flatten()?;
    let asked = res::ClientIdSpec { client: window, mask: res::ClientIdMask::LOCAL_CLIENT_PID };
    let answer = conn.res_query_client_ids(&[asked]).ok()?.reply().ok()?;
    answer.ids.first()?.value.first().copied().filter(|pid| *pid != 0)
}

/// The process gamescope says a window it may show is of: its list is of
/// window, application and process, one after the other (0: not known).
pub(crate) fn gamescope_process(triples: &[u32], window: Window) -> Option<u32> {
    triples.as_chunks::<3>().0.iter().find(|[of, _, _]| *of == window).map(|[_, _, pid]| *pid).filter(|pid| *pid != 0)
}

/// Hear the title of `window` change and it going, and no longer those of `before`.
fn watch(conn: &impl Connection, before: Option<Window>, window: Option<Window>) {
    if before == window {
        return;
    }
    // A window that is gone answers with an error, which is of no matter.
    if let Some(before) = before {
        let _ = conn.change_window_attributes(before, &ChangeWindowAttributesAux::new().event_mask(EventMask::NO_EVENT));
    }
    if let Some(window) = window {
        let _ = conn.change_window_attributes(window, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY));
    }
}

/// Follow the active window of `display` (the one `DISPLAY` names when
/// `None`) and its title, telling `news` until it is no longer listened to
/// or the X server goes away. Blocks: run it on a thread of its own.
pub fn follow_x(display: Option<&str>, news: UnboundedSender<XNews>) {
    let Ok((conn, screen)) = x11rb::connect(display) else { return tracing::debug!("no X server: active windows are not followed") };
    let root = conn.setup().roots[screen].root;
    let Some(atoms) = Atoms::intern(&conn) else { return };
    if conn.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE)).is_err() {
        return;
    }
    let mut watched = active_window(&conn, root, &atoms);
    watch(&conn, None, watched);
    let tell = |window: Option<Window>| XNews::Active(window.and_then(|w| application_window(&conn, root, w, &atoms)), Instant::now());
    if news.send(tell(watched)).is_err() || conn.flush().is_err() {
        return;
    }
    loop {
        let Ok(first) = conn.wait_for_event() else { return };
        std::thread::sleep(GATHER);
        let (mut switched, mut retitled) = (false, false);
        let mut event = Some(first);
        while let Some(e) = event {
            match e {
                Event::PropertyNotify(p) if p.window == root && (p.atom == atoms.active || p.atom == atoms.focused || p.atom == atoms.focusable) => switched = true,
                Event::PropertyNotify(p) if Some(p.window) == watched && (p.atom == atoms.name || p.atom == u32::from(AtomEnum::WM_NAME)) => retitled = true,
                Event::UnmapNotify(u) if Some(u.window) == watched => switched = true,
                Event::DestroyNotify(d) if Some(d.window) == watched => switched = true,
                _ => {}
            }
            event = conn.poll_for_event().ok().flatten();
        }
        let told = if switched {
            let now = active_window(&conn, root, &atoms);
            watch(&conn, watched, now);
            watched = now;
            news.send(tell(now))
        } else if let (true, Some(window)) = (retitled, watched) {
            news.send(XNews::Title { id: window, title: title(&conn, window, &atoms) })
        } else {
            Ok(())
        };
        if told.is_err() || conn.flush().is_err() {
            return;
        }
    }
}

/// The processes of the applications on the accessibility bus, asked anew each time.
pub type Applications = Box<dyn Fn() -> BoxFuture<'static, Vec<u32>> + Send + Sync>;
/// Told of every window that becomes active: its process, when it says (a window of a Windows program read through
/// Wine is no longer in front when another is).
pub type Activated = Box<dyn Fn(Option<u32>) + Send + Sync>;

/// The processes among `applications` that the window of process `pid` is
/// of: that process, a process it started itself (a launcher's program), or
/// one further down that runs the same program (a browser's windows are its
/// main process's, its helpers are its children). Not every program a
/// terminal or an editor started, which has windows of its own.
fn applications_of(pid: u32, applications: &[u32]) -> Vec<u32> {
    let program = |p: u32| std::fs::read_link(format!("/proc/{p}/exe")).ok();
    let of = |a: u32| {
        a == pid
            || crate::doctor::parent_of(a) == Some(pid)
            || (crate::doctor::is_ancestor(pid, a) && program(a).is_some_and(|exe| Some(exe) == program(pid)))
    };
    applications.iter().copied().filter(|&a| of(a)).collect()
}

/// What the X server says of the window in front, for whether an application that says one of its objects
/// has the focus holds the keyboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Front {
    /// Another window just became active, and whose it is was not looked at yet.
    Pending,
    /// The processes of the applications the window in front is of: none when it is no known application's
    /// (one in a sandbox, whose process the X server and the bus do not agree on, or none at all).
    Of(Vec<u32>),
}

/// `None` while no X server is followed: under Wayland nothing says which window has the keyboard.
static FRONT: std::sync::Mutex<Option<Front>> = std::sync::Mutex::new(None);

fn set_front(front: Front) {
    *FRONT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(front);
}

/// The processes the window in front may be of: the one it says, and the one that made it. None while nothing is known.
static PROCESSES: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

fn set_processes(window: Option<&Active>) {
    let processes = window.map_or_else(Vec::new, |w| w.pid.into_iter().chain(w.client).collect());
    *PROCESSES.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = processes;
}

/// Whether the X server has a window of another program in front than `process`, which is on the
/// accessibility bus. False where that is not known: no window is in front, or the process only passes the
/// bus on to a sandbox.
pub fn another_in_front(process: u32) -> bool {
    let processes = PROCESSES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let one_program = |p: &u32| !applications_of(*p, &[process]).is_empty() || !applications_of(process, &[*p]).is_empty();
    let for_a_sandbox = || std::fs::read_to_string(format!("/proc/{process}/comm")).is_ok_and(|name| name.trim() == "xdg-dbus-proxy");
    !processes.is_empty() && !processes.iter().any(one_program) && !for_a_sandbox()
}

/// What the X server says is in front, when one is followed.
pub fn front() -> Option<Front> {
    FRONT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// Whether the application whose processes `is_it` tells holds the keyboard, by what the X server says is in
/// front: `None` when it says nothing of it.
pub fn holds_keyboard(front: Option<&Front>, is_it: impl Fn(u32) -> bool) -> Option<bool> {
    match front? {
        Front::Pending => Some(false),
        Front::Of(applications) if applications.is_empty() => None,
        Front::Of(applications) => Some(applications.iter().any(|p| is_it(*p))),
    }
}

/// Tell the state owner of the active windows the watcher reports that
/// offer nothing through the accessibility bus, and of their titles.
pub async fn tell(mut x: UnboundedReceiver<XNews>, news: UnboundedSender<HostNews>, applications: Applications, activated: Activated) {
    let own = std::process::id();
    let mut next = x.recv().await;
    while let Some(told) = next.take() {
        let (window, since) = match told {
            XNews::Title { id, title } => {
                if news.send(HostNews::PlainWindowTitle { id, title }).is_err() {
                    return;
                }
                next = x.recv().await;
                continue;
            }
            XNews::Active(window, since) => {
                set_front(Front::Pending);
                set_processes(window.as_ref());
                activated(window.as_ref().and_then(|w| w.pid));
                (window, since)
            }
        };
        let Some(mut window) = window.filter(|w| w.pid.is_some_and(|p| p != own)) else {
            set_front(Front::Of(Vec::new()));
            if news.send(HostNews::PlainWindow(None)).is_err() {
                return;
            }
            next = x.recv().await;
            continue;
        };
        // A moment for its application to report it; a new title meanwhile is its title.
        let deadline = tokio::time::Instant::from_std(since) + GRACE;
        loop {
            match tokio::time::timeout_at(deadline, x.recv()).await {
                Ok(Some(XNews::Title { id, title })) if id == window.id => window.title = title,
                Ok(Some(XNews::Title { .. })) => {}
                Ok(other) => {
                    next = other;
                    break;
                }
                Err(_) => break,
            }
        }
        if next.is_some() {
            // Another window became active before this one was looked at.
            continue;
        }
        let of = match window.pid {
            Some(pid) => Some(applications_of(pid, &applications().await)),
            None => None,
        };
        let plain = of.as_ref().is_some_and(Vec::is_empty);
        set_front(Front::Of(of.unwrap_or_default()));
        let wine = window.pid.filter(|_| plain).and_then(crate::wine_window::of_process);
        let told = plain.then_some(PlainWindow { id: window.id, title: window.title, pid: window.pid, wine, since });
        if news.send(HostNews::PlainWindow(told)).is_err() {
            return;
        }
        next = x.recv().await;
    }
}

/// Follow the active window of the X session Auri runs in, telling the state owner of those that offer nothing through the accessibility bus.
pub fn follow(news: UnboundedSender<HostNews>, applications: Applications, activated: Activated) {
    let (tx, rx) = mpsc::unbounded_channel();
    let started = std::thread::Builder::new().name("auri-x11-windows".into()).spawn(move || follow_x(None, tx));
    if let Err(e) = started {
        return tracing::warn!(error = %e, "active windows are not followed");
    }
    tokio::spawn(tell(rx, news, applications, activated));
}

/// Where X window `window` lies on the screen: its corner, as the root window counts. Asked on a connection of
/// its own, seldom (a virtual desktop of Wine's, when a place in it is wanted).
pub fn corner_of(window: Window) -> Option<(i32, i32)> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let at = conn.translate_coordinates(window, root, 0, 0).ok()?.reply().ok()?;
    Some((i32::from(at.dst_x), i32::from(at.dst_y)))
}

#[cfg(test)]
#[path = "x11_windows_tests.rs"]
mod tests;
