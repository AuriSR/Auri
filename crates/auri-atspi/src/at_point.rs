//! What is under the pointer (NVDA's object from point): the top-level
//! object of the application window the window system says is there, and
//! the object in it at the point.
//!
//! AT-SPI knows no window system's windows, and two windows that overlap
//! cannot be told apart by where they are. So the window system names the
//! window, with its process and title, and the top-level object is found
//! among those of the applications of that process: by its title, by where
//! it is, and by being active, in that order. A window of a process the bus
//! does not know (a sandbox gives it numbers of its own) is looked for in
//! every application, by its title alone. From there the objects at the
//! point are asked for, one level after the other, down to the deepest.

use super::geometry::{COORD_SCREEN, COORD_WINDOW, IFACE_COMPONENT};
use super::*;
use auri_ax::{Rect, ScreenWindow};

/// Top-level objects of one application looked at, at most.
pub(super) const MAX_TOPS: usize = 32;
/// Levels gone down from a top-level object to the object at a point, at most.
const MAX_DEPTH: usize = 64;

/// Whether the application of process `app` shows a window of process
/// `window`: the same process, or one the window's process started.
pub(super) fn of_process(window: Option<u32>, app: Option<u32>) -> bool {
    match (window, app) {
        (Some(w), Some(a)) => w == a || crate::lock::parent_of(a) == Some(w),
        _ => false,
    }
}

/// How well a top-level object answers to the window: its title, the
/// middle of the window inside it, and being active. Zero: not at all.
fn score(window: &ScreenWindow, name: &str, states: StateSet, on_screen: Option<Rect>, by_title: bool) -> u32 {
    if !states.contains(State::Showing) {
        return 0;
    }
    let titled = !window.title.is_empty() && name == window.title;
    if by_title {
        return if titled { 4 } else { 0 };
    }
    let (middle_x, middle_y) = (window.area.x + window.area.width / 2, window.area.y + window.area.height / 2);
    let placed = on_screen.is_some_and(|r| r.contains(middle_x, middle_y));
    u32::from(titled) * 4 + u32::from(placed) * 2 + u32::from(states.contains(State::Active))
}

impl AtspiProvider {
    pub(in crate::provider) async fn window_at_of(&self, window: &ScreenWindow) -> AxResult<Option<(NodeId, (i32, i32))>> {
        if self.wayland.get().is_some() {
            return self.window_on_wayland(window).await;
        }
        let c = &self.caller;
        let apps: Vec<ObjRef> = c.call(REGISTRY_BUS, ROOT_PATH, IFACE_ACCESSIBLE, "GetChildren", &()).await?;
        // Mutter's frames of X windows bear the titles of the windows they frame, and are none of them.
        let apps: Vec<ObjRef> = apps.into_iter().filter(|app| !self.draws_x11_frames(&app.0)).collect();
        let processes = join_all(apps.iter().map(|app| c.process(&app.0))).await;
        let mine: Vec<&ObjRef> = apps.iter().zip(processes).filter(|(_, p)| of_process(window.pid, *p)).map(|(app, _)| app).collect();
        let by_title = mine.is_empty();
        let looked_in = if by_title { apps.iter().collect() } else { mine };
        let quick = Duration::from_millis(300).min(c.timeout);
        let tops = join_all(looked_in.into_iter().map(|app| async move {
            let tops: Vec<ObjRef> = c.probe(quick, &app.0, app.1.as_str(), IFACE_ACCESSIBLE, "GetChildren", &()).await.unwrap_or_default();
            tops.into_iter().take(MAX_TOPS).filter_map(|t| self.node_of(&t)).collect::<Vec<_>>()
        }))
        .await;
        let scored = join_all(tops.into_iter().flatten().map(|top| async move {
            let (bus, path) = (&*top.app, &*top.path);
            let (name, states, on_screen) = tokio::join!(
                c.property(bus, path, IFACE_ACCESSIBLE, "Name"),
                c.call::<_, Vec<u32>>(bus, path, IFACE_ACCESSIBLE, "GetState", &()),
                self.extents(&top, COORD_SCREEN),
            );
            let name = name.ok().and_then(|v| String::try_from(v).ok()).unwrap_or_default();
            let states = StateSet::from_words(&states.unwrap_or_default());
            let points = score(window, &name, states, on_screen.ok(), by_title);
            (points, top)
        }))
        .await;
        let Some((_, top)) = scored.into_iter().filter(|(points, _)| *points > 0).max_by_key(|(points, _)| *points) else { return Ok(None) };
        // One toolkit has no places on the screen: its window is where the window system has it.
        let offset = if self.ensure_application(&top.app).await.toolkit == Toolkit::Gtk4 { None } else { self.screen_offset_of(&top).await? };
        Ok(Some((top, offset.unwrap_or((window.area.x, window.area.y)))))
    }

    pub(in crate::provider) async fn object_at_of(&self, root: &NodeId, x: i32, y: i32) -> AxResult<Option<NodeId>> {
        let mut at = root.clone();
        for _ in 0..MAX_DEPTH {
            let child: ObjRef = match self.caller.call(&at.app, &at.path, IFACE_COMPONENT, "GetAccessibleAtPoint", &(x, y, COORD_WINDOW)).await {
                Ok(child) => child,
                // An object that cannot say what is in it at a point is the deepest there is.
                Err(AxError::NotSupported | AxError::Application(_)) => break,
                Err(e) => return Err(e),
            };
            match self.node_of(&child) {
                Some(next) if next != at => at = next,
                _ => break,
            }
        }
        if self.is_stage(&root.app, &root.path) {
            at = self.shell_object_at(root, at, (x, y)).await;
        }
        Ok(Some(at).filter(|at| at != root))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(title: &str) -> ScreenWindow {
        ScreenWindow { id: 7, pid: Some(10), title: title.into(), area: Rect::new(100, 100, 400, 300), of: None }
    }

    #[test]
    fn the_top_level_object_is_told_by_title_then_place_then_being_active() {
        let showing = StateSet::of(&[State::Showing]);
        let active = StateSet::of(&[State::Showing, State::Active]);
        let w = window("Notes");
        assert_eq!(score(&w, "Notes", showing, None, false), 4);
        assert_eq!(score(&w, "Other", showing, Some(Rect::new(90, 80, 420, 330)), false), 2);
        assert_eq!(score(&w, "Other", active, Some(Rect::new(0, 0, 50, 50)), false), 1);
        assert!(score(&w, "Notes", showing, None, false) > score(&w, "Other", active, Some(Rect::new(90, 80, 420, 330)), false));
        assert_eq!(score(&w, "Notes", StateSet::default(), None, false), 0, "what is not shown is not the window");
        // A window no application's process is known for: its title alone.
        assert_eq!(score(&w, "Other", active, Some(Rect::new(90, 80, 420, 330)), true), 0);
        assert_eq!(score(&window(""), "", active, None, true), 0);
    }

    #[test]
    fn an_application_shows_the_windows_of_its_process() {
        assert!(of_process(Some(10), Some(10)));
        assert!(!of_process(Some(10), Some(11)));
        assert!(!of_process(None, Some(10)));
        assert!(of_process(Some(std::process::id()), Some(std::process::id())));
    }
}
