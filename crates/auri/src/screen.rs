//! What Auri does with the screen itself in the session it runs in: text
//! recognized from it, the window in front pictured and clicked at for Auri
//! Agent, and whether there is a pointer to use.

use crate::agent_screen::{FrontWindow, X11Front};
use crate::ocr::{Screen, TesseractRecognizer};
use crate::ocr_x11::X11Screen;
use crate::session::{Display, Session};
use crate::wayland_desktop::{Desktop, Hand};
use crate::wayland_screen::WaylandScreen;
use auri_atspi::AtspiProvider;
use auri_ax::Provider;
use auri_core::Recognizer;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Whether the pointer can be used: in a Wayland session that changes with the key helper.
pub(crate) type MayPoint = Arc<dyn Fn() -> bool + Send + Sync>;

#[derive(Clone)]
pub(crate) struct OnScreen {
    pub recognizer: Option<Arc<dyn Recognizer>>,
    pub front: Option<Arc<dyn FrontWindow>>,
    pub pointer: MayPoint,
    /// Set while a picture of the screen shows the Screen Curtain, and nothing behind it.
    pub covered: Arc<AtomicBool>,
}

impl OnScreen {
    /// `hand`: the pointer of the key helper, used in a Wayland session.
    pub fn new(session: &Session, provider: &Arc<AtspiProvider>, hand: Hand) -> OnScreen {
        let through = |screen: Arc<dyn Screen>| Some(Arc::new(TesseractRecognizer::new(screen)) as Arc<dyn Recognizer>);
        let covered = Arc::new(AtomicBool::new(false));
        match &session.display {
            // Under gamescope the X display is not the screen's.
            Display::X11(display) if std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_none() => OnScreen {
                recognizer: through(Arc::new(X11Screen::new(display))),
                front: Some(Arc::new(X11Front(display.clone()))),
                pointer: Arc::new(|| true),
                covered,
            },
            Display::Wayland => {
                provider.on_wayland(Arc::new(Desktop::new(session.desktop, hand)));
                let screen = Arc::new(WaylandScreen::new(provider.clone(), covered.clone()));
                let pointer = provider.clone();
                OnScreen { recognizer: through(screen.clone()), front: Some(screen), pointer: Arc::new(move || pointer.has_pointer()), covered }
            }
            _ => OnScreen { recognizer: None, front: None, pointer: Arc::new(|| false), covered },
        }
    }
}
