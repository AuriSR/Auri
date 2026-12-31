//! Test doubles for Auri.
//!
//! [`MockProvider`] implements the provider trait over a tree held in memory,
//! with the faults a real desktop produces: slow objects, objects that
//! disappear, objects that cannot be read yet, and applications that stop
//! answering. Tests drive it together with paused tokio time.

use auri_ax::{AxError, AxResult, NodeId, Provider, Role, Snapshot, State, StateSet, Target, TextSpan, TextState, TextUnit, Toolkit};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The application bus name used by [`node`].
pub const APP: &str = ":1.7";

/// A node identifier in the default mock application.
pub fn node(n: u32) -> NodeId {
    NodeId::new(APP, format!("/mock/{n}"), 0)
}

#[derive(Clone)]
struct MockNode {
    snapshot: Snapshot,
    parent: Option<NodeId>,
    delay: Duration,
    gone: bool,
    /// Number of reads that return an unreadable snapshot before the real one.
    unreadable: u32,
    text: Option<MockText>,
}

/// Text of a mock object. `content` is what the text interface returns:
/// for a password field, put the mask characters here, as toolkits do.
#[derive(Clone, Default)]
struct MockText {
    content: String,
    caret: i32,
    selection: Option<(i32, i32)>,
}

#[derive(Default)]
struct Inner {
    nodes: HashMap<NodeId, MockNode>,
    order: Vec<NodeId>,
    unresponsive_apps: Vec<Arc<str>>,
    /// Applications below a lock screen: their objects read as gone.
    withheld_apps: Vec<Arc<str>>,
    active_window: Option<NodeId>,
    /// What the window system says of each application and the keyboard.
    keyboard: HashMap<Arc<str>, bool>,
    snapshot_calls: u64,
    text_watch: Option<NodeId>,
    text_expected: Option<NodeId>,
    change_watch: Option<NodeId>,
    selected: HashMap<NodeId, NodeId>,
    content: HashMap<NodeId, String>,
    focus_grabs: Vec<NodeId>,
    items: items::Items,
    /// The application does not give focus when it is asked to.
    refuses_focus: bool,
    scrolled: Vec<NodeId>,
    activated: Vec<NodeId>,
    cells: Vec<auri_ax::Cell>,
    /// The sizes the page says its tables have.
    shown_sizes: HashMap<NodeId, (Option<i32>, Option<i32>)>,
    text_reads: u64,
    lines_without_break: bool,
    line_delay: Duration,
    /// The empty line at the end is answered with an error.
    no_line_past_end: bool,
    /// The objects that lie inside the text of a piece: (start, end, object).
    inline: HashMap<NodeId, Vec<(usize, usize, NodeId)>>,
    math: HashMap<NodeId, Arc<str>>,
    /// Where the objects and their text are.
    geometry: geometry::Geometry,
    /// Objects that do not do what a click does when asked to.
    inert: Vec<NodeId>,
    /// Objects that are gone, and that a search of their document still finds.
    found_though_gone: Vec<NodeId>,
    /// Objects with the role of a link that are none to follow.
    not_followed: Vec<NodeId>,
    /// The objects whose place in their document was asked for, in order.
    positions: Vec<NodeId>,
    /// How often a document was searched for its elements of a kind.
    searches: usize,
    /// Actions, layout tables and styles of web content.
    web: web::Web,
    /// The address of each document, and where each link leads.
    addresses: HashMap<NodeId, String>,
    /// The documents the user asked to have anew, in order.
    refreshed: Vec<NodeId>,
    /// What office documents say beyond their tree.
    office: office::Office,
}

impl Inner {
    /// True when `id` is `root` or inside it.
    fn inside(&self, id: &NodeId, root: &NodeId) -> bool {
        let mut cur = Some(id.clone());
        for _ in 0..64 {
            match cur {
                Some(c) if &c == root => return true,
                Some(c) => cur = self.nodes.get(&c).and_then(|n| n.parent.clone()),
                None => return false,
            }
        }
        false
    }

    /// The text of an object, with the objects inside it where they are: of
    /// one that holds pieces, their texts one after the other.
    fn flat(&self, id: &NodeId) -> (String, Vec<(usize, usize, NodeId)>) {
        let own = |id: &NodeId| self.content.get(id).cloned().or_else(|| Some(self.nodes.get(id)?.snapshot.name.clone())).unwrap_or_default();
        let inside: Vec<&NodeId> = self.order.iter().filter(|i| self.nodes.get(*i).is_some_and(|n| n.parent.as_ref() == Some(id) && !n.gone)).collect();
        if inside.is_empty() || self.inline.contains_key(id) || self.content.contains_key(id) {
            return (own(id), self.inline.get(id).cloned().unwrap_or_default());
        }
        let (mut text, mut objects) = (String::new(), Vec::new());
        for object in inside {
            if !text.is_empty() {
                text.push(' ');
            }
            let start = text.chars().count();
            let (words, more) = self.flat(object);
            text.push_str(&words);
            objects.push((start, text.chars().count(), object.clone()));
            objects.extend(more.into_iter().map(|(a, b, o)| (a + start, b + start, o)));
        }
        (text, objects)
    }

    /// The piece whose text `id` lies inside, when it does.
    fn inline_in(&self, id: &NodeId) -> Option<NodeId> {
        self.inline.iter().find(|(_, spans)| spans.iter().any(|(_, _, n)| n == id)).map(|(piece, _)| piece.clone())
    }
}

/// An in-memory accessibility tree with injectable faults.
#[derive(Clone, Default)]
pub struct MockProvider {
    inner: Arc<Mutex<Inner>>,
}

impl MockProvider {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().expect("mock provider lock")
    }

    /// Add an object. States `enabled`, `sensitive`, `showing`, and `visible`
    /// are added to the ones given.
    pub fn add(&self, id: NodeId, parent: Option<&NodeId>, role: Role, name: &str, states: &[State]) -> NodeId {
        let mut all = vec![State::Enabled, State::Sensitive, State::Showing, State::Visible];
        all.extend_from_slice(states);
        let snapshot = Snapshot {
            node: Some(id.clone()),
            role: Some(role),
            name: name.to_string(),
            states: StateSet::of(&all),
            parent: parent.cloned(),
            toolkit: Toolkit::Other,
            ..Default::default()
        };
        let mut g = self.lock();
        let top_level = parent.and_then(|p| g.nodes.get(p)).is_some_and(|p| p.snapshot.role() == Role::Application);
        let snapshot = Snapshot { top_level, ..snapshot };
        g.order.push(id.clone());
        g.nodes.insert(id.clone(), MockNode { snapshot, parent: parent.cloned(), delay: Duration::ZERO, gone: false, unreadable: 0, text: None });
        id
    }

    /// Change an object's snapshot in place.
    pub fn update(&self, id: &NodeId, f: impl FnOnce(&mut Snapshot)) {
        if let Some(n) = self.lock().nodes.get_mut(id) {
            f(&mut n.snapshot);
        }
    }

    /// Give `id` the focused state and remove it from every other object.
    pub fn set_focus(&self, id: &NodeId) {
        let mut g = self.lock();
        for (k, n) in g.nodes.iter_mut() {
            n.snapshot.states = if k == id { n.snapshot.states.with(State::Focused) } else { n.snapshot.states.without(State::Focused) };
        }
    }

    pub fn set_active_window(&self, id: Option<&NodeId>) {
        self.lock().active_window = id.cloned();
    }

    /// The window system says application `app` holds the keyboard, or not; `None`: it says nothing of it.
    pub fn set_keyboard_holder(&self, app: &str, holds: Option<bool>) {
        let mut g = self.lock();
        match holds {
            Some(holds) => g.keyboard.insert(app.into(), holds),
            None => g.keyboard.remove(app),
        };
    }

    /// Every read of `id` takes this long.
    pub fn set_delay(&self, id: &NodeId, delay: Duration) {
        if let Some(n) = self.lock().nodes.get_mut(id) {
            n.delay = delay;
        }
    }

    /// The object no longer exists.
    pub fn set_gone(&self, id: &NodeId) {
        if let Some(n) = self.lock().nodes.get_mut(id) {
            n.gone = true;
        }
    }

    /// The object is under `parent` from now on, or under nothing: a browser
    /// takes the page it leaves out of its window, and puts it back when the
    /// user goes back to it. It answers all the same.
    pub fn put_under(&self, id: &NodeId, parent: Option<&NodeId>) {
        if let Some(n) = self.lock().nodes.get_mut(id) {
            n.parent = parent.cloned();
            n.snapshot.parent = parent.cloned();
        }
    }

    /// The page draws `old` anew: it goes away, and `new`, of the same kind
    /// and in the same parent, takes its place among its siblings, called
    /// `name`.
    pub fn draw_anew(&self, old: &NodeId, new: NodeId, name: &str) -> NodeId {
        let mut g = self.lock();
        let Some(was) = g.nodes.get_mut(old) else { return new };
        was.gone = true;
        let (snapshot, parent) = (Snapshot { node: Some(new.clone()), name: name.to_string(), ..was.snapshot.clone() }, was.parent.clone());
        let at = g.order.iter().position(|id| id == old).map_or(g.order.len(), |i| i + 1);
        g.order.insert(at, new.clone());
        g.nodes.insert(new.clone(), MockNode { snapshot, parent, delay: Duration::ZERO, gone: false, unreadable: 0, text: None });
        new
    }

    /// The object is gone, but a search of its document still finds it: it
    /// went away between the search and what is asked of it next.
    pub fn set_gone_after_search(&self, id: &NodeId) {
        let mut g = self.lock();
        if let Some(n) = g.nodes.get_mut(id) {
            n.gone = true;
        }
        g.found_though_gone.push(id.clone());
    }

    /// The objects whose place in their document was asked for, in order.
    pub fn positions_asked(&self) -> Vec<NodeId> {
        self.lock().positions.clone()
    }

    /// How often a document was searched for its elements of a kind.
    pub fn searches_asked(&self) -> usize {
        self.lock().searches
    }

    /// The next `times` reads of `id` return a snapshot with no role or name.
    pub fn set_unreadable(&self, id: &NodeId, times: u32) {
        if let Some(n) = self.lock().nodes.get_mut(id) {
            n.unreadable = times;
        }
    }

    /// The application stops (or resumes) answering.
    pub fn set_unresponsive(&self, app: &str, unresponsive: bool) {
        let mut g = self.lock();
        g.unresponsive_apps.retain(|a| a.as_ref() != app);
        if unresponsive {
            g.unresponsive_apps.push(app.into());
        }
    }

    /// The application is below a lock screen (or no longer is).
    pub fn set_withheld(&self, app: &str, withheld: bool) {
        let mut g = self.lock();
        g.withheld_apps.retain(|a| a.as_ref() != app);
        if withheld {
            g.withheld_apps.push(app.into());
        }
    }

    fn is_withheld(&self, app: &str) -> bool {
        self.lock().withheld_apps.iter().any(|a| a.as_ref() == app)
    }

    /// Remove every object of an application, as when it exits.
    pub fn remove_application(&self, app: &str) {
        let mut g = self.lock();
        g.nodes.retain(|k, _| k.app.as_ref() != app);
        g.order.retain(|k| k.app.as_ref() != app);
        if g.active_window.as_ref().is_some_and(|w| w.app.as_ref() == app) {
            g.active_window = None;
        }
    }

    /// How many snapshot reads were made.
    pub fn snapshot_calls(&self) -> u64 {
        self.lock().snapshot_calls
    }

    /// Give an object text (what its text interface returns) and a caret.
    pub fn set_text(&self, id: &NodeId, content: &str, caret: i32) {
        if let Some(n) = self.lock().nodes.get_mut(id) {
            let selection = n.text.as_ref().and_then(|t| t.selection);
            n.text = Some(MockText { content: content.to_string(), caret, selection });
        }
    }

    /// The toolkit the object says it is of.
    pub fn set_toolkit(&self, id: &NodeId, toolkit: Toolkit) {
        if let Some(n) = self.lock().nodes.get_mut(id) {
            n.snapshot.toolkit = toolkit;
        }
    }

    pub fn set_selection(&self, id: &NodeId, selection: Option<(i32, i32)>) {
        if let Some(t) = self.lock().nodes.get_mut(id).and_then(|n| n.text.as_mut()) {
            t.selection = selection;
        }
    }

    /// The content of a text object, for the test itself (not counted as a read).
    pub fn text(&self, id: &NodeId) -> Option<String> {
        self.lock().nodes.get(id).and_then(|n| n.text.as_ref()).map(|t| t.content.clone())
    }

    /// What is selected of a text, for the test itself.
    pub fn selection(&self, id: &NodeId) -> Option<(i32, i32)> {
        self.lock().nodes.get(id)?.text.as_ref()?.selection
    }

    /// The caret of a text object (moved by `set_caret`).
    pub fn caret(&self, id: &NodeId) -> Option<i32> {
        self.lock().nodes.get(id).and_then(|n| n.text.as_ref()).map(|t| t.caret)
    }

    /// Make lines end before their line break (as some toolkits report them)
    /// instead of after it.
    pub fn set_lines_without_break(&self, on: bool) {
        self.lock().lines_without_break = on;
    }

    /// Answer the line asked for past the last line break with an error,
    /// as some toolkits do, instead of with an empty line.
    pub fn set_line_delay(&self, delay: Duration) {
        self.lock().line_delay = delay;
    }

    pub fn set_no_line_past_end(&self, on: bool) {
        self.lock().no_line_past_end = on;
    }

    /// `span` as the line asked for, or the error of `set_no_line_past_end`.
    fn unless_past_end(&self, unit: TextUnit, span: TextSpan) -> AxResult<TextSpan> {
        if self.lock().no_line_past_end && unit == TextUnit::Line && span.start == span.end {
            return Err(AxError::Application("no line there".into()));
        }
        Ok(span)
    }

    /// The object whose text events were asked for.
    pub fn text_watch(&self) -> Option<NodeId> {
        self.lock().text_watch.clone()
    }

    /// The object whose text is being read, to be watched when that is done.
    pub fn text_expected(&self) -> Option<NodeId> {
        self.lock().text_expected.clone()
    }

    /// Make `child` the selected child of `container` (`None`: nothing selected).
    pub fn set_selected_child(&self, container: &NodeId, child: Option<&NodeId>) {
        let mut g = self.lock();
        match child {
            Some(c) => g.selected.insert(container.clone(), c.clone()),
            None => g.selected.remove(container),
        };
    }

    /// From now on the application does not give focus when it is asked to.
    pub fn refuse_focus(&self) {
        self.lock().refuses_focus = true;
    }

    /// The objects the application was asked to give focus to, in order.
    pub fn focus_grabs(&self) -> Vec<NodeId> {
        self.lock().focus_grabs.clone()
    }

    /// Make `cell` a cell of `table`, with its place and what its headers say.
    #[allow(clippy::too_many_arguments)]
    pub fn set_cell(
        &self,
        cell: &NodeId,
        table: &NodeId,
        row: i32,
        column: i32,
        row_span: i32,
        column_span: i32,
        row_headers: &[&str],
        column_headers: &[&str],
    ) {
        let text = |h: &[&str]| h.iter().map(|s| s.to_string()).collect();
        self.lock().cells.push(auri_ax::Cell {
            node: cell.clone(),
            table: table.clone(),
            row,
            column,
            row_span,
            column_span,
            row_headers: text(row_headers),
            column_headers: text(column_headers),
            shown_row: None,
            shown_column: None,
            sort: None,
        });
    }

    /// The page numbers the row and the column of `cell` itself, counted from one.
    pub fn set_shown_place(&self, cell: &NodeId, row: Option<i32>, column: Option<i32>) {
        if let Some(c) = self.lock().cells.iter_mut().find(|c| &c.node == cell) {
            (c.shown_row, c.shown_column) = (row, column);
        }
    }

    /// The page says how many rows and columns its table has, counted from one.
    pub fn set_shown_size(&self, table: &NodeId, rows: Option<i32>, columns: Option<i32>) {
        self.lock().shown_sizes.insert(table.clone(), (rows, columns));
    }

    /// The object does nothing when it is asked to do what a click does.
    pub fn set_inert(&self, id: &NodeId) {
        self.lock().inert.push(id.clone());
    }

    /// The objects that were activated, in order.
    pub fn activated(&self) -> Vec<NodeId> {
        self.lock().activated.clone()
    }

    /// The objects the application was asked to scroll into view, in order.
    pub fn scrolled(&self) -> Vec<NodeId> {
        self.lock().scrolled.clone()
    }

    /// Put `object` inside the text of `piece`, at these characters of what
    /// `set_content` gave it. It is then read as part of the piece, not as a
    /// piece of its own.
    pub fn set_inline(&self, piece: &NodeId, start: usize, end: usize, object: &NodeId) {
        self.lock().inline.entry(piece.clone()).or_default().push((start, end, object.clone()));
    }

    /// `object`, which is in the text of a piece as one placeholder, is the formula `mathml`.
    pub fn set_math(&self, object: &NodeId, mathml: &str) {
        self.lock().math.insert(object.clone(), mathml.into());
    }

    /// Move objects added later to just after `after` in the order of the
    /// document, in the order given.
    pub fn place_after(&self, objects: &[NodeId], after: &NodeId) {
        let mut g = self.lock();
        g.order.retain(|id| !objects.contains(id));
        let at = g.order.iter().position(|id| id == after).map_or(g.order.len(), |i| i + 1);
        g.order.splice(at..at, objects.iter().cloned());
    }

    /// The address of a document, or where a link leads.
    pub fn set_address(&self, id: &NodeId, address: &str) {
        self.lock().addresses.insert(id.clone(), address.to_string());
    }

    /// The documents whose copy was asked to be made anew, in order.
    pub fn refreshed(&self) -> Vec<NodeId> {
        self.lock().refreshed.clone()
    }

    /// What `content_text` answers for this object.
    pub fn set_content(&self, id: &NodeId, text: &str) {
        self.lock().content.insert(id.clone(), text.to_string());
    }

    pub fn change_watch(&self) -> Option<NodeId> {
        self.lock().change_watch.clone()
    }

    /// How many times text content was read.
    /// The text put into an object as its own editing would, the caret after it.
    pub(crate) fn insert_text_of(&self, id: &NodeId, offset: i32, text: &str) -> AxResult<bool> {
        self.with_text(id, false, |t| {
            let at = t.content.char_indices().nth(offset.max(0) as usize).map_or(t.content.len(), |(i, _)| i);
            t.content.insert_str(at, text);
            t.caret = offset + text.chars().count() as i32;
        })
        .map(|()| true)
    }

    pub fn text_reads(&self) -> u64 {
        self.lock().text_reads
    }

    fn with_text<T>(&self, id: &NodeId, content_read: bool, f: impl FnOnce(&mut MockText) -> T) -> AxResult<T> {
        let mut g = self.lock();
        if g.unresponsive_apps.contains(&id.app) {
            return Err(AxError::Unresponsive);
        }
        if content_read {
            g.text_reads += 1;
        }
        match g.nodes.get_mut(id) {
            None => Err(AxError::Gone),
            Some(n) if n.gone => Err(AxError::Gone),
            Some(n) => n.text.as_mut().map(f).ok_or(AxError::NotSupported),
        }
    }

    fn read(&self, id: &NodeId) -> (AxResult<Snapshot>, Duration) {
        let mut g = self.lock();
        g.snapshot_calls += 1;
        if g.unresponsive_apps.contains(&id.app) {
            return (Err(AxError::Unresponsive), Duration::from_millis(800));
        }
        if g.withheld_apps.contains(&id.app) {
            return (Err(AxError::Gone), Duration::ZERO);
        }
        match g.nodes.get_mut(id) {
            None => (Err(AxError::Gone), Duration::ZERO),
            Some(n) if n.gone => (Err(AxError::Gone), n.delay),
            Some(n) if n.unreadable > 0 => {
                n.unreadable -= 1;
                (Ok(Snapshot { node: Some(id.clone()), ..Default::default() }), n.delay)
            }
            Some(n) => (Ok(n.snapshot.clone()), n.delay),
        }
    }
}

mod geometry;
mod items;
mod office;
mod provider;
mod provider_document;
mod web;
