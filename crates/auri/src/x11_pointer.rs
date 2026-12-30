//! The pointer on the X display, for NVDA's mouse tracking: where it goes,
//! over which application window, its left and right buttons going down
//! and up, and the name of its shape.
//!
//! A thread of this module's own, on an X connection of its own, hears the
//! raw events of the pointer on the root window (XInput 2): every move and
//! button of every device, whatever window has them, under a grab too. When
//! the events that came together are read, the pointer is asked where it is:
//! a storm of motion costs one question, and the moves told are at least
//! [`MOVE_INTERVAL`] apart, as NVDA reads the last place of the mouse in its
//! own time. A button is told at once. What XTEST's devices send is sent by
//! programs, not by a mouse (NVDA's injected input). The shape is the name
//! the cursor shown was given (XFixes), which a cursor theme gives the
//! cursors it makes: a CSS name, or an old name of the X cursor font.
//!
//! The window told with a move is the application's own window under the
//! pointer: the one the window manager manages (it has `WM_STATE`) inside
//! the frame the X server finds there, or that frame itself when nothing
//! manages it (a menu). Its process and title tell the provider which
//! top-level object it is, and its place on the screen, without the shadow
//! a toolkit draws around it (`_GTK_FRAME_EXTENTS`), where that object is
//! for a toolkit that knows no places on the screen.
//!
//! Only in an X session; `wayland_pointer.rs` has the ways of Wayland desktops.

use auri_ax::{Rect, ScreenWindow};
use auri_core::{MouseButton, PointerNews};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;
use x11rb::connection::Connection;
use x11rb::protocol::xfixes::{ConnectionExt as _, CursorNotifyMask};
use x11rb::protocol::xinput::{self, ConnectionExt as _, XIEventMask};
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, Window};
use x11rb::protocol::Event;

/// The shortest time between two moves told.
pub const MOVE_INTERVAL: Duration = Duration::from_millis(50);
/// The longest title read, in bytes.
const TITLE_LENGTH: u32 = 1024;
/// How deep below the frame the X server finds the managed window is looked for.
const SEARCH_DEPTH: usize = 3;
/// XInput's identifiers of every device, and of the master devices alone.
const ALL_DEVICES: u16 = 0;
const ALL_MASTER_DEVICES: u16 = 1;
/// The buttons followed: left, whose going down stops speech, and right.
fn followed_button(detail: u32) -> Option<MouseButton> {
    match detail {
        1 => Some(MouseButton::Left),
        3 => Some(MouseButton::Right),
        _ => None,
    }
}

struct Atoms {
    wm_state: Atom,
    name: Atom,
    utf8: Atom,
    pid: Atom,
    frame: Atom,
}

impl Atoms {
    fn intern(conn: &impl Connection) -> Option<Atoms> {
        let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
        Some(Atoms {
            wm_state: atom("WM_STATE")?,
            name: atom("_NET_WM_NAME")?,
            utf8: atom("UTF8_STRING")?,
            pid: atom("_NET_WM_PID")?,
            frame: atom("_GTK_FRAME_EXTENTS")?,
        })
    }
}

/// The numbers of a property of 32-bit values.
pub(crate) fn numbers(conn: &impl Connection, window: Window, property: Atom, kind: impl Into<Atom>, count: u32) -> Vec<u32> {
    conn.get_property(false, window, property, kind, 0, count)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|r| r.value32().map(|v| v.collect()))
        .unwrap_or_default()
}

fn title(conn: &impl Connection, window: Window, atoms: &Atoms) -> String {
    let read = |property: Atom, kind: Atom| {
        conn.get_property(false, window, property, kind, 0, TITLE_LENGTH / 4).ok()?.reply().ok().filter(|r| !r.value.is_empty()).map(|r| r.value)
    };
    if let Some(name) = read(atoms.name, atoms.utf8) {
        return String::from_utf8_lossy(&name).into_owned();
    }
    read(AtomEnum::WM_NAME.into(), AtomEnum::STRING.into()).map(|n| n.iter().map(|b| char::from(*b)).collect()).unwrap_or_default()
}

/// The window the window manager manages in `window`, the uppermost first.
fn managed(conn: &impl Connection, window: Window, atoms: &Atoms, depth: usize) -> Option<Window> {
    let state = conn.get_property(false, window, atoms.wm_state, AtomEnum::ANY, 0, 0).ok()?.reply().ok()?;
    if state.type_ != u32::from(AtomEnum::NONE) {
        return Some(window);
    }
    if depth == 0 {
        return None;
    }
    let tree = conn.query_tree(window).ok()?.reply().ok()?;
    tree.children.iter().rev().find_map(|child| managed(conn, *child, atoms, depth - 1))
}

/// Where the application draws: the window, without the shadow and the
/// borders its toolkit draws around it (left, right, top, bottom).
pub(crate) fn drawn_area(x: i32, y: i32, width: i32, height: i32, extents: &[u32]) -> Rect {
    let [left, right, top, bottom] = match extents {
        [l, r, t, b, ..] => [*l, *r, *t, *b].map(|e| i32::try_from(e).unwrap_or(0)),
        _ => [0; 4],
    };
    Rect::new(x + left, y + top, (width - left - right).max(0), (height - top - bottom).max(0))
}

/// Where the active window's application draws on the screen.
pub(crate) fn active_window_area(conn: &impl Connection, root: Window, active: Atom, frame: Atom) -> Option<Rect> {
    let window = numbers(conn, root, active, AtomEnum::WINDOW, 1).first().copied().filter(|w| *w != 0)?;
    let geometry = conn.get_geometry(window).ok()?.reply().ok()?;
    let place = conn.translate_coordinates(window, root, 0, 0).ok()?.reply().ok()?;
    let extents = numbers(conn, window, frame, AtomEnum::CARDINAL, 4);
    Some(drawn_area(place.dst_x.into(), place.dst_y.into(), geometry.width.into(), geometry.height.into(), &extents))
}

/// [`active_window_area`] on the X display `display`, asked over a connection of its own.
pub(crate) fn active_window_area_on(display: &str) -> Option<Rect> {
    let (conn, number) = x11rb::connect(Some(display)).ok()?;
    let root = conn.setup().roots.get(number)?.root;
    let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
    active_window_area(&conn, root, atom("_NET_ACTIVE_WINDOW")?, atom("_GTK_FRAME_EXTENTS")?)
}

/// The part of `a` that is in `b`; `None` when there is none.
pub(crate) fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) =
        (a.x.saturating_add(a.width).min(b.x.saturating_add(b.width)), a.y.saturating_add(a.height).min(b.y.saturating_add(b.height)));
    (right > left && bottom > top).then(|| Rect::new(left, top, right - left, bottom - top))
}

/// What is said of an application window under the pointer.
fn screen_window(conn: &impl Connection, root: Window, window: Window, atoms: &Atoms) -> Option<ScreenWindow> {
    let geometry = conn.get_geometry(window).ok()?.reply().ok()?;
    let place = conn.translate_coordinates(window, root, 0, 0).ok()?.reply().ok()?;
    let extents = numbers(conn, window, atoms.frame, AtomEnum::CARDINAL, 4);
    Some(ScreenWindow {
        id: window,
        pid: numbers(conn, window, atoms.pid, AtomEnum::CARDINAL, 1).first().copied(),
        title: title(conn, window, atoms),
        area: drawn_area(place.dst_x.into(), place.dst_y.into(), geometry.width.into(), geometry.height.into(), &extents),
        of: None,
    })
}

/// The devices that are XTEST's: what they send, programs send.
fn xtest_devices(conn: &impl Connection) -> HashSet<u16> {
    let Some(reply) = conn.xinput_xi_query_device(ALL_DEVICES).ok().and_then(|c| c.reply().ok()) else { return HashSet::new() };
    reply.infos.into_iter().filter(|d| String::from_utf8_lossy(&d.name).contains("XTEST")).map(|d| d.deviceid).collect()
}

/// What came together: moves, and by whom; the buttons and shapes, in order.
#[derive(Default)]
struct Gathered {
    moved: bool,
    /// Every move was a program's.
    moved_injected: bool,
    told: Vec<PointerNews>,
}

/// The pointer, as the X server is asked for it.
struct Watch<C: Connection> {
    conn: C,
    root: Window,
    atoms: Atoms,
    xtest: HashSet<u16>,
    /// The frame under the pointer last, and the window managed in it.
    frame: Option<(Window, Window)>,
    last: Option<(i32, i32)>,
    told_at: Option<Instant>,
    /// The names of the cursors' name atoms asked so far.
    names: HashMap<Atom, String>,
}

impl<C: Connection> Watch<C> {
    fn gather(&mut self, event: Event, gathered: &mut Gathered) {
        match event {
            Event::XinputRawMotion(e) => {
                let injected = self.xtest.contains(&e.sourceid);
                gathered.moved_injected = if gathered.moved { gathered.moved_injected && injected } else { injected };
                gathered.moved = true;
            }
            Event::XinputRawButtonPress(e) => {
                if let Some(button) = followed_button(e.detail) {
                    gathered.told.push(PointerNews::Pressed { button, injected: self.xtest.contains(&e.sourceid) });
                }
            }
            Event::XinputRawButtonRelease(e) => {
                if let Some(button) = followed_button(e.detail) {
                    gathered.told.push(PointerNews::Released { button });
                }
            }
            Event::XfixesCursorNotify(e) => gathered.told.push(PointerNews::Shape(self.atom_name(e.name))),
            Event::XinputHierarchy(_) => self.xtest = xtest_devices(&self.conn),
            _ => {}
        }
    }

    /// The name of an atom, empty for none; asked of the X server once.
    fn atom_name(&mut self, atom: Atom) -> String {
        if atom == x11rb::NONE {
            return String::new();
        }
        if let Some(name) = self.names.get(&atom) {
            return name.clone();
        }
        let Some(reply) = self.conn.get_atom_name(atom).ok().and_then(|c| c.reply().ok()) else { return String::new() };
        let name = String::from_utf8_lossy(&reply.name).into_owned();
        self.names.insert(atom, name.clone());
        name
    }

    /// The application window in the frame `frame`, looked for once a frame
    /// it is found in (a window being mapped is managed a moment later).
    fn window_in(&mut self, frame: Window) -> Option<ScreenWindow> {
        let window = match self.frame {
            Some((known, window)) if known == frame => window,
            _ => {
                let window = managed(&self.conn, frame, &self.atoms, SEARCH_DEPTH).or_else(|| self.unmanaged(frame))?;
                self.frame = Some((frame, window));
                window
            }
        };
        screen_window(&self.conn, self.root, window, &self.atoms)
    }

    /// A window nothing manages (a menu, a tooltip) is itself the application's.
    fn unmanaged(&self, frame: Window) -> Option<Window> {
        let attributes = self.conn.get_window_attributes(frame).ok()?.reply().ok()?;
        attributes.override_redirect.then_some(frame)
    }

    /// Where the pointer is now, and over what; `None` when it did not move
    /// since it was last told, or the X server did not say.
    fn moved(&mut self, injected: bool) -> Option<PointerNews> {
        let reply = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        let (x, y) = (i32::from(reply.root_x), i32::from(reply.root_y));
        if self.last == Some((x, y)) {
            return None;
        }
        self.last = Some((x, y));
        let window = if reply.child == x11rb::NONE { None } else { self.window_in(reply.child) };
        Some(PointerNews::Moved { x, y, window, injected, at: Instant::now() })
    }
}

/// Follow the pointer of `display` (the one `DISPLAY` names when `None`),
/// telling `news` until it is no longer listened to or the X server goes
/// away. Blocks: run it on a thread of its own.
pub fn follow_x(display: Option<&str>, news: UnboundedSender<PointerNews>) {
    let Ok((conn, screen)) = x11rb::connect(display) else { return tracing::debug!("no X server: the pointer is not followed") };
    let root = conn.setup().roots[screen].root;
    let Some(atoms) = Atoms::intern(&conn) else { return };
    // 2.1 or later: raw events keep coming while another program holds a grab.
    if conn.xinput_xi_query_version(2, 2).ok().and_then(|c| c.reply().ok()).is_none() {
        return tracing::warn!("the X server has no XInput 2: the pointer is not followed");
    }
    let masks = [
        xinput::EventMask {
            deviceid: ALL_MASTER_DEVICES,
            mask: vec![XIEventMask::RAW_MOTION | XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_BUTTON_RELEASE],
        },
        xinput::EventMask { deviceid: ALL_DEVICES, mask: vec![XIEventMask::HIERARCHY] },
    ];
    if conn.xinput_xi_select_events(root, &masks).ok().and_then(|c| c.check().ok()).is_none() {
        return tracing::warn!("the pointer's events could not be had: it is not followed");
    }
    // The shape is told where the X server has XFixes 2 (cursor names); without it, never.
    let named = conn.xfixes_query_version(2, 0).ok().and_then(|c| c.reply().ok()).is_some_and(|v| v.major_version >= 2);
    if !named || conn.xfixes_select_cursor_input(root, CursorNotifyMask::DISPLAY_CURSOR).ok().and_then(|c| c.check().ok()).is_none() {
        tracing::debug!("the X server names no cursors: the pointer's shape is not followed");
    }
    let xtest = xtest_devices(&conn);
    let mut watch = Watch { conn, root, atoms, xtest, frame: None, last: None, told_at: None, names: HashMap::new() };
    // Where it is at the start is no move.
    watch.last = watch.conn.query_pointer(root).ok().and_then(|c| c.reply().ok()).map(|r| (i32::from(r.root_x), i32::from(r.root_y)));
    loop {
        let Ok(first) = watch.conn.wait_for_event() else { return };
        let mut gathered = Gathered::default();
        watch.gather(first, &mut gathered);
        while let Ok(Some(e)) = watch.conn.poll_for_event() {
            watch.gather(e, &mut gathered);
        }
        for told in std::mem::take(&mut gathered.told) {
            if news.send(told).is_err() {
                return;
            }
        }
        if !gathered.moved {
            continue;
        }
        // The moves of the time left before the next may be told come along.
        if let Some(wait) = watch.told_at.map(|t| (t + MOVE_INTERVAL).saturating_duration_since(Instant::now())).filter(|w| !w.is_zero()) {
            std::thread::sleep(wait);
            while let Ok(Some(e)) = watch.conn.poll_for_event() {
                watch.gather(e, &mut gathered);
            }
            for told in std::mem::take(&mut gathered.told) {
                if news.send(told).is_err() {
                    return;
                }
            }
        }
        watch.told_at = Some(Instant::now());
        if let Some(moved) = watch.moved(gathered.moved_injected) {
            if news.send(moved).is_err() {
                return;
            }
        }
    }
}

/// Follow the pointer of the X session Auri runs in, telling the state owner.
pub fn follow(news: UnboundedSender<PointerNews>) {
    let started = std::thread::Builder::new().name("auri-x11-pointer".into()).spawn(move || follow_x(None, news));
    if let Err(e) = started {
        tracing::warn!(error = %e, "the pointer is not followed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawn_area_leaves_out_what_the_toolkit_draws_around_the_window() {
        assert_eq!(drawn_area(100, 50, 640, 480, &[]), Rect::new(100, 50, 640, 480));
        assert_eq!(drawn_area(100, 50, 640, 480, &[20, 20, 10, 30]), Rect::new(120, 60, 600, 440));
        assert_eq!(drawn_area(0, 0, 10, 10, &[20, 20, 20, 20]), Rect::new(20, 20, 0, 0));
    }
}
