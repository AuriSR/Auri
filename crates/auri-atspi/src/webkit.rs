//! Pages of WebKitGTK that are edited as a whole, as the message written in
//! Evolution is.
//!
//! The object that has the text of such a page is its `body`: all of it, the
//! caret and the selection. It is in no list of children, its states do not
//! say that it is edited, and it is named by its focus reports alone: when
//! the user comes back to the page only the box around it reports the focus.
//! What is typed is reported by nobody: a paragraph says that its caret
//! moved, at times before the text is written, and text outside of any
//! paragraph not even that.
//!
//! The body is therefore read as one field of several lines that stands
//! where its page stands, is found again from the box around the page, and
//! its text is compared with what it was at every report from the page and
//! after every key.
//!
//! A page that is only read, as a message received is, has its box take the
//! focus for it too, each time the user comes back to it. What has the focus
//! in it, a field or a link, says so of itself, and the user is on that.

use super::document::raw;
use super::editor::{text_changes, Inside};
use super::*;
use auri_ax::EventKind;
use std::time::Instant;

/// Pages remembered at most: a few messages written at once.
const MAX_PAGES: usize = 16;
/// How many boxes are between what takes the focus and the page.
const MAX_BOXES: usize = 5;
/// Objects of a page asked at most whether they are edited.
const MAX_ASKED: usize = 4;
/// How long the page is given to name its body.
const NAMED_WITHIN: Duration = Duration::from_millis(400);
/// How long after a key, or a report from the page, its text is looked at.
pub(crate) const LOOK_AGAIN: Duration = Duration::from_millis(25);
/// How often its text is looked at after a key, so far apart each. Text that is in no paragraph
/// (what is typed into an empty page) reports nothing at all.
pub(crate) const LOOKS_AFTER_KEY: u8 = 4;

struct Page {
    document: NodeId,
    body: NodeId,
    /// What the page itself is in.
    above: Option<NodeId>,
}

#[derive(Default)]
pub(crate) struct EditedPages {
    pages: VecDeque<Page>,
    /// The body whose text was told last, and its text, caret and selection then.
    told: Option<(NodeId, Told)>,
    /// Where a look found the caret since the last key, before the page reported that it moved.
    looked: Option<i32>,
    /// The application whose next object to lose the focus is the body looked for, and until when.
    looked_for: Option<(Arc<str>, Instant)>,
    named: Option<NodeId>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Told {
    text: Arc<Vec<char>>,
    caret: i32,
    selection: Option<(i32, i32)>,
}

impl Told {
    /// The text without the line break WebKitGTK ends a line outside of any paragraph with, which
    /// comes and goes as one types: the caret is never after it.
    fn of(text: &str, state: &TextState) -> Told {
        let mut text: Vec<char> = text.chars().collect();
        if text.last() == Some(&'\n') && usize::try_from(state.caret).is_ok_and(|caret| caret < text.len()) {
            text.pop();
        }
        Told { text: Arc::new(text), caret: state.caret, selection: state.selection }
    }
}

impl AtspiProvider {
    fn edited_pages(&self) -> std::sync::MutexGuard<'_, EditedPages> {
        self.edited_pages.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// True when `node` is the body of a page of WebKitGTK that is edited as a whole. Asks nothing
    /// for any other object. What the page is in is put above the body from now on.
    pub(super) async fn is_edited_page(
        &self,
        node: &NodeId,
        role: Option<&u32>,
        attributes: Option<&HashMap<String, String>>,
        parent: Option<&Option<NodeId>>,
    ) -> bool {
        let is = |name: &str, value: &str| attributes.is_some_and(|a| a.get(name).is_some_and(|v| v == value));
        if role != Some(&raw::PANEL) || !is("tag", "body") || !is("toolkit", "WebKitGTK") {
            return false;
        }
        let Some(document) = parent.cloned().flatten() else { return false };
        if !self.is_edited(node).await {
            return false;
        }
        if !self.edited_pages().pages.iter().any(|p| p.body == *node && p.document == document) {
            let above = self.caller.property(&document.app, &document.path, IFACE_ACCESSIBLE, "Parent").await;
            // Not answered: asked again the next time, not remembered as a page that is in nothing.
            let Ok(above) = above else { return true };
            let above = ObjRef::try_from(above).ok().and_then(|r| self.node_of(&r));
            let mut e = self.edited_pages();
            e.pages.retain(|p| p.document != document && p.body != *node);
            if e.pages.len() >= MAX_PAGES {
                e.pages.pop_front();
            }
            e.pages.push_back(Page { document, body: node.clone(), above });
        }
        // What its next change is told from: its text as the user comes to it.
        if !self.is_followed(node) {
            if let Some(now) = self.told_now(node).await {
                self.edited_pages().told = Some((node.clone(), now));
            }
        }
        true
    }

    /// What the text of `n` is where the page says nothing else of it: edited or only read.
    async fn is_edited(&self, n: &NodeId) -> bool {
        let said: AxResult<HashMap<String, String>> = self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetDefaultAttributes", &()).await;
        said.is_ok_and(|a| a.get("editable").is_some_and(|v| v == "true"))
    }

    /// The same of what is in a page: true for its text, not for a field of its own in a page that is only read.
    async fn is_edited_text(&self, n: &NodeId) -> bool {
        let (edited, states) = tokio::join!(self.is_edited(n), self.live_states(n));
        edited && states.is_ok_and(|s| !s.contains(State::Focusable))
    }

    /// What is above the body of an edited page: what its page is in, since it stands for the page.
    pub(super) fn above_edited_page(&self, node: &NodeId) -> Option<NodeId> {
        self.edited_pages().pages.iter().find(|p| p.body == *node).and_then(|p| p.above.clone())
    }

    /// What `root`, a box, has the focus for: what has it in the page inside, that page, or the
    /// body of one that is edited. `None` for a box with anything else in it.
    pub(super) async fn page_inside(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        let mut at = root.clone();
        for _ in 0..MAX_BOXES {
            let count = self.caller.property(&at.app, &at.path, IFACE_ACCESSIBLE, "ChildCount").await?;
            if i32::try_from(count) != Ok(1) {
                return Ok(None);
            }
            let child: ObjRef = self.caller.call(&at.app, &at.path, IFACE_ACCESSIBLE, "GetChildAtIndex", &(0i32,)).await?;
            let Some(child) = self.node_of(&child) else { return Ok(None) };
            match self.raw_role(&child).await? {
                raw::DOCUMENT_WEB => return Ok(self.body_or_page(child).await),
                raw::FILLER | raw::PANEL | raw::SCROLL_PANE => at = child,
                _ => return Ok(None),
            }
        }
        Ok(None)
    }

    async fn body_or_page(&self, document: NodeId) -> Option<NodeId> {
        let known = self.edited_pages().pages.iter().find(|p| p.document == document).map(|p| p.body.clone());
        if let Some(body) = known {
            if self.is_edited(&body).await {
                return Some(body);
            }
            self.edited_pages().pages.retain(|p| p.body != body);
        }
        let (states, children) = tokio::join!(self.live_states(&document), self.children(&document));
        let children: Vec<NodeId> = children.ok()?.into_iter().take(MAX_ASKED).collect();
        let focused = states.is_ok_and(|s| s.contains(State::Focused));
        if focused {
            // A page that has the focus and does not answer what has it in it is left to its box.
            let inside = self.matching_now(&document, &[], &[State::Focused as u32], &[], 2).await.ok()?;
            if let Some(inside) = inside.into_iter().find(|n| *n != document) {
                return Some(inside);
            }
        }
        if !join_all(children.iter().map(|c| self.is_edited_text(c))).await.contains(&true) {
            // Only read, whether it says that it has the focus or not (it does not until something
            // in it had it). One with nothing in it has nothing to come to.
            return (!children.is_empty()).then_some(document);
        }
        match focused {
            true => self.name_body(&document).await,
            false => None,
        }
    }

    /// Have the page name its body. Given the focus it has, WebKitGTK reports what had it, which
    /// is the body; the caret and what is selected stay where they are.
    async fn name_body(&self, document: &NodeId) -> Option<NodeId> {
        {
            let mut e = self.edited_pages();
            (e.looked_for, e.named) = (Some((document.app.clone(), Instant::now() + NAMED_WITHIN)), None);
        }
        let _: AxResult<bool> = self.caller.call(&document.app, &document.path, geometry::IFACE_COMPONENT, "GrabFocus", &()).await;
        let named = async {
            loop {
                if let Some(named) = self.edited_pages().named.take() {
                    return named;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let named = tokio::time::timeout(NAMED_WITHIN, named).await.ok();
        self.edited_pages().looked_for = None;
        let named = named?;
        tracing::debug!("a page of WebKitGTK named its body");
        // Read, it is remembered as the body of its page.
        let read = self.base(&named).await;
        self.is_edited_page(&named, read.role.as_ref().ok(), read.attributes.as_ref().ok(), read.parent.as_ref().ok()).await.then_some(named)
    }

    /// An object lost the focus. True when it is the body looked for, which has the focus still.
    pub(crate) fn body_named(&self, bus: &str, path: &str) -> bool {
        let wanted = self.edited_pages().looked_for.take_if(|(app, until)| &**app == bus || *until < Instant::now());
        let found = wanted.is_some_and(|(app, until)| &*app == bus && until >= Instant::now());
        if found {
            let named = self.node(bus, path);
            self.edited_pages().named = Some(named);
        }
        found
    }

    /// The body whose text is followed, when it is an edited page's.
    pub(crate) fn followed_edited_page(&self) -> Option<NodeId> {
        let bodies: Vec<NodeId> = self.edited_pages().pages.iter().map(|p| p.body.clone()).collect();
        bodies.into_iter().find(|body| self.is_followed(body))
    }

    /// True when a text report of the application `bus` is of the edited page that is followed.
    pub(crate) fn is_of_edited_page(&self, bus: &str) -> bool {
        self.followed_edited_page().is_some_and(|body| &*body.app == bus)
    }

    async fn told_now(&self, body: &NodeId) -> Option<Told> {
        let (state, text) = tokio::join!(self.text_state(body), self.text_range(body, 0, -1));
        let (state, text) = (state.ok()?, text.ok()?);
        Some(Told::of(&text, &state))
    }

    /// What reports from the page say, as those of its body: what differs from what was told last.
    /// None at all: looked at once more, a moment after the last of them.
    pub(super) async fn edited_page_said(&self, body: &NodeId, batch: &[Inside]) -> Vec<(EventKind, Instant)> {
        let began = Instant::now();
        let Some(now) = self.told_now(body).await else { return Vec::new() };
        tracing::debug!(reports = batch.len(), characters = now.text.len(), took = ?began.elapsed(), "page edited as a whole looked at");
        let before = self.edited_pages().told.replace((body.clone(), now.clone())).filter(|(of, _)| of == body).map(|(_, told)| told);
        let at = batch.iter().map(Inside::arrival).min().unwrap_or_else(Instant::now);
        let mut e = self.edited_pages();
        differences(body, before.as_ref(), &now, batch, at, &mut e.looked)
    }

    /// A key was pressed in the page: the next report of its caret is of that key.
    pub(super) fn edited_page_key_came(&self) {
        self.edited_pages().looked = None;
    }

    /// Forget the pages of an application that ended, and the text of a message written there.
    pub(super) fn forget_edited_pages_of(&self, bus: &str) {
        let mut e = self.edited_pages();
        e.pages.retain(|p| &*p.document.app != bus);
        if e.told.as_ref().is_some_and(|(body, _)| &*body.app == bus) {
            e.told = None;
        }
    }
}

/// `looked`: where a look found the caret since the last key, when its report is still to come.
fn differences(
    body: &NodeId,
    before: Option<&Told>,
    now: &Told,
    batch: &[Inside],
    at: Instant,
    looked: &mut Option<i32>,
) -> Vec<(EventKind, Instant)> {
    let mut said = match before {
        Some(before) if before.text != now.text => text_changes(body, &before.text, &now.text, Some(now.caret), at),
        _ => Vec::new(),
    };
    let moved = before.is_none_or(|b| b.caret != now.caret);
    // The caret was told where it is, and now the page reports it too: once is enough. At the end
    // of the text a key moves nothing, and is reported all the same.
    let reported = batch.iter().any(|r| matches!(r, Inside::Caret { .. }));
    let known = reported && !moved && looked.take() == Some(now.caret);
    if moved && batch.is_empty() {
        *looked = Some(now.caret);
    }
    if moved || !said.is_empty() || (reported && !known) {
        said.push((EventKind::CaretMoved { node: body.clone(), offset: now.caret }, at));
    }
    if before.is_some_and(|b| b.selection != now.selection) || batch.iter().any(|r| matches!(r, Inside::Selection(_))) {
        said.push((EventKind::SelectionChanged(body.clone()), at));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body() -> NodeId {
        NodeId { app: ":1.7".into(), path: "/body".into(), generation: 0 }
    }

    fn told(text: &str, caret: i32, selection: Option<(i32, i32)>) -> Told {
        Told::of(text, &TextState { caret, length: 0, selection })
    }

    /// What is said of a change, without when: "+2:1" for one character put in at 2, "-" for one removed.
    fn said(before: Option<&Told>, now: &Told, batch: &[Inside]) -> Vec<String> {
        said_after(before, now, batch, &mut None)
    }

    fn said_after(before: Option<&Told>, now: &Told, batch: &[Inside], looked: &mut Option<i32>) -> Vec<String> {
        differences(&body(), before, now, batch, Instant::now(), looked)
            .into_iter()
            .map(|(kind, _)| match kind {
                EventKind::TextInserted { start, length, .. } => format!("+{start}:{length}"),
                EventKind::TextDeleted { start, length, .. } => format!("-{start}:{length}"),
                EventKind::CaretMoved { offset, .. } => format!("caret {offset}"),
                EventKind::SelectionChanged(_) => "selection".into(),
                other => format!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn what_was_typed_and_removed_is_told_by_the_difference() {
        let caret = [Inside::Caret { path: "/p".into(), offset: 0, arrival: Instant::now() }];
        assert_eq!(said(Some(&told("Hel", 3, None)), &told("Hell", 4, None), &caret), ["+3:1", "caret 4"]);
        assert_eq!(said(Some(&told("Hell", 4, None)), &told("Hel", 3, None), &[]), ["-3:1", "caret 3"]);
        // Typed over what was selected.
        assert_eq!(said(Some(&told("One two", 7, Some((4, 7)))), &told("One x", 5, None), &[]), ["-4:3", "+4:1", "caret 5", "selection"]);
        // A look that finds nothing new says nothing; a report does, though the caret is where it was.
        assert_eq!(said(Some(&told("Hel", 3, None)), &told("Hel", 3, None), &[]), Vec::<String>::new());
        assert_eq!(said(Some(&told("Hel", 3, None)), &told("Hel", 3, None), &caret), ["caret 3"]);
        // Not known before: only where the caret is.
        assert_eq!(said(None, &told("Hel", 3, None), &caret), ["caret 3"]);
    }

    #[test]
    fn a_caret_a_look_found_first_is_not_told_again_when_the_page_reports_it() {
        let caret = [Inside::Caret { path: "/p".into(), offset: 0, arrival: Instant::now() }];
        let (before, now, mut looked) = (told("One two", 0, None), told("One two", 3, None), None);
        assert_eq!(said_after(Some(&before), &now, &[], &mut looked), ["caret 3"]);
        assert_eq!(said_after(Some(&now), &now, &caret, &mut looked), Vec::<String>::new());
        // The next key moves nothing, as at the end of the text: its report is told.
        assert_eq!(said_after(Some(&now), &now, &caret, &mut looked), ["caret 3"]);
        // Told by the report first, and by no look after it.
        assert_eq!(said_after(Some(&before), &now, &caret, &mut looked), ["caret 3"]);
        assert_eq!((said_after(Some(&now), &now, &[], &mut looked), looked), (Vec::new(), None));
    }

    #[test]
    fn the_line_break_that_comes_and_goes_at_the_end_is_not_typed() {
        assert_eq!(said(Some(&told("", 0, None)), &told("H\n", 1, None), &[]), ["+0:1", "caret 1"]);
        assert_eq!(said(Some(&told("Hello\n", 5, None)), &told("Hello", 5, None), &[]), Vec::<String>::new());
        // One that was typed is: the caret is after it.
        assert_eq!(said(Some(&told("Hello\n", 5, None)), &told("Hello\n", 6, None), &[]), ["+5:1", "caret 6"]);
        // Backspace there and Left there read the same in the page: told as removed for both, of
        // which the core says something for Backspace alone.
        assert_eq!(said(Some(&told("Hello\n", 6, None)), &told("Hello\n", 5, None), &[]), ["-5:1", "caret 5"]);
    }
}
