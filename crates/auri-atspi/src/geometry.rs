//! Where objects and their text are, and the pointer: what flat review asks.
//!
//! Everything is asked in the coordinates of the window. Screen coordinates
//! are needed only to put the pointer somewhere, and are taken from the
//! object itself at that moment; an application of the toolkit that has
//! none is told from the others by what it is.

use super::*;
use auri_ax::{Outline, PointerAction, PointerButton, Rect};

pub(super) const IFACE_COMPONENT: &str = "org.a11y.atspi.Component";
const IFACE_ACTION: &str = "org.a11y.atspi.Action";
const IFACE_DEVICE_EVENTS: &str = "org.a11y.atspi.DeviceEventController";
const DEVICE_EVENTS_PATH: &str = "/org/a11y/atspi/registry/deviceeventcontroller";
/// Coordinates counted from the corner of the screen.
pub(super) const COORD_SCREEN: u32 = 0;
/// Coordinates counted from the corner of the object's window.
pub(super) const COORD_WINDOW: u32 = 1;
const RELATION_LABEL_FOR: u32 = 1;
/// Platform roles whose content is cut at their own rectangle: scroll pane,
/// viewport, and the kinds of document.
const CLIPPING_ROLES: [u32; 8] = [49, 68, 82, 92, 93, 94, 95, 96];
const ROLE_LABEL: u32 = 29;
/// Objects inside one object that an outline lists.
const MAX_OUTLINE_CHILDREN: usize = 300;
/// Children asked for at once when an object has more than are listed.
const CHILD_BATCH: usize = 50;
/// Objects climbed from the reading when looking for a long description.
const MAX_LONG_DESCRIPTION_CLIMB: usize = 16;
/// Objects climbed to the frame of a window of LibreOffice.
pub(super) const MAX_FRAME_CLIMB: usize = 64;
/// The roles of a document: a long description is not looked for above it.
const DOCUMENT_ROLE_FRAME: u32 = 82;
const DOCUMENT_ROLE_WEB: u32 = 95;
/// The names under which objects offer their context menu.
const MENU_ACTIONS: [&str; 6] = ["menu", "show-menu", "showmenu", "popup", "popup-menu", "context-menu"];

type RawRect = (i32, i32, i32, i32);

fn rect((x, y, width, height): RawRect) -> Rect {
    Rect::new(x, y, width, height)
}

impl AtspiProvider {
    pub(super) async fn extents(&self, n: &NodeId, coordinates: u32) -> AxResult<Rect> {
        self.caller.call::<_, RawRect>(&n.app, &n.path, IFACE_COMPONENT, "GetExtents", &(coordinates,)).await.map(rect)
    }

    /// The objects inside `n`, at most as many as an outline lists; and whether there are more.
    async fn bounded_children(&self, n: &NodeId, count: i32) -> (Vec<NodeId>, bool) {
        if count <= 0 {
            return (Vec::new(), false);
        }
        if count as usize <= MAX_OUTLINE_CHILDREN {
            return (self.children(n).await.unwrap_or_default(), false);
        }
        // Very many (the cells of a long table): the first of them, a few at a time.
        let mut out = Vec::new();
        for batch in (0..MAX_OUTLINE_CHILDREN as i32).collect::<Vec<_>>().chunks(CHILD_BATCH) {
            let child = |i: i32| async move { self.caller.call::<_, ObjRef>(&n.app, &n.path, IFACE_ACCESSIBLE, "GetChildAtIndex", &(i,)).await };
            let answers = join_all(batch.iter().map(|i| child(*i))).await;
            if answers.iter().any(|a| matches!(a, Err(AxError::Unresponsive | AxError::Gone))) {
                break;
            }
            out.extend(answers.into_iter().flatten().filter_map(|r| self.node_of(&r)));
        }
        (out, true)
    }

    pub(in crate::provider) async fn outline_of(&self, node: &NodeId) -> AxResult<Outline> {
        if !self.is_current(node) {
            return Err(AxError::Gone);
        }
        let c = &self.caller;
        let (bus, path) = (&*node.app, &*node.path);
        let (role, name, states, extents, child_count, interfaces) = tokio::join!(
            c.call::<_, u32>(bus, path, IFACE_ACCESSIBLE, "GetRole", &()),
            c.property(bus, path, IFACE_ACCESSIBLE, "Name"),
            c.call::<_, Vec<u32>>(bus, path, IFACE_ACCESSIBLE, "GetState", &()),
            self.extents(node, COORD_WINDOW),
            c.property(bus, path, IFACE_ACCESSIBLE, "ChildCount"),
            c.call::<_, Vec<String>>(bus, path, IFACE_ACCESSIBLE, "GetInterfaces", &()),
        );
        // Gone and unresponsive are properties of the object, not of one call.
        for e in [role.as_ref().err(), states.as_ref().err()].into_iter().flatten() {
            if matches!(e, AxError::Gone | AxError::Unresponsive) {
                return Err(e.clone());
            }
        }
        let raw_role = role?;
        let states = self.states_of(node, &states.unwrap_or_default());
        let role = Role::from_atspi(raw_role, states.contains(State::Editable)).with_states(states);
        let interfaces = interfaces.unwrap_or_default();
        let offers = |interface: &str| interfaces.iter().any(|i| i == interface);
        let count = child_count.ok().and_then(|v| i32::try_from(v).ok()).unwrap_or(0);
        let (children, more_children) = self.bounded_children(node, count).await;
        let value = if matches!(role, Role::Slider | Role::ProgressBar | Role::LevelBar | Role::ScrollBar) && offers(IFACE_VALUE) {
            self.value(node, &HashMap::new()).await
        } else {
            None
        };
        let label_for = if raw_role == ROLE_LABEL {
            let relations: Vec<(u32, Vec<ObjRef>)> = c.call(bus, path, IFACE_ACCESSIBLE, "GetRelationSet", &()).await.unwrap_or_default();
            relations
                .iter()
                .filter(|(kind, _)| *kind == RELATION_LABEL_FOR)
                .flat_map(|(_, to)| to.iter())
                .filter_map(|r| self.node_of(r))
                .take(4)
                .collect()
        } else {
            Vec::new()
        };
        Ok(Outline {
            name: name.ok().and_then(|v| String::try_from(v).ok()).unwrap_or_default(),
            states: states.normalized(role),
            rect: extents.ok().filter(Rect::has_area),
            children,
            more_children,
            has_text: offers(IFACE_TEXT),
            clips: CLIPPING_ROLES.contains(&raw_role),
            value,
            label_for,
            ..Outline::new(node.clone(), role)
        })
    }

    pub(in crate::provider) async fn range_rect(&self, n: &NodeId, start: i32, end: i32) -> AxResult<Rect> {
        self.caller.call::<_, RawRect>(&n.app, &n.path, IFACE_TEXT, "GetRangeExtents", &(start, end, COORD_WINDOW)).await.map(rect)
    }

    pub(in crate::provider) async fn character_rect(&self, n: &NodeId, offset: i32) -> AxResult<Rect> {
        self.caller.call::<_, RawRect>(&n.app, &n.path, IFACE_TEXT, "GetCharacterExtents", &(offset, COORD_WINDOW)).await.map(rect)
    }

    pub(in crate::provider) async fn offset_at(&self, n: &NodeId, x: i32, y: i32) -> AxResult<i32> {
        self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetOffsetAtPoint", &(x, y, COORD_WINDOW)).await
    }

    /// The pointer on a point of the window of `n`. The place of the point
    /// on the screen is worked out from where `n` says it is in its window
    /// and on the screen.
    pub(in crate::provider) async fn point(&self, n: &NodeId, x: i32, y: i32, action: PointerAction) -> AxResult<bool> {
        if self.wayland.get().is_some() {
            return match self.wayland_offset(n).await? {
                Some((dx, dy)) => self.pointer_on_screen(x.saturating_add(dx), y.saturating_add(dy), action).await,
                None => Ok(false),
            };
        }
        // One toolkit answers the question for the screen with the place in
        // the window: the pointer would go somewhere else.
        if self.ensure_application(&n.app).await.toolkit == Toolkit::Gtk4 {
            return Ok(false);
        }
        match self.offset_told(n).await? {
            Some((dx, dy)) => self.pointer_on_screen(x.saturating_add(dx), y.saturating_add(dy), action).await,
            None => Ok(false),
        }
    }

    /// The pointer put at `x`, `y` of the screen, and clicked there when asked to.
    pub async fn pointer_on_screen(&self, x: i32, y: i32, action: PointerAction) -> AxResult<bool> {
        if x < 0 || y < 0 {
            return Ok(false);
        }
        if let Some(desktop) = self.wayland.get() {
            return Ok(self.wayland_point(&**desktop, x, y, action).await);
        }
        let event = match action {
            PointerAction::Move => "abs",
            PointerAction::LeftClick => "b1c",
            PointerAction::RightClick => "b3c",
        };
        self.mouse_event(x, y, event).await
    }

    /// A button of the pointer pressed or let go, or its wheel turned, where
    /// the pointer is: the registry leaves the pointer where it is for a
    /// button when it is given no place (-1, -1).
    pub(in crate::provider) async fn press_pointer(&self, button: PointerButton) -> AxResult<bool> {
        if let Some(desktop) = self.wayland.get() {
            return Ok(desktop.press(button).await);
        }
        let event = match button {
            PointerButton::LeftDown => "b1p",
            PointerButton::LeftUp => "b1r",
            PointerButton::RightDown => "b3p",
            PointerButton::RightUp => "b3r",
            PointerButton::WheelUp => "b4c",
            PointerButton::WheelDown => "b5c",
            PointerButton::WheelLeft => "b6c",
            PointerButton::WheelRight => "b7c",
        };
        self.mouse_event(-1, -1, event).await
    }

    /// The registry's pointer event `event` at `x`, `y` of the screen.
    async fn mouse_event(&self, x: i32, y: i32, event: &str) -> AxResult<bool> {
        match self.caller.call::<_, ()>(REGISTRY_BUS, DEVICE_EVENTS_PATH, IFACE_DEVICE_EVENTS, "GenerateMouseEvent", &(x, y, event)).await {
            Ok(()) => Ok(true),
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(e) => {
                tracing::debug!(error = %e, event, "the pointer could not be moved");
                Ok(false)
            }
        }
    }

    /// How far the window of `n` lies from the corner of the screen, from
    /// where `n` says it is in both; `None` where the two cannot be told
    /// apart (one toolkit gives the place in the window for both).
    pub(in crate::provider) async fn screen_offset_of(&self, n: &NodeId) -> AxResult<Option<(i32, i32)>> {
        if self.wayland.get().is_some() {
            return match self.wayland_offset(n).await {
                Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
                told => Ok(told.unwrap_or(None)),
            };
        }
        if self.ensure_application(&n.app).await.toolkit == Toolkit::Gtk4 {
            return Ok(None);
        }
        match self.offset_told(n).await {
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            told => Ok(told.unwrap_or(None)),
        }
    }

    /// The same, for an application whose toolkit is known to tell both.
    pub(in crate::provider) async fn offset_told(&self, n: &NodeId) -> AxResult<Option<(i32, i32)>> {
        let own = self.offset_between(n).await?;
        if own.is_none() || !self.known_libreoffice(&n.app) {
            return Ok(own);
        }
        let Some((frame, on_screen)) = self.frame_of(n).await? else { return Ok(own) };
        Ok(if own == Some(frame) { own } else { Some(on_screen) })
    }

    async fn offset_between(&self, n: &NodeId) -> AxResult<Option<(i32, i32)>> {
        let (window, screen) = tokio::join!(self.extents(n, COORD_WINDOW), self.extents(n, COORD_SCREEN));
        match (window, screen) {
            (Ok(w), Ok(s)) if w.has_area() && s.has_area() && (w.width, w.height) == (s.width, s.height) => {
                Ok(s.x.checked_sub(w.x).zip(s.y.checked_sub(w.y)))
            }
            (Err(e @ (AxError::Gone | AxError::Unresponsive)), _) | (_, Err(e @ (AxError::Gone | AxError::Unresponsive))) => Err(e),
            _ => Ok(None),
        }
    }

    /// For the window of LibreOffice that holds `n`: how far it is from the
    /// corner of the screen as its toolkit tells it, and where its frame
    /// starts on the screen. What LibreOffice draws itself (its documents,
    /// not its toolbars and dialogs) is told too high on the screen, by its
    /// menu bar, and in its window from where the frame starts.
    async fn frame_of(&self, n: &NodeId) -> AxResult<Option<((i32, i32), (i32, i32))>> {
        let mut top = n.clone();
        for _ in 0..MAX_FRAME_CLIMB {
            match self.parent_of(&top).await? {
                Some(parent) if &*parent.path != ROOT_PATH => top = parent,
                Some(_) => {
                    let (told, screen) = tokio::join!(self.offset_between(&top), self.extents(&top, COORD_SCREEN));
                    return Ok(told?.zip(screen.ok().map(|s| (s.x, s.y))));
                }
                None => break,
            }
        }
        Ok(None)
    }

    /// Where `n` is in its window; `None` when it has no size there.
    pub(in crate::provider) async fn location_of(&self, n: &NodeId) -> AxResult<Option<Rect>> {
        self.extents(n, COORD_WINDOW).await.map(|r| Some(r).filter(Rect::has_area))
    }

    /// The action of `n`, or of the nearest object of its document that `n`
    /// is inside, that shows a long description, done. The action is told by
    /// its name, which Firefox gives an image with a long description. The
    /// whole climb is bounded in time; an application that does not answer
    /// on the way is not answering, and not "no long description".
    pub(in crate::provider) async fn show_long_description(&self, n: &NodeId) -> AxResult<bool> {
        let climb = async {
            let mut cur = n.clone();
            for _ in 0..MAX_LONG_DESCRIPTION_CLIMB {
                // What the object offers, what it is and what it is in, in one round trip.
                let (count, role, parent) =
                    tokio::join!(self.caller.property(&cur.app, &cur.path, IFACE_ACTION, "NActions"), self.raw_role(&cur), self.parent_of(&cur),);
                let count: i32 = match count.map(i32::try_from) {
                    Ok(Ok(count)) => count,
                    Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                    _ => 0,
                };
                let indexes: Vec<(i32,)> = (0..count.min(16)).map(|i| (i,)).collect();
                let names = join_all(indexes.iter().map(|i| self.caller.call::<_, String>(&cur.app, &cur.path, IFACE_ACTION, "GetName", i))).await;
                if names.iter().any(|name| matches!(name, Err(AxError::Unresponsive))) {
                    return Err(AxError::Unresponsive);
                }
                if let Some(index) = names.iter().position(|name| name.as_ref().is_ok_and(|name| name == "showlongdesc")) {
                    return match self.caller.call::<_, bool>(&cur.app, &cur.path, IFACE_ACTION, "DoAction", &(index as i32,)).await {
                        Ok(done) => Ok(done),
                        Err(AxError::NotSupported) => Ok(false),
                        Err(e) => Err(e),
                    };
                }
                // Not past the document: what is around it is not in it.
                match role {
                    Ok(DOCUMENT_ROLE_FRAME | DOCUMENT_ROLE_WEB) => return Ok(false),
                    Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                    Err(_) => return Ok(false),
                    Ok(_) => {}
                }
                match parent? {
                    Some(parent) => cur = parent,
                    None => return Ok(false),
                }
            }
            Ok(false)
        };
        tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, climb).await.map_err(|_| AxError::Unresponsive)?
    }

    /// The action of `n` that opens its context menu, done; false when it has none.
    pub(in crate::provider) async fn open_menu(&self, n: &NodeId) -> AxResult<bool> {
        let actions: Vec<(String, String, String)> = match self.caller.call(&n.app, &n.path, IFACE_ACTION, "GetActions", &()).await {
            Ok(actions) => actions,
            Err(e @ (AxError::Gone | AxError::Unresponsive)) => return Err(e),
            Err(_) => return Ok(false),
        };
        let Some(index) = actions.iter().position(|(name, _, _)| MENU_ACTIONS.contains(&name.to_ascii_lowercase().as_str())) else {
            return Ok(false);
        };
        match self.caller.call::<_, bool>(&n.app, &n.path, IFACE_ACTION, "DoAction", &(index as i32,)).await {
            Ok(done) => Ok(done),
            Err(AxError::NotSupported) => Ok(false),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_viewport_scroll_pane_or_document_shows_is_cut_at_it_and_nothing_else_cuts() {
        // Each is one of those as the platform's roles are read; an object of unknown kind is not.
        for raw in CLIPPING_ROLES {
            assert!(matches!(Role::from_atspi(raw, false), Role::Panel | Role::Filler | Role::Document), "role {raw}");
        }
        const VIEWPORT: u32 = 68;
        const UNKNOWN: u32 = 67;
        assert!(CLIPPING_ROLES.contains(&VIEWPORT) && !CLIPPING_ROLES.contains(&UNKNOWN));
    }
}
