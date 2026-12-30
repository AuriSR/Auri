//! Where the objects of the mock are, and where their text is.
//!
//! An object has a rectangle when a test gives it one. Its text has places
//! of its own only when the test lays it out: lines of one height from the
//! top of the object, characters of one width from its left edge. Text that
//! was not laid out answers no question about where it is, as some toolkits
//! do not.

use super::*;
use auri_ax::{Outline, PointerAction, PointerButton, Rect};

/// How the text of a mock object is laid out.
#[derive(Clone, Copy)]
pub(crate) struct TextLayout {
    line_height: i32,
    character_width: i32,
    /// Lines scrolled out above the top of the object.
    scrolled: i32,
    /// Single characters have no size (one toolkit answers so).
    no_characters: bool,
}

#[derive(Default)]
pub(crate) struct Geometry {
    rects: HashMap<NodeId, Rect>,
    layouts: HashMap<NodeId, TextLayout>,
    clips: Vec<NodeId>,
    label_for: HashMap<NodeId, Vec<NodeId>>,
    /// Objects whose text is asked for line by line without ever getting past the first.
    stuck: Vec<NodeId>,
    pointer: Vec<(NodeId, i32, i32, PointerAction)>,
    /// The buttons pressed and let go, and the wheel turned, where the pointer was.
    buttons: Vec<PointerButton>,
    no_pointer: bool,
    /// The platform has no pointer to use at all.
    pub(crate) without_pointer: bool,
    /// How far windows lie from the corner of the screen, when a test says.
    screen_offset: Option<(i32, i32)>,
    /// The size of the desktop, where the platform is the one that tells it.
    pub(crate) desktop_size: Option<(i32, i32)>,
    /// Outlines list at most this many objects inside an object.
    outline_cap: Option<usize>,
    menus: Vec<NodeId>,
    offers_menu: Vec<NodeId>,
    outlines: u64,
    /// The top-level object of each window of the window system, by its identifier.
    windows: HashMap<u32, NodeId>,
    /// How often the top-level object of a window was asked for.
    windows_asked: u64,
    /// Where on the screen the corner of every window is that is told by itself (`pointed`).
    corner: Option<(i32, i32)>,
    /// Asked about their text, these say that they are not there.
    denied: Vec<NodeId>,
}

impl Geometry {
    /// Where the object was put, when it was.
    pub(crate) fn rect(&self, id: &NodeId) -> Option<Rect> {
        self.rects.get(id).copied()
    }
}

impl MockProvider {
    /// Put an object at a place in its window.
    pub fn set_rect(&self, id: &NodeId, x: i32, y: i32, width: i32, height: i32) {
        self.lock().geometry.rects.insert(id.clone(), Rect::new(x, y, width, height));
    }

    /// Lay out the text of an object: lines of this height from its top,
    /// characters of this width from its left edge.
    pub fn lay_out_text(&self, id: &NodeId, line_height: i32, character_width: i32) {
        self.lock().geometry.layouts.insert(id.clone(), TextLayout { line_height, character_width, scrolled: 0, no_characters: false });
    }

    /// Scroll the laid out text of an object: this many lines are above its top.
    pub fn scroll_text(&self, id: &NodeId, lines: i32) {
        if let Some(layout) = self.lock().geometry.layouts.get_mut(id) {
            layout.scrolled = lines;
        }
    }

    /// The object says where its lines are, but gives single characters no size.
    pub fn set_characters_without_size(&self, id: &NodeId) {
        if let Some(layout) = self.lock().geometry.layouts.get_mut(id) {
            layout.no_characters = true;
        }
    }

    /// The object has no text, and says as Qt that it is not there when it is asked about it.
    pub fn deny_text(&self, id: &NodeId) {
        self.lock().geometry.denied.push(id.clone());
    }

    /// What the object shows is cut at its own rectangle, as in a scroll pane.
    pub fn set_clips(&self, id: &NodeId) {
        self.lock().geometry.clips.push(id.clone());
    }

    /// Make `label` the label of `target`.
    pub fn set_label_for(&self, label: &NodeId, target: &NodeId) {
        self.lock().geometry.label_for.entry(label.clone()).or_default().push(target.clone());
    }

    /// Asked for its lines one after the other, the object never gets past the first.
    pub fn set_lines_stuck(&self, id: &NodeId) {
        self.lock().geometry.stuck.push(id.clone());
    }

    /// From now on the platform has no pointer (a Wayland session without the key helper's).
    pub fn without_pointer(&self) {
        self.lock().geometry.without_pointer = true;
    }

    /// From now on the pointer cannot be put anywhere.
    pub fn refuse_pointer(&self) {
        self.lock().geometry.no_pointer = true;
    }

    /// The platform tells the size of the desktop (a Wayland session).
    pub fn set_desktop_size(&self, width: i32, height: i32) {
        self.lock().geometry.desktop_size = Some((width, height));
    }

    /// Windows lie this far from the top left corner of the screen.
    pub fn set_screen_offset(&self, x: i32, y: i32) {
        self.lock().geometry.screen_offset = Some((x, y));
    }

    /// Nobody tells where windows are any more.
    pub fn forget_screen_offset(&self) {
        self.lock().geometry.screen_offset = None;
    }

    pub(crate) fn screen_offset_of(&self) -> Option<(i32, i32)> {
        self.lock().geometry.screen_offset
    }

    /// The object opens a context menu when asked to.
    pub fn set_offers_menu(&self, id: &NodeId) {
        self.lock().geometry.offers_menu.push(id.clone());
    }

    /// What was done with the pointer, in order: the object, the point in its window, and what.
    pub fn pointer_events(&self) -> Vec<(NodeId, i32, i32, PointerAction)> {
        self.lock().geometry.pointer.clone()
    }

    /// The objects whose context menu was opened, in order.
    pub fn context_menus(&self) -> Vec<NodeId> {
        self.lock().geometry.menus.clone()
    }

    /// How many outlines were read.
    pub fn outline_calls(&self) -> u64 {
        self.lock().geometry.outlines
    }

    /// Outlines list at most `cap` of the objects inside an object, as the platform's do.
    pub fn set_outline_cap(&self, cap: usize) {
        self.lock().geometry.outline_cap = Some(cap);
    }

    /// The window system's window `id` shows `top`, as the platform finds it.
    pub fn set_window(&self, id: u32, top: &NodeId) {
        self.lock().geometry.windows.insert(id, top.clone());
    }

    /// Where the corner of a window is on the screen of a desktop that tells
    /// only where in a window the pointer is; `None`: nobody knows.
    pub fn set_corner(&self, corner: Option<(i32, i32)>) {
        self.lock().geometry.corner = corner;
    }

    /// The window under a pointer told by the object the window is.
    pub(crate) fn pointed_of(&self, pointer: &auri_ax::PointerInWindow) -> Option<auri_ax::Pointed> {
        let auri_ax::PointedAt::Object { path, .. } = &pointer.window else { return None };
        let g = self.lock();
        let offset = g.geometry.corner?;
        let node = g.nodes.keys().find(|n| *n.path == **path).cloned()?;
        Some(auri_ax::Pointed { window: Some(auri_ax::PointedTop { node, offset }), at: (offset.0 + pointer.x, offset.1 + pointer.y) })
    }

    /// The buttons pressed and let go, and the wheel turned, where the pointer was, in order.
    pub fn pointer_buttons(&self) -> Vec<PointerButton> {
        self.lock().geometry.buttons.clone()
    }

    /// How often the top-level object of a window under the pointer was asked for.
    pub fn windows_asked(&self) -> u64 {
        self.lock().geometry.windows_asked
    }

    /// The top-level object of a window, and where it lies on the screen:
    /// as the test said it, else where the window system has the window.
    pub(crate) fn window_at_of(&self, window: &auri_ax::ScreenWindow) -> Option<(NodeId, (i32, i32))> {
        let mut g = self.lock();
        g.geometry.windows_asked += 1;
        let top = g.geometry.windows.get(&window.id).filter(|top| g.nodes.get(*top).is_some_and(|n| !n.gone)).cloned()?;
        Some((top, g.geometry.screen_offset.unwrap_or((window.area.x, window.area.y))))
    }

    /// The deepest object inside `root` whose rectangle holds the point, the
    /// first of those side by side.
    pub(crate) fn object_at_of(&self, root: &NodeId, x: i32, y: i32) -> AxResult<Option<NodeId>> {
        let mut at = root.clone();
        loop {
            let children = self.all_children(&at)?;
            let rects = &self.lock().geometry.rects;
            match children.into_iter().find(|c| rects.get(c).is_some_and(|r| r.contains(x, y))) {
                Some(child) => at = child,
                None => break,
            }
        }
        Ok(Some(at).filter(|at| at != root))
    }

    /// Every object inside `id`, in order.
    pub(crate) fn all_children(&self, id: &NodeId) -> AxResult<Vec<NodeId>> {
        let g = self.lock();
        if !g.nodes.get(id).is_some_and(|n| !n.gone) {
            return Err(AxError::Gone);
        }
        Ok(g.order.iter().filter(|c| g.nodes.get(*c).is_some_and(|n| !n.gone && n.parent.as_ref() == Some(id))).cloned().collect())
    }

    /// Every object inside the parent of `id`, and that parent.
    pub(crate) fn children_of_parent(&self, id: &NodeId) -> AxResult<(Vec<NodeId>, NodeId)> {
        let parent = self.lock().nodes.get(id).filter(|n| !n.gone).and_then(|n| n.parent.clone()).ok_or(AxError::Gone)?;
        Ok((self.all_children(&parent)?, parent))
    }

    pub(crate) fn outline_of(&self, id: &NodeId) -> (AxResult<Outline>, Duration) {
        let mut g = self.lock();
        g.geometry.outlines += 1;
        if g.unresponsive_apps.contains(&id.app) {
            return (Err(AxError::Unresponsive), Duration::from_millis(800));
        }
        let Some(n) = g.nodes.get(id) else { return (Err(AxError::Gone), Duration::ZERO) };
        if n.gone {
            return (Err(AxError::Gone), n.delay);
        }
        let mut children: Vec<NodeId> =
            g.order.iter().filter(|c| g.nodes.get(*c).is_some_and(|n| !n.gone && n.parent.as_ref() == Some(id))).cloned().collect();
        // As the platform's outlines, bounded in what they list.
        let more_children = g.geometry.outline_cap.is_some_and(|cap| children.len() > cap);
        if let Some(cap) = g.geometry.outline_cap {
            children.truncate(cap);
        }
        let outline = Outline {
            more_children,
            name: n.snapshot.name.clone(),
            states: n.snapshot.states,
            rect: g.geometry.rects.get(id).copied().filter(Rect::has_area),
            children,
            has_text: n.text.is_some(),
            clips: g.geometry.clips.contains(id),
            value: n.snapshot.value.clone(),
            label_for: g.geometry.label_for.get(id).cloned().unwrap_or_default(),
            ..Outline::new(id.clone(), n.snapshot.role())
        };
        (Ok(outline), n.delay)
    }

    /// The first line of the text, for an object that never gets past it.
    pub(crate) fn stuck_on_first_line(&self, id: &NodeId) -> bool {
        self.lock().geometry.stuck.contains(id)
    }

    /// The layout of an object's text with its rectangle and its characters.
    fn laid_out(&self, id: &NodeId) -> AxResult<(Rect, TextLayout, Vec<char>)> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&id.app) {
            return Err(AxError::Unresponsive);
        }
        let n = g.nodes.get(id).filter(|n| !n.gone && !g.geometry.denied.contains(id)).ok_or(AxError::Gone)?;
        let text = n.text.as_ref().ok_or(AxError::NotSupported)?;
        let layout = g.geometry.layouts.get(id).copied().ok_or(AxError::NotSupported)?;
        let rect = g.geometry.rects.get(id).copied().ok_or(AxError::NotSupported)?;
        Ok((rect, layout, text.content.chars().collect()))
    }

    pub(crate) fn range_rect(&self, id: &NodeId, start: i32, end: i32) -> AxResult<Rect> {
        let (rect, layout, chars) = self.laid_out(id)?;
        let start = (start.max(0) as usize).min(chars.len());
        let end = (end.max(0) as usize).clamp(start, chars.len());
        let line = chars[..start].iter().filter(|c| **c == '\n').count() as i32;
        let column = (start - chars[..start].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1)) as i32;
        // The line break at the end of a line takes no room; a line that is nothing else takes one character's.
        let shown = chars[start..end].iter().filter(|c| **c != '\n').count().max(1) as i32;
        Ok(Rect::new(
            rect.x + column * layout.character_width,
            rect.y + (line - layout.scrolled) * layout.line_height,
            shown * layout.character_width,
            layout.line_height,
        ))
    }

    pub(crate) fn character_rect(&self, id: &NodeId, offset: i32) -> AxResult<Rect> {
        let (_, layout, _) = self.laid_out(id)?;
        if layout.no_characters {
            return Ok(Rect::default());
        }
        self.range_rect(id, offset, offset + 1)
    }

    pub(crate) fn offset_at(&self, id: &NodeId, x: i32, y: i32) -> AxResult<i32> {
        let (rect, layout, chars) = self.laid_out(id)?;
        if !rect.contains(x, y) {
            return Ok(-1);
        }
        let line = ((y - rect.y) / layout.line_height + layout.scrolled).max(0) as usize;
        let column = ((x - rect.x) / layout.character_width).max(0) as usize;
        let mut start = 0;
        for _ in 0..line {
            match chars[start..].iter().position(|c| *c == '\n') {
                Some(i) => start += i + 1,
                None => return Ok(-1),
            }
        }
        let length = chars[start..].iter().position(|c| *c == '\n').unwrap_or(chars.len() - start);
        Ok((start + column.min(length)) as i32)
    }

    pub(crate) fn point(&self, id: &NodeId, x: i32, y: i32, action: PointerAction) -> AxResult<bool> {
        let mut g = self.lock();
        if g.unresponsive_apps.contains(&id.app) {
            return Err(AxError::Unresponsive);
        }
        if g.geometry.no_pointer {
            return Ok(false);
        }
        g.geometry.pointer.push((id.clone(), x, y, action));
        Ok(true)
    }

    pub(crate) fn press_pointer(&self, button: PointerButton) -> AxResult<bool> {
        let mut g = self.lock();
        if g.geometry.no_pointer {
            return Ok(false);
        }
        g.geometry.buttons.push(button);
        Ok(true)
    }

    pub(crate) fn open_menu(&self, id: &NodeId) -> AxResult<bool> {
        let mut g = self.lock();
        if !g.geometry.offers_menu.contains(id) {
            return Ok(false);
        }
        g.geometry.menus.push(id.clone());
        Ok(true)
    }
}
