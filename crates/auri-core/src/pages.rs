//! What browse mode knows of a page beyond where the reading is, as the
//! Windows screen reader keeps it (its browse mode and virtual buffers):
//! where the reading was in each page, by the page's address, to start
//! there when the page is loaded again; that a page is still loading; the
//! page read anew when the user asks; and the page's address.

use super::*;
use doc::At;
use std::collections::VecDeque;
use std::sync::Mutex;

#[path = "pages_kept.rs"]
mod kept;
use kept::{lock, Kept, Kepts};
#[path = "pages_restored.rs"]
mod restored;

/// A page still loading this long after browse mode came to it says so.
const LOADING_SAID_AFTER: Duration = Duration::from_secs(1);
/// Documents remembered as come to, and as read when they had loaded.
const MAX_KNOWN: usize = 32;
/// A document that finished loading is read from its top when focus arrives in it within this time.
const LOADED_RECENTLY: Duration = Duration::from_secs(5);
/// Documents that finished loading which are remembered at once.
const MAX_LOADED: usize = 8;
/// A page that has loaded is read this long after it said so, and so is
/// one that focus comes to at once: Firefox reports the load, with the
/// focus of the page, a few milliseconds before all of the page answers.
/// Read at once, its first link had neither text nor name yet: the first
/// reading of a page still loading is held back until the page has been
/// quiet for a moment.
const LOAD_SETTLE: Duration = Duration::from_millis(100);

/// How browse mode was in a page that has loaded, which is read once it has
/// settled (see `LOAD_SETTLE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arrival {
    /// In it already: the page is read from its top, or, read when it had
    /// loaded before, said to be refreshed.
    Loaded,
    /// Focus came to it as it loaded: it is read from where focus put the reading.
    Focused,
}

/// A list of the latest few documents.
#[derive(Default)]
struct Known(VecDeque<NodeId>);

impl Pages {
    fn note_read(&mut self, document: &NodeId) {
        self.read.add(document);
        self.read_last = Some(document.clone());
    }
}

impl Known {
    fn contains(&self, document: &NodeId) -> bool {
        self.0.contains(document)
    }

    /// Adds `document`; false when it was there already.
    fn add(&mut self, document: &NodeId) -> bool {
        if self.contains(document) {
            return false;
        }
        if self.0.len() >= MAX_KNOWN {
            self.0.pop_front();
        }
        self.0.push_back(document.clone());
        true
    }
}

#[derive(Default)]
pub(in crate::core) struct Pages {
    /// Where the reading was in each page. Written by the work that asks
    /// where the reading is, beside the state owner.
    kept: Arc<Mutex<Kepts>>,
    /// Counts the moves of the reading: what is asked for an older one is not kept.
    moves: u64,
    /// When the reading last moved: what is kept for its page may be older.
    moved: Option<Tick>,
    /// What was kept for the page browse mode came to while it was still
    /// loading, as it was then: the page starts there once it has loaded,
    /// whatever the reading that moves in it meanwhile keeps.
    held: Option<(NodeId, Kept)>,
    /// The page browse mode is in (a dialog of a page is read as a document
    /// of its own, in that page), and the address it gave when browse mode
    /// came to it (the one it gives later is learned as its place is kept).
    page: Option<NodeId>,
    pub(in crate::core) address: Option<String>,
    /// A page was come to: its address is to be asked for.
    arrived: bool,
    /// Documents that were read when they had loaded: one that loads again was refreshed.
    read: Known,
    /// The one of them read last.
    read_last: Option<NodeId>,
    /// Documents browse mode has come to.
    seen: Known,
    /// Pages switched to browse mode by hand while pages start in focus mode.
    browsed: Known,
    /// The page that was still loading when browse mode came to it, and when to say so.
    loading: Option<(NodeId, Tick)>,
    /// The documents that finished loading last, and when: the one focus
    /// arrives in soon after is read from its top.
    loaded: Vec<(NodeId, Tick)>,
    /// Focus arrived in a document that has just loaded, and when it
    /// loaded: it is to be read.
    pub(in crate::core) read_now: Option<Tick>,
    /// The page that has loaded, when it is read, and how browse mode was in it.
    settling: Option<(NodeId, Tick, Arrival)>,
    /// The documents that have loaded while another one is read, and when to
    /// look whether one took that one's place (see `restored`).
    instead: Vec<(NodeId, Tick)>,
    /// Where the browser put its caret while focus was away from the page
    /// (its find bar selects each match): the reading goes there when focus
    /// comes back.
    pub(in crate::core) caret_away: Option<NodeId>,
    /// Focus came back to the page: the reading goes to where the caret went meanwhile.
    pub(in crate::core) caret_back: Option<NodeId>,
    /// Where the browser put its caret, when it was reported, and when the
    /// reading follows it: a focus report that comes with it (a field that
    /// gets focus moves the caret into it) takes the reading along instead.
    pub(in crate::core) caret: Option<(NodeId, Instant, Tick)>,
    /// The focus report of this object switches to focus mode even when
    /// focus changes do not: Enter was pressed on a field, or the reading
    /// moved onto one.
    pub(in crate::core) focus_mode_for: Option<(NodeId, Tick)>,
}

impl Pages {
    /// The page that browse mode is in.
    pub(in crate::core) fn page(&self) -> Option<&NodeId> {
        self.page.as_ref()
    }

    /// True when the focus report for `node` is to switch to focus mode
    /// whatever the settings say.
    pub(in crate::core) fn take_focus_mode_for(&mut self, node: &NodeId) -> bool {
        matches!(self.focus_mode_for.take(), Some((n, at)) if n == *node && at.elapsed() < Duration::from_secs(2))
    }

    /// True the first time `document` is come to.
    pub(in crate::core) fn first_time(&mut self, document: &NodeId) -> bool {
        self.seen.add(document)
    }

    /// True when the user chose browse mode by hand in `page`.
    pub(in crate::core) fn browsed(&self, page: Option<&NodeId>) -> bool {
        page.is_some_and(|p| self.browsed.contains(p))
    }

    pub(in crate::core) fn browse_by_hand(&mut self, page: Option<&NodeId>) {
        if let Some(page) = page {
            self.browsed.add(page);
        }
    }

    /// When `document` finished loading, once, when that was a moment ago.
    pub(in crate::core) fn take_loaded(&mut self, document: &NodeId) -> Option<Tick> {
        let loaded = self.loaded.iter().find(|(d, at)| d == document && at.elapsed() < LOADED_RECENTLY).map(|(_, at)| *at);
        if loaded.is_some() {
            self.loaded.retain(|(d, _)| d != document);
        }
        loaded
    }

    /// `document` finished loading while browse mode was not in it: it is
    /// read when focus arrives in it soon. A few of the latest are kept.
    fn note_loaded(&mut self, document: NodeId) {
        self.loaded.retain(|(d, at)| *d != document && at.elapsed() < LOADED_RECENTLY);
        if self.loaded.len() >= MAX_LOADED {
            self.loaded.remove(0);
        }
        self.loaded.push((document, Tick::now()));
    }

    /// Browse mode left the document it was in.
    pub(in crate::core) fn left(&mut self) {
        self.loading = None;
        self.instead.clear();
        self.caret_back = None;
        self.caret = None;
    }

    /// The address of the page browse mode is in, as the page gave it last:
    /// when where the reading is was last kept, or when the page was come
    /// to. A page may change it as it is read (one that rewrites its address
    /// as it goes from part to part).
    fn address_now(&self) -> Option<String> {
        let learned = lock(&self.kept).address.clone().filter(|(page, ..)| self.page.as_ref() == Some(page));
        learned.map(|(_, address, _)| address).or_else(|| self.address.clone())
    }
}

/// True for an address whose place is kept across loads: a page of the web
/// or a file, not a mail message (the Windows screen reader's rule).
fn kept_across_loads(address: &str) -> bool {
    matches!(address.split_once("://").map(|(scheme, _)| scheme), Some("http" | "https" | "ftp" | "ftps" | "file"))
}

impl<P: Provider> Core<P> {
    /// Focus came to `document` (`entered`: from somewhere else).
    pub(in crate::core) fn came_to_document(&mut self, document: &NodeId, place: &Place, entered: bool) {
        let pages = &mut self.browse.pages;
        if place.page.is_some() && pages.page != place.page {
            pages.page = place.page.clone();
            pages.address = None;
            pages.arrived = true;
            pages.held = None;
            // What a page gave when browse mode was in it before is asked anew.
            lock(&pages.kept).address = None;
        }
        if entered && place.loading && place.page.as_ref() == Some(document) {
            pages.loading = Some((document.clone(), Tick::now() + LOADING_SAID_AFTER));
        }
    }

    /// The page was come to: its address is asked for (one question).
    pub(in crate::core) async fn ask_address(&mut self) {
        if !std::mem::take(&mut self.browse.pages.arrived) {
            return;
        }
        let Some(page) = self.browse.pages.page.clone() else { return };
        let address = self.provider.document_url(&page).await.ok().flatten();
        if self.browse.pages.page.as_ref() == Some(&page) {
            self.browse.pages.address = address;
        }
    }

    /// A page come to, or loaded, with the reading at its top: when the
    /// reading was somewhere in a page of this address before, it starts
    /// there (the Windows screen reader remembers it across loads): where it
    /// was before the page was come to, for a page that was still loading
    /// then. Only in browse mode.
    pub(in crate::core) async fn take_kept_place(&mut self, document: &NodeId) {
        let held = self.browse.pages.held.take().filter(|(page, _)| page == document).map(|(_, kept)| kept);
        let at_top = self.browse.cursor.as_ref().is_none_or(|c| c == document) && self.browse.at.is_none();
        if !at_top || !self.in_browse_mode() || self.browse.pages.page() != Some(document) {
            return;
        }
        self.ask_address().await;
        let Some(kept) = held.or_else(|| self.kept_for(document)) else { return };
        let Ok(object) = self.provider.at_position(document, &kept.position).await else { return };
        if object == *document {
            return;
        }
        let Ok((piece, inside)) = self.provider.piece_of(document, &object).await else { return };
        let Ok(piece) = self.load(&piece).await else { return };
        let offset = match (piece.node == object, kept.offset) {
            (true, Some(offset)) => offset.min(piece.len().saturating_sub(1)),
            _ if inside => piece.start_of(&object).unwrap_or(0),
            _ => 0,
        };
        tracing::debug!(?object, offset, "the reading starts where it was in this page before");
        let at = At { piece, offset };
        self.browse.cursor = Some(at.piece.object_at(offset));
        self.browse.at = Some(at);
        self.browse.last_piece = None;
        self.reading_moved();
        if let Some(cursor) = self.browse.cursor.clone() {
            let _ = self.provider.scroll_into_view(&cursor).await;
        }
    }

    /// What is kept for the page `document`, by the address it has now.
    fn kept_for(&self, document: &NodeId) -> Option<Kept> {
        let address = self.browse.pages.address_now().filter(|a| kept_across_loads(a))?;
        lock(&self.browse.pages.kept).by_page.get(&(document.app.clone(), address)).cloned()
    }

    /// What focus asked for while it could not wait: the address of a page
    /// come to, where the reading starts in it, the line where the browser's
    /// caret went while focus was away, reading a page that has just loaded;
    /// and what was chosen in one of Auri's own windows of browse mode.
    pub(in crate::core) async fn after_focus(&mut self) {
        self.pages_after_focus().await;
        self.after_own_window().await;
    }

    async fn pages_after_focus(&mut self) {
        let arrived = self.browse.pages.arrived;
        let caret_back = self.browse.pages.caret_back.take();
        let loaded = self.browse.pages.read_now.take();
        let loaded = if loaded.is_some() && self.was_read_already().await { None } else { loaded };
        if !arrived && caret_back.is_none() && loaded.is_none() {
            return;
        }
        self.ask_address().await;
        // A page still loading is placed when it has loaded, where the
        // reading was in it before it was come to; one that loaded a moment
        // ago, once it has settled.
        let loading = self.browse.pages.loading.is_some();
        let settles = loaded.map(|at| at + LOAD_SETTLE).filter(|due| *due > Tick::now());
        match self.browse.document.clone() {
            Some(document) if settles.is_some() => self.browse.pages.settling = settles.map(|due| (document, due, Arrival::Focused)),
            Some(document) if loaded.is_some() || (arrived && !loading) => self.take_kept_place(&document).await,
            Some(document) if arrived => self.browse.pages.held = self.kept_for(&document).map(|kept| (document, kept)),
            _ => {}
        }
        if let Some(node) = caret_back {
            self.follow_caret(node, Instant::now()).await;
        }
        if loaded.is_some() && settles.is_none() {
            if let Some(document) = self.browse.document.clone() {
                self.browse.pages.note_read(&document);
            }
            self.read_loaded_document().await;
        }
    }

    /// The page focus came back to said again that it has loaded, but was
    /// read before and is still the same page. One gone back to from another
    /// page is read as any that has loaded.
    async fn was_read_already(&mut self) -> bool {
        let Some(document) = self.browse.document.clone() else { return false };
        self.browse.pages.read_last.as_ref() == Some(&document) && !self.another_address(&document).await
    }

    /// A document finished loading. When it is the one focus is in, it is
    /// read once it has settled (see `LOAD_SETTLE`); when focus has not
    /// arrived in it yet, then.
    pub(in crate::core) fn on_document_loaded(&mut self, document: NodeId) {
        if self.browse.pages.loading.as_ref().is_some_and(|(d, _)| *d == document) {
            self.browse.pages.loading = None;
        }
        if self.browse.pages.read.contains(&document) && self.asked_place_lately(&document) {
            // What is kept of it is read anew when next needed; nothing is said.
            tracing::debug!(?document, "the page loaded again for Auri's own question: not a new page");
            self.browse.stale = true;
        } else if self.browse.document.as_ref() == Some(&document) && self.in_browse_mode() {
            self.browse.pages.settling = Some((document, Tick::now() + LOAD_SETTLE, Arrival::Loaded));
        } else {
            // Pages load in the background too.
            if self.browse.document.as_ref().is_some_and(|d| *d != document && d.app == document.app) {
                self.browse.pages.loaded_instead(document.clone());
            }
            self.browse.pages.note_loaded(document);
        }
    }

    /// The page that loaded a moment ago has settled. In browse mode still,
    /// it is read from the top (or from where the reading was in it before),
    /// or from where focus put the reading when focus came to it as it
    /// loaded. One that was read when it had loaded and loads again was
    /// refreshed: that is said, and the line where the reading is. Left
    /// meanwhile, it is read when focus comes back to it soon.
    async fn page_settled(&mut self, document: NodeId, arrival: Arrival) {
        if self.browse.document.as_ref() != Some(&document) || !self.in_browse_mode() {
            return self.browse.pages.note_loaded(document);
        }
        tracing::debug!(?document, ?arrival, "the page that has loaded is read");
        if arrival == Arrival::Loaded {
            if self.browse.pages.read.contains(&document) && !self.another_address(&document).await {
                return self.say_refreshed(None).await;
            }
            // Read from the top, unless focus is already on something in the
            // page: then from there, where the reading is.
            if self.tracker.focus.as_ref().is_none_or(|focus| *focus == document) {
                self.browse.cursor = Some(document.clone());
                self.browse.at = None;
                self.browse.last_piece = None;
                self.browse.selection = None;
            }
        }
        self.take_kept_place(&document).await;
        self.browse.pages.note_read(&document);
        self.read_loaded_document().await;
    }

    async fn read_loaded_document(&mut self) {
        if self.cfg.read_on_load && self.browse.modal.is_none() {
            self.start_reading(false, false, None).await;
        }
    }

    /// When "Loading document..." is due, a page that has loaded is read, or
    /// the browser's caret is to be followed.
    pub(in crate::core) fn page_deadline(&self) -> Option<Tick> {
        let pages = &self.browse.pages;
        let settling = pages.settling.as_ref().map(|(_, at, _)| *at);
        let instead = pages.instead.iter().map(|(_, at)| *at).min();
        [pages.loading.as_ref().map(|(_, at)| *at), settling, instead, pages.caret.as_ref().map(|(_, _, at)| *at)].into_iter().flatten().min()
    }

    /// The page browse mode came to is still loading a second later; a page
    /// that loaded a moment ago has settled; the browser's caret moved a
    /// moment ago and no focus came with it.
    pub(in crate::core) async fn on_page_timer(&mut self) {
        let now = Tick::now();
        if let Some((document, _, arrival)) = self.browse.pages.settling.take_if(|(_, at, _)| *at <= now) {
            self.page_settled(document, arrival).await;
        }
        for document in self.browse.pages.loaded_by(now) {
            self.came_back_to(document).await;
        }
        if let Some((document, _)) = self.browse.pages.loading.take_if(|(_, at)| *at <= now) {
            if self.browse.document.as_ref() == Some(&document) && self.in_browse_mode() && self.browse.modal.is_none() {
                self.say_message(&self.msg(Message::LoadingDocument), Priority::Normal, false);
            }
        }
        if let Some((node, arrival, _)) = self.browse.pages.caret.take_if(|(_, _, at)| *at <= now) {
            self.follow_caret(node, arrival).await;
        }
    }

    /// Nothing of a kind was found further on: while the page is still
    /// loading, that may not be so yet.
    pub(in crate::core) async fn still_loading(&self, document: &NodeId) -> bool {
        let page = self.browse.pages.page().cloned().unwrap_or_else(|| document.clone());
        self.provider.snapshot(&page).await.is_ok_and(|s| s.states.contains(State::Busy))
    }

    /// Auri+F5: what is kept of the page is dropped and the page read anew.
    pub(in crate::core) async fn refresh(&mut self, at: Instant) {
        let Some(page) = self.browse.pages.page().cloned().filter(|_| self.browse.document.is_some()) else {
            return self.say_result(&self.msg(Message::NotInDocument), Some(at));
        };
        self.provider.refresh_document(&page);
        self.say_refreshed(Some(at)).await;
    }

    /// "Refreshed", and the line where the reading is, read anew.
    async fn say_refreshed(&mut self, at: Option<Instant>) {
        let Some(document) = self.browse.document.clone() else { return };
        self.stop_reading();
        self.browse.stale = true;
        let keep = self.last_said.take();
        self.say(Presentation::message(self.msg(Message::Refreshed)), None, at, None, Priority::Interrupt, false);
        self.last_said = keep;
        let here = match self.resolve(&document).await {
            Ok((here, _)) => here,
            Err(e) => return at.map_or((), |at| self.say_document_error(e, at)),
        };
        let line = here.piece.lines[auri_text::layout::line_of(&here.piece.lines, here.offset)];
        // The line is said as NVDA says the caret's line when it comes back to a document.
        let mut presentation = self.presentation_of(&here.piece.clone(), line, true, doc::Came::Moving).await;
        self.document_line_indent(&here, &mut presentation, at);
        let node = here.piece.object_at(here.offset);
        self.browse.last_piece = Some(here.piece.node.clone());
        self.browse.at = Some(here);
        self.say(presentation, Some(node), at, Some(COMMAND_GROUP), Priority::Normal, false);
    }
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
