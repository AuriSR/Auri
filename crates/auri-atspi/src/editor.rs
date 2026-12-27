//! Rich text editors of web pages, such as the one a chat site writes
//! messages in, read as NVDA reads them (after its
//! `MozillaCompoundTextInfo`).
//!
//! Such an editor keeps its text in the paragraphs inside it: its own text
//! has a placeholder for each of them, and its caret is nowhere. Read as it
//! is, it says that placeholder and nothing of what was typed. Its text is
//! therefore read here as one (see [`EditorText`]), and every question about
//! the editor's text is answered from that. Its caret, selection and text
//! change in the paragraph that holds them, which alone reports them: those
//! reports are taken as the editor's own, put in the offsets of the whole
//! text, by the follower beside the drain. An editor may write a paragraph
//! anew for a key: what is reported changed is what differs from the text
//! before it.

use super::document::raw;
use super::*;
use auri_ax::{EventKind, OBJECT_CHAR};
use std::time::Instant;
use text::{changed, EditorText};

/// How deep paragraphs, spans and links nest inside an editor before the rest is left out.
const MAX_DEPTH: u8 = 12;
/// Characters of an editor read at most; a message is far shorter.
const MAX_CHARS: i32 = 100_000;
/// Objects of an editor read at most.
const MAX_OBJECTS: usize = 3000;
/// Placeholders of one object asked about at once.
const ASKED_AHEAD: usize = 64;

/// What stands at a placeholder: the object, its text, whether the page
/// lays it out as a block; for one without text (a picture), its name.
struct Placed {
    child: NodeId,
    text: String,
    block: bool,
    name: Option<String>,
}
/// Objects found to be no editor, remembered so that they are not asked
/// again: as many as review reads of a screen of a page.
const MAX_NOT_EDITORS: usize = 256;

#[path = "editor_follow.rs"]
mod follow;
pub(crate) use follow::spawn_follower;
#[path = "editor_lines.rs"]
mod lines;
#[path = "editor_pieced.rs"]
mod pieced;
#[path = "editor_text.rs"]
mod text;

/// The editor asked about last, and what was found about other objects.
#[derive(Default)]
pub(crate) struct Editors {
    current: Option<Editor>,
    not_editors: VecDeque<NodeId>,
    /// Changes reported of the editor asked about last: a text read before
    /// the last of them is old.
    changes: u64,
    /// The objects the changes since that reading were of, each with the last of its own.
    changed: Vec<(u64, Arc<str>)>,
    /// Some of the text was put together from less than all of it since the
    /// whole was read.
    pieced: bool,
}

struct Editor {
    root: NodeId,
    /// `None`: the object keeps its own text, and is read as any other.
    text: Option<Arc<EditorText>>,
    /// The changes counted when `text` was read.
    read_at: u64,
    /// The text whose changes were told last.
    told: Option<Arc<EditorText>>,
}

/// What the editor whose text is followed, or an object inside it, reported.
pub(crate) enum Inside {
    Changed(Arc<str>, Instant),
    Caret { path: Arc<str>, offset: i32, arrival: Instant },
    Selection(Instant),
}

impl Inside {
    pub(super) fn arrival(&self) -> Instant {
        match self {
            Inside::Changed(_, at) | Inside::Selection(at) | Inside::Caret { arrival: at, .. } => *at,
        }
    }
}

/// What a text report of an object says the follower should know, read
/// from the report itself: never the inserted or removed text.
pub(crate) fn inside(member: &str, path: &str, body: &zbus::message::Body) -> Option<Inside> {
    let now = Instant::now();
    match member {
        "TextChanged" => Some(Inside::Changed(path.into(), now)),
        "TextSelectionChanged" => Some(Inside::Selection(now)),
        "TextCaretMoved" => {
            let offset = body
                .deserialize::<(&str, i32, i32, zbus::zvariant::Value<'_>, HashMap<&str, zbus::zvariant::Value<'_>>)>()
                .map(|(_, a, ..)| a)
                .or_else(|_| body.deserialize::<(&str, i32, i32, zbus::zvariant::Value<'_>, ObjRef)>().map(|(_, a, ..)| a))
                .ok()?;
            Some(Inside::Caret { path: path.into(), offset, arrival: now })
        }
        _ => None,
    }
}

impl AtspiProvider {
    fn editors(&self) -> std::sync::MutexGuard<'_, Editors> {
        self.editors.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn is_followed(&self, root: &NodeId) -> bool {
        self.text_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|k| *k.0 == *root.app && *k.1 == *root.path)
    }

    /// True when (bus, path) is the editor whose text is followed, or an
    /// object read as part of its text.
    pub(crate) fn inside_followed_editor(&self, bus: &str, path: &str) -> bool {
        if self.is_of_edited_page(bus) {
            return true;
        }
        let followed = self.text_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let Some((watched_bus, watched_path)) = followed else { return false };
        let e = self.editors();
        let Some(editor) = e.current.as_ref().filter(|ed| *ed.root.app == *watched_bus && *ed.root.path == *watched_path && &*watched_bus == bus)
        else {
            return false;
        };
        editor.text.as_ref().is_some_and(|t| &*editor.root.path == path || t.holds(path))
    }

    /// The editor asked about last, or an object inside it, changed: its
    /// text is read again before it is next asked about. A change of an
    /// object that keeps its own text may make it an editor: a placeholder
    /// may have come into its text (the changes of the objects of a page are
    /// heard only while the page is copied). True when this is the editor
    /// whose text is followed.
    pub(crate) fn editor_changed(&self, bus: &str, path: &str) -> bool {
        let followed = {
            let mut e = self.editors();
            let Some(editor) = e.current.as_ref().filter(|ed| &*ed.root.app == bus) else { return false };
            let (root, compound) = (&*editor.root.path == path, editor.text.as_ref().is_some_and(|t| t.holds(path)));
            if !(root || compound) {
                return false;
            }
            e.changes += 1;
            let last = e.changes;
            e.changed.retain(|(_, changed)| &**changed != path);
            e.changed.push((last, path.into()));
            // One that kept its own text and got objects inside it may be read as one from now on (an
            // online editor fills the box it takes the keys in with its document when asked to).
            e.current.as_ref().map(|ed| ed.root.clone())
        };
        followed.is_some_and(|root| self.is_followed(&root))
    }

    /// The text of `node` read as one, when it is an editor of a web page
    /// whose text is in the objects inside it; `None` for any other object.
    pub(in crate::provider) async fn editor_text(&self, node: &NodeId) -> Option<Arc<EditorText>> {
        if !self.is_web_app(&node.app) {
            return None;
        }
        let known = {
            let e = self.editors();
            match e.current.as_ref().filter(|ed| ed.root == *node) {
                Some(ed) if ed.read_at == e.changes => return ed.text.clone(),
                Some(_) => true,
                None if e.not_editors.contains(node) => return None,
                None => false,
            }
        };
        if !known {
            // Before anything of its text is asked: a password field is never read.
            let (states, role) =
                tokio::join!(self.live_states(node), self.caller.call::<_, u32>(&node.app, &node.path, IFACE_ACCESSIBLE, "GetRole", &()));
            let editable = states.is_ok_and(|s| s.contains(State::Editable) && s.contains(State::Focusable));
            if !editable || !matches!(role, Ok(r) if r != raw::PASSWORD_TEXT) {
                let mut e = self.editors();
                if e.not_editors.len() >= MAX_NOT_EDITORS {
                    e.not_editors.pop_front();
                }
                e.not_editors.push_back(node.clone());
                return None;
            }
        }
        self.read_editor(node).await
    }

    /// Read the text of the editor `root` anew, and remember it: of one
    /// that is known, the objects that changed where that is all.
    async fn read_editor(&self, root: &NodeId) -> Option<Arc<EditorText>> {
        let at = self.editors().changes;
        let pieced = self.pieced_editor(root).await;
        self.keep_editor(root, at, pieced).await
    }

    /// Remember the text of the editor `root`: what is `known` of it, else
    /// all of it read. `at`: the changes counted before.
    async fn keep_editor(&self, root: &NodeId, at: u64, known: Option<EditorText>) -> Option<Arc<EditorText>> {
        let began = Instant::now();
        let pieced = known.is_some();
        let text = match known {
            Some(text) => Some(text),
            None => self.walk_editor(root).await,
        };
        let text = text.map(Arc::new);
        if let Some(text) = text.as_ref() {
            tracing::debug!(objects = text.objects.len(), characters = text.len(), pieced, took = ?began.elapsed(), "editor of a page read as one");
        }
        // An editor not followed changes unheard: what it held before is not
        // what the next change is told from.
        let followed = self.is_followed(root);
        let mut e = self.editors();
        let told = match e.current.take() {
            Some(old) if old.root == *root && followed => old.told.or_else(|| text.clone()),
            _ => text.clone(),
        };
        e.current = Some(Editor { root: root.clone(), text: text.clone(), read_at: at, told });
        e.changed.retain(|(change, _)| *change > at);
        e.pieced = pieced;
        text
    }

    /// The text of `root` and of the objects inside it, in their order.
    /// `None` when it keeps its own text: it has no placeholder for one.
    async fn walk_editor(&self, root: &NodeId) -> Option<EditorText> {
        enum Work {
            Object { node: NodeId, depth: u8, text: String },
            Text { text: String, path: Arc<str>, start: i32 },
            /// `inside`: what stands there, when it was asked ahead.
            Placeholder { parent: NodeId, offset: i32, index: i32, depth: u8, inside: Option<Option<Placed>> },
            BlockEnd { path: Arc<str>, end: i32, before: i32 },
        }
        let own: String = self.caller.call(&root.app, &root.path, IFACE_TEXT, "GetText", &(0i32, -1i32)).await.ok()?;
        if !own.contains(OBJECT_CHAR) {
            return None;
        }
        let mut out = EditorText::default();
        let mut work = vec![Work::Object { node: root.clone(), depth: 0, text: own }];
        while let Some(item) = work.pop() {
            if out.len() >= MAX_CHARS || out.objects.len() >= MAX_OBJECTS {
                break;
            }
            match item {
                Work::Object { node, depth, text } => {
                    let path: Arc<str> = node.path.clone();
                    out.objects.push((path.clone(), depth));
                    if !text.contains(OBJECT_CHAR) {
                        out.leaves.insert(path.clone());
                    }
                    // Its text, a run between each two placeholders, last first.
                    let mut pieces = Vec::new();
                    let (mut run, mut run_start, mut index) = (String::new(), 0i32, 0i32);
                    for (offset, c) in (0i32..).zip(text.chars()) {
                        if c == OBJECT_CHAR && depth < MAX_DEPTH {
                            pieces.push(Work::Text { text: std::mem::take(&mut run), path: path.clone(), start: run_start });
                            pieces.push(Work::Placeholder { parent: node.clone(), offset, index, depth, inside: None });
                            (run_start, index) = (offset + 1, index + 1);
                        } else {
                            run.push(c);
                        }
                    }
                    pieces.push(Work::Text { text: run, path, start: run_start });
                    // What stands at its placeholders is asked together: one
                    // after the other, a message of ten paragraphs would be
                    // thirty round trips at every key typed into it. No more
                    // at once than may still be read; the rest when it is come to.
                    let ahead = usize::try_from(index).unwrap_or(0).min(MAX_OBJECTS.saturating_sub(out.objects.len())).min(ASKED_AHEAD);
                    let mut asked = join_all((0i32..).take(ahead).map(|i| self.placed(&node, i))).await.into_iter();
                    for piece in &mut pieces {
                        if let Work::Placeholder { inside, .. } = piece {
                            *inside = asked.next();
                        }
                    }
                    work.extend(pieces.into_iter().rev());
                }
                Work::Text { text, path, start } => out.append(&text, &path, start, None),
                Work::Placeholder { parent, offset, index, depth, inside } => {
                    let inside = match inside {
                        Some(asked) => asked,
                        None => self.placed(&parent, index).await,
                    };
                    let Some(Placed { child, text, block, name }) = inside else { continue };
                    if let Some(name) = name {
                        // A picture, as a chat site shows an emoji: said by its name.
                        out.append(&name, &parent.path, offset, Some(1));
                        continue;
                    }
                    if block && !out.at_line_start() {
                        out.append("\n", &parent.path, offset, Some(0));
                    }
                    if block {
                        let end = i32::try_from(text.chars().count()).unwrap_or(i32::MAX);
                        work.push(Work::BlockEnd { path: child.path.clone(), end, before: out.len() });
                    }
                    work.push(Work::Object { node: child, depth: depth + 1, text });
                }
                Work::BlockEnd { path, end, before } => {
                    if out.len() > before {
                        out.owe_break(&path, end);
                    }
                }
            }
        }
        Some(out)
    }

    /// What stands at the `index`-th placeholder of the text of `parent`.
    async fn placed(&self, parent: &NodeId, index: i32) -> Option<Placed> {
        let child = self.placeholder_object(parent, index).await?;
        let (text, attributes) = tokio::join!(
            self.caller.call::<_, String>(&child.app, &child.path, IFACE_TEXT, "GetText", &(0i32, -1i32)),
            self.caller.call::<_, HashMap<String, String>>(&child.app, &child.path, IFACE_ACCESSIBLE, "GetAttributes", &()),
        );
        let text = text.unwrap_or_default();
        if text.is_empty() {
            let name: String = typed_name(self.caller.property(&child.app, &child.path, IFACE_ACCESSIBLE, "Name").await);
            return Some(Placed { child, text, block: false, name: Some(name) });
        }
        let block = !attributes.ok().and_then(|a| a.get("display").cloned()).unwrap_or_else(|| "block".into()).starts_with("inline");
        Some(Placed { child, text, block, name: None })
    }

    /// The object in place of the `index`-th placeholder of the text of `n`.
    async fn placeholder_object(&self, n: &NodeId, index: i32) -> Option<NodeId> {
        let link: ObjRef = self.caller.call(&n.app, &n.path, IFACE_HYPERTEXT, "GetLink", &(index,)).await.ok()?;
        let link = self.node_of(&link)?;
        let object: ObjRef = self.caller.call(&link.app, &link.path, IFACE_HYPERLINK, "GetObject", &(0i32,)).await.ok()?;
        self.node_of(&object)
    }

    /// Where the caret is in the whole text: the deepest object holding it says.
    pub(in crate::provider) async fn editor_caret(&self, root: &NodeId, text: &EditorText) -> AxResult<i32> {
        let mut objects = text.objects.clone();
        objects.sort_by_key(|o| std::cmp::Reverse(o.1));
        let nodes: Vec<NodeId> = objects.iter().map(|(path, _)| self.node(&root.app, path)).collect();
        let offsets = join_all(nodes.iter().map(|node| self.int_property(node, "CaretOffset"))).await;
        let mut failed = None;
        for ((path, _), offset) in objects.iter().zip(offsets) {
            match offset {
                Ok(o) if o >= 0 => {
                    if let Some(found) = text.offset_of(path, o) {
                        return Ok(found);
                    }
                }
                Err(e @ (AxError::Gone | AxError::Unresponsive)) if **path == *root.path => failed = Some(e),
                _ => {}
            }
        }
        failed.map_or(Ok(0), Err)
    }

    /// Caret, length and selection of the editor `root`. The selection runs
    /// from the start of the first object's to the end of the last's.
    pub(in crate::provider) async fn editor_state(&self, root: &NodeId, text: &EditorText) -> AxResult<TextState> {
        let inner: Vec<&Arc<str>> = text.objects.iter().filter(|(_, depth)| *depth > 0 || text.objects.len() == 1).map(|(p, _)| p).collect();
        let selections = join_all(inner.iter().map(|path| {
            let node = self.node(&root.app, path);
            async move {
                let n: i32 = self.caller.call(&node.app, &node.path, IFACE_TEXT, "GetNSelections", &()).await.unwrap_or(0);
                let mut found = Vec::new();
                for i in 0..n.clamp(0, 4) {
                    if let Ok((a, b)) = self.caller.call::<_, (i32, i32)>(&node.app, &node.path, IFACE_TEXT, "GetSelection", &(i,)).await {
                        found.push((a, b));
                    }
                }
                found
            }
        }));
        let (caret, selections) = tokio::join!(self.editor_caret(root, text), selections);
        let ends: Vec<i32> = inner
            .iter()
            .zip(selections)
            .flat_map(|(path, found)| {
                found.into_iter().filter(|(a, b)| a != b).flat_map(move |(a, b)| [text.offset_of(path, a), text.offset_of(path, b)])
            })
            .flatten()
            .collect();
        let selection = ends.iter().min().zip(ends.iter().max()).map(|(a, b)| (*a, *b)).filter(|(a, b)| a != b);
        Ok(TextState { caret: caret?, length: text.len(), selection })
    }

    /// Move the caret to `offset` of the whole text.
    pub(in crate::provider) async fn editor_set_caret(&self, root: &NodeId, text: &EditorText, offset: i32) -> AxResult<()> {
        let (path, at) = text.locate(offset).unwrap_or_else(|| (root.path.clone(), 0));
        let moved: bool = self.caller.call(&root.app, &path, IFACE_TEXT, "SetCaretOffset", &(at,)).await?;
        if moved {
            Ok(())
        } else {
            Err(AxError::NotSupported)
        }
    }

    /// Where `start..end` of the whole text is, from the object that holds its start.
    pub(in crate::provider) async fn editor_rect(&self, root: &NodeId, text: &EditorText, start: i32, end: Option<i32>) -> AxResult<auri_ax::Rect> {
        let (path, at) = text.locate(start).ok_or(AxError::NotSupported)?;
        let node = self.node(&root.app, &path);
        match end.and_then(|end| text.locate(end).filter(|(p, _)| *p == path)) {
            Some((_, until)) => self.range_rect(&node, at, until).await,
            None => self.character_rect(&node, at).await,
        }
    }

    /// The offset of the whole text at a point of the window.
    pub(in crate::provider) async fn editor_offset_at(&self, root: &NodeId, text: &EditorText, x: i32, y: i32) -> AxResult<i32> {
        let inner: Vec<&Arc<str>> = text.objects.iter().filter(|(_, depth)| *depth > 0).map(|(p, _)| p).collect();
        let nodes: Vec<NodeId> = inner.iter().map(|path| self.node(&root.app, path)).collect();
        let found = join_all(nodes.iter().map(|node| self.offset_at(node, x, y))).await;
        inner.iter().zip(found).find_map(|(path, at)| at.ok().filter(|o| *o >= 0).and_then(|o| text.offset_of(path, o))).ok_or(AxError::NotSupported)
    }

    /// The editor asked about last, when its text is followed.
    fn followed_editor(&self) -> Option<NodeId> {
        let root = self.editors().current.as_ref().map(|ed| ed.root.clone())?;
        self.is_followed(&root).then_some(root)
    }

    /// What a few reports from inside the followed editor say, as its own
    /// reports, each with when it came: what changed in its text, then
    /// where its caret is, then that its selection changed.
    async fn editor_said(&self, batch: &[Inside]) -> Vec<(EventKind, Instant)> {
        if let Some(body) = self.followed_edited_page() {
            return self.edited_page_said(&body, batch).await;
        }
        let Some(root) = self.followed_editor() else { return Vec::new() };
        let changed_at = batch.iter().find_map(|r| if let Inside::Changed(_, at) = r { Some(*at) } else { None });
        let caret_report =
            batch.iter().rev().find_map(|r| if let Inside::Caret { path, offset, arrival } = r { Some((path, *offset, *arrival)) } else { None });
        let selected_at = batch.iter().find_map(|r| if let Inside::Selection(at) = r { Some(*at) } else { None });
        let changed: Vec<Arc<str>> = batch.iter().filter_map(|r| if let Inside::Changed(path, _) = r { Some(path.clone()) } else { None }).collect();
        // Every change was counted as it was reported: what is remembered is read again where it is older.
        let Some(text) = self.editor_text(&root).await else { return Vec::new() };
        let mut said = Vec::new();
        let caret = match caret_report.and_then(|(path, offset, _)| text.offset_of(path, offset)) {
            Some(caret) => Some(caret),
            None if changed_at.is_some() || caret_report.is_some() => match self.caret_where_changed(&root, &text, &changed).await {
                Some(caret) => Some(caret),
                None => self.editor_caret(&root, &text).await.ok(),
            },
            None => None,
        };
        if let Some(at) = changed_at {
            let old = {
                let mut e = self.editors();
                e.current.as_mut().filter(|ed| ed.root == root).and_then(|ed| ed.told.replace(text.clone()))
            };
            said.extend(old.map(|old| text_changes(&root, old.chars(), text.chars(), caret, at)).unwrap_or_default());
        }
        if let (Some(offset), Some(at)) = (caret, caret_report.map(|r| r.2).or(changed_at)) {
            said.push((EventKind::CaretMoved { node: root.clone(), offset }, at));
        }
        if let Some(at) = selected_at {
            said.push((EventKind::SelectionChanged(root), at));
        }
        said
    }
}

/// What was removed from a text and what was put into it, as reports of the object `root`.
pub(super) fn text_changes(root: &NodeId, old: &[char], new: &[char], caret: Option<i32>, at: Instant) -> Vec<(EventKind, Instant)> {
    let Some((start, removed, inserted)) = changed(old, new, caret) else { return Vec::new() };
    let mut said = Vec::new();
    if removed > 0 {
        let gone: String = old.iter().skip(start.max(0) as usize).take(removed as usize).collect();
        let removed_text = auri_ax::ChangedText::new(&gone, removed);
        said.push((EventKind::TextDeleted { node: root.clone(), start, length: removed, removed: removed_text }, at));
    }
    if inserted > 0 {
        said.push((EventKind::TextInserted { node: root.clone(), start, length: inserted, inserted: None }, at));
    }
    said
}

/// A name, or nothing.
fn typed_name(v: AxResult<zbus::zvariant::OwnedValue>) -> String {
    v.ok().and_then(|v| String::try_from(v).ok()).unwrap_or_default()
}
