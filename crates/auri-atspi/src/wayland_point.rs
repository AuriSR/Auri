//! The window under the pointer on a Wayland desktop.
//!
//! GNOME tells a screen reader where the pointer is in the window it is over,
//! and whose window that is: the window's object for GTK 4, the process for
//! any other program. It does not tell where on the desktop that is. For a
//! menu, whose surface is one of its own, it tells the place in the menu, and
//! of GTK 4 the window the menu belongs to. So the place on the desktop is
//! worked out first, from where GNOME Shell has the surfaces ([`found`]). From
//! there the place in the window is known. What is in an open menu is looked
//! for in the window as well, which has the menu among its objects.
//!
//! Other desktops name the window and its place ([`ScreenWindow`]). The bus
//! says of every window there that it starts at the corner of the screen, so
//! the top-level object is told by its size and not by its place.

use super::at_point::{of_process, MAX_TOPS};
use super::wayland::{corner_in, ROUNDED};
use super::*;
use auri_ax::{Pointed, PointedAt, PointedTop, PointerInWindow, Provider, Rect, ScreenWindow};
use tokio::time::Instant as Tick;

/// How long what the desktop and the program show is taken to stay as it is:
/// the pointer moves on much faster.
const STAYS: Duration = Duration::from_millis(300);
/// How much nearer to where the pointer was a menu must be than the window
/// itself to be what the pointer is in: while it stays in one program, and as it comes from another.
const NEARER_WITHIN: f64 = 24.0;
const NEARER_FROM_ELSEWHERE: f64 = 100.0;

/// A top-level object of the program the pointer is over.
#[derive(Clone, Debug)]
struct Top {
    node: NodeId,
    active: bool,
    /// The surfaces of the desktop that may be its window, by their numbers,
    /// and how far its places are from the corner of the desktop there.
    at: Vec<(usize, (i32, i32))>,
}

/// What is shown: the surfaces of the desktop, the uppermost first, and the
/// top-level objects of the program under the pointer.
#[derive(Clone, Debug, Default)]
struct Shown {
    surfaces: Vec<Rect>,
    tops: Vec<Top>,
}

/// A top-level object, by its place in the list, and how far its places are from the corner of the desktop.
type Under = (usize, (i32, i32));

/// What is known of the pointer from before.
#[derive(Default)]
pub(super) struct PointerMemory {
    shown: Option<(PointedAt, Tick, Arc<Shown>)>,
    /// Where the pointer was last, and over what.
    last: Option<(PointedAt, (i32, i32))>,
}

fn distance(a: (i32, i32), b: (i32, i32)) -> f64 {
    (f64::from(a.0) - f64::from(b.0)).hypot(f64::from(a.1) - f64::from(b.1))
}

/// Where the pointer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Found {
    at: (i32, i32),
    top: Option<Under>,
    /// In a menu of the program, and not in its window.
    in_menu: bool,
}

/// Where on the desktop the pointer is, that is at `inside` of a window of
/// the program whose top-level objects are in `shown`, and the one of them it
/// is over. The place is the one nearest to where the pointer was before
/// (`last`), as the pointer goes there step by step; `same`: it was over the
/// same program. With `menus`, a surface that is no window of the program may
/// be a menu of it.
fn found(shown: &Shown, inside: (i32, i32), last: Option<(i32, i32)>, same: bool, menus: bool) -> Option<Found> {
    let place = |surface: &Rect| surface.x.checked_add(inside.0).zip(surface.y.checked_add(inside.1)).filter(|(x, y)| surface.contains(*x, *y));
    let of_top = |number: usize| shown.tops.iter().any(|top| top.at.iter().any(|(at, _)| *at == number));
    let far = |at: (i32, i32)| last.map_or(0.0, |last| distance(at, last));
    let places = |windows: bool| {
        let here = shown.surfaces.iter().enumerate().filter(move |(number, _)| of_top(*number) == windows);
        // The first of those that are as near: the uppermost.
        here.filter_map(|(number, surface)| place(surface).map(|at| (number, at))).min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
    };
    let window = places(true);
    // A menu is above the window it belongs to.
    let lowest = shown.tops.iter().flat_map(|top| &top.at).map(|(number, _)| *number).max()?;
    let menu = places(false).filter(|(number, _)| menus && last.is_some() && *number < lowest);
    let margin = if same { NEARER_WITHIN } else { NEARER_FROM_ELSEWHERE };
    let menu = menu.filter(|(_, at)| window.is_none_or(|(_, in_window)| far(*at) + margin < far(in_window)));
    let (number, at) = menu.or(window)?;
    // Windows of one program that are of one size: the active one is the uppermost.
    let mut mine: Vec<(usize, &Top)> = shown.tops.iter().enumerate().collect();
    mine.sort_by_key(|(_, top)| !top.active);
    let top = if menu.is_some() {
        mine.into_iter().find_map(|(index, top)| top.at.first().map(|(_, offset)| (index, *offset)))
    } else {
        let mut rest: Vec<usize> = shown.tops.iter().flat_map(|top| &top.at).map(|(number, _)| *number).collect();
        rest.sort_unstable();
        rest.dedup();
        let mut chosen = None;
        for (index, top) in mine {
            let Some((own, offset)) = top.at.iter().find(|(own, _)| rest.contains(own)) else { continue };
            rest.retain(|number| number != own);
            if *own == number {
                chosen = Some((index, *offset));
            }
        }
        chosen
    };
    Some(Found { at, top, in_menu: menu.is_some() })
}

/// Which of the `surfaces` may be the window of the size `own`, by their
/// numbers, and where the window starts there: those with the least around it.
fn windows_of_size(surfaces: &[Rect], own: (i32, i32)) -> Vec<(usize, (i32, i32))> {
    let around = |surface: &Rect| surface.width.abs_diff(own.0) + surface.height.abs_diff(own.1);
    let fits: Vec<_> = surfaces.iter().enumerate().filter_map(|(number, s)| Some((around(s), number, corner_in(*s, own)?))).collect();
    let least = fits.iter().map(|(around, ..)| *around).min().unwrap_or(0);
    fits.into_iter().filter(|(around, ..)| *around <= least + ROUNDED).map(|(_, number, corner)| (number, corner)).collect()
}

impl AtspiProvider {
    pub(super) async fn pointed_of(&self, pointer: &PointerInWindow) -> AxResult<Option<Pointed>> {
        let inside = (pointer.x, pointer.y);
        let known = |memory: &Mutex<PointerMemory>| memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner).last.clone();
        let before = known(&self.pointer_memory);
        let pointed = if pointer.window == PointedAt::Desktop {
            let node = self.shell_window().await;
            Pointed { window: node.map(|node| PointedTop { node, offset: (0, 0) }), at: inside }
        } else {
            let shown = self.shown_for(&pointer.window, !pointer.x11_apart).await?;
            let same = before.as_ref().is_some_and(|(over, _)| *over == pointer.window);
            let last = before.map(|(_, at)| at);
            let mut place = found(&shown, inside, last, same, true);
            // What is open above the window of a program that is not in front is a menu of the one that is.
            if place.is_some_and(|place| place.in_menu) && !shown.tops.iter().any(|top| top.active) && self.active_window().await?.is_some() {
                place = found(&shown, inside, last, same, false);
            }
            let Some(Found { at, top, .. }) = place else {
                tracing::debug!(?pointer, ?shown, "the pointer is at a place that is not known");
                return Ok(None);
            };
            Pointed { window: top.map(|(index, offset)| PointedTop { node: shown.tops[index].node.clone(), offset }), at }
        };
        tracing::debug!(?pointer, ?pointed, "the pointer");
        self.pointer_memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner).last = Some((pointer.window.clone(), pointed.at));
        Ok(Some(pointed))
    }

    /// What is shown now, asked anew when it was asked for another program, or is old.
    async fn shown_for(&self, over: &PointedAt, x11: bool) -> AxResult<Arc<Shown>> {
        if let Some((of, asked, shown)) = &self.pointer_memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner).shown {
            if of == over && asked.elapsed() < STAYS {
                return Ok(shown.clone());
            }
        }
        let (surfaces, tops) = tokio::join!(self.shell_surfaces(x11), self.tops_of(over));
        let surfaces: Vec<Rect> = surfaces.unwrap_or_default();
        let tops = join_all(tops?.into_iter().map(|node| self.top_at(node, &surfaces))).await.into_iter().flatten().collect();
        let shown = Arc::new(Shown { surfaces, tops });
        self.pointer_memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner).shown = Some((over.clone(), Tick::now(), shown.clone()));
        Ok(shown)
    }

    /// The top-level objects of the program `over` is of.
    async fn tops_of(&self, over: &PointedAt) -> AxResult<Vec<NodeId>> {
        match over {
            PointedAt::Desktop => Ok(Vec::new()),
            PointedAt::Object { bus, path } => Ok(vec![self.node(bus, path)]),
            PointedAt::Process(pid) => self.tops_of_process(*pid).await,
        }
    }

    pub(super) async fn tops_of_process(&self, pid: u32) -> AxResult<Vec<NodeId>> {
        let c = &self.caller;
        let apps: Vec<ObjRef> = c.call(REGISTRY_BUS, ROOT_PATH, IFACE_ACCESSIBLE, "GetChildren", &()).await?;
        let processes = join_all(apps.iter().map(|app| c.process(&app.0))).await;
        let mine = apps.iter().zip(processes).filter(|(app, process)| of_process(Some(pid), *process) && !self.draws_x11_frames(&app.0));
        let tops = join_all(mine.map(|(app, _)| c.call::<_, Vec<ObjRef>>(&app.0, app.1.as_str(), IFACE_ACCESSIBLE, "GetChildren", &()))).await;
        Ok(tops.into_iter().flatten().flat_map(|tops| tops.into_iter().take(MAX_TOPS)).filter_map(|top| self.node_of(&top)).collect())
    }

    /// The top-level object `node` with the surfaces its window may be; `None` when it is not shown.
    async fn top_at(&self, node: NodeId, surfaces: &[Rect]) -> Option<Top> {
        let (states, inner) = tokio::join!(self.live_states(&node), self.location_of(&node));
        let (states, inner) = (states.ok().filter(|s| s.contains(State::Showing))?, inner.ok().flatten()?);
        let away = |(x, y): (i32, i32)| x.checked_sub(inner.x).zip(y.checked_sub(inner.y));
        let sized = windows_of_size(surfaces, (inner.width, inner.height)).into_iter();
        let at = sized.filter_map(|(number, corner)| Some((number, away(corner)?))).collect();
        Some(Top { node, active: states.contains(State::Active), at })
    }

    /// The top-level object of `window`, and how far its places are from the
    /// corner of the desktop: by its title among those of its size, and a
    /// menu that is no window of its own by the window it belongs to.
    pub(super) async fn window_on_wayland(&self, window: &ScreenWindow) -> AxResult<Option<(NodeId, (i32, i32))>> {
        let Some(pid) = window.pid else { return Ok(None) };
        let nodes = self.tops_of_process(pid).await?;
        let mut wanted = Some(window);
        while let Some(window) = wanted {
            let tops = join_all(nodes.iter().map(|node| async move {
                let top = self.top_at(node.clone(), std::slice::from_ref(&window.area)).await?;
                let titled = !window.title.is_empty() && self.name(node).await.is_ok_and(|name| name == window.title);
                let (_, offset) = *top.at.first()?;
                Some((titled, top.active, node.clone(), offset))
            }))
            .await;
            if let Some((.., node, offset)) = tops.into_iter().flatten().max_by_key(|(titled, active, ..)| (*titled, *active)) {
                return Ok(Some((node, offset)));
            }
            wanted = window.of.as_deref();
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDITOR: Rect = Rect { x: 265, y: 131, width: 750, height: 570 };

    fn top(path: &str, active: bool, at: &[(usize, (i32, i32))]) -> Top {
        Top { node: NodeId { app: ":1.7".into(), path: path.into(), generation: 0 }, active, at: at.to_vec() }
    }

    fn at(shown: &Shown, inside: (i32, i32), last: Option<(i32, i32)>, same: bool) -> Option<(i32, i32)> {
        found(shown, inside, last, same, true).map(|found| found.at)
    }

    #[test]
    fn the_place_in_a_window_is_one_on_the_desktop() {
        let shown = Shown { surfaces: vec![EDITOR], tops: vec![top("/editor", true, &[(0, (290, 156))])] };
        let place = Found { at: (639, 415), top: Some((0, (290, 156))), in_menu: false };
        assert_eq!(found(&shown, (374, 284), None, false, true), Some(place));
        // Nowhere in it, and no window at all.
        assert_eq!(at(&shown, (800, 10), None, false), None);
        assert_eq!(at(&Shown { surfaces: vec![EDITOR], tops: vec![] }, (10, 10), Some((300, 150)), true), None);
    }

    #[test]
    fn the_pointer_is_in_the_menu_when_that_is_nearer_to_where_it_was() {
        // Measured on GNOME 51: the menu of Text Editor, and the pointer at 896, 240 of the desktop.
        let shown = Shown { surfaces: vec![Rect::new(791, 176, 273, 570), EDITOR], tops: vec![top("/editor", true, &[(1, (290, 156))])] };
        // The place counts from the menu, the object is the window.
        let menu = Found { at: (896, 240), top: Some((0, (290, 156))), in_menu: true };
        assert_eq!(found(&shown, (105, 64), Some((900, 200)), true, true), Some(menu));
        assert_eq!(at(&shown, (105, 64), Some((1100, 240)), false), Some((896, 240)));
        // From the window's own corner, where the pointer was near.
        assert_eq!(at(&shown, (105, 64), Some((372, 190)), true), Some((370, 195)));
        // Nothing is known of where it was, or the menu is another program's: the window.
        assert_eq!(at(&shown, (105, 64), None, false), Some((370, 195)));
        assert_eq!(found(&shown, (105, 64), Some((900, 200)), false, false).unwrap().at, (370, 195));
    }

    #[test]
    fn a_window_of_another_program_that_lies_a_little_beside_is_not_taken_for_a_menu() {
        let other = Rect::new(291, 157, 750, 570);
        let shown = Shown { surfaces: vec![other, EDITOR], tops: vec![top("/editor", true, &[(1, (290, 156))])] };
        // It came fast from above and from the left, out of the other window.
        assert_eq!(at(&shown, (100, 200), Some((420, 380)), false), Some((365, 331)));
    }

    #[test]
    fn of_two_windows_of_one_size_the_active_one_is_the_uppermost() {
        let (front, back) = (Rect::new(400, 200, 750, 570), EDITOR);
        let of_both = [(0, (425, 225)), (1, (290, 156))];
        let shown = Shown { surfaces: vec![front, back], tops: vec![top("/back", false, &of_both), top("/front", true, &of_both)] };
        let under = |last| found(&shown, (100, 100), Some(last), true, true).map(|found| (found.at, found.top));
        assert_eq!(under((505, 305)), Some(((500, 300), Some((1, (425, 225))))));
        assert_eq!(under((360, 235)), Some(((365, 231), Some((0, (290, 156))))));
    }

    #[test]
    fn a_window_is_the_surface_with_the_least_around_it() {
        // Measured on GNOME 51: Text Editor, and two windows larger than that by no more than a wide shadow.
        let surfaces = [EDITOR, Rect::new(264, 70, 852, 699), Rect::new(214, 70, 852, 699)];
        assert_eq!(windows_of_size(&surfaces, (700, 520)), [(0, (290, 156))]);
        assert_eq!(windows_of_size(&surfaces, (852, 699)), [(1, (264, 70)), (2, (214, 70))]);
        assert_eq!(windows_of_size(&surfaces, (300, 200)), []);
    }
}
