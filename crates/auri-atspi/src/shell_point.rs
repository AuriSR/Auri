//! What is under the pointer in GNOME Shell.
//!
//! Asked what is at a point, the shell names the innermost picture of a
//! button, which has no name, and in its overview a panel that lies behind
//! the icons, or before the bar at the top. Where it names nothing but a
//! panel, its objects are therefore gone through by where they are.

use super::document::raw;
use super::geometry::COORD_WINDOW;
use super::wayland::WINDOWS;
use super::*;
use futures_util::future::BoxFuture;

/// Levels gone down, and objects of one parent looked at, at most: every program there is lies in one grid.
const MOST_DEEP: usize = 24;
const MOST_WIDE: usize = 256;

impl AtspiProvider {
    /// The object at a point of the shell's window `stage`, where the shell itself says `named`.
    pub(super) async fn shell_object_at(&self, stage: &NodeId, named: NodeId, at: (i32, i32)) -> NodeId {
        if named != *stage && self.raw_role(&named).await != Ok(raw::PANEL) {
            return named;
        }
        self.control_in(stage, at, 0).await.unwrap_or(named)
    }

    /// The innermost object inside `parent` at a point that is more than a panel, in what is drawn last there.
    fn control_in<'a>(&'a self, parent: &'a NodeId, at: (i32, i32), depth: usize) -> BoxFuture<'a, Option<NodeId>> {
        Box::pin(async move {
            if depth >= MOST_DEEP {
                return None;
            }
            let mut children = self.children(parent).await.ok()?;
            children.truncate(MOST_WIDE);
            let places = join_all(children.iter().map(|child| self.extents(child, COORD_WINDOW))).await;
            for (child, place) in children.iter().zip(places).rev() {
                let Ok(place) = place else { continue };
                // The menus that are open are in a panel without a size.
                if place.has_area() && !place.contains(at.0, at.1) {
                    continue;
                }
                let (states, role) = tokio::join!(self.live_states(child), self.raw_role(child));
                let (Ok(states), Ok(role)) = (states, role) else { continue };
                // The grid of programs is as empty between them as a panel is.
                let empty = matches!(role, raw::PANEL | raw::GROUPING);
                // The windows of the programs are not the shell's own.
                if !states.contains(State::Showing) || (empty && self.name(child).await.is_ok_and(|name| name == WINDOWS)) {
                    continue;
                }
                if let Some(inside) = self.control_in(child, at, depth + 1).await {
                    return Some(inside);
                }
                if !empty && place.has_area() {
                    return Some(child.clone());
                }
            }
            None
        })
    }
}
