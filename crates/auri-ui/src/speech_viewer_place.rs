//! Where the speech viewer was, and how big: NVDA keeps them when its
//! viewer closes (`speechViewer` x, y, width, height, and the sizes of the
//! displays), and puts it there again when it opens on the same displays;
//! elsewhere the window goes where the desktop puts it, at its first size.
//! They are kept in a file of the interface's own in Auri's state
//! directory, not among the settings: NVDA shows them in none of its
//! panels, and nothing else asks for them.
//!
//! The size is kept on any desktop. The place only on X11, the window
//! manager's frame's: what a window asks the window manager to be put at
//! is where its frame goes (the window's gravity, north-west), so the
//! window's own place less the frame around it (`_NET_FRAME_EXTENTS`) is
//! kept. A window that draws its own frame has none from the window manager.

use gtk::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConfigureWindowAux, ConnectionExt};

/// The file, in Auri's state directory.
const FILE: &str = "speech-viewer.json";
/// The most a file of this is read: a few numbers.
const MOST: u64 = 4096;
/// The greatest width or height, and the farthest place, taken from it: X's.
const LARGEST: i32 = 32767;
/// How long the window manager has to move the window before it is looked at.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(200);
/// How far off a frame may be by its edges (a title bar and borders).
const EDGES: i32 = 64;

/// What is kept of the viewer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub width: i32,
    pub height: i32,
    /// Where its window manager's frame was on the screen, on X11.
    pub at: Option<(i32, i32)>,
    /// The sizes of the displays it was on, as NVDA compares them.
    pub displays: Vec<(i32, i32)>,
}

impl Place {
    /// Whether it is kept for these displays, and is a place at all.
    pub fn fits(&self, displays: &[(i32, i32)]) -> bool {
        let sane = |v: i32| (1..=LARGEST).contains(&v);
        let near = |v: i32| (-LARGEST..=LARGEST).contains(&v);
        self.displays == displays && sane(self.width) && sane(self.height) && self.at.is_none_or(|(x, y)| near(x) && near(y))
    }
}

/// The file: `$XDG_STATE_HOME/auri`, else `~/.local/state/auri`.
pub fn file() -> Option<PathBuf> {
    let absolute = |v: std::ffi::OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());
    let state = std::env::var_os("XDG_STATE_HOME")
        .and_then(absolute)
        .or_else(|| std::env::var_os("HOME").and_then(absolute).map(|h| h.join(".local/state")))?;
    Some(state.join("auri").join(FILE))
}

/// What the file holds, if it holds that.
pub fn load(path: &Path) -> Option<Place> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MOST).read_to_string(&mut text).ok()?;
    serde_json::from_str(&text).ok()
}

/// Keep it: written beside and put in place at once, so that the file is
/// never half written.
pub fn save(path: &Path, place: &Place) -> std::io::Result<()> {
    let dir = path.parent().ok_or_else(|| std::io::Error::other("no directory"))?;
    std::fs::create_dir_all(dir)?;
    let written = path.with_extension("json.new");
    std::fs::write(&written, serde_json::to_vec(place).map_err(std::io::Error::other)?)?;
    std::fs::rename(&written, path)
}

/// The sizes of the displays of the desktop, in their order.
pub fn displays(display: &gtk::gdk::Display) -> Vec<(i32, i32)> {
    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|i| monitors.item(i).and_downcast::<gtk::gdk::Monitor>())
        .map(|m| (m.geometry().width(), m.geometry().height()))
        .collect()
}

/// What is to be kept of `window` as it is now.
pub fn of(window: &gtk::Window) -> Option<Place> {
    let (width, height) = window.default_size();
    if width <= 0 || height <= 0 {
        return None;
    }
    Some(Place { width, height, at: xid(window).and_then(frame_at), displays: displays(&WidgetExt::display(window)) })
}

/// Put `window`, not yet shown, at the size kept; once it is on the
/// screen, at the place kept (the window manager places a window as it is
/// shown, and a place asked for before that would be its to overrule).
pub fn restore(window: &gtk::Window, place: &Place) {
    window.set_default_size(place.width, place.height);
    let Some(at) = place.at else { return };
    WidgetExt::realize(window);
    let Some(surface) = window.surface() else { return };
    let handler = std::rc::Rc::new(std::cell::Cell::new(None));
    let held = handler.clone();
    let id = surface.connect_mapped_notify(move |surface| {
        if !surface.is_mapped() {
            return;
        }
        if let Some(id) = held.take() {
            surface.disconnect(id);
        }
        let Some(xid) = surface.downcast_ref::<gdk_x11::X11Surface>().and_then(|s| u32::try_from(s.xid()).ok()) else { return };
        // GDK marks the surface mapped before it asks the X server to map
        // it: the move waits until that request has reached the server, so
        // that the window manager is given the window to place before it is
        // asked to move it.
        let display = surface.display();
        gtk::glib::idle_add_local_once(move || {
            display.sync();
            move_to(xid, at);
            // A window manager that takes the place asked for as the
            // window's own, not its frame's (i3), puts the frame off by its
            // edges: it is asked once more, by as much. A frame far off was
            // not moved yet, or was kept off the panels: it stays.
            gtk::glib::timeout_add_local_once(SETTLE, move || {
                let Some((x, y)) = frame_at(xid) else { return };
                let off = (at.0 - x, at.1 - y);
                if off != (0, 0) && off.0.abs() <= EDGES && off.1.abs() <= EDGES {
                    move_to(xid, (at.0 + off.0, at.1 + off.1));
                }
            });
        });
    });
    handler.set(Some(id));
}

/// The X window of `window`, on X11.
pub fn xid(window: &gtk::Window) -> Option<u32> {
    window.surface().and_downcast::<gdk_x11::X11Surface>().and_then(|s| u32::try_from(s.xid()).ok())
}

/// Where the window manager's frame around the X window `xid` is on the screen.
fn frame_at(xid: u32) -> Option<(i32, i32)> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let on_root = conn.translate_coordinates(xid, root, 0, 0).ok()?.reply().ok()?;
    let extents = conn.intern_atom(false, b"_NET_FRAME_EXTENTS").ok()?.reply().ok()?.atom;
    let frame = conn.get_property(false, xid, extents, AtomEnum::CARDINAL, 0, 4).ok()?.reply().ok()?;
    let sides: Vec<u32> = frame.value32().map(Iterator::collect).unwrap_or_default();
    let side = |i: usize| sides.get(i).and_then(|v| i32::try_from(*v).ok()).unwrap_or(0);
    // Left, right, top, bottom.
    Some((i32::from(on_root.dst_x) - side(0), i32::from(on_root.dst_y) - side(2)))
}

/// Ask the window manager to put the X window `xid`'s frame at `at`.
fn move_to(xid: u32, (x, y): (i32, i32)) {
    let Ok((conn, _)) = x11rb::connect(None) else { return };
    // An answer is waited for before the connection closes: a request on a
    // connection closed at once was seen never to be dealt with.
    if conn.configure_window(xid, &ConfigureWindowAux::new().x(x).y(y)).is_ok() {
        if let Ok(asked) = conn.get_input_focus() {
            let _ = asked.reply();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Place {
        Place { width: 700, height: 400, at: Some((-8, 40)), displays: vec![(1920, 1080), (1280, 1024)] }
    }

    #[test]
    fn a_place_is_kept_for_the_displays_it_was_on() {
        let p = place();
        assert!(p.fits(&[(1920, 1080), (1280, 1024)]));
        // Another display, another order, one taken away: the desktop's own place.
        assert!(!p.fits(&[(1920, 1080), (1920, 1080)]));
        assert!(!p.fits(&[(1280, 1024), (1920, 1080)]));
        assert!(!p.fits(&[(1920, 1080)]));
        // A size or a place that is none, from a file changed by hand.
        assert!(!Place { width: 0, ..place() }.fits(&p.displays));
        assert!(!Place { height: 40000, ..place() }.fits(&p.displays));
        assert!(!Place { at: Some((0, -40000)), ..place() }.fits(&p.displays));
        // Without a place (not X11), the size alone.
        assert!(Place { at: None, ..place() }.fits(&p.displays));
    }

    #[test]
    fn it_is_written_whole_and_read_back() {
        let dir = std::env::temp_dir().join(format!("auri-ui-place-{}", std::process::id()));
        let path = dir.join("auri").join(FILE);
        save(&path, &place()).expect("written");
        assert_eq!(load(&path), Some(place()));
        assert!(!path.with_extension("json.new").exists());
        // What is not a place is none.
        std::fs::write(&path, "{\"width\": \"wide\"}").unwrap();
        assert_eq!(load(&path), None);
        assert_eq!(load(&dir.join("none.json")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
