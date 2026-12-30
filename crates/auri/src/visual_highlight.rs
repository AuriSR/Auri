//! NVDA's Visual Highlight in an X11 session, and in GNOME.
//!
//! Each frame is a window of its own, shaped to the frame by the X Shape
//! extension: it needs no compositor and covers nothing inside the frame,
//! and its input shape is empty, so every click goes through it to what is
//! under it. The window manager does not manage the windows (they are
//! override-redirect), and they are raised above the others whenever they
//! move. They look as NVDA's do: its colours, its widths of line, the focus
//! dashed, and as far from the object as NVDA draws them.
//!
//! A thread of this module's own, on an X connection of its own, draws
//! them. It starts when there is a frame to draw first, and ends with
//! Auri; the X server takes the windows away with its connection.

//!
//! GNOME lets no program draw above the windows of a Wayland session, but
//! has an X server there for programs that need one, and its windows that
//! manage themselves are above all others. The frames are such windows. That
//! X server may count in finer places than the desktop does on a screen that
//! is enlarged, and the frames are enlarged with it.

use crate::wayland_overlay::Layers;
use crate::x11_pointer::{active_window_area, intersection};
use auri_ax::Rect;
use auri_core::{Frame, FrameKind, ScreenArea, Highlighter};
use std::collections::HashMap;
use std::sync::{mpsc, Mutex, PoisonError};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, PropMode, Rectangle, StackMode, Window, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

/// NVDA's colours.
const BLUE: (u8, u8, u8) = (0x03, 0x36, 0xFF);
const PINK: (u8, u8, u8) = (0xFF, 0x02, 0x66);
const YELLOW: (u8, u8, u8) = (0xFF, 0xDE, 0x03);

/// How a frame looks (NVDA's `HighlightStyle`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Style {
    pub color: (u8, u8, u8),
    /// The width of the line.
    pub width: i32,
    dashed: bool,
    /// How far out from what it is around the middle of the line is.
    margin: i32,
}

/// NVDA's `_ContextStyles`.
pub(crate) fn style(kind: FrameKind) -> Style {
    match kind {
        FrameKind::Focus => Style { color: BLUE, width: 5, dashed: true, margin: 5 },
        FrameKind::Navigator => Style { color: PINK, width: 5, dashed: false, margin: 5 },
        FrameKind::FocusNavigator => Style { color: BLUE, width: 5, dashed: false, margin: 5 },
        FrameKind::BrowseMode => Style { color: YELLOW, width: 2, dashed: false, margin: 2 },
    }
}

/// `rect` where `finer` places are what `of` were.
fn times(rect: Rect, (finer, of): (i32, i32)) -> Rect {
    let there = |v: i32| (f64::from(v) * f64::from(finer) / f64::from(of)).round() as i32;
    let (x, y) = (there(rect.x), there(rect.y));
    Rect::new(x, y, there(rect.x.saturating_add(rect.width)) - x, there(rect.y.saturating_add(rect.height)) - y)
}

impl Style {
    /// The same line where `finer` places are what `of` were.
    fn times(self, by: (i32, i32)) -> Style {
        let line = times(Rect::new(0, 0, self.width, self.margin), by);
        Style { width: line.width.max(1), margin: line.height, ..self }
    }
}

/// The name each window is known by, to whoever lists the X server's windows.
fn name(kind: FrameKind) -> &'static str {
    match kind {
        FrameKind::Focus => "Auri highlight: focus",
        FrameKind::Navigator => "Auri highlight: navigator object",
        FrameKind::FocusNavigator => "Auri highlight: focus and navigator object",
        FrameKind::BrowseMode => "Auri highlight: browse mode cursor",
    }
}

pub(crate) const KINDS: [FrameKind; 4] = [FrameKind::Focus, FrameKind::Navigator, FrameKind::FocusNavigator, FrameKind::BrowseMode];

/// Where the window of a frame around `rect` goes, and the pieces of the
/// line in it: the line has its middle `margin` out from `rect`, as a pen
/// of NVDA's draws it. A dashed line is dashes of three times its width,
/// with gaps of its width between them (GDI+'s dashes).
pub(crate) fn outline(rect: Rect, style: Style) -> (Rect, Vec<Rectangle>) {
    let out = style.margin + (style.width + 1) / 2;
    let window = Rect::new(rect.x - out, rect.y - out, rect.width + 2 * out, rect.height + 2 * out);
    let (w, h, t) = (window.width, window.height, style.width.min(window.width / 2).min(window.height / 2).max(1));
    let mut pieces = Vec::new();
    let mut piece = |x: i32, y: i32, width: i32, height: i32| {
        if width > 0 && height > 0 {
            let clamp = |v: i32| i16::try_from(v).unwrap_or(i16::MAX);
            let size = |v: i32| u16::try_from(v).unwrap_or(u16::MAX);
            pieces.push(Rectangle { x: clamp(x), y: clamp(y), width: size(width), height: size(height) });
        }
    };
    let (dash, gap) = if style.dashed { (3 * t, t) } else { (i32::MAX / 2, 0) };
    // Along the top and the bottom, the corners included; down the sides between them.
    let mut x = 0;
    while x < w {
        let length = dash.min(w - x);
        piece(x, 0, length, t);
        piece(x, h - t, length, t);
        x += dash + gap;
    }
    let mut y = t;
    while y < h - t {
        let length = dash.min(h - t - y);
        piece(0, y, t, length);
        piece(w - t, y, t, length);
        y += dash + gap;
    }
    (window, pieces)
}

/// NVDA's Visual Highlight on the X display Auri runs on.
pub struct X11Highlighter {
    display: String,
    /// The X server of a Wayland session.
    wayland: bool,
    /// What the drawing thread is told; `None` before it started, and after it ended.
    thread: Mutex<Option<mpsc::Sender<Vec<Frame>>>>,
}

impl X11Highlighter {
    pub fn new(display: &str) -> X11Highlighter {
        X11Highlighter { display: display.into(), wayland: false, thread: Mutex::new(None) }
    }

    /// Of a Wayland session that has the X server `display` for old programs.
    pub fn above_wayland(display: &str) -> X11Highlighter {
        X11Highlighter { wayland: true, ..X11Highlighter::new(display) }
    }
}

impl Highlighter for X11Highlighter {
    fn show(&self, frames: &[Frame]) {
        let mut thread = self.thread.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tell) = thread.as_ref() {
            if tell.send(frames.to_vec()).is_ok() {
                return;
            }
        }
        // Nothing drawn yet, or the thread ended with its X server: there is
        // nothing to take away, and a frame to draw starts it (again).
        *thread = None;
        if frames.is_empty() {
            return;
        }
        let (tell, told) = mpsc::channel();
        let (display, wayland) = (self.display.clone(), self.wayland);
        let started = std::thread::Builder::new().name("auri-highlight".into()).spawn(move || draw(&display, wayland, told));
        if let Err(e) = started {
            tracing::warn!(error = %e, "the visual highlight could not be started");
            return;
        }
        let _ = tell.send(frames.to_vec());
        *thread = Some(tell);
    }
}

/// The frames' windows on an X connection.
struct Drawer<C: Connection> {
    conn: C,
    root: Window,
    active: u32,
    frame_extents: u32,
    windows: HashMap<FrameKind, Window>,
    mapped: HashMap<FrameKind, bool>,
    /// The compositor, in a Wayland session.
    desktop: Option<(wayland_client::EventQueue<Layers>, Layers)>,
}

/// Draw the frames `told`, until Auri lets go of it.
fn draw(display: &str, wayland: bool, told: mpsc::Receiver<Vec<Frame>>) {
    let (conn, number) = match x11rb::connect(Some(display)) {
        Ok(connected) => connected,
        Err(e) => return tracing::warn!(error = %e, "the visual highlight has no X connection"),
    };
    // Without shapes a frame would be a box that covers what it is around.
    if conn.extension_information(x11rb::protocol::shape::X11_EXTENSION_NAME).ok().flatten().is_none() {
        return tracing::warn!("the X server has no Shape extension: the visual highlight cannot be drawn");
    }
    let Some(mut drawer) = Drawer::new(conn, number) else { return };
    if wayland {
        let Some(desktop) = Layers::connect() else { return tracing::warn!("the visual highlight has no compositor to ask") };
        drawer.desktop = Some(desktop);
    }
    drawer.run(told);
}

impl<C: Connection> Drawer<C> {
    fn new(conn: C, number: usize) -> Option<Drawer<C>> {
        let root = conn.setup().roots.get(number)?.root;
        let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
        let (active, frame_extents) = (atom("_NET_ACTIVE_WINDOW")?, atom("_GTK_FRAME_EXTENTS")?);
        Some(Drawer { conn, root, active, frame_extents, windows: HashMap::new(), mapped: HashMap::new(), desktop: None })
    }

    /// The whole screen as it is now: a monitor plugged in makes it larger.
    fn screen(&self) -> Option<Rect> {
        let root = self.conn.get_geometry(self.root).ok()?.reply().ok()?;
        Some(Rect::new(0, 0, root.width.into(), root.height.into()))
    }

    fn run(mut self, told: mpsc::Receiver<Vec<Frame>>) {
        while let Ok(mut frames) = told.recv() {
            // Only the newest frames matter.
            while let Ok(newer) = told.try_recv() {
                frames = newer;
            }
            // Which window of the desktop is in front, the X server of a Wayland session does not know.
            if self.desktop.is_some() {
                frames.retain(|f| matches!(f.place, ScreenArea::Screen(_)));
            }
            let window = if frames.iter().any(|f| matches!(f.place, ScreenArea::ActiveWindow(_))) { self.active_window_area() } else { None };
            let screen = if frames.is_empty() { None } else { self.screen() };
            let finer = screen.and_then(|screen| self.finer(screen)).unwrap_or((1, 1));
            for kind in KINDS {
                let rect = frames.iter().find(|f| f.kind == kind).and_then(|f| match f.place {
                    ScreenArea::Screen(rect) => Some(rect),
                    ScreenArea::ActiveWindow(rect) => window.map(|w| Rect { x: rect.x + w.x, y: rect.y + w.y, ..rect }),
                });
                // What is off the screen is framed where it is on it, as NVDA does.
                match rect.zip(screen).and_then(|(r, screen)| intersection(times(r, finer), screen)) {
                    Some(rect) => self.place(kind, rect, style(kind).times(finer)),
                    None => self.hide(kind),
                }
            }
            if self.conn.flush().is_err() {
                return;
            }
        }
    }

    /// How many places of the X screen `screen` there are for how many of the desktop, in a Wayland session.
    fn finer(&mut self, screen: Rect) -> Option<(i32, i32)> {
        let (queue, desktop) = self.desktop.as_mut()?;
        queue.roundtrip(desktop).ok()?;
        let wide = desktop.screens.all.values().filter_map(|screen| Some(screen.area()?.right())).max()?;
        Some((screen.width, wide)).filter(|(finer, wide)| *finer > 0 && *wide > 0)
    }

    /// Where the active window's application draws on the screen.
    fn active_window_area(&self) -> Option<Rect> {
        active_window_area(&self.conn, self.root, self.active, self.frame_extents)
    }

    /// The window of `kind`, made when it is first needed.
    fn window(&mut self, kind: FrameKind) -> Option<Window> {
        if let Some(window) = self.windows.get(&kind) {
            return Some(*window);
        }
        let c = &self.conn;
        let id = c.generate_id().ok()?;
        let colormap = c.setup().roots.iter().find(|s| s.root == self.root)?.default_colormap;
        let (r, g, b) = style(kind).color;
        let wide = |v: u8| u16::from(v) * 0x101;
        let pixel = c.alloc_color(colormap, wide(r), wide(g), wide(b)).ok()?.reply().ok()?.pixel;
        let aux = CreateWindowAux::new().override_redirect(1).background_pixel(pixel);
        c.create_window(x11rb::COPY_DEPTH_FROM_PARENT, id, self.root, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, x11rb::COPY_FROM_PARENT, &aux)
            .ok()?;
        let _ = c.change_property8(PropMode::REPLACE, id, AtomEnum::WM_NAME, AtomEnum::STRING, name(kind).as_bytes());
        let _ = c.change_property8(PropMode::REPLACE, id, AtomEnum::WM_CLASS, AtomEnum::STRING, b"auri-highlight\0Auri\0");
        // No click lands on it.
        let _ = c.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[]);
        self.windows.insert(kind, id);
        Some(id)
    }

    fn place(&mut self, kind: FrameKind, rect: Rect, style: Style) {
        let Some(window) = self.window(kind) else { return };
        let (area, pieces) = outline(rect, style);
        let size = |v: i32| u32::try_from(v.max(1)).unwrap_or(1);
        let aux = ConfigureWindowAux::new().x(area.x).y(area.y).width(size(area.width)).height(size(area.height)).stack_mode(StackMode::ABOVE);
        let c = &self.conn;
        let _ = c.configure_window(window, &aux);
        let _ = c.shape_rectangles(SO::SET, SK::BOUNDING, ClipOrdering::UNSORTED, window, 0, 0, &pieces);
        if !self.mapped.insert(kind, true).unwrap_or(false) {
            let _ = c.map_window(window);
        }
    }

    fn hide(&mut self, kind: FrameKind) {
        if self.mapped.insert(kind, false).unwrap_or(false) {
            if let Some(window) = self.windows.get(&kind) {
                let _ = self.conn.unmap_window(*window);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covers(pieces: &[Rectangle], x: i32, y: i32) -> bool {
        pieces.iter().any(|p| {
            let (px, py) = (i32::from(p.x), i32::from(p.y));
            (px..px + i32::from(p.width)).contains(&x) && (py..py + i32::from(p.height)).contains(&y)
        })
    }

    #[test]
    fn a_frame_is_a_line_around_the_object_as_nvda_draws_it() {
        let (window, pieces) = outline(Rect::new(100, 50, 40, 20), style(FrameKind::FocusNavigator));
        // The middle of the line five pixels out, the line five wide.
        assert_eq!(window, Rect::new(92, 42, 56, 36));
        assert!(covers(&pieces, 0, 0) && covers(&pieces, 55, 35) && covers(&pieces, 4, 20) && covers(&pieces, 51, 20));
        // Nothing inside the line: the object is seen through it.
        assert!(!covers(&pieces, 5, 5) && !covers(&pieces, 28, 18) && !covers(&pieces, 50, 30));
    }

    #[test]
    fn the_focus_is_dashed_and_the_browse_mode_cursor_thin() {
        let (window, dashed) = outline(Rect::new(0, 0, 100, 100), style(FrameKind::Focus));
        // A dash of fifteen, a gap of five.
        assert!(covers(&dashed, 14, 0) && !covers(&dashed, 15, 0) && !covers(&dashed, 19, 0) && covers(&dashed, 20, 0));
        // Down the sides from below the top line.
        assert!(covers(&dashed, 0, 5) && covers(&dashed, 0, 19) && !covers(&dashed, 0, 20) && covers(&dashed, window.width - 1, 25));
        let (window, thin) = outline(Rect::new(10, 10, 8, 16), style(FrameKind::BrowseMode));
        assert_eq!(window, Rect::new(7, 7, 14, 22));
        assert!(covers(&thin, 1, 1) && !covers(&thin, 2, 2));
    }

    #[test]
    fn on_an_x_server_with_finer_places_a_frame_is_as_much_larger() {
        assert_eq!(times(Rect::new(10, 20, 101, 30), (2560, 1280)), Rect::new(20, 40, 202, 60));
        assert_eq!(times(Rect::new(10, 20, 101, 30), (1, 1)), Rect::new(10, 20, 101, 30));
        let line = style(FrameKind::Focus).times((3, 2));
        assert_eq!((line.width, line.margin, line.dashed), (8, 8, true));
    }

    #[test]
    fn what_is_off_the_screen_is_framed_where_it_is_on_it() {
        let screen = Rect::new(0, 0, 1024, 768);
        assert_eq!(intersection(Rect::new(-10, 700, 50, 100), screen), Some(Rect::new(0, 700, 40, 68)));
        assert_eq!(intersection(Rect::new(2000, 0, 10, 10), screen), None);
    }
}
