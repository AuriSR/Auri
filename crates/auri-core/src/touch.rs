//! The Touch Cursor: the objects of the window that has focus, one after
//! the other, as DSR's Touch Cursor goes through them (JAWS's Touch Cursor,
//! its object navigation).
//!
//! It starts on the focused object, in the window that holds it, and never
//! leaves that window. Left and Right go through the objects in the order
//! of the tree, depth first, passing over those that are not on the screen
//! and the containers that are called nothing; Up and Down go to the
//! previous and next object of a kind, chosen with Page Up and Page Down.
//! Advanced navigation goes through every object: siblings, the first
//! object inside, the object around. Nothing that is said moves the focus;
//! Enter does what the object does when pressed. When the focus moves, the
//! next key goes on from the focus.

use super::*;
use auri_ax::{AxResult, Outline, PointerAction, Role, State};
use auri_rules::Fragment;
use std::collections::HashMap;

/// Objects looked at, at most, for one key: DSR's bound.
const MAX_STEPS: usize = 5000;
/// How long one key may look, at most, as long as flat review builds its
/// picture: past it, the key ends as at the end of the window.
const WALK_BUDGET: std::time::Duration = std::time::Duration::from_millis(1500);

/// The kinds the Touch Cursor goes to with Up and Down, in DSR's order.
pub(super) const KINDS: [&str; 8] = ["region", "heading", "list-item", "button", "link", "group", "landmark", "form-field"];
/// The kind chosen when the Touch Cursor is first turned on: headings.
const FIRST_KIND: usize = 1;

/// Where the Touch Cursor is.
pub(in crate::core) struct Touch {
    /// From the window down to the object it is on.
    path: Vec<NodeId>,
    /// The focus the place was taken with: once the focus is elsewhere, the
    /// next key goes on from the focus.
    focus: Option<NodeId>,
    /// The kind Up and Down go to, in `KINDS`.
    kind: usize,
    /// Advanced navigation: every object, by siblings, children and parents.
    advanced: bool,
}

/// What was asked of objects for one key, by object, and when the key began.
struct Seen {
    outlines: HashMap<NodeId, Outline>,
    began: Instant,
}

impl Seen {
    fn new() -> Seen {
        Seen { outlines: HashMap::new(), began: Instant::now() }
    }

    /// The key has looked for as long as it may.
    fn spent(&self) -> bool {
        self.began.elapsed() > WALK_BUDGET
    }
}

/// Whether the Touch Cursor stops at an object outside advanced
/// navigation: one on the screen, and of a role that says something, or
/// called or valued something (DSR's `is_touch_stop`).
fn stops_at(o: &Outline) -> bool {
    use Role::*;
    if !o.states.contains(State::Visible) || !o.states.contains(State::Showing) {
        return false;
    }
    let says_something = !o.name.trim().is_empty() || o.value.as_ref().is_some_and(|v| v.text.as_deref().is_some_and(|t| !t.trim().is_empty()));
    let only_holds = matches!(o.role, Window | Panel | Filler | Unknown(_) | Grouping | Application | Section | Form | Paragraph);
    says_something || !only_holds
}

/// Whether an object is of the kind `kind` (one of `KINDS`).
fn of_kind(o: &Outline, kind: &str) -> bool {
    use Role::*;
    if !o.states.contains(State::Showing) {
        return false;
    }
    match kind {
        "region" => o.role == Landmark && !o.name.trim().is_empty(),
        "heading" => o.role == Heading,
        "list-item" => o.role == ListItem,
        "button" => matches!(o.role, Button | ToggleButton),
        "link" => o.role == Link,
        "group" => o.role == Grouping,
        "landmark" => o.role == Landmark,
        _ => matches!(o.role, Entry | PasswordEntry | ComboBox | CheckBox | RadioButton | Slider | SpinButton | Switch | Button | ToggleButton),
    }
}

impl<P: Provider> Core<P> {
    /// A command of the Touch Cursor.
    pub(super) async fn touch_command(&mut self, id: &str, at: Instant) {
        if id == "touch.start" {
            return self.start_touch(at).await;
        }
        if self.touch.is_none() {
            return self.say_result(&self.msg(Message::CommandNotAvailable), Some(at));
        }
        // The focus moved since the place was taken: the key goes on from the focus.
        if self.touch.as_ref().is_some_and(|t| t.focus != self.tracker.focus) {
            match self.touch_path_to_focus().await {
                Some(path) => {
                    let focus = self.tracker.focus.clone();
                    if let Some(t) = self.touch.as_mut() {
                        (t.path, t.focus) = (path, focus);
                    }
                }
                // The focus cannot be read: the Touch Cursor goes off, saying nothing.
                None => {
                    self.touch = None;
                    self.apply_layers();
                    return self.unread(None);
                }
            }
        }
        let advanced = self.touch.as_ref().is_some_and(|t| t.advanced);
        match id {
            "touch.current" => self.say_touch_object(at).await,
            "touch.advanced" => {
                let on = !advanced;
                if let Some(t) = self.touch.as_mut() {
                    t.advanced = on;
                }
                self.say_result(&self.msg(Message::AdvancedNavigation { on }), Some(at));
            }
            "touch.next-kind" | "touch.previous-kind" if !advanced => {
                let Some(t) = self.touch.as_mut() else { return };
                let n = KINDS.len();
                t.kind = if id == "touch.next-kind" { (t.kind + 1) % n } else { (t.kind + n - 1) % n };
                let kind = KINDS[t.kind];
                self.say_result(&self.msg(Message::TouchKind { kind }), Some(at));
            }
            "touch.activate" => self.touch_activate(at).await,
            "touch.context-menu" => self.touch_context_menu(at).await,
            "touch.left-click" => self.touch_click(PointerAction::LeftClick, at).await,
            "touch.right-click" => self.touch_click(PointerAction::RightClick, at).await,
            "touch.to-focus" => {
                if let Some(path) = self.touch_path_to_focus().await {
                    let focus = self.tracker.focus.clone();
                    if let Some(t) = self.touch.as_mut() {
                        (t.path, t.focus) = (path, focus);
                    }
                    self.say_touch_object(at).await;
                }
            }
            _ => self.touch_move(id, advanced, at).await,
        }
    }

    /// Turn the Touch Cursor on, on the focused object; on again, start
    /// there anew.
    async fn start_touch(&mut self, at: Instant) {
        let Some(path) = self.touch_path_to_focus().await else {
            self.touch = None;
            self.apply_layers();
            return self.say_result(&self.msg(Message::TouchCursorUnavailable), Some(at));
        };
        let kind = self.touch.as_ref().map_or(FIRST_KIND, |t| t.kind);
        self.touch = Some(Touch { path, focus: self.tracker.focus.clone(), kind, advanced: false });
        self.apply_layers();
        let said = self.touch_presentation().await;
        let mut fragments = vec![Fragment::Message(self.msg(Message::TouchCursor))];
        fragments.extend(said.fragments);
        self.say(Presentation { fragments }, self.touch_object(), Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
    }

    /// From the window that holds the focus down to the focus. `None`
    /// without a focus, or when its application does not answer.
    async fn touch_path_to_focus(&self) -> Option<Vec<NodeId>> {
        let focus = self.tracker.focus.clone()?;
        let subject = self.provider.snapshot(&focus).await.ok()?;
        if subject.top_level {
            return Some(vec![focus]);
        }
        let above = self.provider.ancestors(&focus).await.ok()?;
        let mut path: Vec<NodeId> = Vec::new();
        for a in &above {
            if a.role() == Role::Application {
                break;
            }
            path.push(a.node.clone()?);
            if a.top_level {
                break;
            }
        }
        path.reverse();
        path.push(focus);
        Some(path)
    }

    /// The object the Touch Cursor is on.
    pub(super) fn touch_object(&self) -> Option<NodeId> {
        self.touch.as_ref().and_then(|t| t.path.last().cloned())
    }

    /// What is said of the object the Touch Cursor is on: as the focus is
    /// said, without what it is in.
    async fn touch_presentation(&mut self) -> Presentation {
        let Some(node) = self.touch_object() else { return Presentation::default() };
        self.review_reads(review::Contents::Object(node.clone()));
        let Ok(subject) = self.provider.snapshot(&node).await else { return Presentation::default() };
        let subject = self.provider.details(subject).await;
        let p = present(&subject, Reason::Query, &Context::default(), &self.cfg.settings);
        if render_speech(&p, &self.lexicon).trim().is_empty() {
            return Presentation::message(self.msg(Message::UnnamedElement));
        }
        p
    }

    async fn say_touch_object(&mut self, at: Instant) {
        let p = self.touch_presentation().await;
        self.say(p, self.touch_object(), Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
    }

    /// The outline of `node`, asked once for one key.
    async fn touch_outline(&self, seen: &mut Seen, node: &NodeId) -> AxResult<Outline> {
        if let Some(o) = seen.outlines.get(node) {
            return Ok(o.clone());
        }
        let o = self.provider.outline(node).await?;
        seen.outlines.insert(node.clone(), o.clone());
        Ok(o)
    }

    /// One step through the window in the order of the tree: into the last
    /// object of `path` when `into`, else past it. False at the end.
    async fn touch_forward(&self, seen: &mut Seen, path: &mut Vec<NodeId>, into: bool) -> AxResult<bool> {
        if into {
            let last = path.last().cloned().ok_or(AxError::Gone)?;
            if let Some(first) = self.touch_outline(seen, &last).await?.children.first() {
                path.push(first.clone());
                return Ok(true);
            }
        }
        while path.len() > 1 {
            let current = path.pop().ok_or(AxError::Gone)?;
            let parent = path.last().cloned().ok_or(AxError::Gone)?;
            let siblings = self.touch_outline(seen, &parent).await?.children;
            if let Some(next) = siblings.iter().position(|s| *s == current).and_then(|i| siblings.get(i + 1)) {
                path.push(next.clone());
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// One step back in the order of the tree: the deepest last object of
    /// the sibling before, or the parent. False at the window.
    async fn touch_backward(&self, seen: &mut Seen, path: &mut Vec<NodeId>) -> AxResult<bool> {
        if path.len() <= 1 {
            return Ok(false);
        }
        let current = path.pop().ok_or(AxError::Gone)?;
        let parent = path.last().cloned().ok_or(AxError::Gone)?;
        let siblings = self.touch_outline(seen, &parent).await?.children;
        if let Some(before) = siblings.iter().position(|s| *s == current).filter(|i| *i > 0).map(|i| siblings[i - 1].clone()) {
            path.push(before);
            self.touch_deepest_last(seen, path).await?;
        }
        Ok(true)
    }

    /// Down to the deepest last object inside the last of `path`.
    async fn touch_deepest_last(&self, seen: &mut Seen, path: &mut Vec<NodeId>) -> AxResult<()> {
        for _ in 0..MAX_STEPS {
            if seen.spent() {
                break;
            }
            let last = path.last().cloned().ok_or(AxError::Gone)?;
            match self.touch_outline(seen, &last).await?.children.last() {
                Some(child) => path.push(child.clone()),
                None => break,
            }
        }
        Ok(())
    }

    /// A key that moves the Touch Cursor.
    async fn touch_move(&mut self, id: &str, advanced: bool, at: Instant) {
        let Some(mut path) = self.touch.as_ref().map(|t| t.path.clone()) else { return };
        let kind = self.touch.as_ref().map_or(FIRST_KIND, |t| t.kind);
        let mut seen = Seen::new();
        let moved = if advanced { self.touch_tree_move(id, &mut seen, &mut path).await } else { self.touch_linear_move(id, kind, &mut seen, &mut path).await };
        match moved {
            Ok(true) => {
                if let Some(t) = self.touch.as_mut() {
                    t.path = path;
                }
                self.say_touch_object(at).await;
            }
            Ok(false) => {
                let message = match id {
                    _ if advanced && id == "touch.previous-of-kind" => Message::NoParentElement,
                    _ if advanced && id == "touch.next-of-kind" => Message::NoChildElement,
                    "touch.previous" | "touch.previous-of-kind" | "touch.previous-kind" | "touch.first" => Message::NoPreviousElement,
                    _ => Message::NoNextElement,
                };
                self.say_result(&self.msg(message), Some(at));
            }
            Err(AxError::Unresponsive) => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            // What the cursor was in went away: it goes to the focus, and says
            // where it is now; nothing if the focus cannot be read either.
            Err(_) => match self.touch_path_to_focus().await {
                Some(path) => {
                    let focus = self.tracker.focus.clone();
                    if let Some(t) = self.touch.as_mut() {
                        (t.path, t.focus) = (path, focus);
                    }
                    self.say_touch_object(at).await;
                }
                None => self.unread(None),
            },
        }
    }

    /// The moves outside advanced navigation: to the next or previous object
    /// that says something, of the kind chosen, the first, the last.
    async fn touch_linear_move(&self, id: &str, kind: usize, seen: &mut Seen, path: &mut Vec<NodeId>) -> AxResult<bool> {
        let wanted = |o: &Outline| match id {
            "touch.next-of-kind" | "touch.previous-of-kind" => of_kind(o, KINDS[kind]),
            _ => stops_at(o),
        };
        let mut candidate = path.clone();
        match id {
            // From the window: the first that says something after it.
            "touch.first" => candidate.truncate(1),
            // From the deepest last object of the window, which may say something itself.
            "touch.last" => {
                candidate.truncate(1);
                self.touch_deepest_last(seen, &mut candidate).await?;
                let last = candidate.last().cloned().ok_or(AxError::Gone)?;
                if candidate.len() > 1 && wanted(&self.touch_outline(seen, &last).await?) {
                    *path = candidate;
                    return Ok(true);
                }
            }
            _ => {}
        }
        let backward = matches!(id, "touch.previous" | "touch.previous-of-kind" | "touch.last");
        for _ in 0..MAX_STEPS {
            if seen.spent() {
                return Ok(false);
            }
            let stepped = if backward { self.touch_backward(seen, &mut candidate).await? } else { self.touch_forward(seen, &mut candidate, true).await? };
            // The window itself is never a stop.
            if !stepped || candidate.len() <= 1 {
                return Ok(false);
            }
            let here = candidate.last().cloned().ok_or(AxError::Gone)?;
            if wanted(&self.touch_outline(seen, &here).await?) {
                *path = candidate;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The moves of advanced navigation: Right and Left to the siblings,
    /// Down into the first object inside, Up to the object around (never
    /// past the window), Page Up to the window, Page Down to its last object.
    async fn touch_tree_move(&self, id: &str, seen: &mut Seen, path: &mut Vec<NodeId>) -> AxResult<bool> {
        let last = path.last().cloned().ok_or(AxError::Gone)?;
        match id {
            "touch.next" | "touch.previous" => {
                let Some(parent) = path.len().checked_sub(2).map(|i| path[i].clone()) else { return Ok(false) };
                let siblings = self.touch_outline(seen, &parent).await?.children;
                let Some(i) = siblings.iter().position(|s| *s == last) else { return Ok(false) };
                let to = if id == "touch.next" { siblings.get(i + 1) } else { i.checked_sub(1).and_then(|j| siblings.get(j)) };
                match to {
                    Some(to) => {
                        *path.last_mut().ok_or(AxError::Gone)? = to.clone();
                        Ok(true)
                    }
                    None => Ok(false),
                }
            }
            "touch.next-of-kind" => match self.touch_outline(seen, &last).await?.children.first() {
                Some(first) => {
                    path.push(first.clone());
                    Ok(true)
                }
                None => Ok(false),
            },
            "touch.previous-of-kind" if path.len() > 1 => {
                path.pop();
                Ok(true)
            }
            "touch.previous-kind" if path.len() > 1 => {
                path.truncate(1);
                Ok(true)
            }
            "touch.next-kind" => {
                path.truncate(1);
                self.touch_deepest_last(seen, path).await?;
                Ok(path.len() > 1)
            }
            "touch.first" | "touch.last" => self.touch_linear_move(id, FIRST_KIND, seen, path).await,
            _ => Ok(false),
        }
    }

    /// Enter: what the object does when it is pressed, or the focus put on
    /// it, as DSR activates (it does not click); "cannot activate" otherwise.
    async fn touch_activate(&mut self, at: Instant) {
        let Some(node) = self.touch_object() else { return };
        match self.provider.activate(&node).await {
            Ok(true) => return,
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            _ => {}
        }
        if self.provider.grab_focus(&node).await.unwrap_or(false) {
            return;
        }
        self.say_result(&self.msg(Message::CannotActivate), Some(at));
    }

    /// The context menu of the object: by what it offers for it, or with the
    /// key itself once the object has the focus, as DSR opens it.
    async fn touch_context_menu(&mut self, at: Instant) {
        let Some(node) = self.touch_object() else { return };
        if self.provider.context_menu(&node).await.unwrap_or(false) {
            return;
        }
        if self.provider.grab_focus(&node).await.unwrap_or(false) {
            return self.pass_key(at);
        }
        self.say_result(&self.msg(Message::CannotActivate), Some(at));
    }

    /// Keypad Slash and Star: a click at the middle of the object. Where
    /// the pointer cannot be used, a left click presses the object, as
    /// flat review's click does.
    async fn touch_click(&mut self, action: PointerAction, at: Instant) {
        let Some(node) = self.touch_object() else { return };
        let place = self.provider.location(&node).await.ok().flatten();
        let mut clicked = match place.filter(|_| self.cfg.pointer) {
            Some(r) => self.point(&node, r.x + r.width / 2, r.y + r.height / 2, action).await.unwrap_or(false),
            None => false,
        };
        if !clicked && action == PointerAction::LeftClick {
            clicked = self.provider.activate(&node).await.unwrap_or(false);
        }
        let message = match (clicked, action) {
            (true, PointerAction::RightClick) => Message::RightClick,
            (true, _) => Message::LeftClick,
            (false, _) if self.cfg.pointer => Message::PointerUnavailable,
            (false, _) => Message::NotInWayland,
        };
        self.say_result(&self.msg(message), Some(at));
    }
}

impl<P: Provider> Core<P> {
    /// The commands of all cursors: back to the PC cursor, the Touch
    /// Cursor brought in, which cursor is on.
    pub(super) async fn cursor_command(&mut self, id: &str, at: Instant) {
        match id {
            // DSR's Keypad Plus: the Touch Cursor is left.
            "cursor.pc" => {
                self.touch = None;
                self.apply_layers();
                self.say_result(&self.msg(Message::PcCursor), Some(at));
            }
            // DSR's Insert+Keypad Plus: the Touch Cursor to the focus; without it, the focus to the Auri Cursor.
            "cursor.route-in" if self.touch.is_some() => self.touch_command("touch.to-focus", at).await,
            "cursor.route-in" => self.review_command("review.focus-here", 1, at).await,
            "cursor.report" => {
                let cursor = match &self.touch {
                    Some(t) if t.advanced => "touch-advanced",
                    Some(_) => "touch",
                    _ if self.in_browse_mode() => "browse",
                    _ if self.browse.document.is_some() => "forms",
                    _ => "pc",
                };
                self.say_result(&self.msg(Message::ActiveCursor { cursor }), Some(at));
            }
            _ => self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)),
        }
    }
}

#[cfg(test)]
#[path = "touch_tests.rs"]
mod tests;
