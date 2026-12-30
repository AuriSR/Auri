//! The screen of a Wayland session: captured for content recognition and for
//! the pictures of Auri Agent, and clicked at through the key helper.
//!
//! The desktop gives a picture of all of it (`wayland_picture.rs`), and the
//! accessibility bus and the desktop tell where the window in front is on it
//! (`auri-atspi`, `wayland.rs`). Where they do not, the whole desktop is
//! recognized, in its own coordinates.

use crate::agent_screen::{Front, FrontWindow, Picture, BETWEEN_CLICKS};
use crate::ocr::{grey_of, Grey, Screen, Shot};
use crate::wayland_picture::{part, taken, NoPicture};
use auri_atspi::AtspiProvider;
use auri_ax::{PointerAction, Provider, Rect};
use auri_core::{RecognitionError, ScreenArea};
use futures_util::future::BoxFuture;
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct WaylandScreen {
    provider: Arc<AtspiProvider>,
}

impl WaylandScreen {
    pub fn new(provider: Arc<AtspiProvider>) -> WaylandScreen {
        WaylandScreen { provider }
    }

    /// The window in front: its title, and where it is on the desktop.
    async fn window(&self) -> Option<(String, Rect)> {
        let window = self.provider.active_window().await.ok()??;
        let (place, offset, snapshot) =
            tokio::join!(self.provider.location(&window), self.provider.screen_offset(&window), self.provider.snapshot(&window));
        let (place, (dx, dy)) = (place.ok()??, offset.ok()??);
        let title = snapshot.map(|s| s.name).unwrap_or_default();
        Some((title, Rect { x: place.x + dx, y: place.y + dy, ..place }))
    }

    /// `area` on the desktop, and where its own coordinates start there. The
    /// whole desktop, for a window nobody tells the place of.
    async fn on_the_desktop(&self, area: ScreenArea, desktop: (i32, i32)) -> (Rect, (i32, i32)) {
        match area {
            ScreenArea::Screen(rect) => (rect, (0, 0)),
            ScreenArea::ActiveWindow(rect) => match self.window().await {
                Some((_, window)) => (Rect { x: rect.x + window.x, y: rect.y + window.y, ..rect }, (window.x, window.y)),
                None => (Rect::new(0, 0, desktop.0, desktop.1), (0, 0)),
            },
        }
    }

    /// The desktop as it is now, and its size.
    async fn desktop(&self) -> Result<(Picture, (i32, i32)), NoPicture> {
        let picture = taken().await?;
        let size = self.provider.wayland_size().await.unwrap_or((picture.width as i32, picture.height as i32));
        Ok((picture, size))
    }
}

impl Screen for WaylandScreen {
    fn taken(&self, area: ScreenArea) -> BoxFuture<'static, Result<Shot, RecognitionError>> {
        let screen = self.clone();
        Box::pin(async move {
            let (picture, size) = screen.desktop().await.map_err(|why| match why {
                NoPicture::Refused => RecognitionError::NotAllowed,
                NoPicture::Failed => RecognitionError::Failed,
            })?;
            let (rect, (x, y)) = screen.on_the_desktop(area, size).await;
            let cut = tokio::task::spawn_blocking(move || {
                let (cut, place, density) = part(&picture, size, rect)?;
                let pixels = cut.rgb.as_chunks::<3>().0.iter().map(|colour| grey_of(*colour)).collect();
                let grey = Grey { width: cut.width as usize, height: cut.height as usize, pixels };
                Some(Shot { grey, place: Rect { x: place.x - x, y: place.y - y, ..place }, density })
            });
            cut.await.ok().flatten().ok_or(RecognitionError::Failed)
        })
    }

    fn click(&self, area: ScreenArea, x: i32, y: i32) -> BoxFuture<'static, bool> {
        let screen = self.clone();
        Box::pin(async move {
            let (_, (dx, dy)) = screen.on_the_desktop(area, (0, 0)).await;
            screen.provider.pointer_on_screen(x + dx, y + dy, PointerAction::LeftClick).await.unwrap_or(false)
        })
    }
}

impl FrontWindow for WaylandScreen {
    fn front(&self) -> BoxFuture<'static, Option<Front>> {
        let screen = self.clone();
        Box::pin(async move { screen.window().await.map(|(title, place)| Front { title, width: place.width, height: place.height }) })
    }

    fn picture(&self) -> BoxFuture<'static, Option<Picture>> {
        let screen = self.clone();
        Box::pin(async move {
            let (_, window) = screen.window().await?;
            let (picture, size) = screen.desktop().await.ok()?;
            tokio::task::spawn_blocking(move || part(&picture, size, window).map(|(cut, ..)| cut)).await.ok().flatten()
        })
    }

    fn click(&self, x: i32, y: i32, right: bool, double: bool) -> BoxFuture<'static, bool> {
        let screen = self.clone();
        Box::pin(async move {
            let Some((_, window)) = screen.window().await else { return false };
            if x < 0 || y < 0 || x >= window.width || y >= window.height {
                return false;
            }
            let action = if right { PointerAction::RightClick } else { PointerAction::LeftClick };
            for click in 0..if double && !right { 2 } else { 1 } {
                if click > 0 {
                    tokio::time::sleep(BETWEEN_CLICKS).await;
                }
                if !screen.provider.pointer_on_screen(window.x + x, window.y + y, action).await.unwrap_or(false) {
                    return false;
                }
            }
            true
        })
    }
}
