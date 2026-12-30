//! The colours a terminal's cells stand on, read off the screen (an X11
//! session): the bar over the row the user is on, the button that is lit.
//! Terminals say little of it through the platform's accessibility: one
//! keeps reverse video to itself, one tells the colours it had before.
//!
//! Of every row a thin strip near its top is read, where letters seldom
//! reach: the commonest colour of a cell there is the one it stands on. The
//! cell of the caret is read whole, to see whether a cursor is on it.

use crate::ocr_x11::origin;
use crate::screen_image::ScreenImage;
use crate::x11_pointer::intersection;
use auri_ax::Rect;
use auri_core::{Cells, CellsAsk, ScreenArea};
use std::sync::Mutex;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

/// How far below the top of a row its strip is, and how high.
const STRIP: (i32, i32) = (1, 2);
/// The largest terminal that is read.
const MOST: u16 = 1000;

type Colour = [u8; 3];

/// Reads the screen of one X display, on a connection it keeps.
pub(crate) struct ScreenCells {
    display: String,
    conn: Mutex<Option<(RustConnection, usize)>>,
}

/// The commonest of some colours.
fn commonest(colours: &mut Vec<(Colour, usize)>) -> Option<Colour> {
    let most = colours.iter().max_by_key(|(_, n)| *n).map(|(c, _)| *c);
    colours.clear();
    most
}

fn count(colours: &mut Vec<(Colour, usize)>, colour: Colour) {
    match colours.iter_mut().find(|(c, _)| *c == colour) {
        Some((_, n)) => *n += 1,
        None => colours.push((colour, 1)),
    }
}

/// Whether a cursor is on a cell, whose pixels these are, row by row:
/// `beside` are the colours the cells next to it stand on. A cursor is a
/// block (the cell stands on another colour), a line at its left (or a
/// frame) or a line at its foot. Anything else is its character, the edge
/// of the letter before it, or that of a bar beside it.
fn cursor_on(pixels: &[Colour], width: usize, beside: &[Colour]) -> bool {
    if width == 0 || pixels.len() < width || beside.is_empty() {
        return false;
    }
    let mut counted = Vec::new();
    pixels.iter().for_each(|p| count(&mut counted, *p));
    let Some(ground) = commonest(&mut counted) else { return false };
    if !beside.contains(&ground) {
        return true;
    }
    let drawn = |p: &Colour| *p != ground && !beside.contains(p);
    let rows = pixels.len() / width;
    let column = |c: usize| (0..rows).filter(|r| drawn(&pixels[r * width + c])).count();
    let line_at_left = (0..width.min(2)).any(|c| 10 * column(c) >= 9 * rows);
    let line_at_foot = (rows.saturating_sub(3)..rows).any(|r| pixels[r * width..(r + 1) * width].iter().all(drawn));
    line_at_left || line_at_foot
}

fn read(conn: &RustConnection, number: usize, ask: &CellsAsk) -> Option<Cells> {
    let screen = conn.setup().roots.get(number)?;
    let (dx, dy) = origin(conn, screen.root, ask.area)?;
    let (ScreenArea::Screen(area) | ScreenArea::ActiveWindow(area)) = ask.area;
    let area = Rect { x: area.x.checked_add(dx)?, y: area.y.checked_add(dy)?, ..area };
    let whole = Rect::new(0, 0, screen.width_in_pixels.into(), screen.height_in_pixels.into());
    let (rows, columns) = (i32::from(ask.rows), i32::from(ask.columns));
    if ask.rows == 0
        || ask.columns == 0
        || ask.rows > MOST
        || ask.columns > MOST
        || area.width < 2 * columns
        || area.height < 4 * rows
        || intersection(area, whole) != Some(area)
    {
        return None;
    }
    let left = |column: i32| column * area.width / columns;
    let top = |row: i32| row * area.height / rows;
    let (caret_row, caret_column) = (i32::from(ask.caret.0), i32::from(ask.caret.1).min(columns - 1));
    let mut shots: Vec<Rect> = (0..rows).map(|row| Rect::new(area.x, area.y + top(row) + STRIP.0, area.width, STRIP.1)).collect();
    // The caret's cell, and those after it that may have the cursor. After
    // the last column there is no cell to see one in.
    let last = if caret_row < rows && ask.caret.1 < ask.columns { (caret_column + i32::from(ask.look.max(1))).min(columns) } else { caret_column };
    for column in caret_column..last {
        let (x, y) = (left(column), top(caret_row));
        shots.push(Rect::new(area.x + x, area.y + y, left(column + 1) - x, top(caret_row + 1) - y));
    }
    let images = ScreenImage::all(conn, number, &shots)?;
    // Which column each pixel of a row is of.
    let mut of = vec![0usize; area.width as usize];
    for column in 0..columns {
        of[left(column) as usize..left(column + 1) as usize].fill(column as usize);
    }
    let mut grounds = Vec::with_capacity(rows as usize * columns as usize);
    let mut counted: Vec<Vec<(Colour, usize)>> = vec![Vec::new(); columns as usize];
    for image in &images[..rows as usize] {
        image.colours(|x, _, colour| count(&mut counted[of[x]], colour))?;
        grounds.extend(counted.iter_mut().map(|cell| commonest(cell).unwrap_or_default()));
    }
    let mut cursor = None;
    for (column, (image, shot)) in (caret_column..last).zip(images.iter().zip(&shots).skip(rows as usize)) {
        let mut pixels = Vec::new();
        image.colours(|_, _, colour| pixels.push(colour))?;
        let at = (caret_row * columns + column) as usize;
        let beside: Vec<Colour> =
            [(column > 0).then(|| grounds[at - 1]), (column + 1 < columns).then(|| grounds[at + 1])].into_iter().flatten().collect();
        if !cursor_on(&pixels, shot.width as usize, &beside) {
            continue;
        }
        // What a block cursor covers stands on what is beside it.
        if let Some(ground) = beside.first().filter(|_| !beside.contains(&grounds[at])) {
            grounds[at] = *ground;
        }
        cursor = Some(column as u16);
        break;
    }
    Some(Cells { grounds, cursor })
}

impl ScreenCells {
    pub(crate) fn new(display: &str) -> ScreenCells {
        ScreenCells { display: display.into(), conn: Mutex::new(None) }
    }

    pub(crate) fn read(&self, ask: &CellsAsk) -> Option<Cells> {
        let mut kept = self.conn.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.is_none() {
            *kept = x11rb::connect(Some(&self.display)).map_err(|e| tracing::warn!(error = %e, "no X connection for the colours of a terminal")).ok();
        }
        let (conn, number) = kept.as_ref()?;
        let cells = read(conn, *number, ask);
        if cells.is_none() && conn.get_input_focus().ok().and_then(|asked| asked.reply().ok()).is_none() {
            // The connection is gone: another is made the next time.
            *kept = None;
        }
        cells
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUND: Colour = [0, 0, 0];
    const INK: Colour = [200, 200, 200];

    /// A cell of four by six pixels, `ink` telling where it is not the ground.
    fn cell(ink: impl Fn(usize, usize) -> bool) -> Vec<Colour> {
        (0..6).flat_map(|row| (0..4).map(move |column| (row, column))).map(|(r, c)| if ink(r, c) { INK } else { GROUND }).collect()
    }

    #[test]
    fn a_cursor_is_seen_in_the_shapes_it_has() {
        let sees = |pixels: &[Colour]| cursor_on(pixels, 4, &[GROUND, GROUND]);
        assert!(!sees(&cell(|_, _| false)));
        // A block, a line at the left, a line at the foot, a frame.
        assert!(sees(&cell(|_, _| true)));
        assert!(sees(&cell(|_, c| c == 0)));
        assert!(sees(&cell(|r, _| r == 5)));
        assert!(sees(&cell(|r, c| r == 0 || r == 5 || c == 0 || c == 3)));
        // On a letter: a block, with the letter in the ground's colour; a line.
        assert!(sees(&cell(|r, c| !(r == 2 && c == 1))));
        assert!(sees(&cell(|r, c| c == 0 || r == 2)));
        // A letter alone is none; nor is the end of a bar, which stands on what is beside it.
        assert!(!sees(&cell(|r, c| r == 2 || c == 2)));
        assert!(!cursor_on(&cell(|_, _| true), 4, &[GROUND, INK]));
        assert!(!cursor_on(&cell(|_, c| c == 0), 4, &[INK, GROUND]));
        // The edge of the letter before it reaches into it.
        assert!(!sees(&cell(|r, c| c == 0 && (1..4).contains(&r))));
    }

    #[test]
    fn the_commonest_colour_of_a_cell_is_its_ground() {
        let mut counted = Vec::new();
        [GROUND, INK, GROUND].iter().for_each(|c| count(&mut counted, *c));
        assert_eq!(commonest(&mut counted), Some(GROUND));
        assert_eq!(commonest(&mut counted), None);
    }
}
