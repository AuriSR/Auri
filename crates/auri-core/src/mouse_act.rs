//! What is done with the mouse besides following it, as NVDA's mouse
//! commands do it: its left and right button locked down and let go (for
//! dragging), its wheel turned where the pointer is, and its new shape said
//! (NVDA's "Report mouse shape changes").
//!
//! What Auri does with the pointer itself (a click of the Auri Cursor, the
//! pointer put where it is, a button locked) comes back from the window
//! system as what a program did, through the same device. For a moment
//! after Auri did it, a program's press is taken for Auri's own and stops
//! no speech, as NVDA lets its own clicks alone; a program's move is read
//! only when Auri put the pointer somewhere, as NVDA reads where it put the
//! mouse, and not after a click, which NVDA makes where the mouse is.

use super::mouse::MouseButton;
use super::*;
use auri_ax::{AxResult, PointerAction, PointerButton};
use auri_i18n::{mouse_text, same_shape, MouseMessage};

/// How long after Auri did something with the pointer what a program does
/// with it is taken for that.
const OWN_ECHO: Duration = Duration::from_secs(1);

/// How long a new shape stays before it is said (NVDA's delay): a shape
/// passed over on the way is not.
pub(super) const SHAPE_REPORT_DELAY: Duration = Duration::from_millis(100);

impl<P: Provider> Core<P> {
    /// Whether Auri can use the pointer: always on X11, and in a Wayland
    /// session through a key helper that has one.
    pub(super) fn may_point(&self) -> bool {
        !self.cfg.wayland || self.provider.has_pointer()
    }

    /// Auri is about to do something with the pointer: what comes back of it
    /// is its own. `read_move`: the pointer is put somewhere to be read there.
    pub(super) fn pointer_own(&mut self, read_move: bool) {
        self.mouse.own = Some((Tick::now() + OWN_ECHO, read_move));
    }

    /// Put the pointer on a point of the window `node` is in, and click there
    /// when asked to (the provider's [`Provider::pointer`]), as Auri's own.
    pub(super) async fn point(&mut self, node: &NodeId, x: i32, y: i32, action: PointerAction) -> AxResult<bool> {
        self.pointer_own(action == PointerAction::Move);
        self.provider.pointer(node, x, y, action).await
    }

    /// Whether what a program does with the pointer now is Auri's own, and
    /// if so whether a move is read.
    pub(super) fn own_pointer(&self) -> Option<bool> {
        self.mouse.own.filter(|(until, _)| Tick::now() < *until).map(|(_, read)| read)
    }

    /// The pointer took another shape. A cursor without a name (the X
    /// server's own, one a program drew) cannot be said: the next named one
    /// is new. Names of the same shape (a theme's old name and its new one)
    /// are one shape.
    pub(super) fn shape_changed(&mut self, name: String) {
        if name.is_empty() {
            (self.mouse.shape, self.mouse.shape_due) = (None, None);
            return;
        }
        if self.mouse.shape.as_deref().is_some_and(|known| same_shape(known, &name)) {
            return;
        }
        self.mouse.shape = Some(name);
        if self.cfg.mouse.report_shape {
            self.mouse.shape_due = Some(Tick::now() + SHAPE_REPORT_DELAY);
        }
    }

    /// The shape the pointer kept is said, after what was being said (NVDA's message).
    pub(super) fn say_shape(&mut self) {
        self.mouse.shape_due = None;
        let Some(name) = self.mouse.shape.clone().filter(|_| self.cfg.mouse.report_shape) else { return };
        if let Some(text) = mouse_text(self.cfg.language, &MouseMessage::Shape(&name)) {
            self.say_message(&text, Priority::Normal, false);
        }
    }

    /// NVDA's lock of a mouse button: the button goes down where the pointer
    /// is and stays down, or comes up when it is down.
    pub(super) async fn toggle_button_lock(&mut self, button: MouseButton, at: Instant) {
        if !self.may_point() {
            return self.say_result(&self.msg(Message::NotInWayland), Some(at));
        }
        let down = self.mouse.down[button.index()];
        let (press, said) = match (button, down) {
            (MouseButton::Left, false) => (PointerButton::LeftDown, MouseMessage::LeftLock(true)),
            (MouseButton::Left, true) => (PointerButton::LeftUp, MouseMessage::LeftLock(false)),
            (MouseButton::Right, false) => (PointerButton::RightDown, MouseMessage::RightLock(true)),
            (MouseButton::Right, true) => (PointerButton::RightUp, MouseMessage::RightLock(false)),
        };
        self.pointer_own(false);
        match self.provider.pointer_button(press).await {
            Ok(true) => {
                self.mouse.down[button.index()] = !down;
                self.say_result(&mouse_text(self.cfg.language, &said).unwrap_or_default(), Some(at));
            }
            Err(AxError::Unresponsive) => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            _ => self.say_result(&self.msg(Message::PointerUnavailable), Some(at)),
        }
    }

    /// NVDA's wheel at the mouse: turned one step where the pointer is. Nothing is said.
    pub(super) async fn turn_wheel(&mut self, turn: PointerButton, at: Instant) {
        if !self.may_point() {
            return self.say_result(&self.msg(Message::NotInWayland), Some(at));
        }
        match self.provider.pointer_button(turn).await {
            Ok(true) => {}
            Err(AxError::Unresponsive) => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            _ => self.say_result(&self.msg(Message::PointerUnavailable), Some(at)),
        }
    }
}
