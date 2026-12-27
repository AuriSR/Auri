//! The windows of browse mode in Auri's interface: the list of elements of
//! a page, looking for text in it, and the message that a text was not
//! found, as the established Windows screen reader shows them (its browse
//! mode's elements list, its cursor manager's find dialog and message).
//!
//! Auri asks its interface for the window and remembers the page and where
//! the reading was. The window asks for what it shows through the control
//! socket, and says what was chosen once it has closed. That is done when
//! focus is back in the page: the element is activated or moved to, or the
//! text looked for. Coming back is said as that screen reader says it: the
//! window the page is in, and not the page and its mode again. A page that
//! cannot be read when the window asks for its elements is said, as for the
//! spoken list, and the window is not shown, or closes.
//!
//! Where no window can be shown, the list and the prompt are spoken (see
//! `modal`): when there is no control socket for the interface to ask
//! through, when the interface cannot be started (no display, no program,
//! or the interface Auri started ended in failure), and when a window that
//! was asked for has not asked Auri for anything within a few seconds while
//! the focus stayed in the page.

use super::*;
use auri_protocol::{ElementItem, ElementsAct, ElementsListing, ErrorKind, FindDescription, FindRun, RpcError, ACTIVATED_KINDS};
use auri_rules::Fragment;
use modal::KINDS;
use std::sync::atomic::{AtomicU64, Ordering};

/// How long after focus came back to the page what was chosen in the window may still arrive.
const BACK_WAIT: Duration = Duration::from_secs(2);
/// How long what was chosen in the window waits for focus to come back to the page.
const PAGE_WAIT: Duration = Duration::from_secs(5);
/// Characters of the label of one element in the list.
const MAX_LABEL: usize = 200;
/// Room the elements of a listing may take on a line of the protocol, as
/// they are written there.
const LISTING_BUDGET: usize = auri_protocol::MAX_LINE * 3 / 4;
/// How long finding out which landmarks lie in which may take.
const NESTING_BUDGET: Duration = Duration::from_millis(600);
/// Landmarks whose place in the page is asked for at once.
const PLACED_AT_ONCE: usize = 16;
/// How long a window that was asked for may take to ask what it shows.
/// After that, while the focus is still in the page, it did not come, and
/// the list or the prompt is spoken.
const ASK_WAIT: Duration = Duration::from_secs(3);

/// Names each listing given to the window.
static LISTINGS: AtomicU64 = AtomicU64::new(1);

/// The window that was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opened {
    Elements,
    Find {
        forward: bool,
    },
    /// The message that a text was not found.
    Message,
}

/// What was chosen in the window, to be done in the page.
enum Then {
    Element { node: NodeId, placed: super::office::Placed, activate: bool },
    Find { text: String, case_sensitive: bool, forward: bool },
}

/// Where a listed element is: its object, or the paragraph of an office
/// document it stands in, and where that is.
type ListedAt = (NodeId, super::office::Placed);

/// A window of Auri's interface that browse mode opened, and what comes of it.
pub(super) struct OwnWindow {
    /// The page it is about.
    pub(super) document: NodeId,
    /// Where the reading was when it was opened.
    cursor: Option<NodeId>,
    at: Option<doc::At>,
    /// The caret then, by its paragraph and its place in it, in a text
    /// document of an office program.
    pub(super) office: Option<(NodeId, i32)>,
    /// What had the focus then: coming back to it is coming back from the window.
    focused: Option<NodeId>,
    what: Opened,
    /// The listing given last: its name, its kind, and its elements.
    listing: Option<(u64, usize, Vec<ListedAt>)>,
    /// What was chosen, and when.
    then: Option<(Then, Tick)>,
    /// When focus came back to the page; `None` while the window is open.
    back: Option<Tick>,
    /// Focus came back on what had it before, and the mode is not to be said again.
    quiet: bool,
    /// When it was asked for, and whether it has asked Auri for anything since.
    opened: Tick,
    asked: bool,
    /// The window the page is in was said on the way back.
    window_said: bool,
}

fn unavailable(why: &str) -> RpcError {
    ErrorKind::Unavailable.error(why)
}

fn shortened(label: &str) -> String {
    if label.chars().count() <= MAX_LABEL {
        return label.to_string();
    }
    label.chars().take(MAX_LABEL - 1).chain(std::iter::once('…')).collect()
}

impl<P: Provider> Core<P> {
    /// Ask the interface for a window about `document`. False when none can
    /// be shown: there is no interface, or no control socket for it to ask
    /// through, or it cannot be started (no display, no program, or the one
    /// started before ended in failure).
    pub(super) fn open_own_window(&mut self, document: NodeId, what: Opened) -> bool {
        let name = match what {
            Opened::Elements => "elements",
            Opened::Find { .. } => "find",
            Opened::Message => "not-found",
        };
        let shown = self.windows && self.interface.as_ref().is_some_and(|open| open(name));
        if shown {
            self.browse.window = Some(OwnWindow {
                document,
                cursor: self.browse.cursor.clone(),
                at: self.browse.at.clone(),
                office: if self.browse.document.is_none() { self.office_caret() } else { None },
                focused: self.tracker.focus.clone(),
                what,
                listing: None,
                then: None,
                back: None,
                quiet: false,
                opened: Tick::now(),
                asked: false,
                window_said: false,
            });
        }
        shown
    }

    /// Focus is about to be said. When it came back to the page a window was
    /// opened from, on what had the focus then, only the window the page is
    /// in is said: the page, where the reading is and the mode are as they were.
    /// `in_page`: the document the user was in until now.
    pub(super) fn back_from_own_window(
        &mut self,
        node: &NodeId,
        document: Option<&NodeId>,
        in_page: Option<&NodeId>,
        presentation: &mut Presentation,
    ) {
        let frame = self.tracker.presented.as_ref().is_some_and(|s| matches!(s.role(), Role::Panel | Role::Filler | Role::Window));
        let Some(window) = self.browse.window.as_mut().filter(|w| w.back.is_none()) else { return };
        match document {
            // On the way back to the page, a browser can give the focus to the
            // frame of its window first (Firefox does): only the window is said.
            None if frame && node.app == window.document.app => {
                presentation.fragments.retain(|f| matches!(f, Fragment::Context { role: Role::Window | Role::Dialog | Role::Application, .. }));
                window.window_said |= !presentation.is_empty();
                return;
            }
            // The window itself has the focus, or something else that is no page: the window waits.
            None => return,
            Some(other) if *other != window.document => {
                self.browse.window = None;
                return;
            }
            // The page says again what has the focus in it (Auri's own key
            // can make it do that): the focus has not left it for the window yet.
            Some(page) if in_page == Some(page) => return,
            Some(_) => {}
        }
        window.back = Some(Tick::now());
        if window.focused.as_ref() == Some(node) {
            window.quiet = true;
            presentation.fragments.retain(|f| matches!(f, Fragment::Context { role: Role::Window | Role::Dialog | Role::Application, .. }));
            // Said already, when the frame of the window had the focus on the way back.
            if window.window_said {
                presentation.fragments.clear();
            }
        }
    }

    /// Whether focus has just come back from a window on what had it before:
    /// the mode, which did not change, is not said. Asked once, by every
    /// focus placed in a page, whatever else decides that it is quiet.
    pub(super) fn quietly_back(&mut self) -> bool {
        self.browse.window.as_mut().is_some_and(|w| std::mem::take(&mut w.quiet))
    }

    /// After each piece of work: do what was chosen in the window once focus
    /// is back in the page, and forget a window whose time is over.
    pub(super) async fn after_own_window(&mut self) {
        let Some(window) = self.browse.window.as_ref() else { return };
        if !window.asked && window.back.is_none() && window.opened.elapsed() > ASK_WAIT {
            return self.window_did_not_come().await;
        }
        let expired = match (&window.then, window.back) {
            (Some((_, since)), None) => since.elapsed() > PAGE_WAIT,
            (None, Some(back)) => back.elapsed() > BACK_WAIT,
            _ => false,
        };
        let in_page = self.document_here().as_ref() == Some(&window.document);
        if expired || (window.back.is_some() && !in_page) {
            self.browse.window = None;
            return;
        }
        if window.back.is_none() || window.then.is_none() {
            return;
        }
        let Some(OwnWindow { then: Some((then, _)), .. }) = self.browse.window.take() else { return };
        let at = Instant::now();
        match then {
            Then::Element { node, placed, activate } => self.go_to_element(node, placed, activate, at).await,
            Then::Find { text, case_sensitive, forward } => self.find_text(text, case_sensitive, forward, at).await,
        }
    }

    /// A window that was asked for has not asked for anything: it did not
    /// come. While the focus is still in the page, what it would have shown
    /// is spoken instead.
    async fn window_did_not_come(&mut self) {
        let Some(window) = self.browse.window.take() else { return };
        tracing::warn!(what = ?window.what, "a window of browse mode did not come: it is spoken instead");
        if self.document_here().as_ref() != Some(&window.document) {
            return;
        }
        let at = Instant::now();
        match window.what {
            Opened::Elements => self.speak_elements_list(window.document, at).await,
            Opened::Find { forward } => self.speak_find_prompt(forward, at),
            Opened::Message => {
                let text = self.browse.searched.clone().unwrap_or_default();
                self.say_result(&self.msg(Message::NotFound { text: &text }), Some(at));
            }
        }
    }

    /// Activate an element of a list (as Enter does in browse mode), or move the reading there and say it.
    /// In an office document, `placed` is where the paragraph `node` is and it in that.
    pub(super) async fn go_to_element(&mut self, node: NodeId, placed: super::office::Placed, activate: bool, at: Instant) {
        if self.browse.document.is_none() {
            return self.go_to_office_element(node, placed, activate, at).await;
        }
        if !activate {
            return self.arrive(node, at).await;
        }
        self.browse.cursor = Some(node);
        self.browse.at = None;
        self.browse.last_piece = None;
        self.browse.selection = None;
        self.reading_moved();
        self.activate(at).await;
    }

    /// A request of a window of browse mode.
    pub(super) async fn on_window_request(&mut self, request: auri_control::CoreRequest) {
        use auri_control::CoreRequest;
        if let Some(window) = self.browse.window.as_mut() {
            window.asked = true;
        }
        match request {
            CoreRequest::ElementsList { kind, reply } => {
                let listing = self.window_elements(kind).await;
                let _ = reply.send(listing);
            }
            CoreRequest::ElementsAct { act, reply } => {
                let _ = reply.send(self.window_act(act));
                self.after_own_window().await;
            }
            CoreRequest::FindDescribe(reply) => {
                let history = self.cfg.browse.find_history.then(|| self.browse.find.history.clone());
                let text = self.browse.searched.clone().unwrap_or_default();
                let _ = reply.send(FindDescription { text, case_sensitive: self.browse.find.case_sensitive, history });
            }
            CoreRequest::FindRun { run, reply } => {
                let _ = reply.send(self.window_find(run));
                self.after_own_window().await;
            }
            _ => {}
        }
    }

    /// The elements of one kind of the page the list was opened for, and the
    /// one the reading was on or after when it was opened.
    async fn window_elements(&mut self, kind: Option<String>) -> Result<ElementsListing, RpcError> {
        let Some(window) = self.browse.window.as_ref().filter(|w| w.what == Opened::Elements) else {
            return Err(unavailable("the list of elements was not opened from a page"));
        };
        let kind = match kind {
            Some(id) => KINDS.iter().position(|(k, _)| *k == id).ok_or_else(|| ErrorKind::InvalidParams.error(format!("no kind {id:?}")))?,
            None => self.kind_listed(),
        };
        let (document, cursor, at) = (window.document.clone(), window.cursor.clone(), window.at.clone());
        // Where the reading was decides which element is chosen; focus is in the window now.
        let kept = (std::mem::replace(&mut self.browse.cursor, cursor), std::mem::replace(&mut self.browse.at, at));
        let listed = self.elements_of(&document, kind).await;
        (self.browse.cursor, self.browse.at) = kept;
        let list = match listed {
            Ok(list) => list,
            // The page cannot be read: Auri says so, as the spoken list does,
            // and waits for the window no more. One that is not shown yet is
            // not shown; one that is open closes.
            Err(e) => {
                let why = if e == AxError::Unresponsive { "the application does not respond" } else { "the page cannot be read" };
                self.browse.window = None;
                self.say_document_error(e, Instant::now());
                return Err(unavailable(why));
            }
        };
        let nodes: Vec<NodeId> = list.items.iter().map(|i| i.node.clone()).collect();
        let levels: Vec<Option<u32>> =
            if KINDS[kind].0 == "landmark" { self.nesting(&document, &nodes).await } else { list.items.iter().map(|i| i.level).collect() };
        let (mut items, mut used, mut more) = (Vec::new(), 0usize, list.more);
        for (item, level) in list.items.iter().zip(levels) {
            let item = ElementItem { label: shortened(&item.label), level };
            used += item.encoded_len();
            if used > LISTING_BUDGET {
                more = true;
                break;
            }
            items.push(item);
        }
        let places = list.items.iter().take(items.len()).map(|i| (i.node.clone(), i.placed)).collect();
        let selected = (list.current < items.len()).then_some(list.current);
        let listing = LISTINGS.fetch_add(1, Ordering::Relaxed);
        if let Some(window) = self.browse.window.as_mut() {
            window.listing = Some((listing, kind, places));
        }
        let kinds = self.kinds_here().iter().map(|k| k.to_string()).collect();
        Ok(ElementsListing { listing, kind: KINDS[kind].0.to_string(), items, selected, more, kinds })
    }

    /// How deep each landmark lies among the others: one, and one more for
    /// each landmark it is inside of. `None` for all when none is inside
    /// another (there is nothing to tell), and for one whose place is not known.
    async fn nesting(&self, document: &NodeId, nodes: &[NodeId]) -> Vec<Option<u32>> {
        let deadline = Tick::now() + NESTING_BUDGET;
        let mut paths = Vec::with_capacity(nodes.len());
        for together in nodes.chunks(PLACED_AT_ONCE) {
            if Tick::now() >= deadline {
                break;
            }
            let placed = futures_util::future::join_all(together.iter().map(|node| self.provider.position(node, document))).await;
            paths.extend(placed.into_iter().map(Result::ok));
        }
        let mut around: Vec<Vec<i32>> = Vec::new();
        let mut depths: Vec<Option<u32>> = paths
            .into_iter()
            .map(|path| {
                let path = path?;
                while around.last().is_some_and(|outer| !(path.len() > outer.len() && path.starts_with(outer))) {
                    around.pop();
                }
                around.push(path);
                Some(around.len() as u32)
            })
            .collect();
        depths.resize(nodes.len(), None);
        if depths.iter().all(|d| d.is_none_or(|d| d <= 1)) {
            return vec![None; nodes.len()];
        }
        depths
    }

    /// An element of the listing given last was chosen.
    fn window_act(&mut self, act: ElementsAct) -> Result<(), RpcError> {
        let Some(window) = self.browse.window.as_mut().filter(|w| w.what == Opened::Elements) else {
            return Err(unavailable("the list of elements is no longer open"));
        };
        let Some((_, kind, nodes)) = window.listing.as_ref().filter(|(listing, ..)| *listing == act.listing) else {
            return Err(ErrorKind::InvalidParams.error("that is not the listing given last"));
        };
        let Some((node, placed)) = nodes.get(act.item).cloned() else { return Err(ErrorKind::InvalidParams.error("the listing has no such element")) };
        let kind = *kind;
        // Only what can be pressed is activated; anything else is moved to.
        let activate = act.activate && ACTIVATED_KINDS.contains(&KINDS[kind].0);
        window.then = Some((Then::Element { node, placed, activate }, Tick::now()));
        // The kind acted on is the one the list opens on next time.
        self.browse.listed = kind;
        Ok(())
    }

    /// The text to look for was given.
    fn window_find(&mut self, run: FindRun) -> Result<(), RpcError> {
        let Some(window) = self.browse.window.as_mut() else { return Err(unavailable("the window to look for text is no longer open")) };
        let Opened::Find { forward } = window.what else { return Err(unavailable("the window to look for text was not opened from a page")) };
        // Nothing to look for: nothing is done, as in the established screen reader.
        if !run.text.is_empty() {
            window.then = Some((Then::Find { text: run.text, case_sensitive: run.case_sensitive, forward }, Tick::now()));
        }
        Ok(())
    }
}
