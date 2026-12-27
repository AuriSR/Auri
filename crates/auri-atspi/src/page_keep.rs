//! Making the copy of the page the user is in, and keeping it current.
//!
//! The copy is made in the background, a few objects at a time, while
//! everything is still asked of the application. What the application
//! reports as changed is marked by the drain, which asks nothing itself;
//! everything marked is copied again together, a moment after the last
//! change.

use super::document::raw;
use super::page::{Page, Stored, BUSY, MAX_OBJECTS};
use super::page_fetch::Fetched;
use super::*;
use futures_util::stream::{FuturesUnordered, StreamExt};
use std::sync::atomic::Ordering;
use std::time::Instant;
use tokio::sync::Notify;

/// Objects asked about at once while a page is copied, each in a few joined
/// questions. The application answers them one after the other on its main
/// thread: more at once only makes the user's own questions wait longer
/// behind them. A page of 15,000 objects in Chromium was copied in 0.94 s
/// with 4, in 0.90 s with 8 and with 16.
const IN_FLIGHT: usize = 4;
/// Questions of the copy waiting for an answer at once, of all objects
/// together. An object with many links in its text asks for each of them:
/// without a bound, a thousand questions could stand before the user's own.
pub(super) const BACKGROUND_QUESTIONS: usize = 16;
/// A copy given up because its application did not answer is made again
/// no sooner than this: made again at once, a slow page would be loaded
/// again at every key, and miss the next deadline as well.
const RETRY_AFTER: Duration = Duration::from_secs(10);
/// The changes of the page's application that only the copy has a use
/// for: listened to only while its page is copied. Every property, not
/// only those Auri otherwise follows: a script that gives an element a
/// role is reported as a change of the property "accessible-role".
const PAGE_SIGNALS: [&str; 4] = ["StateChanged", "ChildrenChanged", "AttributesChanged", "PropertyChange"];
/// Changes are gathered this long after the last of them before what they
/// touched is copied again.
const SETTLE: Duration = Duration::from_millis(100);
/// A page that never stops changing is copied again this long after the
/// first change all the same, or what changed would be asked for for ever.
const MOST_SETTLE: Duration = Duration::from_secs(1);
/// A browser may answer the first question for the attributes of a page
/// with nothing, and keep them only from then on: the copy waits for them,
/// at most this many times this far apart.
const PRIME_TRIES: u32 = 20;
const PRIME_SPACING: Duration = Duration::from_millis(50);
/// A page that is still loading is waited for this long at most, asking
/// this often, before its copy is given up for a while. Chromium reports
/// nothing of what it adds while it loads; once it has loaded, the copy is
/// made again in any case.
const LOAD_WAIT: Duration = Duration::from_secs(30);
const LOAD_SPACING: Duration = Duration::from_millis(100);
/// A page that has loaded is copied once nothing was reported of it for
/// this long, or after the longer wait in any case: its scripts go on
/// building it after it loaded, and Chromium does not report all they do.
const QUIET: Duration = Duration::from_secs(1);
const MOST_QUIET_WAIT: Duration = Duration::from_secs(10);

/// What a round of copying found inside the objects it copied that it did
/// not walk (each with the object it is in), and what left them (each with
/// the object it left).
type Found = (Vec<(NodeId, NodeId)>, Vec<(NodeId, NodeId)>);

/// Why the copy stopped being made.
enum Stop {
    /// Another document is watched, or none.
    Left,
    /// The application stopped answering, or the document went away: the
    /// copy is dropped, and made again when the document is watched again.
    Dropped,
    /// A page larger than is copied, or not a web page: it is not copied.
    NotCopied,
}

/// True for a change of state that can change what the objects inside the
/// object say, without a word to them: a combo box that opens shows its
/// list. Not the states that belong to the one object alone: they come
/// often (the focus), and the objects inside are many.
fn changes_inside(state: &str) -> bool {
    !matches!(state, "focused" | "selected" | "checked" | "pressed" | "indeterminate" | "visited" | "armed" | "active")
}

impl AtspiProvider {
    /// Copy `document` from now on, and nothing else. `None`: browse mode
    /// left the page, whose copy is kept current and used again when the
    /// user comes back from the address bar or another window.
    pub(super) fn watch_page(&self, document: Option<&NodeId>) {
        let Some(document) = document else { return };
        let old = {
            let mut page = self.page();
            // The same page: kept, unless it was given up for a while and the while is over.
            if page.as_ref().is_some_and(|p| p.document == *document && !p.retry_at.is_some_and(|at| Instant::now() >= at)) {
                return;
            }
            self.start_page(&mut page, document.clone(), false)
        };
        Self::let_go(old);
    }

    /// Put a new copy of `document` in the slot, made in the background,
    /// and return the one it replaces. With `loaded`, the page has just
    /// loaded and its scripts may still be building it: the copy waits for
    /// a quiet moment counted from now.
    fn start_page(&self, slot: &mut Option<Page>, document: NodeId, loaded: bool) -> Option<Page> {
        // Not copied: the slot only says which page browse mode is in, which
        // the live regions of a page need to know, and everything is asked
        // of the application.
        if !self.page_copy {
            let mut page = Page::new(document, 0, MAX_OBJECTS);
            drop(page.give_up());
            return slot.replace(page);
        }
        let (Some(me), Ok(runtime)) = (self.me.upgrade(), tokio::runtime::Handle::try_current()) else { return slot.take() };
        let epoch = self.page_epochs.fetch_add(1, Ordering::Relaxed) + 1;
        let mut new = Page::new(document.clone(), epoch, MAX_OBJECTS);
        if loaded {
            new.heard = Some(Instant::now());
        }
        let wake = new.wake.clone();
        let old = slot.replace(new);
        runtime.spawn(async move { me.keep_page(document, epoch, wake).await });
        old
    }

    /// The copy is not wanted any more, whichever page it is of.
    pub(super) fn drop_page(&self) {
        let old = self.page().take();
        Self::let_go(old);
    }

    /// The application `bus` left: its page is not copied any more.
    pub(super) fn forget_page_of(&self, bus: &str) {
        let old = {
            let mut page = self.page();
            if page.as_ref().is_some_and(|p| p.app() == bus) {
                page.take()
            } else {
                None
            }
        };
        Self::let_go(old);
    }

    /// Tell the work for a copy that it is over, and free it: outside the
    /// lock and off the drain, since a large page takes a while to free.
    fn let_go(old: Option<Page>) {
        if let Some(old) = old {
            old.wake.notify_one();
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn_blocking(move || drop(old));
            }
        }
    }

    /// What the copy holds of the object at (bus, path) changed, and of
    /// what is around it; with `inside`, of the objects in it too.
    pub(crate) fn page_changed(&self, bus: &str, path: &str, inside: bool) {
        self.mark_page(bus, |p| p.changed_around(path, inside));
    }

    /// True when the copy holds the object at (bus, path), and it and every
    /// object above it up to the document, all unchanged since they were
    /// copied, are in no live region: what changes there is not worth a
    /// question. A region made live by a script that changes an attribute
    /// marks the object it is on, and the answer is then no.
    pub(crate) fn page_says_not_live(&self, bus: &str, path: &str) -> bool {
        self.page().as_ref().filter(|p| p.app() == bus).is_some_and(|p| p.in_no_live_region(path))
    }

    /// The children of the object at (bus, path) changed: it, what is around
    /// it, and everything the copy holds inside it, or the whole page when
    /// that part is too large.
    pub(crate) fn page_children_changed(&self, bus: &str, path: &str) {
        let mut whole = None;
        self.mark_page(bus, |p| {
            if !p.changed_within(path) {
                whole = Some(p.document.path.clone());
            }
            p.changed_around(path, false)
        });
        if let Some(document) = whole {
            self.copy_page_again(bus, &document, true);
        }
    }

    /// A state of the object at (bus, path) changed.
    pub(crate) fn page_state_changed(&self, bus: &str, path: &str, state: &str, on: bool) {
        if state == "focused" && on {
            return self.mark_page(bus, |p| p.focus_moved(path));
        }
        if state == "busy" && self.copy_page_again(bus, path, on) {
            return;
        }
        self.page_changed(bus, path, changes_inside(state));
    }

    /// The document at (bus, path) finished loading: if it is the one
    /// copied, it is copied again, from nothing. Chromium reports nothing of
    /// what it adds to a page while it loads.
    pub(crate) fn page_loaded(&self, bus: &str, path: &str) {
        self.copy_page_again(bus, path, false);
    }

    /// The user asked for `document` anew: when it is the one copied, the
    /// copy is made again from nothing, and everything is asked of the
    /// application meanwhile. Without a copy there is nothing to drop.
    pub(crate) fn refresh_page(&self, document: &NodeId) {
        self.copy_page_again(&document.app, &document.path, true);
    }

    /// The structure of something of the application `bus` changed: while
    /// a page of it waits to be copied, it is not quiet yet.
    pub(crate) fn page_built(&self, bus: &str) {
        let mut page = self.page();
        if let Some(p) = page.as_mut().filter(|p| p.app() == bus && p.is_copying()) {
            p.heard = Some(Instant::now());
        }
    }

    /// The document at (bus, path), when it is the one copied, began to load
    /// (`loading`) or finished: it is copied again from nothing, decided and
    /// done under one lock. A copy being made now after the load already
    /// waits for its end, and counts the quiet moment from now. True when
    /// it is the document copied.
    fn copy_page_again(&self, bus: &str, path: &str, loading: bool) -> bool {
        let old = {
            let mut page = self.page();
            let Some(p) = page.as_mut().filter(|p| p.app() == bus && &*p.document.path == path) else { return false };
            if !loading && !p.copies_again_on_load() {
                if p.is_copying() {
                    p.heard = Some(Instant::now());
                }
                return true;
            }
            let document = p.document.clone();
            self.start_page(&mut page, document, true)
        };
        Self::let_go(old);
        true
    }

    /// The object at (bus, path) went away.
    pub(crate) fn page_gone(&self, bus: &str, path: &str) {
        // The document itself: there is nothing left to copy, nor to listen to.
        let old = {
            let mut page = self.page();
            if page.as_ref().is_some_and(|p| p.app() == bus && &*p.document.path == path) {
                page.take()
            } else {
                None
            }
        };
        if old.is_some() {
            return Self::let_go(old);
        }
        self.mark_page(bus, |p| p.gone(path));
    }

    /// For the drain: decided without any question to the application.
    fn mark_page(&self, bus: &str, mark: impl FnOnce(&mut Page) -> bool) {
        let mut page = self.page();
        if let Some(p) = page.as_mut().filter(|p| p.app() == bus) {
            if mark(p) {
                p.wake.notify_one();
            }
        }
    }

    /// `f` on the page, when it is still the one of `epoch`.
    fn on_page<T>(&self, epoch: u64, f: impl FnOnce(&mut Page) -> T) -> Option<T> {
        self.page().as_mut().filter(|p| p.epoch == epoch).map(f)
    }

    /// Make the copy and keep it current, hearing every change of its
    /// application while it does.
    async fn keep_page(self: Arc<Self>, document: NodeId, epoch: u64, wake: Arc<Notify>) {
        // Only the pages of Chromium-family browsers. Firefox changes
        // attributes of its objects (the display of an element, what a table
        // cell says of itself) without reporting it: its pages are asked as before.
        if self.ensure_application(&document.app).await.toolkit != Toolkit::Chromium {
            return self.stopped(epoch, Stop::NotCopied);
        }
        // Heard before anything is asked: a change after the first answer must be reported.
        if !self.page_signals(&document.app, "AddMatch").await {
            self.page_signals(&document.app, "RemoveMatch").await;
            return self.stopped(epoch, Stop::NotCopied);
        }
        self.keep(&document, epoch, wake).await;
        self.page_signals(&document.app, "RemoveMatch").await;
    }

    /// Ask the bus for the signals of `PAGE_SIGNALS` from the application
    /// `bus`, or to stop sending them. Other applications send them as well,
    /// and nobody hears them. True when the bus did as it was asked.
    async fn page_signals(&self, bus: &str, method: &str) -> bool {
        // A unique bus name: anything else in a rule is not taken.
        if !bus.starts_with(':') || !bus.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '_' | '-')) {
            return false;
        }
        let mut taken = true;
        for member in PAGE_SIGNALS {
            let rule = format!("type='signal',sender='{bus}',interface='{IFACE_EVENT_OBJECT}',member='{member}'");
            let body = (rule,);
            let conn = self.caller.conn();
            let asked = conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), method, &body);
            if tokio::time::timeout(self.caller.timeout, asked).await.map_or(true, |r| r.is_err()) {
                tracing::debug!(method, "the bus did not take a rule for the copy of the page");
                taken = false;
            }
        }
        taken
    }

    async fn keep(&self, document: &NodeId, epoch: u64, wake: Arc<Notify>) {
        let started = Instant::now();
        let made = async {
            self.prime(document, epoch).await?;
            self.copy(epoch, document, vec![(document.clone(), None)], true).await
        };
        match made.await {
            Ok(_) => {
                let Some(held) = self.on_page(epoch, |p| {
                    p.complete();
                    p.len()
                }) else {
                    return;
                };
                tracing::debug!(objects = held, ms = started.elapsed().as_millis() as u64, "the page was copied");
            }
            Err(stop) => return self.stopped(epoch, stop),
        }
        loop {
            wake.notified().await;
            // A moment after the last change, all that changed at once.
            let latest = Instant::now() + MOST_SETTLE;
            loop {
                let Some(last) = self.on_page(epoch, |p| p.last_change) else { return };
                let Some(due) = last.map(|t| (t + SETTLE).min(latest)).filter(|due| *due > Instant::now()) else { break };
                tokio::time::sleep_until(due.into()).await;
            }
            if let Err(stop) = self.refresh(epoch, document).await {
                return self.stopped(epoch, stop);
            }
        }
    }

    fn stopped(&self, epoch: u64, stop: Stop) {
        let mut page = self.page();
        let Some(p) = page.as_mut().filter(|p| p.epoch == epoch) else { return };
        let held = match stop {
            Stop::Left => return,
            Stop::Dropped => {
                tracing::debug!("the application did not answer, or the page went away, while it was copied; the copy is given up for a while");
                p.retry_at = Some(Instant::now() + RETRY_AFTER);
                p.give_up()
            }
            Stop::NotCopied => {
                tracing::debug!("the page is not copied");
                p.give_up()
            }
        };
        drop(page);
        drop(held);
    }

    /// Only a web page is copied, and only once its application gives its attributes.
    async fn prime(&self, document: &NodeId, epoch: u64) -> Result<(), Stop> {
        match self.ask::<_, u32>(document, IFACE_ACCESSIBLE, "GetRole", &()).await {
            Ok(raw::DOCUMENT_WEB) => {}
            Ok(_) => return Err(Stop::NotCopied),
            Err(_) => return Err(Stop::Dropped),
        }
        for _ in 0..PRIME_TRIES {
            match self.ask::<_, HashMap<String, String>>(document, IFACE_ACCESSIBLE, "GetAttributes", &()).await {
                Ok(attributes) if !attributes.is_empty() => break,
                Err(AxError::Unresponsive | AxError::Gone) => return Err(Stop::Dropped),
                _ => {}
            }
            tokio::time::sleep(PRIME_SPACING).await;
            self.on_page(epoch, |_| ()).ok_or(Stop::Left)?;
        }
        // Not while it loads: what it adds meanwhile is not reported.
        let until = Instant::now() + LOAD_WAIT;
        loop {
            match self.ask::<_, Vec<u32>>(document, IFACE_ACCESSIBLE, "GetState", &()).await {
                Ok(states) if states.first().is_some_and(|word| word & (1 << BUSY) != 0) => {
                    // Still loading: the quiet moment is counted from its end.
                    self.on_page(epoch, |p| p.heard = Some(Instant::now())).ok_or(Stop::Left)?;
                }
                Ok(_) => break,
                Err(_) => return Err(Stop::Dropped),
            }
            if Instant::now() >= until {
                return Err(Stop::Dropped);
            }
            tokio::time::sleep(LOAD_SPACING).await;
            self.on_page(epoch, |_| ()).ok_or(Stop::Left)?;
        }
        // Not while its scripts are still building it.
        let until = Instant::now() + MOST_QUIET_WAIT;
        loop {
            let heard = self.on_page(epoch, |p| p.heard).ok_or(Stop::Left)?;
            if heard.is_none_or(|at| at.elapsed() >= QUIET) || Instant::now() >= until {
                return Ok(());
            }
            tokio::time::sleep(LOAD_SPACING).await;
        }
    }

    /// Everything marked as changed, copied again: then what left the
    /// objects copied again leaves the copy, and what came into them is copied.
    async fn refresh(&self, epoch: u64, document: &NodeId) -> Result<(), Stop> {
        let marked = self.on_page(epoch, |p| p.take_marked()).ok_or(Stop::Left)?;
        if marked.is_empty() {
            return Ok(());
        }
        let (new, left) = self.copy(epoch, document, marked.into_iter().map(|n| (n, None)).collect(), false).await?;
        self.on_page(epoch, |p| {
            for (child, parent) in &left {
                p.left(child, parent);
            }
        })
        .ok_or(Stop::Left)?;
        self.copy(epoch, document, new.into_iter().map(|(n, lister)| (n, Some(lister))).collect(), true).await.map(|_| ())
    }

    /// Copy the objects of `start`, each with the object that listed it
    /// when that is known, a few at a time. With `walk`, also everything
    /// inside them that the copy does not hold. Returns what is inside them
    /// that the copy does not hold and was not walked, and what left them,
    /// each with the object it is or was in.
    async fn copy(&self, epoch: u64, document: &NodeId, start: Vec<(NodeId, Option<NodeId>)>, walk: bool) -> Result<Found, Stop> {
        let mut queue: VecDeque<(NodeId, Option<NodeId>)> = start.into();
        let mut flying = FuturesUnordered::new();
        let (mut new, mut left) = (Vec::new(), Vec::new());
        loop {
            while flying.len() < IN_FLIGHT {
                let Some((n, lister)) = queue.pop_front() else { break };
                // Asked about already, by way of another object that lists it.
                let Some(since) = self.on_page(epoch, |p| (!p.is_asking(&n)).then(|| p.begin(&n))).ok_or(Stop::Left)? else { continue };
                flying.push(async move {
                    let fetched = self.fetch(&n, &n == document).await;
                    (n, lister, since, fetched)
                });
            }
            let Some((n, lister, since, fetched)) = flying.next().await else { break };
            match fetched {
                Ok(Fetched::Facts(facts)) => match self.on_page(epoch, |p| p.store(&n, *facts, since)).ok_or(Stop::Left)? {
                    Stored::Held { new: inside, left: gone } => {
                        if walk {
                            queue.extend(inside.into_iter().map(|child| (child, Some(n.clone()))));
                        } else {
                            new.extend(inside.into_iter().map(|child| (child, n.clone())));
                        }
                        left.extend(gone.into_iter().map(|child| (child, n.clone())));
                    }
                    Stored::Dropped => {}
                    Stored::TooLarge => return Err(Stop::NotCopied),
                },
                // Without the document there is no page to copy.
                Ok(_) if n == *document => return Err(Stop::Dropped),
                Ok(Fetched::Skipped) => self.on_page(epoch, |p| p.failed(&n)).ok_or(Stop::Left)?,
                // Destroyed without a report: what listed it lists it no more.
                Ok(Fetched::Destroyed) => self.on_page(epoch, |p| p.destroyed(&n, lister.as_ref())).ok_or(Stop::Left)?,
                Err(_) => return Err(Stop::Dropped),
            }
        }
        Ok((new, left))
    }

    /// One question with the deadline of every call, which says nothing
    /// about the health of the application when it is missed: the copy is
    /// made beside what the user does, and only stops when it is.
    pub(super) async fn ask<B, R>(&self, n: &NodeId, iface: &str, method: &str, body: &B) -> AxResult<R>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType + Sync,
        R: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        // The bound is never closed: a permit always comes.
        let _permit = self.page_permits.acquire().await.ok();
        self.caller.probe(self.caller.timeout, &n.app, &n.path, iface, method, body).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_belongs_to_more_than_the_object_marks_what_is_inside_it() {
        assert!(changes_inside("expanded") && changes_inside("collapsed") && changes_inside("enabled"));
        assert!(!changes_inside("focused") && !changes_inside("selected") && !changes_inside("checked"));
    }
}
