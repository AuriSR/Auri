//! The small questions the reading of a document is made of, each answered
//! from the copy of the page when the copy may answer for the object, and
//! asked of the application otherwise, exactly as it always was.
//!
//! With `AURI_PAGE_CHECK=1` every answer the copy gives is asked of the
//! application as well, and a difference is logged: what was asked and of
//! which object, never what either answer holds.

use super::document::{raw, run_of};
use super::page::{positional, Facts, Page, Rule, Text};
use super::*;
use std::future::Future;

/// Children asked for at once of an object of LibreOffice; one that says it
/// has more is a spreadsheet (or something like it), and is not asked.
const MAX_LISTED_CHILDREN: i32 = 5000;

/// What a snapshot is read from, asked in one joined question.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Base {
    pub role: AxResult<u32>,
    pub name: AxResult<String>,
    pub states: AxResult<Vec<u32>>,
    pub description: AxResult<String>,
    pub attributes: AxResult<HashMap<String, String>>,
    pub child_count: AxResult<i32>,
    pub parent: AxResult<Option<NodeId>>,
}

impl Base {
    fn of(f: &Facts) -> Self {
        Base {
            role: Ok(f.role),
            name: Ok(f.name.clone()),
            states: Ok(f.states.clone()),
            description: Ok(f.description.clone()),
            attributes: Ok(f.attributes.clone()),
            child_count: Ok(i32::try_from(f.child_refs).unwrap_or(i32::MAX)),
            parent: Ok(f.parent.clone()),
        }
    }

    /// The facts on which two of them differ, by name: for states, the
    /// numbers of those that differ, and for attributes, the names of those
    /// whose values differ. Never a value.
    fn differences(&self, other: &Base) -> Vec<String> {
        let mut out: Vec<String> = [
            (self.role == other.role, "role"),
            (self.name == other.name, "name"),
            (self.description == other.description, "description"),
            (self.child_count == other.child_count, "child count"),
            (self.parent == other.parent, "parent"),
        ]
        .into_iter()
        .filter(|(same, _)| !same)
        .map(|(_, what)| what.to_string())
        .collect();
        match (&self.states, &other.states) {
            (Ok(a), Ok(b)) => {
                let bits = unshown(StateSet::from_words(a)).bits() ^ unshown(StateSet::from_words(b)).bits();
                out.extend((0..64).filter(|i| bits & (1 << i) != 0).map(|i| format!("state {i}")));
            }
            (a, b) if a != b => out.push("states".into()),
            _ => {}
        }
        match (&self.attributes, &other.attributes) {
            (Ok(a), Ok(b)) => {
                let mut names: Vec<&String> = a.keys().chain(b.keys()).filter(|k| a.get(*k) != b.get(*k)).collect();
                names.sort();
                names.dedup();
                out.extend(names.into_iter().map(|k| format!("attribute {k}")));
            }
            (a, b) if a != b => out.push("attributes".into()),
            _ => {}
        }
        out
    }
}

/// States as the copy keeps them current. Whether an object of a page is
/// on screen ("showing") follows the scrolling of the page, and browsers
/// say nothing when it changes: the copy has it as it was when the object
/// was copied. Nothing that reads the copy looks at it; what looks for
/// objects on screen asks the application (see `live_states`).
fn unshown(states: StateSet) -> StateSet {
    states.without(State::Showing)
}

/// The states of a run of a block (see `document::runs`): those of its
/// block, but for taking focus and being selected.
fn run_states(states: StateSet) -> StateSet {
    states.without(State::Focusable).without(State::Focused).without(State::Selectable).without(State::Selected)
}

/// What kind of answer the application gave, for the page check: never what it holds.
trait Outcome {
    fn outcome(&self) -> &'static str {
        "answer"
    }
}

impl<T> Outcome for AxResult<T> {
    fn outcome(&self) -> &'static str {
        match self {
            Ok(_) => "answer",
            Err(AxError::Gone) => "gone",
            Err(_) => "error",
        }
    }
}

impl<T> Outcome for Option<T> {
    fn outcome(&self) -> &'static str {
        if self.is_some() {
            "answer"
        } else {
            "nothing"
        }
    }
}

/// Longest name or description handed on, in characters. An application
/// may claim anything; nobody listens to more than this.
pub(super) const MAX_NAME_CHARS: usize = 10_000;

/// A name or description cut to [`MAX_NAME_CHARS`].
pub(super) fn cut_name(mut name: String) -> String {
    if let Some((byte, _)) = name.char_indices().nth(MAX_NAME_CHARS) {
        name.truncate(byte);
    }
    name
}

/// A value the application gave, as the type it is meant to be.
fn typed<T: TryFrom<zbus::zvariant::OwnedValue, Error = zbus::zvariant::Error>>(v: AxResult<zbus::zvariant::OwnedValue>) -> AxResult<T> {
    v.and_then(|v| T::try_from(v).map_err(|e| AxError::Application(e.to_string())))
}

/// A text cut at `most` characters, and whether there was more. `None` for no text.
fn cut(text: &str, most: usize) -> Option<(String, bool)> {
    if text.is_empty() {
        return None;
    }
    Some(match text.char_indices().nth(most) {
        Some((at, _)) => (text[..at].to_string(), true),
        None => (text.to_string(), false),
    })
}

impl AtspiProvider {
    pub(super) fn page(&self) -> std::sync::MutexGuard<'_, Option<Page>> {
        self.page.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// True when `bus` is the application of the page browse mode is in, or
    /// was in last. For the drain: decided without any question.
    pub(crate) fn is_page_application(&self, bus: &str) -> bool {
        self.page().as_ref().is_some_and(|p| p.app() == bus)
    }

    /// What the copy says of `n`, through `answer`. `None` when the copy may
    /// not answer for `n`, or `answer` finds nothing in it to answer with.
    fn copied<T>(&self, n: &NodeId, answer: impl FnOnce(&Facts) -> Option<T>) -> Option<T> {
        self.copy_of(&n.app)?.as_ref()?.facts(n).and_then(answer)
    }

    /// The copy, when it may answer for the application `app` at all. Not
    /// while calls to the application fail at once: the user is told it
    /// does not answer, as without a copy, rather than read a page that
    /// may have changed since.
    fn copy_of(&self, app: &str) -> Option<std::sync::MutexGuard<'_, Option<Page>>> {
        (!self.caller.is_failing_fast(app)).then(|| self.page())
    }

    /// The copy's answer when there is one, else the application's.
    async fn agreed<T: PartialEq + Outcome>(&self, what: &'static str, n: &NodeId, copied: Option<T>, live: impl Future<Output = T>) -> T {
        let Some(copied) = copied else { return live.await };
        if self.page_check {
            let live = live.await;
            if live != copied {
                tracing::warn!(primitive = what, node = ?n, live = live.outcome(), "the copy of the page differs from the application");
            }
        }
        copied
    }

    pub(super) async fn raw_role(&self, n: &NodeId) -> AxResult<u32> {
        // A run of a block is text (see `document::runs`).
        if run_of(n).is_some() {
            return Ok(raw::STATIC);
        }
        let live = async {
            // Asked once in one walk through the pieces (see `walk_memo`).
            if let Some(told) = walk_memo::role(n) {
                return Ok(told);
            }
            let role = self.caller.call(&n.app, &n.path, IFACE_ACCESSIBLE, "GetRole", &()).await;
            if let Ok(role) = &role {
                walk_memo::keep_role(n, *role);
            }
            role
        };
        self.agreed("role", n, self.copied(n, |f| Some(Ok(f.role))), live).await
    }

    pub(super) async fn name(&self, n: &NodeId) -> AxResult<String> {
        if run_of(n).is_some() {
            return Ok(String::new());
        }
        let live = async { typed(self.caller.property(&n.app, &n.path, IFACE_ACCESSIBLE, "Name").await).map(cut_name) };
        self.agreed("name", n, self.copied(n, |f| Some(Ok(f.name.clone()))), live).await
    }

    pub(super) async fn description(&self, n: &NodeId) -> AxResult<String> {
        let live = async { typed(self.caller.property(&n.app, &n.path, IFACE_ACCESSIBLE, "Description").await).map(cut_name) };
        self.agreed("description", n, self.copied(n, |f| Some(Ok(f.description.clone()))), live).await
    }

    /// The states of an object; whether it is on screen as it was when it
    /// was copied, when the copy answers (see [`unshown`]).
    pub(super) async fn states(&self, n: &NodeId) -> AxResult<StateSet> {
        // Those of its block, but for taking focus: the text of a block takes none.
        if let Some((block, _)) = run_of(n) {
            return Box::pin(self.states(&block)).await.map(run_states);
        }
        let Some(copied) = self.copied(n, |f| Some(StateSet::from_words(&f.states))) else { return self.live_states(n).await };
        if self.page_check && self.live_states(n).await.map(unshown) != Ok(unshown(copied)) {
            tracing::warn!(primitive = "states", node = ?n, "the copy of the page differs from the application");
        }
        Ok(copied)
    }

    /// The states of an object as the application says them now: for what
    /// looks for objects on screen.
    pub(super) async fn live_states(&self, n: &NodeId) -> AxResult<StateSet> {
        let v: Vec<u32> = self.caller.call(&n.app, &n.path, IFACE_ACCESSIBLE, "GetState", &()).await?;
        Ok(StateSet::from_words(&v))
    }

    pub(super) async fn attributes(&self, n: &NodeId) -> AxResult<HashMap<String, String>> {
        if run_of(n).is_some() {
            return Ok(HashMap::new());
        }
        let live = async {
            if let Some(told) = walk_memo::attributes(n) {
                return Ok(told);
            }
            let attributes = self.caller.call(&n.app, &n.path, IFACE_ACCESSIBLE, "GetAttributes", &()).await;
            if let Ok(attributes) = &attributes {
                walk_memo::keep_attributes(n, attributes);
            }
            attributes
        };
        // Where a member is in its set is always asked (see `positional`).
        let copied = self.copied(n, |f| (!positional(&f.attributes)).then(|| Ok(f.attributes.clone())));
        self.agreed("attributes", n, copied, live).await
    }

    pub(super) async fn parent_of(&self, n: &NodeId) -> AxResult<Option<NodeId>> {
        if let Some((block, _)) = run_of(n) {
            return Ok(Some(block));
        }
        let live = async {
            let r: ObjRef = typed(self.caller.property(&n.app, &n.path, IFACE_ACCESSIBLE, "Parent").await)?;
            Ok(self.node_of(&r))
        };
        self.agreed("parent", n, self.copied(n, |f| Some(Ok(f.parent.clone()))), live).await
    }

    pub(super) async fn index_in_parent(&self, n: &NodeId) -> AxResult<i32> {
        // Among what the reading finds in its block.
        if let Some((block, _)) = run_of(n) {
            let found = self.reading_children(&block).await?;
            return found.iter().position(|c| c == n).and_then(|i| i32::try_from(i).ok()).ok_or(AxError::Gone);
        }
        let live = self.caller.call(&n.app, &n.path, IFACE_ACCESSIBLE, "GetIndexInParent", &());
        let copied = self.copy_of(&n.app).and_then(|p| p.as_ref().and_then(|p| p.index_in_parent(n))).map(Ok);
        self.agreed("index in parent", n, copied, live).await
    }

    /// The child of `n` at `index`, `None` when it has none there. From the
    /// copy only when the application named an object for every child: it
    /// counts the others too.
    pub(super) async fn child_at(&self, n: &NodeId, index: i32) -> AxResult<Option<NodeId>> {
        if run_of(n).is_some() {
            return Ok(None);
        }
        let live = async {
            let r: ObjRef = self.caller.call(&n.app, &n.path, IFACE_ACCESSIBLE, "GetChildAtIndex", &(index,)).await?;
            Ok(self.node_of(&r))
        };
        let copied =
            self.copied(n, |f| (f.child_refs == f.children.len()).then(|| Ok(usize::try_from(index).ok().and_then(|i| f.children.get(i).cloned()))));
        self.agreed("child at index", n, copied, live).await
    }

    /// How many objects are inside `n`, as it says itself.
    pub(super) async fn child_count_of(&self, n: &NodeId) -> AxResult<usize> {
        let count: i32 = typed(self.caller.property(&n.app, &n.path, IFACE_ACCESSIBLE, "ChildCount").await)?;
        Ok(usize::try_from(count).unwrap_or(0))
    }

    pub(super) async fn children(&self, n: &NodeId) -> AxResult<Vec<NodeId>> {
        if run_of(n).is_some() {
            return Ok(Vec::new());
        }
        // A spreadsheet of LibreOffice says it has some two thousand million
        // cells, and asked for its children it makes every one: nothing is
        // asked of an object that has more than a page could show.
        // What does not say how many children it has is not asked for them either.
        if self.known_libreoffice(&n.app) {
            let count = self.caller.property(&n.app, &n.path, IFACE_ACCESSIBLE, "ChildCount").await?;
            if i32::try_from(count).map_or(true, |c| c > MAX_LISTED_CHILDREN) {
                return Ok(Vec::new());
            }
        }
        let live = async {
            if let Some(told) = walk_memo::children(n) {
                return Ok(told);
            }
            let v: Vec<ObjRef> = self.caller.call(&n.app, &n.path, IFACE_ACCESSIBLE, "GetChildren", &()).await?;
            let children: Vec<NodeId> = v.iter().filter_map(|r| self.node_of(r)).collect();
            walk_memo::keep_children(n, &children);
            Ok(children)
        };
        self.agreed("children", n, self.copied(n, |f| Some(Ok(f.children.clone()))), live).await
    }

    /// How many objects [`Self::children`] would list for `n`, without the
    /// list: a browser takes as long over the list of a large object as
    /// over a hundred small answers, and the number is one of those.
    pub(super) async fn listed_count(&self, n: &NodeId) -> AxResult<usize> {
        if run_of(n).is_some() {
            return Ok(0);
        }
        if let Some(copied) = self.copied(n, |f| Some(f.children.len())) {
            return Ok(copied);
        }
        if let Some(told) = walk_memo::count(n) {
            return Ok(told);
        }
        let count = self.child_count_of(n).await?;
        // What is not asked for its children lists none.
        let count = if self.known_libreoffice(&n.app) && i32::try_from(count).map_or(true, |c| c > MAX_LISTED_CHILDREN) { 0 } else { count };
        walk_memo::keep_count(n, count);
        Ok(count)
    }

    /// All the text of an object, placeholders included, cut at `most`
    /// characters, and whether there was more. In one question, to the end
    /// (-1), as Orca asks it: asking for the length first is a
    /// round trip more at every level of what a piece holds. `None` for an
    /// object without text.
    pub(super) async fn whole_text(&self, n: &NodeId, most: usize) -> Option<(String, bool)> {
        if run_of(n).is_some() {
            let (text, _) = Box::pin(self.run_text(n)).await?;
            return cut(&text, most);
        }
        let live = async {
            if let Some(told) = walk_memo::text(n) {
                return cut(&told, most);
            }
            let text: String = self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetText", &(0i32, -1i32)).await.ok()?;
            walk_memo::keep_text(n, &text);
            cut(&text, most)
        };
        let copied = self.copied(n, |f| match &f.text {
            Text::Asked | Text::Guarded => None,
            Text::Nothing => Some(None),
            Text::Held { text, .. } => Some(cut(text, most)),
        });
        self.agreed("text", n, copied, live).await
    }

    /// The object in place of the `index`-th placeholder of the text of `n`.
    pub(super) async fn embedded(&self, n: &NodeId, index: i32) -> Option<NodeId> {
        // The placeholders of a run are those of its block, from where it starts.
        if run_of(n).is_some() {
            let (block, _, _, before) = Box::pin(self.run_part(n)).await?;
            return Box::pin(self.embedded(&block, i32::try_from(before).ok()?.checked_add(index)?)).await;
        }
        let live = async {
            let link: ObjRef = self.caller.call(&n.app, &n.path, IFACE_HYPERTEXT, "GetLink", &(index,)).await.ok()?;
            let link = self.node_of(&link)?;
            let object: ObjRef = self.caller.call(&link.app, &link.path, IFACE_HYPERLINK, "GetObject", &(0i32,)).await.ok()?;
            self.node_of(&object)
        };
        let copied = self.copied(n, |f| match &f.text {
            Text::Held { inside, .. } => usize::try_from(index).ok().and_then(|i| inside.get(i).cloned()),
            _ => None,
        });
        self.agreed("placeholder", n, copied, live).await
    }

    /// The objects inside `root` that have one of `roles` (any role when
    /// there are none), all of `states`, and one of `attributes` (when there
    /// are any), in the order of the tree, at most `count` (0: all).
    pub(super) async fn matches(
        &self,
        root: &NodeId,
        rule: Rule<'_>,
        live: impl Future<Output = AxResult<Vec<NodeId>>>,
        count: usize,
    ) -> AxResult<Vec<NodeId>> {
        let copied = self.copy_of(&root.app).and_then(|mut p| p.as_mut().and_then(|p| p.matching(root, &rule, count))).map(Ok);
        self.agreed("matches", root, copied, live).await
    }

    /// What a snapshot of `n` is read from.
    pub(super) async fn base(&self, n: &NodeId) -> Base {
        if let Some((block, _)) = run_of(n) {
            let states = self.states(n).await.map(|s| (0..2).map(|w| (s.bits() >> (32 * w)) as u32).collect());
            return Base {
                role: Ok(raw::STATIC),
                name: Ok(String::new()),
                states,
                description: Ok(String::new()),
                attributes: Ok(HashMap::new()),
                child_count: Ok(0),
                parent: Ok(Some(block)),
            };
        }
        let Some(mut copied) = self.copied(n, |f| Some(Base::of(f))) else { return self.live_base(n).await };
        // Where a member is in its set is always asked (see `positional`).
        if copied.attributes.as_ref().is_ok_and(positional) {
            copied.attributes = self.caller.call(&n.app, &n.path, IFACE_ACCESSIBLE, "GetAttributes", &()).await;
        }
        if self.page_check {
            let differ = copied.differences(&self.live_base(n).await);
            if !differ.is_empty() {
                tracing::warn!(primitive = "snapshot", facts = ?differ, node = ?n, "the copy of the page differs from the application");
            }
        }
        copied
    }

    async fn live_base(&self, n: &NodeId) -> Base {
        let c = &self.caller;
        let (bus, path) = (&*n.app, &*n.path);
        let (role, name, states, description, attributes, child_count, parent) = tokio::join!(
            c.call::<_, u32>(bus, path, IFACE_ACCESSIBLE, "GetRole", &()),
            c.property(bus, path, IFACE_ACCESSIBLE, "Name"),
            c.call::<_, Vec<u32>>(bus, path, IFACE_ACCESSIBLE, "GetState", &()),
            c.property(bus, path, IFACE_ACCESSIBLE, "Description"),
            c.call::<_, HashMap<String, String>>(bus, path, IFACE_ACCESSIBLE, "GetAttributes", &()),
            c.property(bus, path, IFACE_ACCESSIBLE, "ChildCount"),
            c.property(bus, path, IFACE_ACCESSIBLE, "Parent"),
        );
        Base {
            role,
            name: typed(name).map(cut_name),
            states,
            description: typed(description).map(cut_name),
            attributes,
            child_count: typed(child_count),
            parent: typed::<ObjRef>(parent).map(|r| self.node_of(&r)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_between_characters() {
        assert_eq!(cut("", 3), None);
        assert_eq!(cut("çğü", 2), Some(("çğ".to_string(), true)));
        assert_eq!(cut("çğ", 2), Some(("çğ".to_string(), false)));
    }

    #[test]
    fn a_difference_names_what_differs_and_never_says_it() {
        let base = |name: &str, value: &str| Base {
            role: Ok(73),
            name: Ok(name.to_string()),
            states: Ok(vec![0, 0]),
            description: Ok(String::new()),
            attributes: Ok(HashMap::from([("tag".to_string(), value.to_string())])),
            child_count: Ok(0),
            parent: Ok(None),
        };
        let differ = base("secret one", "p").differences(&base("secret two", "div"));
        assert_eq!(differ, vec!["name".to_string(), "attribute tag".to_string()]);
    }
}
