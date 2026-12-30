//! NVDA's Visual Highlight: frames on the screen around the object that has
//! the focus (dashed blue), the navigator object (solid pink; solid blue
//! when it is the focus too) and the browse mode cursor (thin yellow), so
//! that whoever looks at the screen beside the user sees where the user is.
//!
//! Here is where the frames go. They are worked out again whenever what
//! they are around changes, as NVDA does on its focus, review and browse
//! mode events; an object that moves on the screen meanwhile is followed
//! at the next change, as in NVDA. The platform draws them (a
//! [`Highlighter`]), so that no click lands on them. While the Screen
//! Curtain is up there are none: they would be above it on some desktops.

use super::*;
use auri_ax::Rect;

/// What a frame is around, and so how it looks (NVDA's `_ContextStyles`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrameKind {
    /// The object that has the focus: dashed blue.
    Focus,
    /// The navigator object: solid pink.
    Navigator,
    /// The object that has the focus, which is the navigator object too: solid blue.
    FocusNavigator,
    /// The browse mode cursor: thin yellow.
    BrowseMode,
}

/// A rectangle on the screen: where a frame goes, and what is recognized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenArea {
    /// A rectangle of the screen.
    Screen(Rect),
    /// A rectangle of the active window: its toolkit tells no places on the screen.
    ActiveWindow(Rect),
}

/// A frame to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub kind: FrameKind,
    pub place: ScreenArea,
}

/// What draws the frames: the platform's way.
pub trait Highlighter: Send + Sync {
    /// Draw these frames, and no others: none takes all of them away.
    fn show(&self, frames: &[Frame]);
}

/// What the frames were worked out for.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Around {
    focus: Option<NodeId>,
    navigator: Option<NodeId>,
    /// The browse mode cursor: the object and the character in it.
    browse: Option<(NodeId, usize)>,
}

#[derive(Default)]
pub(super) struct HighlightState {
    /// The platform's highlighter; `None` where nothing can be drawn on the screen.
    highlighter: Option<Arc<dyn Highlighter>>,
    /// What the frames shown were worked out for; `None` while it is off.
    around: Option<Around>,
    /// Something a frame is around is gone: the frames are worked out again.
    stale: bool,
}

impl Around {
    fn nodes(&self) -> impl Iterator<Item = &NodeId> {
        self.focus.iter().chain(&self.navigator).chain(self.browse.as_ref().map(|(node, _)| node))
    }
}

/// The widest border a toolkit draws around its windows. What is wider is a
/// shadow, which is no part of the window's place.
const MOST_BORDER: i32 = 8;

impl<P: Provider> Core<P> {
    /// Attach the platform's way of drawing frames on the screen.
    pub fn with_highlighter(mut self, highlighter: Arc<dyn Highlighter>) -> Self {
        self.highlight.highlighter = Some(highlighter);
        self
    }

    /// The frames where they are to be, when what they are around changed
    /// (or the settings did).
    pub(super) async fn highlight_sync(&mut self) {
        let Some(highlighter) = self.highlight.highlighter.clone() else { return };
        let s = self.cfg.visual_highlight;
        // Behind the Screen Curtain nobody sees a frame, and above it nobody is to see one.
        let around = (s.enabled && !self.curtain.up).then(|| Around {
            focus: self.tracker.focus.clone().filter(|_| s.focus),
            navigator: if s.navigator { self.navigator_seen() } else { None },
            // NVDA frames the cursor of browse mode, not of focus mode.
            browse: if s.browse_mode && self.in_browse_mode() { self.reading_key() } else { None },
        });
        if around == self.highlight.around && !std::mem::take(&mut self.highlight.stale) {
            return;
        }
        let frames = match &around {
            Some(around) => self.frames(around).await,
            None => Vec::new(),
        };
        self.highlight.around = around;
        highlighter.show(&frames);
    }

    /// Objects that are gone: a frame around one of them goes (the
    /// navigator object stays where object navigation left it, framed no more).
    pub(super) fn highlight_gone(&mut self, gone: impl Fn(&NodeId) -> bool) {
        if self.highlight.around.as_ref().is_some_and(|around| around.nodes().any(gone)) {
            self.highlight.stale = true;
        }
    }

    async fn frames(&self, around: &Around) -> Vec<Frame> {
        let focus = match &around.focus {
            Some(node) => self.frame_place(node).await,
            None => None,
        };
        let navigator = match &around.navigator {
            Some(node) => self.frame_place(node).await,
            None => None,
        };
        let browse = match &around.browse {
            Some((piece, offset)) => self.caret_frame_place(&auri_ax::TextPlace { piece: piece.clone(), offset: *offset }).await,
            None => None,
        };
        let frame = |kind| move |place| Frame { kind, place };
        let mut frames = Vec::new();
        match (focus, navigator) {
            // The navigator object is where the focus is, as it mostly is: one frame of its own colour.
            (Some(focus), Some(navigator)) if focus == navigator => frames.push(Frame { kind: FrameKind::FocusNavigator, place: focus }),
            (focus, navigator) => {
                frames.extend(focus.map(frame(FrameKind::Focus)));
                frames.extend(navigator.map(frame(FrameKind::Navigator)));
            }
        }
        frames.extend(browse.map(frame(FrameKind::BrowseMode)));
        frames
    }

    /// Where the object `node` is; `None` when it is nowhere to be seen.
    pub(super) async fn frame_place(&self, node: &NodeId) -> Option<ScreenArea> {
        let rect = self.provider.location(node).await.ok().flatten()?;
        self.on_the_screen(node, rect).await
    }

    /// Where the character at `place` of the reading is (NVDA's caret
    /// rectangle, the character after the caret); the piece itself when
    /// there is no character there.
    async fn caret_frame_place(&self, place: &auri_ax::TextPlace) -> Option<ScreenArea> {
        match self.provider.place_extents(place).await.ok().filter(|(_, rect)| rect.has_area()) {
            Some((object, rect)) => self.on_the_screen(&object, rect).await,
            None => self.frame_place(&place.piece).await,
        }
    }

    /// `rect`, a rectangle of the window of `node`, on the screen. Where
    /// the toolkit tells no places on the screen, the window is the one the
    /// pointer found the object in, or else the active window, which an
    /// object of another application is not in: that one has no frame.
    pub(super) async fn on_the_screen(&self, node: &NodeId, rect: Rect) -> Option<ScreenArea> {
        let moved = |(dx, dy): (i32, i32)| ScreenArea::Screen(Rect { x: rect.x.saturating_add(dx), y: rect.y.saturating_add(dy), ..rect });
        match self.provider.screen_offset(node).await {
            Ok(Some(offset)) => Some(moved(offset)),
            Ok(None) => match self.pointer_window_offset(node) {
                Some(offset) => Some(moved(offset)),
                None if self.tracker.focus.as_ref().is_some_and(|focus| focus.app == node.app) => {
                    let (dx, dy) = self.window_border().await;
                    Some(ScreenArea::ActiveWindow(Rect { x: rect.x.saturating_add(dx), y: rect.y.saturating_add(dy), ..rect }))
                }
                None => None,
            },
            Err(_) => None,
        }
    }

    /// How far places in the active window are off by the border that its
    /// toolkit draws itself (GTK 4, where nothing composes the screen). It
    /// counts from the inside of the border: the window says that it starts
    /// before its own corner, by the border, and what is in it is counted
    /// from there again. Twice the border, then.
    async fn window_border(&self) -> (i32, i32) {
        // The outermost objects around the focus are the application and its window.
        for outer in self.tracker.chain.iter().rev().take(2) {
            if let Ok(Some(window)) = self.provider.location(outer).await {
                let twice = |before: i32| if (1..=MOST_BORDER).contains(&before) { 2 * before } else { 0 };
                return (twice(-window.x), twice(-window.y));
            }
        }
        (0, 0)
    }
}
