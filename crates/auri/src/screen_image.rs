//! A part of the screen as the X server sends it, read pixel by pixel: for
//! content recognition (`ocr.rs`), for the pictures Auri Agent looks at
//! (`agent_screen.rs`) and for the colours of a terminal (`terminal_cells.rs`).

use auri_ax::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat, ImageOrder, Screen, Visualid};

/// A part of the screen.
pub(crate) struct ScreenImage {
    layout: Layout,
    data: Vec<u8>,
}

impl ScreenImage {
    /// The part `shot` of screen `number`, all of which is on the screen.
    pub(crate) fn taken(conn: &impl Connection, number: usize, shot: Rect) -> Option<ScreenImage> {
        ScreenImage::all(conn, number, &[shot])?.pop()
    }

    /// Several parts of screen `number`, asked for together: one wait for all of them.
    pub(crate) fn all(conn: &impl Connection, number: usize, shots: &[Rect]) -> Option<Vec<ScreenImage>> {
        let screen = conn.setup().roots.get(number)?;
        let place = |v: i32| i16::try_from(v).ok();
        let mut asked = Vec::with_capacity(shots.len());
        for shot in shots {
            let (width, height) = (u16::try_from(shot.width).ok()?, u16::try_from(shot.height).ok()?);
            asked.push((width, height, conn.get_image(ImageFormat::Z_PIXMAP, screen.root, place(shot.x)?, place(shot.y)?, width, height, !0).ok()?));
        }
        let mut images = Vec::with_capacity(asked.len());
        for (width, height, image) in asked {
            let image = image.reply().map_err(|e| tracing::warn!(error = %e, "the screen could not be captured")).ok()?;
            images.push(ScreenImage { layout: Layout::of(conn, screen, image.depth, image.visual, width, height)?, data: image.data });
        }
        Some(images)
    }

    /// Each pixel, row by row: its column, its row, and its red, green and
    /// blue. `None` for a kind of pixels that is not read here.
    pub(crate) fn colours(&self, each: impl FnMut(usize, usize, [u8; 3])) -> Option<()> {
        self.layout.colours(&self.data, each)
    }
}

/// How the X server lays out the pixels of an image it sends.
struct Layout {
    width: usize,
    height: usize,
    bits: usize,
    pad: usize,
    lsb: bool,
    masks: [u32; 3],
}

impl Layout {
    fn of(conn: &impl Connection, screen: &Screen, depth: u8, visual: Visualid, width: u16, height: u16) -> Option<Layout> {
        let setup = conn.setup();
        let format = setup.pixmap_formats.iter().find(|f| f.depth == depth)?;
        let visual = screen.allowed_depths.iter().flat_map(|d| &d.visuals).find(|v| v.visual_id == visual)?;
        Some(Layout {
            width: width.into(),
            height: height.into(),
            bits: format.bits_per_pixel.into(),
            pad: format.scanline_pad.into(),
            lsb: setup.image_byte_order == ImageOrder::LSB_FIRST,
            masks: [visual.red_mask, visual.green_mask, visual.blue_mask],
        })
    }

    /// Each pixel of the image in red, green and blue; `None` for a kind of
    /// pixels that is not read here (fewer than 24 bits, which no screen of today has).
    fn colours(&self, data: &[u8], mut each: impl FnMut(usize, usize, [u8; 3])) -> Option<()> {
        if (self.bits != 32 && self.bits != 24) || self.pad == 0 {
            return None;
        }
        let bytes = self.bits / 8;
        let stride = (self.width * self.bits).div_ceil(self.pad) * self.pad / 8;
        if self.height == 0 || data.len() < stride * (self.height - 1) + self.width * bytes {
            return None;
        }
        let channel = |pixel: u32, mask: u32| -> u8 {
            if mask == 0 {
                return 0;
            }
            let value = (pixel & mask) >> mask.trailing_zeros();
            (value * 255 / (mask >> mask.trailing_zeros())) as u8
        };
        for row in 0..self.height {
            for column in 0..self.width {
                let at = row * stride + column * bytes;
                let raw = &data[at..at + bytes];
                let pixel = if self.lsb {
                    raw.iter().rev().fold(0u32, |v, b| (v << 8) | u32::from(*b))
                } else {
                    raw.iter().fold(0u32, |v, b| (v << 8) | u32::from(*b))
                };
                each(column, row, self.masks.map(|m| channel(pixel, m)));
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pixels_of_the_x_server_are_red_green_and_blue() {
        let layout = Layout { width: 2, height: 1, bits: 32, pad: 32, lsb: true, masks: [0xff0000, 0x00ff00, 0x0000ff] };
        let mut seen = Vec::new();
        layout.colours(&[1, 2, 3, 0, 4, 5, 6, 0], |column, row, colour| seen.push((column, row, colour))).unwrap();
        assert_eq!(seen, [(0, 0, [3, 2, 1]), (1, 0, [6, 5, 4])]);
        assert!(layout.colours(&[1, 2, 3], |_, _, _| {}).is_none());
        // The other order of bytes, and rows padded to four bytes.
        let packed = Layout { width: 1, height: 2, bits: 24, lsb: false, ..layout };
        let mut seen = Vec::new();
        packed.colours(&[1, 2, 3, 0, 4, 5, 6], |_, row, colour| seen.push((row, colour))).unwrap();
        assert_eq!(seen, [(0, [1, 2, 3]), (1, [4, 5, 6])]);
        assert!(Layout { bits: 16, ..packed }.colours(&[0; 8], |_, _, _| {}).is_none());
    }
}
