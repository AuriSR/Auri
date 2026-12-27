//! Where the reading was in each page, kept by the page's address, as the
//! Windows screen reader keeps it: the place is noted whenever the reading
//! is set somewhere (`_set_selection`; focus on the document itself sets
//! none) and kept for the page's address when the page goes away
//! (`terminate`). Auri asks where the reading is beside the state owner once
//! it has rested a moment, so that no key waits for it.

use super::*;
use std::sync::MutexGuard;

/// Where the reading is is kept for its page this long after it last moved:
/// asking where it is costs a question for each level of the page.
pub(super) const REST: Duration = Duration::from_secs(1);
/// Pages whose place is kept at once; the oldest is forgotten first.
pub(super) const MAX_KEPT: usize = 256;

/// Where the reading was in a page: the object, as the index of each object
/// in its parent from the document down, and the character in its text when
/// the reading was in the text of that object. And the move of the reading
/// it was kept for: what is kept for an older move never replaces it.
#[derive(Clone, Debug)]
pub(super) struct Kept {
    pub(super) position: Vec<i32>,
    pub(super) offset: Option<usize>,
    pub(super) generation: u64,
}

/// The places kept, by application and the address of the page.
#[derive(Default)]
pub(super) struct Kepts {
    pub(super) by_page: HashMap<(Arc<str>, String), Kept>,
    order: VecDeque<(Arc<str>, String)>,
    /// The object asked about last, in which document, under which address,
    /// and where it is: the reading that moves inside it costs no question
    /// but the address.
    last: Option<(NodeId, NodeId, String, Vec<i32>)>,
    /// The latest move of the reading in each document whose place is still
    /// to be kept: an older one is not asked about, and a move in another
    /// page (focus went to another tab) does not count.
    pending: HashMap<NodeId, u64>,
    /// The address a page gave when its place was last asked for, and for
    /// which move: a page may change it as it is read.
    pub(super) address: Option<(NodeId, String, u64)>,
}

impl Kepts {
    /// `kept` is kept for the page at `key`, unless what is kept there is for a newer move.
    pub(super) fn insert(&mut self, key: (Arc<str>, String), kept: Kept) {
        if let Some(known) = self.by_page.get_mut(&key) {
            if known.generation < kept.generation {
                *known = kept;
            }
            return;
        }
        self.by_page.insert(key.clone(), kept);
        self.order.push_back(key);
        if self.order.len() > MAX_KEPT {
            if let Some(oldest) = self.order.pop_front() {
                self.by_page.remove(&oldest);
            }
        }
    }
}

pub(super) fn lock(kept: &Mutex<Kepts>) -> MutexGuard<'_, Kepts> {
    kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Pages {
    /// The reading moved in `document`: the number of the move, which is
    /// the latest there.
    fn next_move(&mut self, document: &NodeId) -> u64 {
        self.moves += 1;
        lock(&self.kept).pending.insert(document.clone(), self.moves);
        self.moves
    }
}

impl<P: Provider> Core<P> {
    /// A page loaded again whose address is another now: another page in the place of the one read, which keeps
    /// its document (MSHTML's under Wine), read as a new page. Its address is the new one's.
    pub(in crate::core) async fn another_address(&mut self, document: &NodeId) -> bool {
        let Some(before) = self.browse.pages.address_now() else { return false };
        let now = self.provider.document_url(document).await.ok().flatten();
        let another = now.as_ref().is_some_and(|now| *now != before);
        if another {
            self.browse.pages.address = now;
            lock(&self.browse.pages.kept).address = None;
        }
        another
    }

    /// The reading moved: where it is is kept for its page once it has
    /// rested a moment, asked beside the state owner, so that no key waits
    /// for it. Only the latest move in a page is asked about; a move in
    /// another page leaves this one to be kept all the same.
    pub(in crate::core) fn keep_place_later(&mut self) {
        let Some((document, object, offset)) = self.place_to_keep() else { return };
        let generation = self.browse.pages.next_move(&document);
        self.browse.pages.moved = Some(Tick::now());
        let (provider, kept) = (self.provider.clone(), self.browse.pages.kept.clone());
        tokio::spawn(async move {
            tokio::time::sleep(REST).await;
            if lock(&kept).pending.get(&document) == Some(&generation) {
                keep(&*provider, &kept, &document, &object, offset, generation).await;
            }
        });
    }

    /// The reading may be about to leave the page (a link is followed):
    /// where it is is kept now, when it was not kept yet.
    pub(in crate::core) async fn keep_place_now(&mut self) {
        if !self.browse.pages.moved.take().is_some_and(|at| at.elapsed() < REST) {
            return;
        }
        let Some((document, object, offset)) = self.place_to_keep() else { return };
        let generation = self.browse.pages.next_move(&document);
        keep(&*self.provider, &self.browse.pages.kept, &document, &object, offset, generation).await;
    }

    /// Where `piece` was in `document`, as the index of each object in its
    /// parent from the document down, when it was kept for the reading in
    /// it (once the reading had rested there).
    pub(in crate::core) fn kept_position(&self, document: &NodeId, piece: &NodeId) -> Option<Vec<i32>> {
        lock(&self.browse.pages.kept).last.as_ref().filter(|(d, o, ..)| d == document && o == piece).map(|(.., position)| position.clone())
    }

    /// `was` was drawn anew as `now`, in the same place of `document`: what
    /// is kept of where it is goes on with `now`, and costs no question.
    pub(in crate::core) fn keep_drawn_anew(&self, document: &NodeId, was: &NodeId, now: &NodeId) {
        if let Some(last) = lock(&self.browse.pages.kept).last.as_mut().filter(|(d, o, ..)| d == document && o == was) {
            last.1 = now.clone();
        }
    }

    /// The document, the object and the character where the reading is, in
    /// a page (not in a dialog of one). None on the page itself, with no
    /// character: focus on the document, or a page just come to, sets the
    /// reading nowhere to keep, and must not replace where it was in a page
    /// of that address before.
    fn place_to_keep(&self) -> Option<(NodeId, NodeId, Option<usize>)> {
        let document = self.browse.document.clone().filter(|d| self.browse.pages.page() == Some(d))?;
        match &self.browse.at {
            Some(at) => Some((document, at.piece.node.clone(), Some(at.offset))),
            None => {
                let cursor = self.browse.cursor.clone().filter(|c| *c != document)?;
                Some((document, cursor, None))
            }
        }
    }
}

/// Ask for the page's address and, for a page whose place is kept, where
/// `object` is in `document`, and keep the place under that address, unless
/// a newer move was kept there meanwhile. The address is asked each time (a
/// page may change it as it is read); where the object asked about last is,
/// under the same address, is not asked again.
pub(super) async fn keep<P: Provider>(provider: &P, kept: &Mutex<Kepts>, document: &NodeId, object: &NodeId, offset: Option<usize>, generation: u64) {
    let address = provider.document_url(document).await.ok().flatten();
    let known = address.as_ref().and_then(|a| lock(kept).last.clone().filter(|(d, o, at, _)| d == document && o == object && at == a));
    let position = match (address.as_deref(), known) {
        (_, Some((.., position))) => Some(position),
        (Some(address), None) if kept_across_loads(address) => {
            if object == document {
                Some(Vec::new())
            } else {
                provider.position(object, document).await.ok()
            }
        }
        _ => None,
    };
    let mut kepts = lock(kept);
    if kepts.pending.get(document) == Some(&generation) {
        kepts.pending.remove(document);
    }
    let Some(address) = address else { return };
    if kepts.address.as_ref().is_none_or(|(page, _, known)| page != document || *known < generation) {
        kepts.address = Some((document.clone(), address.clone(), generation));
    }
    let Some(position) = position else { return };
    kepts.last = Some((document.clone(), object.clone(), address.clone(), position.clone()));
    kepts.insert((document.app.clone(), address), Kept { position, offset, generation });
}
