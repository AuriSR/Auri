//! A copy of the web page the user is in, for browse mode.
//!
//! Every key of browse mode asks a page many small questions: what an
//! object is, what is inside it, what its text says. Asked over the bus one
//! after the other, a large page answers a key in tens of milliseconds;
//! from a copy, in a few. The copy holds the raw facts the application
//! gives, as it gives them, so an answer from it is the answer the
//! application would give.
//!
//! Held for each object of the document: its role, name, description,
//! states, attributes, parent and children, and its text with the object
//! behind each placeholder in it. Never the text of a password field.
//! Everything else (tables, relations, values, actions, places on screen,
//! focus) is always asked of the application.
//!
//! The copy answers only once it is complete, and only for an object that
//! has not changed since it was copied: a change the application reports
//! marks the object, which is then asked of the application until it has
//! been copied again. Nothing below a frame is copied.

use auri_ax::{NodeId, Role, State, StateSet};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Notify;

/// Objects of one page that are copied at most. A larger page is not copied:
/// a page of 15,000 objects took 37 MB, so this bound is about 250 MB.
pub(in crate::provider) const MAX_OBJECTS: usize = 100_000;
/// Characters of the text of one object that are copied at most. A longer
/// text is asked for: no piece of a page reads more of one object.
pub(in crate::provider) const MAX_TEXT_CHARS: usize = 200_000;
/// Placeholders of the text of one object whose objects are copied: as many
/// as a piece of a page looks into.
pub(in crate::provider) const MAX_LINKS: usize = 256;
/// The platform's state "showing": on screen.
const SHOWING: u32 = 25;
/// The platform's state "focused".
const FOCUSED: u32 = 12;
/// The platform's state "busy": a document still loading.
pub(in crate::provider) const BUSY: u32 = 3;

/// What one object is, as the application said it.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::provider) struct Facts {
    pub role: u32,
    pub name: String,
    pub description: String,
    /// The state words, as the application gave them.
    pub states: Vec<u32>,
    pub attributes: HashMap<String, String>,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    /// How many children the application listed, those that name no
    /// object included: what it says its child count is.
    pub child_refs: usize,
    pub text: Text,
}

/// The text of one object.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::provider) enum Text {
    /// Not copied, and so asked for: a very long text.
    Asked,
    /// Never copied, and so asked for, as the rest of Auri asks for it: the
    /// text of a password field, of a field the user types into, of a
    /// terminal, and of anything inside one of them.
    Guarded,
    /// The object has no text.
    Nothing,
    /// Its text, and the object behind each of its first placeholders
    /// (`None` where the application gave none).
    Held { text: String, inside: Vec<Option<NodeId>> },
}

use matching::Placed;
pub(in crate::provider) use matching::Rule;

/// One object of the copy.
struct Entry {
    generation: u32,
    facts: Facts,
    /// The count of the last change reported of the object since it was
    /// copied; zero when there was none, and only then does the copy answer for it.
    changed: u64,
    /// Every object in it that the copy holds was marked since it was
    /// stored: marking them again for the next report would only cost the
    /// drain time. Cleared when one of them is stored again.
    inside_marked: bool,
}

/// True when the text of an object of this role and these state words is
/// never copied, as the rest of Auri decides what may hold a password: a
/// password field, and any field the user types into or terminal, since
/// toolkits do not reliably mark password fields.
pub(in crate::provider) fn never_copied(role: u32, states: &[u32]) -> bool {
    let editable = StateSet::from_words(states).contains(State::Editable);
    editable || matches!(Role::from_atspi(role, editable), Role::PasswordEntry | Role::Entry | Role::Terminal)
}

/// What a copy held, given back to be freed outside the lock.
pub(in crate::provider) struct Discarded {
    _objects: HashMap<Arc<str>, Entry>,
}

/// True when attributes say where an object is in a set ("2 of 5"). The
/// browser computes them from the other members, wherever those are, and
/// reports nothing to the member when the set changes: they are always
/// asked for.
pub(in crate::provider) fn positional(attributes: &HashMap<String, String>) -> bool {
    attributes.contains_key("posinset") || attributes.contains_key("setsize")
}

/// An object being asked for: what was reported of it meanwhile.
#[derive(Default)]
struct Asking {
    changed: u64,
    gone: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Being made: everything is asked of the application.
    Copying,
    Complete,
    /// Not copied (a page larger than is copied, or not a web page): everything is asked.
    GivenUp,
}

/// What became of what was found of an object.
#[derive(Debug, PartialEq)]
pub(in crate::provider) enum Stored {
    /// Held. With the objects now inside it that the copy does not hold,
    /// and those that were inside it and are not any more.
    Held { new: Vec<NodeId>, left: Vec<NodeId> },
    /// Not held: the object went away while it was asked for.
    Dropped,
    /// The page is larger than is copied: the copy was given up.
    TooLarge,
}

/// The copy of one document.
pub(in crate::provider) struct Page {
    pub document: NodeId,
    /// Which watch of a document this copy is for: work for an older one stops.
    pub epoch: u64,
    /// Woken when something changed, and when the page is no longer watched.
    pub wake: Arc<Notify>,
    /// When the last change was reported.
    pub last_change: Option<Instant>,
    /// When the application last reported a change of anything, held or not.
    pub heard: Option<Instant>,
    stage: Stage,
    objects: HashMap<Arc<str>, Entry>,
    asking: HashMap<Arc<str>, Asking>,
    /// Changes reported so far. A change counts against what was found of
    /// an object when it came after the question for it was asked.
    changes: u64,
    limit: usize,
    /// For a copy given up because the application did not answer: when it
    /// may be made again. Made again at once, a slow page would be loaded
    /// again at every key and miss the next deadline as well.
    pub retry_at: Option<Instant>,
    /// The document is loading. Chromium reports nothing of what it adds to
    /// a page while it loads: nothing is answered from the copy meanwhile,
    /// and it is made again once the page has loaded.
    pub busy: bool,
    /// The objects of the document in its order, for the questions asked of
    /// all of them: made when first wanted, and let go of at any change.
    /// `Some(None)` when the copy cannot tell.
    order: Option<Option<Vec<Placed>>>,
    /// Containers all of whose part was marked since the last refresh began.
    deep_marked: HashSet<Arc<str>>,
    /// The object the copy holds as focused. Firefox reports the object
    /// that gains the focus, not the one that loses it: that one is marked
    /// when the focus moves.
    focused: Option<Arc<str>>,
}

impl Page {
    pub fn new(document: NodeId, epoch: u64, limit: usize) -> Self {
        Page {
            document,
            epoch,
            wake: Arc::new(Notify::new()),
            last_change: None,
            heard: None,
            stage: Stage::Copying,
            objects: HashMap::new(),
            asking: HashMap::new(),
            changes: 0,
            limit,
            retry_at: None,
            busy: false,
            focused: None,
            deep_marked: HashSet::new(),
            order: None,
        }
    }

    /// The application the page is in.
    pub fn app(&self) -> &str {
        &self.document.app
    }

    /// True while the copy is being made for the first time.
    pub fn is_copying(&self) -> bool {
        self.stage == Stage::Copying
    }

    /// True when the document finishing a load is copied again: unless the
    /// copy is being made after the load already, or the page is never
    /// copied (not a web page, too large, not a Chromium-family browser).
    pub fn copies_again_on_load(&self) -> bool {
        match self.stage {
            Stage::Copying => self.busy,
            Stage::Complete => true,
            Stage::GivenUp => self.retry_at.is_some(),
        }
    }

    pub fn len(&self) -> usize {
        self.objects.len()
    }

    pub fn complete(&mut self) {
        if self.stage == Stage::Copying {
            self.stage = Stage::Complete;
            self.order = None;
        }
    }

    /// Everything is asked of the application from now on. Returns what
    /// the copy held, to be freed by the caller.
    pub fn give_up(&mut self) -> Discarded {
        self.stage = Stage::GivenUp;
        self.asking.clear();
        self.order = None;
        Discarded { _objects: std::mem::take(&mut self.objects) }
    }

    /// True when the copy holds this object, changed or not.
    pub fn holds(&self, n: &NodeId) -> bool {
        n.app == self.document.app && self.objects.get(&*n.path).is_some_and(|e| e.generation == n.generation)
    }

    /// What the copy says of `n`. `None` when it may not answer for it: it
    /// is not complete, does not hold the object, or the object changed.
    pub fn facts(&self, n: &NodeId) -> Option<&Facts> {
        if self.stage != Stage::Complete || self.busy || n.app != self.document.app {
            return None;
        }
        let e = self.objects.get(&*n.path)?;
        (e.generation == n.generation && e.changed == 0).then_some(&e.facts)
    }

    /// The place of `n` among the children of its parent. Not when the
    /// parent listed children that name no object: the application counts them.
    pub fn index_in_parent(&self, n: &NodeId) -> Option<i32> {
        let parent = self.facts(self.facts(n)?.parent.as_ref()?)?;
        if parent.child_refs != parent.children.len() {
            return None;
        }
        let at = parent.children.iter().position(|c| c == n)?;
        i32::try_from(at).ok()
    }

    /// True when the object at `path` and every object above it up to the
    /// document are held unchanged, and none is in a live region.
    pub fn in_no_live_region(&self, path: &str) -> bool {
        let mut at: Arc<str> = path.into();
        for _ in 0..64 {
            let Some(e) = self.objects.get(&at).filter(|e| e.changed == 0) else { return false };
            let a = &e.facts.attributes;
            if a.contains_key("container-live") || a.contains_key("live") {
                return false;
            }
            if *at == *self.document.path {
                return true;
            }
            let Some(parent) = e.facts.parent.as_ref() else { return false };
            at = parent.path.clone();
        }
        false
    }

    /// True when the copy holds `n`, changed or not, and its text is never
    /// copied for what it is: what is inside it is not copied either.
    pub fn guards(&self, n: &NodeId) -> bool {
        n.app == self.document.app && self.objects.get(&*n.path).is_some_and(|e| e.generation == n.generation && e.facts.text == Text::Guarded)
    }

    /// True while the application is being asked about `n`: it is not asked twice at once.
    pub fn is_asking(&self, n: &NodeId) -> bool {
        self.asking.contains_key(&*n.path)
    }

    /// The objects that changed since they were copied, as a refresh
    /// begins: a report from now on marks all of a part again.
    pub fn take_marked(&mut self) -> Vec<NodeId> {
        self.deep_marked.clear();
        self.marked()
    }

    /// The objects that changed since they were copied.
    pub fn marked(&self) -> Vec<NodeId> {
        let app = &self.document.app;
        self.objects
            .iter()
            .filter(|(_, e)| e.changed > 0)
            .map(|(path, e)| NodeId { app: app.clone(), path: path.clone(), generation: e.generation })
            .collect()
    }

    /// The object at `path` changed. True when the copy holds it or is
    /// asking for it, and so has something to copy again.
    pub fn changed(&mut self, path: &str) -> bool {
        self.changes += 1;
        let count = self.changes;
        let mut marked = false;
        if let Some(e) = self.objects.get_mut(path) {
            e.changed = count;
            marked = true;
        }
        if let Some(a) = self.asking.get_mut(path) {
            a.changed = count;
            marked = true;
        }
        if marked {
            self.last_change = Some(Instant::now());
            self.order = None;
        }
        marked
    }

    /// The object at `path` changed, and with it, as browsers report
    /// changes, what is around it. The object it is in: a combo box says
    /// where its selected item is, and the change is reported of the list
    /// inside it. With `inside`, the objects in it: the list of a combo box
    /// that opens is shown without a word of its own.
    pub fn changed_around(&mut self, path: &str, inside: bool) -> bool {
        let around: Vec<Arc<str>> = match self.objects.get_mut(path) {
            Some(e) => {
                // A container reported again before it was copied again: what
                // is in it is marked already, and a list that is filled
                // reports once for each of its items. Except what is being
                // asked for: the answer may be older than this report.
                let again = inside && e.inside_marked;
                e.inside_marked |= inside;
                let asking = &self.asking;
                let children = e.facts.children.iter().filter(|c| inside && (!again || asking.contains_key(&*c.path))).map(|c| c.path.clone());
                e.facts.parent.iter().map(|p| p.path.clone()).chain(children).collect()
            }
            None => Vec::new(),
        };
        let mut marked = self.changed(path);
        for other in around {
            marked |= self.changed(&other);
        }
        marked
    }

    /// The focus came to the object at `path`: the object that had it changed too.
    pub fn focus_moved(&mut self, path: &str) -> bool {
        let before = self.focused.replace(path.into());
        let mut marked = before.is_some_and(|b| &*b != path && self.changed(&b));
        marked |= self.changed_around(path, false);
        marked
    }

    /// The object at `path` went away: it and everything inside it leave the
    /// copy, and the object it was in changed.
    pub fn gone(&mut self, path: &str) -> bool {
        let asked = self.asking.get_mut(path).map(|a| a.gone = true).is_some();
        let Some(e) = self.objects.get(path) else { return asked };
        let parent = e.facts.parent.as_ref().map(|p| p.path.clone());
        self.remove(path);
        if let Some(parent) = parent {
            self.changed(&parent);
        }
        self.last_change = Some(Instant::now());
        true
    }

    /// Take the object at `path` and everything inside it out of the copy.
    fn remove(&mut self, path: &str) {
        self.order = None;
        let mut stack: Vec<Arc<str>> = vec![path.into()];
        while let Some(p) = stack.pop() {
            if let Some(e) = self.objects.remove(&p) {
                stack.extend(e.facts.children.iter().map(|c| c.path.clone()));
            }
        }
    }

    /// The application is asked about `n`. What is reported of it from now
    /// on counts against what is found: returns the count to give `store`.
    pub fn begin(&mut self, n: &NodeId) -> u64 {
        // What the parent was marked for may come before what is found: a
        // report of the parent from now on marks the object again.
        let parent = self.objects.get(&*n.path).and_then(|e| e.facts.parent.as_ref()).map(|p| p.path.clone());
        if let Some(parent) = parent.and_then(|p| self.objects.get_mut(&p)) {
            parent.inside_marked = false;
        }
        self.asking.insert(n.path.clone(), Asking::default());
        self.changes
    }

    /// Take in what was found of `n`, asked when the count of changes was
    /// `since`. A change reported after that leaves it marked: it may not
    /// be in what was found.
    pub fn store(&mut self, n: &NodeId, facts: Facts, since: u64) -> Stored {
        let asked = self.asking.remove(&*n.path).unwrap_or_default();
        if asked.gone || self.stage == Stage::GivenUp || n.app != self.document.app {
            return Stored::Dropped;
        }
        if !self.objects.contains_key(&*n.path) && self.objects.len() >= self.limit {
            // Nothing is answered from it from now on; what it holds is
            // freed by whoever gives it up, outside the lock.
            self.stage = Stage::GivenUp;
            return Stored::TooLarge;
        }
        let before = self.objects.get(&*n.path).filter(|e| e.generation == n.generation);
        let changed = before.map_or(0, |e| e.changed).max(asked.changed);
        let now: HashSet<&NodeId> = facts.children.iter().collect();
        let left = before.map(|e| e.facts.children.iter().filter(|c| !now.contains(c)).cloned().collect()).unwrap_or_default();
        let new = facts.children.iter().filter(|c| !self.holds(c)).cloned().collect();
        self.order = None;
        let inside_marked = before.is_some_and(|e| e.inside_marked);
        if facts.states.first().is_some_and(|word| word & (1 << FOCUSED) != 0) {
            self.focused = Some(n.path.clone());
        }
        if *n == self.document && facts.states.first().is_some_and(|word| word & (1 << BUSY) != 0) {
            self.busy = true;
        }
        // Stored clean, the object is not marked with the others in its parent.
        if let Some(parent) = facts.parent.as_ref().and_then(|p| self.objects.get_mut(&*p.path)) {
            parent.inside_marked = false;
        }
        self.objects
            .insert(n.path.clone(), Entry { generation: n.generation, facts, changed: if changed > since { changed } else { 0 }, inside_marked });
        Stored::Held { new, left }
    }

    /// The application destroyed `n` without a report: it leaves the copy,
    /// and what it was in (or what listed it, when the copy did not hold
    /// it) is asked for, and copied again.
    pub fn destroyed(&mut self, n: &NodeId, lister: Option<&NodeId>) {
        let held = self.holds(n);
        self.asking.remove(&*n.path);
        if held {
            self.gone(&n.path);
        } else if let Some(lister) = lister {
            self.changed(&lister.path);
        }
    }

    /// Nothing could be copied of `n`: something below which nothing is
    /// copied, or something that could not be read. It is asked for.
    pub fn failed(&mut self, n: &NodeId) {
        self.asking.remove(&*n.path);
        if self.holds(n) {
            self.remove(&n.path);
        }
    }

    /// `child` is no longer inside `parent`. Unless it says it is inside
    /// something else now, it leaves the copy with everything inside it.
    /// Unless it changed since it was copied: then where it is now is not
    /// known yet, and it is copied again (or found gone) with what changed.
    pub fn left(&mut self, child: &NodeId, parent: &NodeId) {
        let stays = match self.objects.get(&*child.path) {
            Some(e) if e.generation == child.generation => e.changed > 0 || e.facts.parent.as_ref().is_some_and(|p| p != parent),
            _ => return,
        };
        if !stays {
            self.remove(&child.path);
        }
    }
}

#[path = "page_match.rs"]
mod matching;

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
