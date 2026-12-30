//! What Auri Agent does with the screen itself, for windows that tell a
//! screen reader nothing: the title and the size of the active window, a
//! picture of it in colour, and a click at a point of it ([`FrontWindow`]).
//! Here as the X server does it; in a Wayland session `wayland_screen.rs`.
//!
//! Points are counted from where the active window's application draws, as
//! content recognition counts them (`ocr.rs`).

use crate::screen_image::ScreenImage;
use crate::x11_pointer::{active_window_area, intersection, numbers};
use auri_ax::Rect;
use futures_util::future::BoxFuture;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, MOTION_NOTIFY_EVENT};
use x11rb::protocol::xtest::{self, ConnectionExt as _};
use x11rb::CURRENT_TIME;

/// The longest side of a picture sent to a model: the providers make a
/// larger one smaller themselves, and a point of it would then be another
/// point of the window.
const LONGEST: f64 = 1456.0;
/// A window larger than this on a side is not pictured.
pub(crate) const MOST_SIDE: i32 = 8192;
/// How many bytes of a title are read.
const TITLE_LENGTH: u32 = 1024;
/// Between the two clicks of a double click.
pub(crate) const BETWEEN_CLICKS: std::time::Duration = std::time::Duration::from_millis(60);

/// The active window, for the agent: the session's way.
pub(crate) trait FrontWindow: Send + Sync {
    fn front(&self) -> BoxFuture<'static, Option<Front>>;
    /// A picture of it, as large as the window: what of it is off the screen is black.
    fn picture(&self) -> BoxFuture<'static, Option<Picture>>;
    /// A button clicked at a point inside it.
    fn click(&self, x: i32, y: i32, right: bool, double: bool) -> BoxFuture<'static, bool>;
}

/// The active window of an X display.
pub(crate) struct X11Front(pub String);

impl X11Front {
    /// `ask` on a thread where it may wait for the X server.
    fn asked<T: Send + 'static>(&self, ask: impl FnOnce(&str) -> T + Send + 'static) -> BoxFuture<'static, Option<T>> {
        let display = self.0.clone();
        Box::pin(async move { tokio::task::spawn_blocking(move || ask(&display)).await.ok() })
    }
}

impl FrontWindow for X11Front {
    fn front(&self) -> BoxFuture<'static, Option<Front>> {
        let asked = self.asked(front);
        Box::pin(async { asked.await.flatten() })
    }

    fn picture(&self) -> BoxFuture<'static, Option<Picture>> {
        let asked = self.asked(picture);
        Box::pin(async { asked.await.flatten() })
    }

    fn click(&self, x: i32, y: i32, right: bool, double: bool) -> BoxFuture<'static, bool> {
        let asked = self.asked(move |display| click(display, x, y, right, double));
        Box::pin(async { asked.await.unwrap_or(false) })
    }
}

/// The active window, as the desktop tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Front {
    pub title: String,
    pub width: i32,
    pub height: i32,
}

/// A picture, three bytes a pixel (red, green, blue), row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Picture {
    pub rgb: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// How many pixels of a window one pixel of its picture stands for.
pub(crate) fn scale_of(width: i32, height: i32) -> f64 {
    (f64::from(width.max(height)) / LONGEST).max(1.0)
}

struct Server<C> {
    conn: C,
    root: Window,
    area: Rect,
}

fn atom(conn: &impl Connection, name: &str) -> Option<u32> {
    conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom)
}

fn active(conn: &impl Connection, root: Window) -> Option<Window> {
    numbers(conn, root, atom(conn, "_NET_ACTIVE_WINDOW")?, AtomEnum::WINDOW, 1).first().copied().filter(|w| *w != 0)
}

/// The connection, and where the active window's application draws.
fn server(display: &str) -> Option<(Server<impl Connection>, usize)> {
    let (conn, number) = x11rb::connect(Some(display)).map_err(|e| tracing::debug!(error = %e, "the agent has no X connection")).ok()?;
    let root = conn.setup().roots.get(number)?.root;
    let area = active_window_area(&conn, root, atom(&conn, "_NET_ACTIVE_WINDOW")?, atom(&conn, "_GTK_FRAME_EXTENTS")?)?;
    Some((Server { conn, root, area }, number))
}

/// The active window: its title and its size.
fn front(display: &str) -> Option<Front> {
    let (Server { conn, root, area }, _) = server(display)?;
    let window = active(&conn, root)?;
    let read = |property: u32, kind: u32| {
        conn.get_property(false, window, property, kind, 0, TITLE_LENGTH / 4).ok()?.reply().ok().filter(|r| !r.value.is_empty()).map(|r| r.value)
    };
    let title = match (atom(&conn, "_NET_WM_NAME"), atom(&conn, "UTF8_STRING")) {
        (Some(name), Some(utf8)) => read(name, utf8).map(|t| String::from_utf8_lossy(&t).into_owned()),
        _ => None,
    };
    let title = title
        .or_else(|| read(AtomEnum::WM_NAME.into(), AtomEnum::STRING.into()).map(|n| n.iter().map(|b| char::from(*b)).collect()))
        .unwrap_or_default();
    Some(Front { title, width: area.width, height: area.height })
}

/// A picture of the active window, as large as the window: what of it is
/// off the screen is black.
fn picture(display: &str) -> Option<Picture> {
    let (Server { conn, area, .. }, number) = server(display)?;
    if area.width <= 0 || area.height <= 0 || area.width > MOST_SIDE || area.height > MOST_SIDE {
        return None;
    }
    let screen = conn.setup().roots.get(number)?;
    let whole = Rect::new(0, 0, screen.width_in_pixels.into(), screen.height_in_pixels.into());
    let shot = intersection(area, whole)?;
    let image = ScreenImage::taken(&conn, number, shot)?;
    let (width, height) = (usize::try_from(area.width).ok()?, usize::try_from(area.height).ok()?);
    let mut rgb = vec![0u8; width * height * 3];
    let (left, top) = (usize::try_from(shot.x - area.x).ok()?, usize::try_from(shot.y - area.y).ok()?);
    image.colours(|column, row, colour| {
        let at = ((top + row) * width + left + column) * 3;
        rgb[at..at + 3].copy_from_slice(&colour);
    })?;
    Some(Picture { rgb, width: u32::try_from(width).ok()?, height: u32::try_from(height).ok()? })
}

/// The picture with one pixel for every `scale` by `scale` of them: each
/// the mean of those it stands for.
pub(crate) fn smaller(picture: &Picture, scale: f64) -> Picture {
    if scale <= 1.0 || picture.width == 0 || picture.height == 0 {
        return picture.clone();
    }
    let (from_width, from_height) = (picture.width as usize, picture.height as usize);
    let width = ((f64::from(picture.width) / scale).floor() as usize).max(1);
    let height = ((f64::from(picture.height) / scale).floor() as usize).max(1);
    // The first pixel of the old ones each new one stands for.
    let edge = |at: usize, most: usize| ((at as f64 * scale).floor() as usize).min(most);
    let mut rgb = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        let (top, bottom) = (edge(y, from_height - 1), edge(y + 1, from_height).max(edge(y, from_height - 1) + 1));
        for x in 0..width {
            let (left, right) = (edge(x, from_width - 1), edge(x + 1, from_width).max(edge(x, from_width - 1) + 1));
            let mut sums = [0u32; 3];
            for row in top..bottom {
                for column in left..right {
                    let at = (row * from_width + column) * 3;
                    for (sum, value) in sums.iter_mut().zip(&picture.rgb[at..at + 3]) {
                        *sum += u32::from(*value);
                    }
                }
            }
            let count = ((bottom - top) * (right - left)) as u32;
            rgb.extend(sums.map(|sum| (sum / count) as u8));
        }
    }
    Picture { rgb, width: width as u32, height: height as u32 }
}

/// The pointer put at a point of the active window and a button clicked
/// there, as XTEST makes a program's clicks. Only a point inside the window.
fn click(display: &str, x: i32, y: i32, right: bool, double: bool) -> bool {
    let done = || -> Option<()> {
        let (Server { conn, root, area }, _) = server(display)?;
        if x < 0 || y < 0 || x >= area.width || y >= area.height {
            return None;
        }
        conn.extension_information(xtest::X11_EXTENSION_NAME).ok().flatten()?;
        press_at(&conn, root, (i16::try_from(area.x + x).ok()?, i16::try_from(area.y + y).ok()?), right, double)
    };
    done().is_some()
}

/// The pointer put at a point of the screen and a button clicked there, on a server that has XTEST.
pub(crate) fn press_at(conn: &impl Connection, root: Window, (x, y): (i16, i16), right: bool, double: bool) -> Option<()> {
    let button = if right { 3 } else { 1 };
    conn.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, CURRENT_TIME, root, x, y, 0).ok()?;
    for press in 0..if double && !right { 2 } else { 1 } {
        if press > 0 {
            conn.flush().ok()?;
            std::thread::sleep(BETWEEN_CLICKS);
        }
        conn.xtest_fake_input(BUTTON_PRESS_EVENT, button, CURRENT_TIME, root, 0, 0, 0).ok()?;
        conn.xtest_fake_input(BUTTON_RELEASE_EVENT, button, CURRENT_TIME, root, 0, 0, 0).ok()?;
    }
    // Done once the server answers what was sent after it.
    conn.get_input_focus().ok()?.reply().ok().map(|_| ())
}

/// Words of one recognized line further apart than this (in pixels, or one
/// and a half times the line's height if that is more) are told apart.
const FAR_APART: i32 = 24;

/// The recognized lines, each with the point of its middle in the picture.
/// Words far apart on one line are pieces of their own (the buttons of a
/// row, the columns of a table): the middle of all of them would be a point
/// between them, where a click hits none.
pub(crate) fn lines_of(recognized: &[auri_core::RecognizedLine], scale: f64) -> Vec<auri_agent::Line> {
    let mut out = Vec::new();
    for line in recognized {
        let height = line.iter().map(|w| w.rect.height).max().unwrap_or(0);
        let far = (height * 3 / 2).max(FAR_APART);
        let mut piece: Vec<&auri_core::RecognizedWord> = Vec::new();
        for word in line.iter().filter(|w| !w.text.trim().is_empty()) {
            if piece.last().is_some_and(|before| word.rect.x - (before.rect.x + before.rect.width) > far) {
                out.extend(piece_of(&piece, scale));
                piece.clear();
            }
            piece.push(word);
        }
        out.extend(piece_of(&piece, scale));
    }
    out
}

/// Words that stand together, as one text with the point of its middle.
fn piece_of(words: &[&auri_core::RecognizedWord], scale: f64) -> Option<auri_agent::Line> {
    let (first, last) = (words.first()?, words.last()?);
    let (top, bottom) = (words.iter().map(|w| w.rect.y).min()?, words.iter().map(|w| w.rect.y + w.rect.height).max()?);
    let (x, y) = ((first.rect.x + last.rect.x + last.rect.width) / 2, (top + bottom) / 2);
    let text = words.iter().map(|word| word.text.trim()).collect::<Vec<_>>().join(" ");
    Some(auri_agent::Line { text, x: (f64::from(x) / scale).round() as i32, y: (f64::from(y) / scale).round() as i32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_made_smaller_by_the_mean_of_its_pixels() {
        // Four by two pixels: the left half white, the right half black.
        let mut rgb = Vec::new();
        for _ in 0..2 {
            rgb.extend([255u8; 6]);
            rgb.extend([0u8; 6]);
        }
        let picture = Picture { rgb, width: 4, height: 2 };
        let half = smaller(&picture, 2.0);
        assert_eq!((half.width, half.height), (2, 1));
        assert_eq!(half.rgb, [255, 255, 255, 0, 0, 0]);
        // Not made larger, and not changed when it is small enough.
        assert_eq!(smaller(&picture, 1.0), picture);
        assert_eq!(smaller(&picture, 0.5), picture);
        // A scale that is no whole number still covers every pixel once.
        let odd = smaller(&Picture { rgb: vec![9; 5 * 3 * 3], width: 5, height: 3 }, 1.5);
        assert_eq!((odd.width, odd.height), (3, 2));
        assert!(odd.rgb.iter().all(|v| *v == 9));
    }

    #[test]
    fn a_window_no_longer_than_the_longest_side_is_pictured_as_it_is() {
        assert_eq!(scale_of(800, 600), 1.0);
        assert_eq!(scale_of(1456, 900), 1.0);
        assert_eq!(scale_of(2912, 1000), 2.0);
        assert!(scale_of(1920, 1080) > 1.3 && scale_of(1920, 1080) < 1.4);
    }
}
