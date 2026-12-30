//! Where windows are on a Wayland desktop, and the pointer there.
//!
//! No program is told where its window is: each says that its window starts
//! at the corner of the screen. So the desktop is asked, for the window in
//! front, which is the one the user is in. GNOME Shell has the windows of the
//! desktop among its own objects on the accessibility bus, one above the
//! other, with their places; other desktops have ways of their own, which the
//! program that uses this crate knows ([`WaylandDesktop`]).
//!
//! Programs written for X11 (under Xwayland) do know where they are, and what
//! they say is taken.
//!
//! The pointer of the accessibility bus does not reach a Wayland desktop. The
//! one of the key helper does: it is put at a part of the whole desktop.

use super::geometry::{COORD_SCREEN, MAX_FRAME_CLIMB};
use super::*;
use auri_ax::{PointerAction, PointerButton, Rect};
use futures_util::future::BoxFuture;

/// What a Wayland desktop tells and does that the accessibility bus does not.
pub trait WaylandDesktop: Send + Sync {
    /// The window in front: what its program draws of it, without a shadow
    /// around it or a title bar of the desktop's. `None` where it is not told.
    fn front(&self) -> BoxFuture<'_, Option<Rect>>;
    /// The size of the desktop, all its screens together.
    fn size(&self) -> BoxFuture<'_, Option<(i32, i32)>>;
    /// Whether there is a pointer to use now. Asks nothing.
    fn has_pointer(&self) -> bool;
    /// The pointer put at a part of the desktop, 0 to 65535 of its width and
    /// height, and clicked there when asked to.
    fn point(&self, x: u16, y: u16, action: PointerAction) -> BoxFuture<'_, bool>;
    /// A button of the pointer pressed or let go where it is, or its wheel turned.
    fn press(&self, button: PointerButton) -> BoxFuture<'_, bool>;
}

/// What GNOME Shell calls the panel its windows are in.
pub(super) const WINDOWS: &str = "Window group";
/// What it calls the window of a program for X11 in it.
const X11_WINDOW: &str = "X11 window";
/// How many objects in the window of the shell are looked at for the one that holds the desktop.
const MOST_PARTS: usize = 8;
/// Windows looked at, from the one on top.
const MAX_WINDOWS: usize = 32;
/// The widest shadow, both sides together, and the highest title bar with it.
const MOST_AROUND: i32 = 220;
/// How far two sizes of one window lie apart at most because each was
/// rounded by itself, where the desktop is drawn one and a half times as large.
pub(super) const ROUNDED: u32 = 3;

/// Where a window of the size `inner` starts in `outer`, its surface as the
/// shell places it: with the shadow around it, as wide on the left as on the
/// right and below, and a title bar its toolkit draws above it. `None` when
/// the surface is not one of a window of this size.
fn inner_corner(outer: Rect, (width, height): (i32, i32)) -> Option<(i32, i32)> {
    let around = |outer: i32, inner: i32| outer.checked_sub(inner).filter(|more| (0..=MOST_AROUND).contains(more));
    let (across, down) = (around(outer.width, width)?, around(outer.height, height)?);
    let side = across / 2;
    outer.x.checked_add(side).zip(outer.y.checked_add((down - side).max(0)))
}

/// Where a window of the size `own`, as its program tells it, starts on the
/// desktop, which says that the window in front is at `front`. One of the two
/// may count what is around the window and the other not: the program its
/// shadow, or the desktop a title bar. `None` when `front` is another window:
/// the one in front changed meanwhile, or the program has more than one.
pub(super) fn corner_in(front: Rect, own: (i32, i32)) -> Option<(i32, i32)> {
    let near = |told: i32, own: i32| if told.abs_diff(own) <= ROUNDED { told } else { own };
    let own = (near(front.width, own.0), near(front.height, own.1));
    inner_corner(front, own).or_else(|| {
        let (left, above) = inner_corner(Rect::new(0, 0, own.0, own.1), (front.width, front.height))?;
        front.x.checked_sub(left).zip(front.y.checked_sub(above))
    })
}

/// The part of `length`, in 65536ths, the middle of the pixel `at` is at.
fn part_of(at: i32, length: i32) -> Option<u16> {
    if !(0..length).contains(&at) {
        return None;
    }
    u16::try_from((2 * i64::from(at) + 1) * 32768 / i64::from(length)).ok()
}

impl AtspiProvider {
    /// The session is one of Wayland, with this desktop.
    pub fn on_wayland(&self, desktop: Arc<dyn WaylandDesktop>) {
        let _ = self.wayland.set(desktop);
    }

    /// True when the pointer can be used now.
    pub(super) fn pointer_there(&self) -> bool {
        self.wayland.get().is_none_or(|desktop| desktop.has_pointer())
    }

    /// The size of the Wayland desktop; `None` in an X11 session, or where it is not told.
    pub async fn wayland_size(&self) -> Option<(i32, i32)> {
        let told = self.wayland.get()?;
        match self.shell_desktop().await {
            Some(desktop) => self.extents(&desktop, COORD_SCREEN).await.ok().filter(Rect::has_area).map(|r| (r.width, r.height)),
            None => told.size().await,
        }
    }

    /// The object of GNOME Shell that is as large as the desktop, and holds
    /// everything on it: the first in its window that has a size, as empty
    /// ones come before it at times.
    async fn shell_desktop(&self) -> Option<NodeId> {
        for part in self.children(&self.shell_window().await?).await.ok()?.into_iter().take(MOST_PARTS) {
            if self.extents(&part, COORD_SCREEN).await.is_ok_and(|place| place.has_area()) {
                return Some(part);
            }
        }
        None
    }

    /// Where the window of the size `size` that is in front starts on the desktop.
    pub(super) async fn front_corner(&self, size: (i32, i32)) -> Option<(i32, i32)> {
        let Some(desktop) = self.shell_desktop().await else {
            return corner_in(self.wayland.get()?.front().await?, size);
        };
        self.surfaces_in(&desktop, true).await?.into_iter().find_map(|outer| inner_corner(outer, size))
    }

    /// Where the surfaces of the windows are on the desktop of GNOME, the
    /// uppermost first; without those of programs for X11 when `x11` is not set.
    pub(super) async fn shell_surfaces(&self, x11: bool) -> Option<Vec<Rect>> {
        self.surfaces_in(&self.shell_desktop().await?, x11).await
    }

    async fn surfaces_in(&self, desktop: &NodeId, x11: bool) -> Option<Vec<Rect>> {
        let mut windows = Vec::new();
        for group in self.children(desktop).await.ok()?.into_iter().take(4) {
            if self.name(&group).await.is_ok_and(|name| name == WINDOWS) {
                windows = self.children(&group).await.ok()?;
                break;
            }
        }
        // The lowest is the background of the desktop, no window.
        let places = windows.iter().skip(1).rev().take(MAX_WINDOWS).map(|window| async move {
            let place = self.extents(window, COORD_SCREEN).await.ok().filter(Rect::has_area)?;
            (x11 || self.name(window).await.is_ok_and(|name| name != X11_WINDOW)).then_some(place)
        });
        Some(join_all(places).await.into_iter().flatten().collect())
    }

    /// The outermost object around `n` that is no application: its window.
    async fn window_around(&self, n: &NodeId) -> AxResult<Option<NodeId>> {
        let mut top = n.clone();
        for _ in 0..MAX_FRAME_CLIMB {
            match self.parent_of(&top).await? {
                Some(parent) if &*parent.path != ROOT_PATH => top = parent,
                Some(_) => return Ok(Some(top)),
                None => break,
            }
        }
        Ok(None)
    }

    /// How far the window of `n` lies from the corner of the Wayland desktop;
    /// `None` where nothing tells, and for a window that is not in front.
    pub(super) async fn wayland_offset(&self, n: &NodeId) -> AxResult<Option<(i32, i32)>> {
        // What the shell draws itself is where it says it is.
        if self.is_gnome_shell(&n.app) {
            return Ok(Some((0, 0)));
        }
        // A program for X11 knows where its windows are. Others say that they
        // start at the corner of the desktop, and Qt says at that of a screen.
        if !matches!(self.ensure_application(&n.app).await.toolkit, Toolkit::Gtk4 | Toolkit::Qt) {
            if let Some(told) = self.offset_told(n).await?.filter(|told| *told != (0, 0)) {
                return Ok(Some(told));
            }
        }
        let Some(window) = self.window_around(n).await? else { return Ok(None) };
        if !self.live_states(&window).await?.contains(State::Active) {
            return Ok(None);
        }
        let Some(inner) = self.location_of(&window).await? else { return Ok(None) };
        let corner = self.front_corner((inner.width, inner.height)).await;
        Ok(corner.and_then(|(x, y)| x.checked_sub(inner.x).zip(y.checked_sub(inner.y))))
    }

    /// The pointer put at `x`, `y` of the Wayland desktop.
    pub(super) async fn wayland_point(&self, desktop: &dyn WaylandDesktop, x: i32, y: i32, action: PointerAction) -> bool {
        if !desktop.has_pointer() {
            return false;
        }
        let Some((width, height)) = self.wayland_size().await else { return false };
        match (part_of(x, width), part_of(y, height)) {
            (Some(x), Some(y)) => desktop.point(x, y, action).await,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_starts_inside_the_shadow_and_the_title_bar_its_toolkit_draws() {
        // Measured on GNOME 51: GNOME Console, Text Editor, and Kate with the title bar of Qt.
        assert_eq!(inner_corner(Rect::new(249, 127, 782, 578), (732, 528)), Some((274, 152)));
        assert_eq!(inner_corner(Rect::new(265, 131, 750, 570), (700, 520)), Some((290, 156)));
        assert_eq!(inner_corner(Rect::new(317, 160, 646, 513), (640, 480)), Some((320, 190)));
        // One that fills the screen has nothing around it.
        assert_eq!(inner_corner(Rect::new(0, 32, 1280, 768), (1280, 768)), Some((0, 32)));
        // Surfaces of other windows.
        assert_eq!(inner_corner(Rect::new(0, 0, 400, 300), (640, 480)), None);
        assert_eq!(inner_corner(Rect::new(0, 0, 1280, 800), (640, 480)), None);
        // Nonsense from the shell.
        assert_eq!(inner_corner(Rect::new(i32::MAX, 0, 782, 578), (732, 528)), None);
    }

    #[test]
    fn the_window_the_desktop_tells_of_is_believed_only_when_it_has_the_size_of_this_one() {
        let front = Rect::new(100, 60, 640, 480);
        assert_eq!(corner_in(front, (640, 480)), Some((100, 60)));
        // Rounded by each for itself.
        assert_eq!(corner_in(front, (641, 478)), Some((100, 60)));
        // The program counts its shadow, 26 pixels on every side.
        assert_eq!(corner_in(front, (692, 532)), Some((74, 34)));
        // The desktop counts the title bar, and here the width is rounded too.
        assert_eq!(corner_in(front, (640, 450)), Some((100, 90)));
        assert_eq!(corner_in(front, (642, 450)), Some((100, 90)));
        // Other windows: smaller, larger, and wider but less high.
        for other in [(300, 200), (1280, 800), (700, 400)] {
            assert_eq!(corner_in(front, other), None, "{other:?}");
        }
        assert_eq!(corner_in(Rect::new(i32::MIN, 0, 640, 480), (692, 532)), None);
    }

    #[test]
    fn a_pixel_of_the_desktop_is_a_part_of_it_and_comes_back_as_the_same_pixel() {
        for (at, length) in [(0, 1280), (1, 1280), (639, 1280), (1279, 1280), (3839, 3840), (0, 1)] {
            let part = part_of(at, length).unwrap();
            assert_eq!(i64::from(part) * i64::from(length) / 65536, i64::from(at), "{at} of {length}");
        }
        assert_eq!((part_of(-1, 1280), part_of(1280, 1280), part_of(0, 0)), (None, None, None));
    }
}
