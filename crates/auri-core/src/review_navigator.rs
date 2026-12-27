//! NVDA's object navigation: the navigator object, which is what object
//! review reads, moved to the object around it, the next and the previous
//! one, the first one inside, and through the tree as one flat list; the
//! object said as NVDA's `speakObject` says it, and pressed.
//!
//! The tree is walked as NVDA's simple review mode walks it (its default):
//! what is only there for layout (a pane, a section, a panel or a group
//! called nothing) is passed over, and what is invisible or not showing
//! too; the walk stays inside the window, which NVDA leaves for the desktop.
//! With simple review mode off the containing, next, previous and first
//! object are every object, as NVDA's; its flattened view stays simple.

use super::*;
use auri_ax::{AxResult, Outline, State};
use auri_rules::Reason;
use std::collections::HashMap;
use std::sync::Arc;
use std::future::Future;
use std::pin::Pin;

/// Objects asked, at most, for one key.
const MAX_STEPS: usize = 5000;
/// Steps of the walk, at most, for one key: also what a tree that holds
/// itself (an application's fault) costs before the walk gives up.
const MAX_CALLS: usize = 20_000;
/// How deep the walk goes, at most, into objects inside objects, and how
/// deep it calls itself.
const MAX_DEPTH: usize = 200;
/// How long one key may look, at most, as long as the picture of a window may take.
const WALK_BUDGET: Duration = Duration::from_millis(1500);

/// NVDA's `presentationType`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// Invisible: neither it nor what is inside it is gone to.
    Unavailable,
    /// There for layout only: passed over, what is inside it is gone to.
    Layout,
    Content,
}

/// What an object is to object navigation, by NVDA's rules for its roles
/// (`NVDAObject._get_presentationType`, with its default settings: tables
/// and landmarks are reported). `in_document`: in a web page, what is
/// scrolled out of view is "not showing" and is still gone to, as NVDA
/// goes to what is off screen.
fn shown(o: &Outline, in_document: bool) -> Shown {
    use Role::*;
    // NVDA's invisible; outside a page AT-SPI says of what is hidden (a
    // page of a notebook not in front) that it is not showing.
    if !o.states.contains(State::Visible) || (!in_document && !o.states.contains(State::Showing)) {
        return Shown::Unavailable;
    }
    let named = !o.name.trim().is_empty();
    match o.role {
        // Static text counts when it says something.
        Label if !named => Shown::Layout,
        Unknown(_) | Filler | Section | Paragraph => Shown::Layout,
        Window | Panel | Grouping | Form if !named => Shown::Layout,
        _ => Shown::Content,
    }
}

/// One key's walk through the tree: what was asked of each object is asked once.
struct Tree<'p, P: Provider> {
    provider: &'p P,
    outlines: HashMap<NodeId, Arc<Outline>>,
    began: Tick,
    /// The walk is in a web page.
    in_document: bool,
    /// NVDA's simple review mode: what is there for layout only, or not shown, is passed over.
    simple: bool,
    calls: usize,
    depth: usize,
    /// The walk gave up before it was done: what it found is not believed.
    exhausted: bool,
}

/// A place in the tree: from the window down to the object.
type Path = Vec<NodeId>;
type Found<'a> = Pin<Box<dyn Future<Output = AxResult<Option<Path>>> + Send + 'a>>;

/// What stops a walk that may not go on: it unwinds through every call.
const GAVE_UP: AxError = AxError::Unresponsive;

impl<'p, P: Provider> Tree<'p, P> {
    fn new(provider: &'p P, in_document: bool, simple: bool) -> Self {
        Tree { provider, outlines: HashMap::new(), began: Tick::now(), in_document, simple, calls: 0, depth: 0, exhausted: false }
    }

    /// One more step; an error once the walk has looked as long and as far as it may.
    fn step(&mut self) -> AxResult<()> {
        self.calls += 1;
        if self.outlines.len() > MAX_STEPS || self.calls > MAX_CALLS || self.depth > MAX_DEPTH || self.began.elapsed() > WALK_BUDGET {
            self.exhausted = true;
            return Err(GAVE_UP);
        }
        Ok(())
    }

    async fn outline(&mut self, node: &NodeId) -> AxResult<Arc<Outline>> {
        self.step()?;
        if let Some(o) = self.outlines.get(node) {
            return Ok(o.clone());
        }
        let o = Arc::new(self.provider.outline(node).await?);
        self.outlines.insert(node.clone(), o.clone());
        Ok(o)
    }

    /// What an object on the way is: one that went away (a list drawn anew)
    /// is passed over, as one that is invisible.
    async fn shown(&mut self, node: &NodeId) -> AxResult<Shown> {
        match self.outline(node).await {
            Ok(_) if !self.simple => Ok(Shown::Content),
            Ok(o) => Ok(shown(&o, self.in_document)),
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(_) => Ok(Shown::Unavailable),
        }
    }

    /// `path` with `node` inside its last object; none where that would
    /// make the path too deep, or hold an object twice (a tree that holds itself).
    fn into(path: &Path, node: NodeId) -> Option<Path> {
        (path.len() < MAX_DEPTH && !path.contains(&node)).then(|| [path.as_slice(), std::slice::from_ref(&node)].concat())
    }

    /// The first (or last) object inside the last of `path`: by its index
    /// where the outline does not list them all.
    async fn end_child(&mut self, path: &Path, last: bool) -> AxResult<Option<Path>> {
        let Some(node) = path.last() else { return Ok(None) };
        let o = match self.outline(node).await {
            Ok(o) => o,
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            Err(_) => return Ok(None),
        };
        let child = match (last && o.more_children, last) {
            (true, _) => match self.provider.child_count(node).await {
                Ok(count) if count > 0 => self.provider.child_at(node, count - 1).await.ok().flatten().or_else(|| o.children.last().cloned()),
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                _ => o.children.last().cloned(),
            },
            (false, true) => o.children.last().cloned(),
            (false, false) => o.children.first().cloned(),
        };
        Ok(child.and_then(|child| Tree::<P>::into(path, child)))
    }

    /// The sibling after (or before) the last of `path`; none for the
    /// window. By index where the outline of the parent does not list it.
    async fn sibling(&mut self, path: &Path, back: bool) -> AxResult<Option<Path>> {
        let [.., parent, current] = path.as_slice() else { return Ok(None) };
        let o = match self.outline(parent).await {
            Ok(o) => o,
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            Err(_) => return Ok(None),
        };
        let listed = o.children.iter().position(|s| s == current);
        let index = match listed {
            Some(i) => Some(i),
            None if o.more_children => match self.provider.index_in_parent(current).await {
                Ok(i) => Some(i),
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                Err(_) => None,
            },
            None => None,
        };
        let Some(index) = index else { return Ok(None) };
        let Some(wanted) = (if back { index.checked_sub(1) } else { index.checked_add(1) }) else { return Ok(None) };
        let next = match o.children.get(wanted) {
            Some(next) => Some(next.clone()),
            None if o.more_children => match self.provider.child_at(parent, wanted).await {
                Ok(next) => next,
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                Err(_) => None,
            },
            None => None,
        };
        let above = &path[..path.len() - 1];
        Ok(next.filter(|next| !above.contains(next)).map(|next| [above, std::slice::from_ref(&next)].concat()))
    }

    /// NVDA's `_findSimpleNext`: the next (or previous) object that is
    /// content, into what is there for layout, and on past the end of
    /// what holds it while that is there for layout too.
    fn find(&mut self, path: Path, use_child: bool, use_parent: bool, back: bool) -> Found<'_> {
        Box::pin(async move {
            self.depth += 1;
            let found = self.find_here(path, use_child, use_parent, back).await;
            self.depth -= 1;
            found
        })
    }

    async fn find_here(&mut self, path: Path, use_child: bool, use_parent: bool, back: bool) -> AxResult<Option<Path>> {
        self.step()?;
        if use_child {
            if let Some(child) = self.end_child(&path, back).await? {
                let found = match self.shown(child.last().ok_or(AxError::Gone)?).await? {
                    Shown::Content => Some(child),
                    Shown::Layout => self.find(child, true, false, back).await?,
                    Shown::Unavailable => self.find(child, false, false, back).await?,
                };
                if found.is_some() {
                    return Ok(found);
                }
            }
        }
        if let Some(next) = self.sibling(&path, back).await? {
            let found = match self.shown(next.last().ok_or(AxError::Gone)?).await? {
                Shown::Content => Some(next),
                Shown::Layout => self.find(next, true, false, back).await?,
                Shown::Unavailable => self.find(next, false, false, back).await?,
            };
            if found.is_some() {
                return Ok(found);
            }
        }
        if use_parent {
            let mut parent = path[..path.len().saturating_sub(1)].to_vec();
            while let Some(node) = parent.last().cloned() {
                if self.shown(&node).await? == Shown::Content {
                    break;
                }
                if let Some(next) = self.find(parent.clone(), false, false, back).await? {
                    return Ok(Some(next));
                }
                parent.pop();
            }
        }
        Ok(None)
    }

    /// NVDA's `simpleParent`: the nearest object around that is content.
    async fn parent(&mut self, path: &Path) -> AxResult<Option<Path>> {
        let mut parent = path[..path.len().saturating_sub(1)].to_vec();
        while let Some(node) = parent.last().cloned() {
            if self.shown(&node).await? == Shown::Content {
                return Ok(Some(parent));
            }
            parent.pop();
        }
        Ok(None)
    }

    /// NVDA's `simpleFirstChild` (and `simpleLastChild`).
    async fn first_child(&mut self, path: &Path, last: bool) -> AxResult<Option<Path>> {
        let Some(child) = self.end_child(path, last).await? else { return Ok(None) };
        match self.shown(child.last().ok_or(AxError::Gone)?).await? {
            Shown::Content => Ok(Some(child)),
            other => self.find(child, other != Shown::Unavailable, false, last).await,
        }
    }

    /// NVDA's `nextInFlow`: inside, else the next, else the next of what is around.
    async fn next_in_flow(&mut self, path: &Path) -> AxResult<Option<Path>> {
        if let Some(child) = self.first_child(path, false).await? {
            return Ok(Some(child));
        }
        if let Some(next) = self.find(path.clone(), false, true, false).await? {
            return Ok(Some(next));
        }
        let mut around = self.parent(path).await?;
        while let Some(parent) = around {
            if let Some(next) = self.find(parent.clone(), false, true, false).await? {
                return Ok(Some(next));
            }
            around = self.parent(&parent).await?;
        }
        Ok(None)
    }

    /// NVDA's `previousInFlow`: the deepest last object of the previous one, else what is around.
    async fn previous_in_flow(&mut self, path: &Path) -> AxResult<Option<Path>> {
        let Some(mut previous) = self.find(path.clone(), false, true, true).await? else { return self.parent(path).await };
        while let Some(last) = self.first_child(&previous, true).await? {
            previous = last;
        }
        Ok(Some(previous))
    }
}

impl<P: Provider> Core<P> {
    /// From the window down to `node`.
    async fn path_to(&self, node: &NodeId) -> AxResult<Path> {
        let subject = self.provider.snapshot(node).await?;
        let mut path: Path = Vec::new();
        if !subject.top_level {
            for above in self.provider.ancestors(node).await? {
                if above.role() == Role::Application {
                    break;
                }
                let Some(at) = above.node.clone() else { break };
                path.push(at);
                if above.top_level {
                    break;
                }
            }
        }
        path.reverse();
        path.push(node.clone());
        Ok(path)
    }

    /// The navigator object: the object object navigation went to, while
    /// the focus did not move since (with "Follow system focus" on); else
    /// what the Auri Cursor is on in screen and document review, or what
    /// object review reads.
    pub(in crate::core) async fn navigator(&mut self) -> Option<NodeId> {
        // The focus moved since the Auri Cursor last looked: it is the navigator object now.
        let follow = self.cfg.review_follow_focus && self.focus_left_behind();
        self.follow_moved_focus();
        if self.review.on_object {
            if let Some(object) = self.review.object.clone() {
                return Some(object);
            }
        }
        match self.settle_review_mode() {
            Mode::Document => self.review.document.at.as_ref().map(|(_, at)| at.piece.object_at(at.offset)).or_else(|| self.browse.cursor.clone()),
            Mode::Screen if follow => self.tracker.focus.clone(),
            Mode::Screen => match self.reviewing().and_then(|(model, place)| model.piece(place)) {
                Some(piece) => Some(piece.node.clone()),
                None => self.tracker.focus.clone(),
            },
            Mode::Object => self.review.object.clone().or_else(|| self.tracker.focus.clone()),
        }
    }

    /// A command of NVDA's object navigation.
    pub(in crate::core) async fn object_command(&mut self, id: &str, at: Instant) {
        self.review_own_key(at);
        self.review.saying = Default::default();
        self.say_all_over();
        if id == "object.activate" {
            return self.navigator_activate(at).await;
        }
        if !matches!(id, "object.parent" | "object.first-child" | "object.next" | "object.previous" | "object.next-in-flow" | "object.previous-in-flow") {
            return self.say_result(&self.msg(Message::CommandNotAvailable), Some(at));
        }
        let Some(node) = self.navigator().await else { return self.say_result(&self.msg(Message::NoNavigatorObject), Some(at)) };
        // The path to it is known when object navigation brought it there;
        // what is around may have been drawn anew since: then it is asked again.
        let kept = (self.review.path.last() == Some(&node)).then(|| self.review.path.clone());
        let mut found = Ok(None);
        let mut exhausted = false;
        for path in [kept, None] {
            let fresh = path.is_none();
            let path = match path {
                Some(path) => Ok(path),
                None => self.path_to(&node).await,
            };
            found = match path {
                Ok(path) => {
                    let in_document = self.browse.document.as_ref().is_some_and(|document| path.contains(document));
                    // NVDA's flattened view walks as simple review mode does, whatever the mode.
                    let simple = self.cfg.review_simple || id.ends_with("-in-flow");
                    let mut tree = Tree::new(&*self.provider, in_document, simple);
                    let walked = match id {
                        "object.parent" => tree.parent(&path).await,
                        "object.first-child" => tree.first_child(&path, false).await,
                        "object.next" => tree.find(path, false, true, false).await,
                        "object.previous" => tree.find(path, false, true, true).await,
                        "object.next-in-flow" => tree.next_in_flow(&path).await,
                        _ => tree.previous_in_flow(&path).await,
                    };
                    exhausted = tree.exhausted;
                    walked
                }
                Err(e) => Err(e),
            };
            if fresh || exhausted || matches!(found, Ok(Some(_)) | Err(AxError::Unresponsive)) {
                break;
            }
        }
        match found {
            // The walk gave up (a very large or very slow tree): nothing it found is believed.
            _ if exhausted => self.say_result(&self.msg(Message::ReviewPartial), Some(at)),
            Ok(Some(path)) => self.set_navigator(path, at).await,
            Ok(None) => {
                let edge = match id {
                    "object.parent" => Message::NoContainingObject,
                    "object.first-child" => Message::NoObjectsInside,
                    "object.next" | "object.next-in-flow" => Message::NoNextObject,
                    _ => Message::NoPreviousObject,
                };
                self.say_result(&self.msg(edge), Some(at));
            }
            Err(AxError::Unresponsive) => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            // What it was on went away: the next key starts from the focus.
            Err(_) => {
                self.review.object = None;
                self.review.on_object = false;
                self.review.path.clear();
                self.unread(Some(node));
            }
        }
    }

    /// The navigator object is the last of `path`: the Auri Cursor is on it
    /// in the mode it is in (object review reads it; screen review is at
    /// it; document review at its place in the document, where it has
    /// one), and it is said as NVDA says it.
    async fn set_navigator(&mut self, path: Path, at: Instant) {
        let Some(node) = path.last().cloned() else { return };
        self.review.object = Some(node.clone());
        self.review.path = path;
        self.review.on_object = true;
        (self.review.focus, self.review.looked) = (self.tracker.focus.clone(), true);
        self.review.model = None;
        if self.review.mode == Mode::Document {
            let place = match self.browse.document.clone() {
                Some(document) => self.place_of(&document, &node).await.ok().flatten().map(|(place, _)| (document, place)),
                None => None,
            };
            match place {
                Some(place) => self.review.document.at = Some(place),
                // Not in the document: object review, as NVDA's (#3320).
                None => self.review.mode = Mode::Object,
            }
        }
        self.review_reads(Contents::Object(node.clone()));
        self.review_say_object(node, None, Reason::Focus, at).await;
    }

    /// NVDA+Numpad Enter: what the navigator object does when pressed, or
    /// what an object around it does; "Activate", or "No action".
    async fn navigator_activate(&mut self, at: Instant) {
        let Some(node) = self.navigator().await else { return self.say_result(&self.msg(Message::NoNavigatorObject), Some(at)) };
        let mut path = match self.review.path.last() == Some(&node) {
            true => self.review.path.clone(),
            false => self.path_to(&node).await.unwrap_or_else(|_| vec![node.clone()]),
        };
        // Up to what is around only past what has no action of its own, as
        // NVDA climbs: never past what went away.
        while let Some(object) = path.pop() {
            match self.provider.activate(&object).await {
                Ok(true) => return self.say_result(&self.msg(Message::Activate), Some(at)),
                Ok(false) => {}
                Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
                Err(_) => return self.unread(Some(object)),
            }
        }
        self.say_result(&self.msg(Message::NoAction), Some(at));
    }

    /// NVDA+Numpad 5: the navigator object as it is said when asked for;
    /// twice, its name and value spelled; three times, they are copied.
    pub(super) async fn report_navigator(&mut self, repeat: u8, at: Instant) {
        let Some(node) = self.navigator().await else { return self.say_result(&self.msg(Message::NoNavigatorObject), Some(at)) };
        self.review_reads(Contents::Object(node.clone()));
        if repeat < 2 {
            return self.review_say_object(node, None, Reason::Query, at).await;
        }
        let text = match self.object_words(&node).await {
            Ok(text) if !text.is_empty() => text,
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            _ => return self.unread(Some(node)),
        };
        if repeat == 2 {
            return self.say_result(&self.spelled(&text), Some(at));
        }
        let copied = self.clipboard.as_ref().is_some_and(|set| set(&text));
        self.say_result(&self.msg(if copied { Message::CopiedToClipboard } else { Message::ClipboardUnavailable }), Some(at));
    }
}
