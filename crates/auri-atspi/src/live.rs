//! Live regions of web pages: what a change of one says, as NVDA says it
//! (its in-process hook for browsers on Windows), done here over AT-SPI.
//!
//! A browser says that a region is live only in the object attributes it
//! puts on every object inside one: `container-live` (polite, assertive),
//! `container-atomic`, `container-relevant` and `container-busy`. A change
//! is reported as text inserted into an object of the region: the new
//! characters, and a placeholder for each new element. What the change says
//! is taken from that report, as NVDA takes it: read later from the page,
//! the text may already have changed again. Each new element is found
//! through the link at its offset and read whole. A region that stops being
//! busy is said whole, as Orca says it; a name that changes in a region is
//! said, as NVDA says it.
//!
//! The reading is done here, one change after the other in the order they
//! came, and not by the state owner: a page that adds fifty messages at once
//! must not keep a key from being answered. What is found is passed on as
//! an announcement.

use super::document::raw;
use super::*;
use crate::PlatformCounters;
use auri_ax::{AxEvent, EventKind, OBJECT_CHAR};
use std::future::Future;
use std::pin::Pin;
use tokio::sync::mpsc;

/// Politeness values that make a region live; "rude" is an old word for assertive.
const LIVE: [&str; 3] = ["polite", "assertive", "rude"];
/// Objects read at most for one change, so that a large insertion cannot hold Auri.
const MAX_OBJECTS: usize = 300;
/// Characters said at most for one change, as an announcement is said.
pub(crate) const MAX_CHARS: usize = 1000;
/// Objects above one that are looked at at most, for its region or its document.
const MAX_DEPTH: usize = 64;
/// Characters of one object's text read at most.
const MAX_TEXT: usize = 200_000;
/// Changes waiting to be read at most; more are dropped.
const MAX_WAITING: usize = 128;
/// Changes that came at one moment are looked at together: how long the next of them is waited for, how
/// many are taken, and how far above a changed object another change is looked for.
const TOGETHER_GAP: Duration = Duration::from_millis(12);
const MAX_TOGETHER: usize = 32;
const MAX_ABOVE: usize = 6;
/// Elements put in at one moment that are looked up at most.
const MAX_PUT_IN: usize = 16;

/// A change of an object that may be in a live region.
pub(crate) enum LiveChange {
    /// Text inserted at `start`, as the report gave it, placeholders included.
    Text { node: NodeId, start: i32, text: String },
    /// Its name or description changed.
    Named(NodeId),
    /// A window of a chat program came: that of a conversation somebody has begun.
    Opened(NodeId),
    /// It stopped being busy: a region is said whole once it is done.
    Settled(NodeId),
}

impl LiveChange {
    fn node(&self) -> &NodeId {
        match self {
            LiveChange::Text { node, .. } | LiveChange::Named(node) | LiveChange::Opened(node) | LiveChange::Settled(node) => node,
        }
    }
}

/// Which changes of a region are worth saying (`aria-relevant`): additions
/// and changes of text by default, everything for "all".
fn relevant(value: Option<&str>) -> (bool, bool) {
    match value {
        None | Some("all") => (true, true),
        Some(value) => (value.contains("additions") || value.contains("all"), value.contains("text") || value.contains("all")),
    }
}

/// What the objects of a change say, put together as NVDA puts it together.
#[derive(Default)]
struct Gathered {
    text: String,
    objects: usize,
}

impl Gathered {
    fn said(&self) -> String {
        let words: Vec<&str> = self.text.split_whitespace().collect();
        words.join(" ").chars().take(MAX_CHARS).collect()
    }

    fn full(&self) -> bool {
        self.objects >= MAX_OBJECTS || self.text.len() > MAX_CHARS * 4
    }
}

/// The reader of changes: takes them in the order they came, and passes on
/// what each says as an announcement through `sink`.
pub(crate) fn spawn_reader(
    provider: Arc<AtspiProvider>,
    sink: Arc<dyn Fn(AxEvent) + Send + Sync>,
    counters: Arc<PlatformCounters>,
) -> mpsc::Sender<LiveChange> {
    let (tx, mut rx) = mpsc::channel::<LiveChange>(MAX_WAITING);
    tokio::spawn(async move {
        // The page browse mode is in is taken as it is when a change comes, not after the wait for the
        // others: a page that is still being built when its change comes says nothing of it.
        let browsed = |provider: &AtspiProvider| provider.page().as_ref().map(|p| p.document.clone());
        let mut conversations = chat::Conversations::default();
        while let Some(first) = rx.recv().await {
            let mut pages = vec![browsed(&provider)];
            let mut together = vec![first];
            while together.len() < MAX_TOGETHER {
                match tokio::time::timeout(TOGETHER_GAP, rx.recv()).await {
                    Ok(Some(next)) => {
                        pages.push(browsed(&provider));
                        together.push(next);
                    }
                    _ => break,
                }
            }
            let covered = provider.said_by_another(&together).await;
            for ((change, covered), page) in together.iter().zip(covered).zip(pages) {
                let said = match change {
                    _ if covered => None,
                    LiveChange::Text { node, start, text } if provider.is_chat_program(&node.app) => {
                        provider.chat_said(&mut conversations, node, *start, text).await.map(|said| (said, false))
                    }
                    LiveChange::Opened(window) => provider.conversation_opened(window).await.map(|said| (said, false)),
                    _ => provider.live_said(change, page).await,
                };
                match said {
                    Some((text, assertive)) => {
                        counters.forwarded.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        sink(AxEvent::now(EventKind::Announcement { node: change.node().clone(), text, assertive, live: true }));
                    }
                    None => {
                        counters.discarded.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            }
        }
    });
    tx
}

impl AtspiProvider {
    /// True when the application `bus` is a browser whose pages may have live regions.
    pub(crate) fn is_web_app(&self, bus: &str) -> bool {
        self.apps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(bus)
            .is_some_and(|a| matches!(a.toolkit, Toolkit::Chromium | Toolkit::Gecko))
    }

    /// For each of the changes that came at one moment: whether another of them says it. An element put
    /// into a region is reported as new in the object it was put into, and its own text, and that of every
    /// element inside it, as text put into each of them, in no order that can be relied on: the object
    /// that got the new element says all of it, in the order of the page. Only what lies in an element
    /// that is said so is left to it: a change of something that was there already is said by itself,
    /// and so is everything where the region does not want what is added to it said.
    async fn said_by_another(&self, together: &[LiveChange]) -> Vec<bool> {
        let mut covered = vec![false; together.len()];
        if together.len() < 2 {
            return covered;
        }
        // The elements put in, of every change that says the elements put into its object.
        let mut put_in: Vec<NodeId> = Vec::new();
        for change in together {
            let LiveChange::Text { node, start, text } = change else { continue };
            if !text.contains(OBJECT_CHAR) || put_in.len() >= MAX_PUT_IN {
                continue;
            }
            let Ok(attributes) = self.attributes(node).await else { continue };
            if !relevant(attributes.get("container-relevant").map(String::as_str)).0 {
                continue;
            }
            for (i, _) in text.chars().enumerate().filter(|(_, c)| *c == OBJECT_CHAR).take(MAX_PUT_IN - put_in.len()) {
                let offset = start.saturating_add(i32::try_from(i).unwrap_or(i32::MAX));
                if let Some(child) = self.link_at(node, offset).await {
                    put_in.push(child);
                }
            }
        }
        if put_in.is_empty() {
            return covered;
        }
        for (i, change) in together.iter().enumerate() {
            if !matches!(change, LiveChange::Text { .. }) {
                continue;
            }
            let mut current = change.node().clone();
            for _ in 0..MAX_ABOVE {
                if put_in.contains(&current) {
                    covered[i] = true;
                    break;
                }
                match self.parent_of(&current).await {
                    Ok(Some(parent)) => current = parent,
                    _ => break,
                }
            }
        }
        covered
    }

    /// What a change says, and whether it is said before what waits, when
    /// it is a change of a live region of the page browse mode is in that
    /// the page wants said.
    async fn live_said(&self, change: &LiveChange, browsed: Option<NodeId>) -> Option<(String, bool)> {
        let node = change.node();
        let attributes = self.attributes(node).await.ok()?;
        let politeness = attributes.get("container-live").or_else(|| attributes.get("live")).filter(|p| LIVE.contains(&p.as_str()))?;
        let settled = matches!(change, LiveChange::Settled(_));
        // A region being changed says so; it is said once it is done.
        if !settled && attributes.get("container-busy").is_some_and(|b| b == "true") {
            return None;
        }
        // Typing into a field an author marked live would be read back as it
        // is typed; and a password field is never read.
        let protected = !matches!(self.raw_role(node).await, Ok(r) if r != raw::PASSWORD_TEXT);
        if protected || self.states(node).await.ok()?.contains(State::Editable) {
            return None;
        }
        let (additions, text) = relevant(attributes.get("container-relevant").map(String::as_str));
        if !(additions || text) || !self.in_page_browsed(node, browsed).await {
            return None;
        }
        let mut gathered = Gathered::default();
        match (change, self.atomic_region(node, &attributes).await) {
            // An atomic region is said whole, whatever part of it changed.
            (_, Some(region)) => self.gather(&mut gathered, &region).await,
            (LiveChange::Settled(_) | LiveChange::Opened(_), None) => self.gather(&mut gathered, node).await,
            (LiveChange::Named(_), None) if text => {
                let base = self.base(node).await;
                for said in [base.name.unwrap_or_default(), base.description.unwrap_or_default()] {
                    gathered.text.push_str(&said);
                    gathered.text.push(' ');
                }
            }
            (LiveChange::Named(_), None) => {}
            (LiveChange::Text { start, text: inserted, .. }, None) => {
                for (i, c) in inserted.chars().enumerate() {
                    if c != OBJECT_CHAR {
                        if text {
                            gathered.text.push(c);
                        }
                        continue;
                    }
                    if !additions || gathered.full() {
                        continue;
                    }
                    let offset = start.saturating_add(i32::try_from(i).unwrap_or(i32::MAX));
                    if let Some(child) = self.link_at(node, offset).await {
                        if !self.is_off(&child).await {
                            self.gather(&mut gathered, &child).await;
                        }
                    }
                }
            }
        }
        let said = gathered.said();
        (!said.is_empty()).then(|| (said, politeness != "polite"))
    }

    /// What an object of a web page says when it is read whole, as a live
    /// region is: an alert that appears is said with it.
    pub(in crate::provider) async fn page_content(&self, node: &NodeId) -> String {
        let mut gathered = Gathered::default();
        self.gather(&mut gathered, node).await;
        gathered.said()
    }

    /// The element in place of the placeholder at `offset` of the text of `node`.
    async fn link_at(&self, node: &NodeId, offset: i32) -> Option<NodeId> {
        let index: i32 = self.caller.call(&node.app, &node.path, IFACE_HYPERTEXT, "GetLinkIndex", &(offset,)).await.ok()?;
        if index < 0 {
            return None;
        }
        self.embedded(node, index).await
    }

    /// The region, or the part of one, marked atomic that `node` is in.
    async fn atomic_region(&self, node: &NodeId, attributes: &HashMap<String, String>) -> Option<NodeId> {
        let (mut current, mut attributes) = (node.clone(), attributes.clone());
        for _ in 0..MAX_DEPTH {
            if attributes.get("atomic").is_some_and(|a| a == "true") {
                return Some(current);
            }
            if attributes.get("container-atomic").is_none_or(|a| a != "true") {
                return None;
            }
            current = self.parent_of(&current).await.ok()??;
            attributes = self.attributes(&current).await.ok()?;
        }
        None
    }

    /// The outermost document `node` is in, when it is on screen and loaded.
    pub(in crate::provider) async fn page_of(&self, node: &NodeId) -> Option<NodeId> {
        let (mut current, mut page) = (node.clone(), None);
        for _ in 0..MAX_DEPTH {
            if self.raw_role(&current).await.is_ok_and(|r| r == raw::DOCUMENT_WEB) {
                page = Some(current.clone());
            }
            match self.parent_of(&current).await {
                Ok(Some(parent)) => current = parent,
                _ => break,
            }
        }
        let page = page?;
        let states = self.live_states(&page).await.ok()?;
        (states.contains(State::Showing) && !states.contains(State::Busy)).then_some(page)
    }

    /// True when `node` is in the page browse mode is in, of the window the
    /// user is in, which also holds while the focus is in the browser's own
    /// controls, as NVDA has it. Not in a tab behind another, another window
    /// of the same browser, or a page that is built before browse mode
    /// comes to it.
    async fn in_page_browsed(&self, node: &NodeId, browsed: Option<NodeId>) -> bool {
        let Some(browsed) = browsed else { return false };
        if browsed.app != node.app {
            return false;
        }
        match (self.page_of(node).await, self.page_of(&browsed).await) {
            (Some(page), Some(browsed)) => page == browsed,
            _ => false,
        }
    }

    /// True for something the page marked as not live, inside a live region.
    async fn is_off(&self, node: &NodeId) -> bool {
        self.attributes(node).await.is_ok_and(|a| a.get("live").is_some_and(|l| l == "off"))
    }

    /// What `node` says: its text with each element in it read in its
    /// place, or what is inside it, or else its name and description. Never
    /// the text of a password field, nor of what may be one: an object whose
    /// role does not come counts as one.
    fn gather<'a>(&'a self, gathered: &'a mut Gathered, node: &'a NodeId) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            if gathered.full() {
                return;
            }
            gathered.objects += 1;
            let before = gathered.text.len();
            let protected = !matches!(self.raw_role(node).await, Ok(r) if r != raw::PASSWORD_TEXT);
            let text = if protected { None } else { self.whole_text(node, MAX_TEXT).await };
            match text {
                Some((text, _)) => {
                    let mut index = 0;
                    for c in text.chars() {
                        if c != OBJECT_CHAR {
                            gathered.text.push(c);
                            continue;
                        }
                        if gathered.full() {
                            break;
                        }
                        if let Some(child) = self.embedded(node, index).await {
                            if !self.is_off(&child).await {
                                self.gather(gathered, &child).await;
                            }
                        }
                        index += 1;
                    }
                    gathered.text.push(' ');
                }
                None if !protected => {
                    for child in self.children(node).await.unwrap_or_default().into_iter().take(MAX_OBJECTS) {
                        if gathered.full() {
                            break;
                        }
                        if !self.is_off(&child).await {
                            self.gather(gathered, &child).await;
                        }
                    }
                }
                None => {}
            }
            if gathered.text[before..].trim().is_empty() {
                gathered.text.truncate(before);
                let base = self.base(node).await;
                for said in [base.name.unwrap_or_default(), base.description.unwrap_or_default()] {
                    if !said.replace(OBJECT_CHAR, "").trim().is_empty() {
                        gathered.text.push_str(&said);
                        gathered.text.push(' ');
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_region_wants_said() {
        assert_eq!(relevant(None), (true, true));
        assert_eq!(relevant(Some("all")), (true, true));
        assert_eq!(relevant(Some("additions")), (true, false));
        assert_eq!(relevant(Some("additions text")), (true, true));
        assert_eq!(relevant(Some("removals")), (false, false));
    }

    #[test]
    fn what_is_said_is_one_line_and_bounded() {
        let mut g = Gathered::default();
        g.text.push_str("Ada:  hello\n there ");
        assert_eq!(g.said(), "Ada: hello there");
        g.text = "x ".repeat(3000);
        assert_eq!(g.said().chars().count(), MAX_CHARS);
    }
}
