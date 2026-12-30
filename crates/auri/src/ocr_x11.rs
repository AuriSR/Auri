//! The screen of an X11 session, captured for content recognition and
//! clicked at, through the X server.

use crate::ocr::{grey_of, Grey, Screen, Shot};
use crate::screen_image::ScreenImage;
use crate::x11_pointer::{active_window_area, intersection};
use auri_ax::Rect;
use auri_core::{RecognitionError, ScreenArea};
use futures_util::future::BoxFuture;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::xproto::{ConnectionExt as _, Window, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, MOTION_NOTIFY_EVENT};
use x11rb::protocol::xtest::{self, ConnectionExt as _};
use x11rb::CURRENT_TIME;

/// The X display Auri runs on.
pub(crate) struct X11Screen {
    display: String,
}

impl X11Screen {
    pub fn new(display: &str) -> X11Screen {
        X11Screen { display: display.into() }
    }
}

impl Screen for X11Screen {
    fn taken(&self, area: ScreenArea) -> BoxFuture<'static, Result<Shot, RecognitionError>> {
        let display = self.display.clone();
        Box::pin(async move {
            let captured = tokio::task::spawn_blocking(move || capture(&display, area)).await;
            captured.ok().flatten().ok_or(RecognitionError::Failed)
        })
    }

    fn click(&self, area: ScreenArea, x: i32, y: i32) -> BoxFuture<'static, bool> {
        let display = self.display.clone();
        Box::pin(async move { tokio::task::spawn_blocking(move || click(&display, area, x, y).is_some()).await.unwrap_or(false) })
    }
}

/// The part of the screen in `area` that is on it.
fn capture(display: &str, area: ScreenArea) -> Option<Shot> {
    let (conn, number) = x11rb::connect(Some(display)).map_err(|e| tracing::warn!(error = %e, "OCR has no X connection")).ok()?;
    let screen = conn.setup().roots.get(number)?;
    let root = screen.root;
    let origin = origin(&conn, root, area)?;
    let rect = match area {
        ScreenArea::Screen(rect) | ScreenArea::ActiveWindow(rect) => Rect { x: rect.x + origin.0, y: rect.y + origin.1, ..rect },
    };
    let whole = Rect::new(0, 0, screen.width_in_pixels.into(), screen.height_in_pixels.into());
    let shot = intersection(rect, whole)?;
    let image = ScreenImage::taken(&conn, number, shot)?;
    let (width, height) = (usize::try_from(shot.width).ok()?, usize::try_from(shot.height).ok()?);
    let mut pixels = Vec::with_capacity(width * height);
    image.colours(|_, _, colour| pixels.push(grey_of(colour)))?;
    let place = Rect { x: shot.x - origin.0, y: shot.y - origin.1, ..shot };
    Some(Shot { grey: Grey { width, height, pixels }, place, area, density: 1.0 })
}

/// Where the coordinates of `area` start on the screen: its corner, or the
/// corner of what the active window's application draws.
pub(crate) fn origin(conn: &impl Connection, root: Window, area: ScreenArea) -> Option<(i32, i32)> {
    match area {
        ScreenArea::Screen(_) => Some((0, 0)),
        ScreenArea::ActiveWindow(_) => {
            let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
            let window = active_window_area(conn, root, atom("_NET_ACTIVE_WINDOW")?, atom("_GTK_FRAME_EXTENTS")?)?;
            Some((window.x, window.y))
        }
    }
}

/// The pointer put at a point of `area` and its left button clicked there,
/// as XTEST makes a program's clicks.
fn click(display: &str, area: ScreenArea, x: i32, y: i32) -> Option<()> {
    let (conn, number) = x11rb::connect(Some(display)).ok()?;
    let root = conn.setup().roots.get(number)?.root;
    conn.extension_information(xtest::X11_EXTENSION_NAME).ok().flatten()?;
    let (dx, dy) = origin(&conn, root, area)?;
    let (x, y) = (i16::try_from(x + dx).ok()?, i16::try_from(y + dy).ok()?);
    conn.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, CURRENT_TIME, root, x, y, 0).ok()?;
    conn.xtest_fake_input(BUTTON_PRESS_EVENT, 1, CURRENT_TIME, root, 0, 0, 0).ok()?;
    conn.xtest_fake_input(BUTTON_RELEASE_EVENT, 1, CURRENT_TIME, root, 0, 0, 0).ok()?;
    // Done once the server answers what was sent after it.
    let answered = conn.get_input_focus().ok()?.reply().ok().map(|_| ());
    answered
}
