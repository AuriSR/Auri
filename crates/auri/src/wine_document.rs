//! A copy of a document of a Windows program's (a page of a browser's), for
//! browse mode: its objects as the host copies them (`wine/doc.h`), made in
//! the program when the host's library is there and kept here, so that the
//! many small questions of browse mode (`wine_pieces.rs`) are answered at
//! once. What changes in the program marks its copies; one marked is made
//! anew when next asked about, not more often than [`FRESH_FOR`].

use crate::wine_access::{node, parts, Ask, Reader, WineAccess};
use auri_ax::{AxError, AxResult, Current, NodeId, PagePart, Role, StateSet};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a copy is used though the program said something changed: pages that change all the time are copied
/// that often at most.
const FRESH_FOR: Duration = Duration::from_millis(400);
/// How long the host may take for one part of a copy: the first makes it.
const COPY_ANSWER: Duration = Duration::from_secs(20);
/// How long a whole copy may take, in however many parts it comes: it is made on the state owner, whose
/// heartbeat the watchdog takes as stale after 5 seconds (`systemd_notify.rs`), so well below that.
pub(crate) const COPY_WHOLE: Duration = Duration::from_secs(4);
/// What a copy holds at most, as the host bounds it (`wine/doc.h`: `DOC_MOST_NODES`, `DOC_ROOM`, `DOC_MOST_DEPTH`):
/// a host that sends more is not Auri's, and its copy is not read.
const MOST_RECORDS: u32 = 50_000;
const MOST_BYTES: usize = 24 * 1024 * 1024;
const MOST_DEPTH: usize = 64;
/// Copies kept at once.
const MOST_KEPT: usize = 4;

/// One object of a copy.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: NodeId,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// Where it stands in its parent's text, in UTF-16 units as the program counts them.
    pub offset: Option<u32>,
    pub role: Role,
    pub states: StateSet,
    pub level: Option<u32>,
    pub position: Option<(u32, u32)>,
    /// Of a table's cell: row, column, rows and columns it covers.
    pub cell: Option<(i32, i32, i32, i32)>,
    pub name: String,
    pub value: String,
    pub description: String,
    pub attributes: HashMap<String, String>,
    pub text: Vec<char>,
    pub target: Option<String>,
    pub page_part: Option<PagePart>,
    pub current: Option<Current>,
}

/// A copy of a document: its objects in the order of the document, the document first.
#[derive(Debug, Default)]
pub struct Page {
    pub items: Vec<Item>,
    pub index: HashMap<NodeId, usize>,
    /// One past the last object inside each.
    pub end: Vec<usize>,
    /// The pieces read, in order, and the piece each object is (or is in).
    pub stops: Vec<usize>,
    pub piece: Vec<Option<usize>>,
    /// The copy stopped at a bound before the document's end.
    pub cut: bool,
}

struct Kept {
    page: Arc<Page>,
    made: Instant,
    /// Last read: the copy read longest ago is the one let go of.
    used: Instant,
    changed: bool,
}

/// A cell's place and span in its table, at most.
const MOST_SPAN: i32 = 65_535;
/// Documents whose objects the host told of by their records, remembered at most.
const MOST_TOLD: usize = 64;

/// The copies kept, by document; one is made at a time.
#[derive(Default)]
pub struct Pages {
    kept: Mutex<HashMap<NodeId, Kept>>,
    making: tokio::sync::Mutex<()>,
    /// Counted at every change told and every copy marked stale: a copy made while one came is kept as marked.
    changes: AtomicU64,
    stales: AtomicU64,
    /// The document of each scope its objects are named in, by application: an object of a copy no longer kept
    /// (let go of, or Auri started anew while the program kept its records) has its copy made again.
    told: Mutex<HashMap<(String, u32), NodeId>>,
}

impl Pages {
    fn kept(&self) -> std::sync::MutexGuard<'_, HashMap<NodeId, Kept>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Something changed in the application `app`: its copies are made anew when next asked about.
    pub fn changed(&self, app: &str) {
        self.changes.fetch_add(1, Ordering::SeqCst);
        self.kept().iter_mut().filter(|(d, _)| &*d.app == app).for_each(|(_, k)| k.changed = true);
    }

    /// The application `app` is gone: nothing of it is kept.
    pub fn forget(&self, app: &str) {
        self.kept().retain(|d, _| &*d.app != app);
    }

    /// Something changed in `document` that its copy is read for at once (the state of the object that has the focus):
    /// the copy is made anew when next asked about, however lately it was made.
    pub fn stale(&self, document: &NodeId) {
        self.stales.fetch_add(1, Ordering::SeqCst);
        if let Some(k) = self.kept().get_mut(document) {
            k.changed = true;
            k.made = Instant::now().checked_sub(FRESH_FOR).unwrap_or(k.made);
        }
    }

    /// The copy of `document` is dropped, to be made again.
    pub fn drop_copy(&self, document: &NodeId) {
        self.changes.fetch_add(1, Ordering::SeqCst);
        self.kept().remove(document);
    }

    fn usable(&self, document: &NodeId) -> Option<Arc<Page>> {
        let mut kept = self.kept();
        let k = kept.get_mut(document)?;
        k.used = Instant::now();
        (!k.changed || k.made.elapsed() < FRESH_FOR).then(|| k.page.clone())
    }

    /// The copy of the document that `node` is in, kept: the one of those kept that holds it.
    pub fn holding(&self, node: &NodeId) -> Option<(NodeId, Arc<Page>)> {
        let mut kept = self.kept();
        let (document, k) = kept.iter_mut().find(|(_, k)| k.page.index.contains_key(node))?;
        k.used = Instant::now();
        Some((document.clone(), k.page.clone()))
    }

    /// `document`'s objects are told of, or copied, by names made of its scope.
    pub fn document_told(&self, document: &NodeId) {
        let Some((_, _, window, item)) = parts(document) else { return };
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if told.len() >= MOST_TOLD {
            told.clear();
        }
        told.insert((document.app.to_string(), scope(window, item)), document.clone());
    }

    /// The document of an object of a copy named by its scope (none kept holds it).
    pub fn document_of(&self, node: &NodeId) -> Option<NodeId> {
        let (_, _, _, item) = parts(node)?;
        let scope = u32::try_from(item.checked_neg()? >> 32).ok()?;
        self.told.lock().unwrap_or_else(PoisonError::into_inner).get(&(node.app.to_string(), scope)).cloned()
    }

    fn marks(&self) -> (u64, u64) {
        (self.changes.load(Ordering::SeqCst), self.stales.load(Ordering::SeqCst))
    }
}

/// A copy being made: when it is given up after the program was asked for it (the asking dropped, a part not
/// answered), the copy kept before is dropped too, as the program's records are now the new walk's.
struct Making<'a> {
    pages: &'a Pages,
    document: &'a NodeId,
    done: bool,
}

impl Drop for Making<'_> {
    fn drop(&mut self) {
        if !self.done {
            self.pages.drop_copy(self.document);
        }
    }
}

impl WineAccess {
    /// The copy of `document`: kept, or made.
    pub async fn page(&self, document: &NodeId) -> AxResult<Arc<Page>> {
        // Below a lock screen a copy made before is withheld as the program is.
        if self.locked() {
            return Err(AxError::Gone);
        }
        if let Some(page) = self.pages.usable(document) {
            return Ok(page);
        }
        let _making = self.pages.making.lock().await;
        if let Some(page) = self.pages.usable(document) {
            return Ok(page);
        }
        let before = self.pages.marks();
        let mut making = Making { pages: &self.pages, document, done: false };
        let page = Arc::new(self.copy(document).await?);
        making.done = true;
        self.pages.document_told(document);
        // What changed while it was made is not in it.
        let (changes, stales) = self.pages.marks();
        let (changed, stale) = (changes != before.0, stales != before.1);
        let now = Instant::now();
        let made = if stale { now.checked_sub(FRESH_FOR).unwrap_or(now) } else { now };
        let mut kept = self.pages.kept();
        if kept.len() >= MOST_KEPT && !kept.contains_key(document) {
            if let Some(oldest) = kept.iter().min_by_key(|(_, k)| k.used).map(|(d, _)| d.clone()) {
                kept.remove(&oldest);
            }
        }
        kept.insert(document.clone(), Kept { page: page.clone(), made, used: now, changed: changed || stale });
        Ok(page)
    }

    /// The copy as the host makes it, asked for a frame at a time.
    async fn copy(&self, document: &NodeId) -> AxResult<Page> {
        let (link, pid, window, item) = parts(document).ok_or(AxError::Gone)?;
        let mut records: Vec<u8> = Vec::new();
        let (mut have, mut cut, mut in_program) = (0u32, false, false);
        let deadline = tokio::time::Instant::now() + COPY_WHOLE;
        loop {
            let within = deadline.saturating_duration_since(tokio::time::Instant::now()).min(COPY_ANSWER);
            if within.is_zero() {
                return Err(AxError::Unresponsive);
            }
            let body = self.ask_link_within(link, Ask::Document, window, item, have.to_le_bytes().to_vec(), within).await?;
            let mut r = Reader(&body);
            let (Some(total), Some(first), Some(count), Some(stopped)) = (r.u32(), r.u32(), r.u32(), r.u8()) else { return Err(AxError::Gone) };
            // Each part follows the last and brings some of what is left, no more than a copy holds.
            if total > MOST_RECORDS || first != have || have < total && (count == 0 || count > total - have) {
                return Err(AxError::Gone);
            }
            let more = body.get(13..).unwrap_or_default();
            if records.len() + more.len() > MOST_BYTES {
                return Err(AxError::Gone);
            }
            records.extend_from_slice(more);
            have = have.checked_add(count).ok_or(AxError::Gone)?;
            cut |= stopped & 1 != 0;
            in_program |= stopped & 2 != 0;
            if have >= total {
                break;
            }
        }
        let mut page = parse(&records, scope(window, item), |window, item| node(link, pid, window, item)).ok_or(AxError::Gone)?;
        tracing::debug!(objects = page.items.len(), cut, in_program, "a Windows program's document copied");
        page.cut |= cut;
        // The first is the document as it was asked about.
        if let Some(first) = page.items.first_mut() {
            first.id = document.clone();
        }
        Ok(crate::wine_pieces::laid_out(page))
    }
}

/// What tells the copies of one program's documents apart in the names of their objects that have none of their
/// own: 31 bits of the document's own name.
fn scope(window: u64, item: i64) -> u32 {
    let hash = [window, item as u64].iter().flat_map(|n| n.to_le_bytes()).fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    hash & 0x7fff_ffff
}

/// The name of the object at `at` of a copy that has no name of its own, which the host knows nothing of: window 0,
/// an item below 0 made of the copy's scope and the object's place.
fn unnamed(scope: u32, at: usize) -> i64 {
    -((i64::from(scope) << 32) | (at as i64 + 1))
}

/// What the host is asked about an object of a copy as: its record in the copy (the place its [`unnamed`] name is
/// made of) after this tag, of its document's window (`wine/access.h`, `ACCESS_COPY_TAG`).
pub const COPY_TAG: i64 = (0xc000_0000_u64 << 32) as i64;

/// The host's name of the object of a copy named `item` by [`unnamed`]: [`COPY_TAG`] and its record.
pub fn copy_record(item: i64) -> Option<i64> {
    let at = (item.checked_neg()? & 0xffff_ffff) - 1;
    (item < 0 && at >= 0).then_some(COPY_TAG | at)
}

/// The name Auri has for an object the host tells of by [`COPY_TAG`] and its record in the copy of the document of
/// `window` (a page of MSHTML's, whose objects only the program knows): the document itself for its first record,
/// else the record's own [`unnamed`] name. None for an object of any other name.
pub fn copied_object(window: u64, item: i64) -> Option<(u64, i64)> {
    if (item as u64) >> 32 != COPY_TAG as u64 >> 32 {
        return None;
    }
    let record = (item & 0xffff_ffff) as usize;
    Some(if record == 0 { (window, 0) } else { (0, unnamed(scope(window, 0), record)) })
}

/// The records of a copy (`wine/doc.h`), each object named by `name` (an object without a name of its own by its
/// place in the copy and the copy's `scope`). The document's own text, when it has words of its own beside its
/// objects, is a paragraph apart (`text_apart`), and so are the words of any object beside the blocks it holds
/// (`wine_runs`).
pub fn parse(mut records: &[u8], scope: u32, name: impl Fn(u64, i64) -> NodeId) -> Option<Page> {
    let mut page = Page::default();
    // How deep each object is: a copy deeper, or of more objects, than the host makes one is cut there.
    let mut depths: Vec<usize> = Vec::new();
    while !records.is_empty() {
        let mut r = Reader(records);
        let (window, item) = r.object()?;
        let (parent, offset) = (r.i32()?, r.i32()?);
        let (role, bits, level, position, count) = (r.u8()?, r.u32()?, r.u16()?, r.u32()?, r.u32()?);
        let cell = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
        let (name_text, value, description, attributes, text, target) = (r.text()?, r.text()?, r.text()?, r.text()?, r.text()?, r.text()?);
        let consumed = records.len() - r.0.len();
        records = &records[consumed..];
        let at = page.items.len();
        let id = if window == 0 { name(0, unnamed(scope, at)) } else { name(window, item) };
        let role = crate::wine_objects::role(role);
        let attributes = crate::wine_ia2::attributes(&attributes);
        let mut read = auri_ax::Snapshot { role: Some(role), ..auri_ax::Snapshot::default() };
        crate::wine_ia2::apply(&mut read, &attributes);
        let parent = usize::try_from(parent).ok().filter(|p| *p < at);
        let depth = parent.map_or(0, |p| depths[p] + 1);
        if depth > MOST_DEPTH || at >= MOST_RECORDS as usize {
            page.cut = true;
            break;
        }
        depths.push(depth);
        if let Some(p) = parent {
            page.items[p].children.push(at);
        }
        page.index.insert(id.clone(), at);
        page.items.push(Item {
            id,
            parent,
            children: Vec::new(),
            offset: u32::try_from(offset).ok(),
            role,
            states: crate::wine_objects::states(bits).normalized(role),
            level: (level > 0).then_some(u32::from(level)),
            position: (position > 0 && count > 0).then_some((position, count)),
            // A program's spans are bounded, so that a cell's last row and column are counted without overflow.
            cell: (cell.0 >= 0 && cell.1 >= 0).then_some((
                cell.0.min(MOST_SPAN),
                cell.1.min(MOST_SPAN),
                cell.2.clamp(1, MOST_SPAN),
                cell.3.clamp(1, MOST_SPAN),
            )),
            name: name_text,
            value,
            description,
            attributes,
            text: text.chars().collect(),
            target: (!target.is_empty()).then_some(target),
            page_part: read.page_part,
            current: read.current,
        });
    }
    let apart = name(0, unnamed(scope, page.items.len()));
    text_apart(&mut page, apart);
    // Named past every record and the document's words apart.
    let mut next = page.items.len() + 1;
    crate::wine_runs::runs_apart(&mut page, || {
        next += 1;
        name(0, unnamed(scope, next - 1))
    });
    Some(page)
}

/// The document's words, when it has some of its own beside its objects (a page of plain text, its links in it), in
/// a paragraph of their own that holds what the document held: browse mode reads pieces, never the document itself.
fn text_apart(page: &mut Page, id: NodeId) {
    let Some(root) = page.items.first() else { return };
    if !root.text.iter().any(|c| *c != auri_ax::OBJECT_CHAR && !c.is_whitespace()) {
        return;
    }
    let mut items = std::mem::take(&mut page.items);
    let moved = |at: usize| at + 1;
    for item in items.iter_mut().skip(1) {
        item.parent = item.parent.map(moved);
        item.children.iter_mut().for_each(|c| *c = moved(*c));
    }
    let root = &mut items[0];
    let paragraph = Item {
        id,
        parent: Some(0),
        children: root.children.iter().map(|c| moved(*c)).collect(),
        offset: Some(0),
        role: Role::Paragraph,
        states: StateSet::default(),
        level: None,
        position: None,
        cell: None,
        name: String::new(),
        value: String::new(),
        description: String::new(),
        attributes: HashMap::new(),
        text: std::mem::replace(&mut root.text, vec![auri_ax::OBJECT_CHAR]),
        target: None,
        page_part: None,
        current: None,
    };
    root.children = vec![1];
    items.insert(1, paragraph);
    page.index = items.iter().enumerate().map(|(at, item)| (item.id.clone(), at)).collect();
    page.items = items;
}

impl WineAccess {
    /// An object of a copy that the host has no name of its own for, as the program is asked about it: its
    /// document's window and its record in the copy (a page of MSHTML's, whose objects only the program knows).
    pub fn copied_place(&self, node: &NodeId) -> Option<(u64, i64)> {
        let (_, _, window, item) = crate::wine_access::parts(node)?;
        let (document, _) = (window == 0).then(|| self.pages.holding(node)).flatten()?;
        let (_, _, window, _) = crate::wine_access::parts(&document)?;
        Some((window, copy_record(item)?))
    }

    /// An object of a copy the host has no name of its own for (its window 0), read from the copy of its document,
    /// made anew first when something changed in it.
    pub async fn copied_snapshot(&self, node: &NodeId) -> Option<auri_ax::Snapshot> {
        let document = match self.pages.holding(node) {
            Some((document, _)) => document,
            None => self.pages.document_of(node)?,
        };
        let page = self.page(&document).await.ok()?;
        let at = *page.index.get(node)?;
        Some(crate::wine_pieces::snapshot_of(&page, at))
    }

    /// The copy of the document `node` is in, when one is kept: for an object the host has no name of its own for.
    pub fn kept_item(&self, node: &NodeId) -> Option<(Arc<Page>, usize)> {
        if self.locked() {
            return None;
        }
        let (_, page) = self.pages.holding(node)?;
        let at = *page.index.get(node)?;
        Some((page, at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_object_told_of_by_its_record_finds_its_document_with_no_copy_kept() {
        let pages = Pages::default();
        let document = node(3, 9, 0x40, 0);
        pages.document_told(&document);
        let (window, item) = copied_object(0x40, COPY_TAG | 12).expect("an object of the copy");
        assert_eq!(pages.document_of(&node(3, 9, window, item)), Some(document));
        // Another program's is not it.
        assert_eq!(pages.document_of(&node(3, 10, window, item)), None);
    }
}
