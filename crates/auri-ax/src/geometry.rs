//! Where objects and their text are on screen: what flat review is built from.
//!
//! Every rectangle is in the coordinates of the window the object is in.
//! Screen coordinates are not used: one toolkit does not have them.

use crate::{NodeId, Role, StateSet, Value};

/// A rectangle in the coordinates of a window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect { x, y, width, height }
    }

    /// True when the rectangle covers something.
    pub fn has_area(&self) -> bool {
        self.width > 0 && self.height > 0
    }

    /// The first row of pixels below the rectangle.
    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }

    /// The first column of pixels to the right of the rectangle.
    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    /// The part both rectangles cover; `None` when they share nothing.
    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (right, bottom) = (self.right().min(other.right()), self.bottom().min(other.bottom()));
        (right > x && bottom > y).then(|| Rect::new(x, y, right - x, bottom - y))
    }

    /// True when the point is inside the rectangle.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// One object as flat review needs it: what it is, where it is, and what is
/// inside it. Never holds the text content of the object.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub node: NodeId,
    pub role: Role,
    pub name: String,
    pub states: StateSet,
    /// Where it is in its window. `None` when the application does not say,
    /// or gives it no size.
    pub rect: Option<Rect>,
    /// The objects inside it, in order; bounded in number.
    pub children: Vec<NodeId>,
    /// It has more objects inside it than `children` lists.
    pub more_children: bool,
    /// It has text of its own that can be asked for by offset.
    pub has_text: bool,
    /// What it shows is cut at its own rectangle: a scroll pane, a document.
    pub clips: bool,
    /// The value of a slider, scroll bar or progress bar.
    pub value: Option<Value>,
    /// The objects it is the label of.
    pub label_for: Vec<NodeId>,
}

impl Outline {
    /// An outline with nothing in it but what it is: for building one up.
    pub fn new(node: NodeId, role: Role) -> Outline {
        Outline {
            node,
            role,
            name: String::new(),
            states: StateSet::EMPTY,
            rect: None,
            children: Vec::new(),
            more_children: false,
            has_text: false,
            clips: false,
            value: None,
            label_for: Vec::new(),
        }
    }
}

/// What is done with the pointer at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerAction {
    /// Only put the pointer there.
    Move,
    LeftClick,
    RightClick,
}

/// A button of the pointer pressed or let go, or its wheel turned, where
/// the pointer is (NVDA's button locks and its wheel at the mouse).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerButton {
    LeftDown,
    LeftUp,
    RightDown,
    RightUp,
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
}

/// An application's window the window system shows on the screen: what it
/// says of the window under the pointer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenWindow {
    /// The window system's identifier of the window.
    pub id: u32,
    /// The process the window says it is of.
    pub pid: Option<u32>,
    pub title: String,
    /// Where the application draws on the screen: the window without the
    /// shadows and borders its toolkit draws around it.
    pub area: Rect,
    /// For a menu or the like: the window it belongs to, where the window
    /// system tells it.
    pub of: Option<Box<ScreenWindow>>,
}

/// Where the pointer is, as a desktop tells it that does not say where on
/// the screen that is: in the window it is over, counted from the corner of
/// what its application draws there, with a shadow around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointerInWindow {
    pub window: PointedAt,
    pub x: i32,
    pub y: i32,
    /// The desktop draws larger than the windows of programs for X11 are
    /// told. In one of those the place cannot be relied on.
    pub x11_apart: bool,
}

/// What a desktop says of the window under the pointer.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PointedAt {
    /// None: what the desktop draws itself. The place is that on the screen.
    Desktop,
    /// The window is this object of the accessibility bus, or a menu of it.
    Object { bus: String, path: String },
    /// A window of this process.
    Process(u32),
}

/// The window the pointer is over, found from a [`PointerInWindow`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pointed {
    /// Its top-level object; `None` when no application shows it.
    pub window: Option<PointedTop>,
    /// Where the pointer is on the screen.
    pub at: (i32, i32),
}

/// The top-level object of the window under the pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointedTop {
    pub node: crate::NodeId,
    /// How far it lies from the corner of the screen: what is added to a
    /// place in it to have it on the screen.
    pub offset: (i32, i32),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangles_share_what_both_cover() {
        let a = Rect::new(0, 0, 100, 50);
        assert_eq!(a.intersection(&Rect::new(50, 25, 100, 100)), Some(Rect::new(50, 25, 50, 25)));
        assert_eq!(a.intersection(&Rect::new(100, 0, 10, 10)), None, "touching is not sharing");
        assert_eq!(a.intersection(&Rect::new(10, 10, 0, 0)), None);
        assert!(a.has_area() && !Rect::new(0, 0, 0, 5).has_area() && !Rect::new(0, 0, -1, -1).has_area());
        assert!(a.contains(99, 49) && !a.contains(100, 49) && !a.contains(-1, 0));
        assert_eq!((a.right(), a.bottom()), (100, 50));
    }
}
