//! The screen of a Wayland session: captured for content recognition and for
//! the pictures of Auri Agent, and clicked at through the key helper.
//!
//! The desktop gives a picture of all of it (`wayland_picture.rs`), and the
//! accessibility bus and the desktop tell where the window in front is on it
//! (`auri-atspi`, `wayland.rs`). Where they do not, the whole desktop is
//! recognized, in its own coordinates, and says so. The agent is never given
//! more than the window.
//!
//! The picture may take long, as the desktop may ask the user first. So the
//! window is looked for before and after it: one that moved, or another in
//! its place, is not cut out of the picture.

use crate::agent_screen::{smaller, Front, FrontWindow, Picture, BETWEEN_CLICKS, MOST_SIDE};
use crate::ocr::{grey_of, Grey, Screen, Shot};
use crate::wayland_picture::{part, taken, NoPicture};
use auri_atspi::AtspiProvider;
use auri_ax::{NodeId, PointerAction, Provider, Rect};
use auri_core::{RecognitionError, ScreenArea};
use futures_util::future::BoxFuture;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct WaylandScreen {
    provider: Arc<AtspiProvider>,
    covered: Arc<AtomicBool>,
}

/// The window in front, and where it is on the desktop.
#[derive(Clone, Debug, PartialEq, Eq)]
struct InFront {
    window: NodeId,
    place: Rect,
}

/// What is cut out of a picture of the desktop, and what the places in it count from.
#[derive(Debug, PartialEq, Eq)]
struct Cut {
    /// The size of the desktop in its own places.
    desktop: (i32, i32),
    /// The part, on the desktop.
    part: Rect,
    /// Where the coordinates of `area` start on the desktop.
    from: (i32, i32),
    area: ScreenArea,
}

/// What of a picture of `pixels` is recognized for `area`; `None` when the
/// window is not where it was. The desktop has the size `desktop`, and the
/// window was found at `before` and at `after` it was pictured.
fn cut(area: ScreenArea, desktop: Option<(i32, i32)>, pixels: (i32, i32), before: Option<&InFront>, after: Option<&InFront>) -> Option<Cut> {
    // Without the size nobody knows how many pixels a place has: where the words are is not known either.
    let Some(desktop) = desktop else {
        let part = Rect::new(0, 0, pixels.0, pixels.1);
        return Some(Cut { desktop: pixels, part, from: (0, 0), area: ScreenArea::Screen(Rect::new(0, 0, 0, 0)) });
    };
    match (area, before, after) {
        (ScreenArea::Screen(part), ..) => Some(Cut { desktop, part, from: (0, 0), area }),
        (ScreenArea::ActiveWindow(rect), Some(before), Some(after)) => {
            let Rect { x, y, .. } = before.place;
            let part = Rect { x: rect.x.saturating_add(x), y: rect.y.saturating_add(y), ..rect };
            (before == after).then_some(Cut { desktop, part, from: (x, y), area })
        }
        (ScreenArea::ActiveWindow(_), ..) => {
            let part = Rect::new(0, 0, desktop.0, desktop.1);
            Some(Cut { desktop, part, from: (0, 0), area: ScreenArea::Screen(part) })
        }
    }
}

/// The window at `window` as large as it is on the desktop, however many
/// pixels a place has: a point of the picture is the same point of the window.
fn of_window(picture: &Picture, desktop: (i32, i32), window: Rect) -> Option<Picture> {
    if !window.has_area() || window.width > MOST_SIDE || window.height > MOST_SIDE {
        return None;
    }
    let (cut, place, density) = part(picture, desktop, window)?;
    if density < 1.0 {
        return None;
    }
    let cut = smaller(&cut, density);
    let (width, height) = (window.width as usize, window.height as usize);
    let (left, top) = ((place.x - window.x) as usize, (place.y - window.y) as usize);
    let (across, down) = ((cut.width as usize).min(width - left), (cut.height as usize).min(height - top));
    let mut rgb = vec![0u8; width * height * 3];
    for row in 0..down {
        let (from, to) = (row * cut.width as usize * 3, ((top + row) * width + left) * 3);
        rgb[to..to + across * 3].copy_from_slice(&cut.rgb[from..from + across * 3]);
    }
    Some(Picture { rgb, width: width as u32, height: height as u32 })
}

impl WaylandScreen {
    /// `covered`: whether a picture of the screen shows the Screen Curtain, and nothing behind it.
    pub fn new(provider: Arc<AtspiProvider>, covered: Arc<AtomicBool>) -> WaylandScreen {
        WaylandScreen { provider, covered }
    }

    /// The window in front, if it is known where it is.
    async fn in_front(&self) -> Option<InFront> {
        let window = self.provider.active_window().await.ok()??;
        let (place, offset) = tokio::join!(self.provider.location(&window), self.provider.screen_offset(&window));
        let (place, (dx, dy)) = (place.ok()??, offset.ok()??);
        Some(InFront { window, place: Rect { x: place.x.saturating_add(dx), y: place.y.saturating_add(dy), ..place } })
    }

    async fn click_on_desktop(&self, x: i32, y: i32, action: PointerAction) -> bool {
        self.provider.pointer_on_screen(x, y, action).await.unwrap_or(false)
    }
}

impl Screen for WaylandScreen {
    fn taken(&self, area: ScreenArea) -> BoxFuture<'static, Result<Shot, RecognitionError>> {
        let screen = self.clone();
        Box::pin(async move {
            let in_front = async || match area {
                ScreenArea::Screen(_) => None,
                ScreenArea::ActiveWindow(_) => screen.in_front().await,
            };
            if screen.covered.load(Ordering::Relaxed) {
                return Err(RecognitionError::Curtain);
            }
            let before = in_front().await;
            let picture = taken().await.map_err(|why| match why {
                NoPicture::Refused => RecognitionError::NotAllowed,
                NoPicture::Failed => RecognitionError::Failed,
            })?;
            let (after, size) = tokio::join!(in_front(), screen.provider.wayland_size());
            let pixels = (picture.width as i32, picture.height as i32);
            let Cut { desktop, part: wanted, from, area } =
                cut(area, size, pixels, before.as_ref(), after.as_ref()).ok_or(RecognitionError::Failed)?;
            let cut = tokio::task::spawn_blocking(move || {
                let (cut, place, density) = part(&picture, desktop, wanted)?;
                let pixels = cut.rgb.as_chunks::<3>().0.iter().map(|colour| grey_of(*colour)).collect();
                let grey = Grey { width: cut.width as usize, height: cut.height as usize, pixels };
                let place = Rect { x: place.x.saturating_sub(from.0), y: place.y.saturating_sub(from.1), ..place };
                Some(Shot { grey, place, area, density })
            });
            cut.await.ok().flatten().ok_or(RecognitionError::Failed)
        })
    }

    fn click(&self, area: ScreenArea, x: i32, y: i32) -> BoxFuture<'static, bool> {
        let screen = self.clone();
        Box::pin(async move {
            let (dx, dy) = match area {
                ScreenArea::Screen(rect) if rect.has_area() => (0, 0),
                ScreenArea::Screen(_) => return false,
                ScreenArea::ActiveWindow(_) => match screen.in_front().await {
                    Some(InFront { place, .. }) => (place.x, place.y),
                    None => return false,
                },
            };
            screen.click_on_desktop(x.saturating_add(dx), y.saturating_add(dy), PointerAction::LeftClick).await
        })
    }
}

impl FrontWindow for WaylandScreen {
    fn front(&self) -> BoxFuture<'static, Option<Front>> {
        let screen = self.clone();
        Box::pin(async move {
            let InFront { window, place } = screen.in_front().await?;
            let title = screen.provider.snapshot(&window).await.map(|s| s.name).unwrap_or_default();
            Some(Front { title, width: place.width, height: place.height })
        })
    }

    fn picture(&self) -> BoxFuture<'static, Option<Picture>> {
        let screen = self.clone();
        Box::pin(async move {
            if screen.covered.load(Ordering::Relaxed) {
                return None;
            }
            let before = screen.in_front().await?;
            let picture = taken().await.ok()?;
            let (after, desktop) = tokio::join!(screen.in_front(), screen.provider.wayland_size());
            let desktop = desktop?;
            if after.as_ref() != Some(&before) {
                tracing::info!("the window in front is another or elsewhere since the screen was pictured");
                return None;
            }
            tokio::task::spawn_blocking(move || of_window(&picture, desktop, before.place)).await.ok().flatten()
        })
    }

    fn click(&self, x: i32, y: i32, right: bool, double: bool) -> BoxFuture<'static, bool> {
        let screen = self.clone();
        Box::pin(async move {
            let Some(InFront { place: window, .. }) = screen.in_front().await else { return false };
            if x < 0 || y < 0 || x >= window.width || y >= window.height {
                return false;
            }
            let action = if right { PointerAction::RightClick } else { PointerAction::LeftClick };
            for click in 0..if double && !right { 2 } else { 1 } {
                if click > 0 {
                    tokio::time::sleep(BETWEEN_CLICKS).await;
                }
                if !screen.click_on_desktop(window.x.saturating_add(x), window.y.saturating_add(y), action).await {
                    return false;
                }
            }
            true
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESKTOP: Option<(i32, i32)> = Some((1280, 800));
    const PIXELS: (i32, i32) = (2560, 1600);

    fn window(id: u32, x: i32, y: i32) -> InFront {
        InFront { window: NodeId { app: ":1.5".into(), path: format!("/{id}").into(), generation: 0 }, place: Rect::new(x, y, 640, 480) }
    }

    #[test]
    fn a_part_of_a_window_is_cut_where_the_window_is_and_counts_from_its_corner() {
        let (area, at) = (ScreenArea::ActiveWindow(Rect::new(10, 20, 30, 40)), window(1, 100, 200));
        let found = cut(area, DESKTOP, PIXELS, Some(&at), Some(&at)).unwrap();
        assert_eq!(found, Cut { desktop: (1280, 800), part: Rect::new(110, 220, 30, 40), from: (100, 200), area });
    }

    #[test]
    fn a_window_that_is_another_or_elsewhere_after_the_picture_is_not_cut_out_of_it() {
        let area = ScreenArea::ActiveWindow(Rect::new(10, 20, 30, 40));
        for after in [window(2, 100, 200), window(1, 101, 200)] {
            assert_eq!(cut(area, DESKTOP, PIXELS, Some(&window(1, 100, 200)), Some(&after)), None);
        }
    }

    #[test]
    fn the_whole_desktop_is_recognized_when_nothing_tells_the_place_of_the_window_and_says_so() {
        let (area, at) = (ScreenArea::ActiveWindow(Rect::new(10, 20, 30, 40)), window(1, 100, 200));
        let whole = Rect::new(0, 0, 1280, 800);
        for (before, after) in [(None, None), (Some(&at), None), (None, Some(&at))] {
            let found = cut(area, DESKTOP, PIXELS, before, after).unwrap();
            assert_eq!(found, Cut { desktop: (1280, 800), part: whole, from: (0, 0), area: ScreenArea::Screen(whole) });
        }
    }

    #[test]
    fn on_a_desktop_of_unknown_size_nobody_says_where_the_words_are() {
        let at = window(1, 100, 200);
        for area in [ScreenArea::ActiveWindow(Rect::new(10, 20, 30, 40)), ScreenArea::Screen(Rect::new(10, 20, 30, 40))] {
            let found = cut(area, None, PIXELS, Some(&at), Some(&at)).unwrap();
            assert_eq!((found.part, found.area), (Rect::new(0, 0, 2560, 1600), ScreenArea::Screen(Rect::new(0, 0, 0, 0))));
        }
    }

    /// A desktop of four by two places, each of two by two pixels in a colour of its own, from 10 on.
    fn drawn_twice_as_large() -> Picture {
        let rgb = (0..4u8).flat_map(|y| (0..8u8).flat_map(move |x| [10 + (y / 2) * 4 + x / 2; 3])).collect();
        Picture { rgb, width: 8, height: 4 }
    }

    #[test]
    fn a_window_drawn_twice_as_large_is_pictured_as_large_as_it_is() {
        let window = of_window(&drawn_twice_as_large(), (4, 2), Rect::new(1, 0, 2, 2)).unwrap();
        assert_eq!((window.width, window.height), (2, 2));
        assert_eq!(window.rgb, [[11; 3], [12; 3], [15; 3], [16; 3]].concat());
    }

    #[test]
    fn what_of_a_window_is_off_the_desktop_is_black() {
        let window = of_window(&drawn_twice_as_large(), (4, 2), Rect::new(-1, 1, 2, 2)).unwrap();
        assert_eq!((window.width, window.height), (2, 2));
        assert_eq!(window.rgb, [[0; 3], [14; 3], [0; 3], [0; 3]].concat());
    }
}
