//! Windows programs under Wine, read as NVDA reads Windows' own controls.
//!
//! Auri's host in a prefix (`wine/access.c`) watches what Windows says
//! happens in the programs there, and reads their controls when asked, over
//! a connection of its own to the bridge (`wine.rs`), which hands it here
//! once the host has said `W`. Its events go to the state owner's queue as
//! the accessibility bus's do; its objects are read through
//! [`WineAccess::ask`] by the provider that serves them (`provider_mux.rs`).
//!
//! An object is a window of a program or an item of one, named by the host
//! with the window's handle and the item's number (a list's from 1, a
//! tree's handle). Its node: the application `wine:<link>:<process>`, the
//! path `<window>.<item>` (hexadecimal and decimal), so that nothing needs
//! to be kept on either side for it to be asked about again.

use crate::link_pump::{pump, Question, Terms};
use auri_atspi::lock::LockScreen;
use auri_ax::{AxError, AxEvent, AxResult, EventKind, NodeId};
use auri_core::EventQueue;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot};

/// How long the host may take to answer: one window that does not answer is passed over after half a second.
const ANSWER: Duration = Duration::from_secs(2);

/// What is asked of the host (`wine/access.c`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ask {
    Read = 1,
    Parent = 2,
    Children = 3,
    Activate = 4,
    Focus = 5,
    Foreground = 6,
    Program = 7,
    Text = 8,
    Line = 9,
    SetCaret = 10,
    GrabFocus = 11,
    At = 12,
    XWindow = 13,
    CharacterArea = 14,
    OffsetAt = 15,
    Insert = 16,
    Format = 17,
    Desktop = 18,
    Document = 19,
}

/// The node of an object of link `link`, of the Windows process `pid`.
pub fn node(link: u32, pid: u32, window: u64, item: i64) -> NodeId {
    NodeId::new(format!("wine:{link}:{pid}"), format!("{window:x}.{item}"), 0)
}

/// Whether a node is a Windows program's, read through its host.
pub fn is_wine(node: &NodeId) -> bool {
    node.app.starts_with("wine:")
}

/// The link, the process, the window and the item of a node of ours.
pub fn parts(node: &NodeId) -> Option<(u32, u32, u64, i64)> {
    let mut app = node.app.strip_prefix("wine:")?.split(':');
    let (link, pid) = (app.next()?.parse().ok()?, app.next()?.parse().ok()?);
    let (window, item) = node.path.split_once('.')?;
    Some((link, pid, u64::from_str_radix(window, 16).ok()?, item.parse().ok()?))
}

struct Link {
    requests: mpsc::UnboundedSender<Question>,
    /// The applications whose objects were told, made gone when the link ends.
    seen: BTreeSet<Arc<str>>,
    /// The prefix the host serves, as it says (`None`: it cannot tell).
    prefix: Option<PathBuf>,
}

/// The hosts linked for reading their programs.
pub struct WineAccess {
    queue: Arc<EventQueue>,
    links: Mutex<BTreeMap<u32, Link>>,
    next: AtomicU32,
    /// The window a host last said came to the front, until a window of the accessibility bus does.
    front: Mutex<Option<NodeId>>,
    /// Counts the windows the X server or the bus said came to the front: what a host is asked after one is
    /// let go when another came meanwhile.
    activation: AtomicU64,
    /// While a lock screen is up, every Windows program is below it: nothing of them is read.
    lock: OnceLock<Arc<LockScreen>>,
    /// Copies of documents, for browse mode (`wine_document.rs`).
    pub(crate) pages: crate::wine_document::Pages,
}

impl WineAccess {
    pub fn new(queue: Arc<EventQueue>) -> Arc<WineAccess> {
        Arc::new(WineAccess {
            queue,
            links: Mutex::new(BTreeMap::new()),
            next: AtomicU32::new(1),
            front: Mutex::new(None),
            activation: AtomicU64::new(0),
            lock: OnceLock::new(),
            pages: crate::wine_document::Pages::default(),
        })
    }

    /// The lock screen whose being up withholds every Windows program.
    pub fn below(&self, lock: Arc<LockScreen>) {
        let _ = self.lock.set(lock);
    }

    pub(crate) fn locked(&self) -> bool {
        self.lock.get().is_some_and(|l| l.is_up())
    }

    /// Whether a process (of the system Wine runs on) runs a Windows program a linked host reads: its program is
    /// Wine's and its prefix one a host serves.
    pub fn serves(&self, pid: u32) -> bool {
        serves_in(pid, &self.prefixes())
    }

    /// The prefixes the linked hosts serve; a host that cannot tell is taken to serve the user's `~/.wine`.
    fn prefixes(&self) -> Vec<PathBuf> {
        let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".wine"));
        self.links().values().filter_map(|l| l.prefix.clone().or_else(|| home.clone())).map(|p| same_path(&p)).collect()
    }

    fn links(&self) -> std::sync::MutexGuard<'_, BTreeMap<u32, Link>> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether any host is linked.
    pub fn linked(&self) -> bool {
        !self.links().is_empty()
    }

    /// The Windows window in front, when the last window to come to the front was one (none below a lock screen).
    pub fn front(&self) -> Option<NodeId> {
        if self.locked() {
            return None;
        }
        self.front.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// A window of the accessibility bus came to the front.
    pub fn other_in_front(&self) {
        self.activation.fetch_add(1, Ordering::SeqCst);
        *self.front.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Ask the host of `node` about it: the status (0 done, 1 gone) and what it said.
    pub async fn ask(&self, node: &NodeId, what: Ask) -> AxResult<Vec<u8>> {
        let (link, _, window, item) = parts(node).ok_or(AxError::Gone)?;
        // An object of a copy that only the program knows (of a page of MSHTML's) is activated, given the focus, or
        // asked its text (a field's, while it has the focus) by its place in the copy, through its document's window.
        if window == 0 && matches!(what, Ask::Activate | Ask::GrabFocus | Ask::Text) {
            let (window, item) = self.copied_place(node).ok_or(AxError::Gone)?;
            return self.ask_link(link, what, window, item).await;
        }
        self.ask_link(link, what, window, item).await
    }

    pub async fn ask_link(&self, link: u32, what: Ask, window: u64, item: i64) -> AxResult<Vec<u8>> {
        self.ask_link_with(link, what, window, item, Vec::new()).await
    }

    /// Ask about the text of `node` with a number (an offset, a point): of a window (or a part of one) in the item's
    /// place, as a host has always been asked; of a program's own object, after the request, followed by `extra`.
    pub async fn ask_text(&self, node: &NodeId, what: Ask, value: i64, extra: &[u8]) -> AxResult<Vec<u8>> {
        let (link, _, window, item) = parts(node).ok_or(AxError::Gone)?;
        // An object of a page's copy is asked by its record in the copy, through its document's window.
        let (window, item) = if window == 0 { self.copied_place(node).ok_or(AxError::Gone)? } else { (window, item) };
        // Only a program's own objects (the host knows them by their tag) have text of their own: a window's, or a
        // part of a window's (an item of its list), is the window's.
        if (item as u64) >> 62 != 2 && crate::wine_document::copied_object(window, item).is_none() {
            return self.ask_link_with(link, what, window, value, extra.to_vec()).await;
        }
        let mut payload = value.to_le_bytes().to_vec();
        payload.extend_from_slice(extra);
        self.ask_link_with(link, what, window, item, payload).await
    }

    /// A window came to the front, by the X server's word: the count of them, to be compared with
    /// [`WineAccess::activation`] once what it brought is known.
    pub(crate) fn activated(&self) -> u64 {
        self.activation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub(crate) fn activation(&self) -> u64 {
        self.activation.load(Ordering::SeqCst)
    }

    /// The hosts that serve the prefix of process `pid`: one on each of its desktops (a virtual desktop of
    /// Wine's has a host of its own), in the order they linked.
    pub fn links_serving(&self, pid: u32) -> Vec<u32> {
        let Some(prefix) = crate::wine_discovery::wine_prefix_of(pid).map(|p| same_path(&p)) else { return Vec::new() };
        let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".wine"));
        let mut serving: Vec<u32> = self
            .links()
            .iter()
            .filter(|(_, l)| l.prefix.clone().or_else(|| home.clone()).is_some_and(|p| same_path(&p) == prefix))
            .map(|(link, _)| *link)
            .collect();
        serving.sort_unstable();
        serving
    }

    /// Ask with `payload` after the request.
    pub async fn ask_link_with(&self, link: u32, what: Ask, window: u64, item: i64, payload: Vec<u8>) -> AxResult<Vec<u8>> {
        self.ask_link_within(link, what, window, item, payload, ANSWER).await
    }

    /// Ask, the host given `within` to answer (a copy of a document takes longer than an object).
    pub async fn ask_link_within(&self, link: u32, what: Ask, window: u64, item: i64, payload: Vec<u8>, within: Duration) -> AxResult<Vec<u8>> {
        // Below a lock screen, whatever asks.
        if self.locked() {
            return Err(AxError::Gone);
        }
        let (answer, answered) = oneshot::channel();
        {
            let links = self.links();
            let sender = &links.get(&link).ok_or(AxError::Gone)?.requests;
            // What is asked, of which window and item, and what follows: the text put in a field.
            let mut body = Vec::with_capacity(17 + payload.len());
            body.push(what as u8);
            body.extend_from_slice(&window.to_le_bytes());
            body.extend_from_slice(&item.to_le_bytes());
            body.extend_from_slice(&payload);
            sender.send(Question { body, answer }).map_err(|_| AxError::Gone)?;
        }
        match tokio::time::timeout(within, answered).await {
            Ok(Ok((0, body))) => Ok(body),
            Ok(Ok(_)) | Ok(Err(_)) => Err(AxError::Gone),
            Err(_) => Err(AxError::Unresponsive),
        }
    }

    fn told(&self, link: u32, body: &[u8]) {
        let Some((kind, pid, window, item)) = event(body) else { return };
        tracing::debug!(link, kind, pid, window, item, "a Wine host told");
        if kind == 2 && window == 0 {
            // The window it told in front went, and no window of its programs is in front now.
            let mut front = self.front.lock().unwrap_or_else(PoisonError::into_inner);
            if front.as_ref().is_some_and(|f| parts(f).is_some_and(|(l, ..)| l == link)) {
                *front = None;
            }
            return;
        }
        // An object of a page's copy, told by its record: the copy's own name for it. A change of its state (the
        // focus's, a check box checked) is read from a copy made anew.
        let copied = crate::wine_document::copied_object(window, item);
        if copied.is_some_and(|(w, _)| w == 0) {
            self.pages.document_told(&node(link, pid, window, 0));
        }
        if kind == 3 && copied.is_some() {
            self.pages.stale(&node(link, pid, window, 0));
        }
        let (window, item) = copied.unwrap_or((window, item));
        let node = node(link, pid, window, item);
        if let Some(l) = self.links().get_mut(&link) {
            l.seen.insert(node.app.clone());
        }
        // What changes a page makes its copies made anew.
        if matches!(kind, 3 | 7 | 8 | 11 | 13 | 14 | 16 | 17) {
            self.pages.changed(&node.app);
        }
        let kind = match kind {
            1 => EventKind::FocusGained(node),
            2 => return self.came_to_front(node),
            3 => EventKind::Changed(node),
            4 => EventKind::SelectedChildrenChanged(node),
            5 => EventKind::ProgressChanged(node),
            // An edit control's caret, and its text: the offset, or a place and a length, in the item's place; an
            // object's (12 to 15), after the event.
            6 => EventKind::CaretMoved { node: crate::wine_access::node(link, pid, window, 0), offset: i32::try_from(item).unwrap_or(0) },
            7 | 8 => {
                let (node, (start, length)) = (crate::wine_access::node(link, pid, window, 0), place(item));
                if kind == 7 {
                    EventKind::TextInserted { node, start, length, inserted: None }
                } else {
                    EventKind::TextDeleted { node, start, length, removed: None }
                }
            }
            9 => EventKind::SelectionChanged(crate::wine_access::node(link, pid, window, 0)),
            10 => EventKind::Appeared(node),
            // A live region changed: what to say of it, as dynamic content, after what is being said unless the page
            // says it is to be said at once. Or the program asked for it to be said (UI Automation's notification):
            // not dynamic content.
            11 | 18 => {
                let mut r = Reader(body.get(EVENT_SIZE..).unwrap_or_default());
                let Some(text) = r.text() else { return };
                let order = r.u8().unwrap_or(0);
                // It takes the place of what is being said; with no text, that is all it asks for.
                if kind == 18 && order == 2 {
                    self.queue.push(AxEvent::now(EventKind::StopSpeech(node.clone())));
                }
                if text.is_empty() {
                    return;
                }
                EventKind::Announcement { node, text, assertive: order != 0, live: kind == 11 }
            }
            12..=14 => {
                let mut r = Reader(body.get(EVENT_SIZE..).unwrap_or_default());
                let mut number = || r.u32().map(|n| i32::try_from(n).unwrap_or(i32::MAX));
                let Some(first) = number() else { return };
                match kind {
                    12 => EventKind::CaretMoved { node, offset: first },
                    13 => EventKind::TextInserted { node, start: first, length: number().unwrap_or(0), inserted: None },
                    _ => EventKind::TextDeleted { node, start: first, length: number().unwrap_or(0), removed: None },
                }
            }
            15 => EventKind::SelectionChanged(node),
            16 => EventKind::DocumentLoaded(node),
            // Objects came or went inside a page: only its copies are made anew.
            17 => return,
            _ => return,
        };
        self.queue.push(AxEvent::now(kind));
    }

    /// A window of a host's came to the front: it is the one in front, and Auri is told.
    pub(crate) fn came_to_front(&self, window: NodeId) {
        if let Some((link, ..)) = parts(&window) {
            if let Some(l) = self.links().get_mut(&link) {
                l.seen.insert(window.app.clone());
            }
        }
        *self.front.lock().unwrap_or_else(PoisonError::into_inner) = Some(window.clone());
        self.tell(EventKind::WindowActivated(window));
    }

    /// Auri told what happened in a Windows program.
    pub(crate) fn tell(&self, kind: EventKind) {
        self.queue.push(AxEvent::now(kind));
    }

    /// Serve a host's link, once it has said `W` (and `hello`: the version, then the prefix it serves), until it ends.
    pub async fn serve<R, W>(&self, read: &mut R, write: &mut W, hello: &[u8]) -> std::io::Result<()>
    where
        R: AsyncRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        let link = self.next.fetch_add(1, Ordering::Relaxed);
        let (requests, mut asked) = mpsc::unbounded_channel::<Question>();
        let prefix = hello.get(1..).map(|p| String::from_utf8_lossy(p).into_owned()).filter(|p| p.starts_with('/')).map(PathBuf::from);
        self.links().insert(link, Link { requests, seen: BTreeSet::new(), prefix });
        tracing::info!(link, "a Wine host reads its programs for Auri");
        let terms = Terms { longest: crate::wine::MAX_FRAME, chunk: 16 * 1024, patience: None };
        let ended = pump(read, write, terms, &mut asked, |body| self.told(link, body)).await;
        let gone = self.links().remove(&link).map(|l| l.seen).unwrap_or_default();
        for app in gone {
            self.pages.forget(&app);
            self.queue.push(AxEvent::now(EventKind::ApplicationGone(app)));
        }
        // Read as it is, a lock screen or not: what is in front after it must not be of this link.
        {
            let mut front = self.front.lock().unwrap_or_else(PoisonError::into_inner);
            if front.as_ref().is_some_and(|f| parts(f).is_some_and(|(l, ..)| l == link)) {
                *front = None;
            }
        }
        tracing::info!(link, error = %ended, "a Wine host's reading ended");
        Ok(())
    }
}

/// A path as it is on the disk, links followed, to tell one prefix from another; as given when it cannot be read.
fn same_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The processes that run Windows programs a linked host reads (`WineAccess::serves`): while a host reads them,
/// their windows are not windows that offer nothing (`x11_windows.rs`).
pub fn served_processes(access: &WineAccess) -> Vec<u32> {
    let prefixes = access.prefixes();
    let Ok(entries) = std::fs::read_dir("/proc") else { return Vec::new() };
    entries.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok()).filter(|&pid| serves_in(pid, &prefixes)).collect()
}

fn serves_in(pid: u32, prefixes: &[PathBuf]) -> bool {
    !prefixes.is_empty() && crate::wine_discovery::wine_prefix_of(pid).is_some_and(|p| prefixes.contains(&same_path(&p)))
}

/// A place in a text and a length, as the host tells them in an item's place: the place in the low half.
fn place(item: i64) -> (i32, i32) {
    let (low, high) = (item as u64 & 0xffff_ffff, item as u64 >> 32);
    (i32::try_from(low).unwrap_or(i32::MAX), i32::try_from(high).unwrap_or(0))
}

/// An event: its kind, the process, the window and the item.
/// The bytes of an event before what some kinds carry after it: kind, pid, window, item.
const EVENT_SIZE: usize = 1 + 4 + 8 + 8;

fn event(body: &[u8]) -> Option<(u8, u32, u64, i64)> {
    let mut r = Reader(body);
    Some((r.u8()?, r.u32()?, r.u64()?, r.u64()? as i64))
}

/// What the host said, read in order.
pub struct Reader<'a>(pub &'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (taken, rest) = (self.0.get(..n)?, self.0.get(n..)?);
        self.0 = rest;
        Some(taken)
    }
    pub fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    pub fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }
    pub fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))
    }
    pub fn text(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        self.take(n).map(|b| String::from_utf8_lossy(b).into_owned())
    }
    /// An object: its window and its item.
    pub fn object(&mut self) -> Option<(u64, i64)> {
        Some((self.u64()?, self.u64()? as i64))
    }
}
