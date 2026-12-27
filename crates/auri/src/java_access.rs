//! Java programs, read through Auri's own agent inside them.
//!
//! On Linux a Swing program offers the accessibility bus nothing unless a
//! bridge library is installed and switched on in each Java it runs with,
//! and a JavaFX program offers nothing at all. Auri's agent
//! (`java/impl/auri/java`), loaded into the program's virtual machine
//! (`java_attach.rs`), reads the program's own objects where they live and
//! tells what happens to them, over a connection to the bridge (`java.rs`),
//! which hands it here once the agent has greeted. Its events go to the
//! state owner's queue as the accessibility bus's do; its objects are read
//! through [`JavaAccess::ask`] by the provider that serves them
//! (`java_provider.rs`).
//!
//! An object is a component of the program or a part of one (the item of a
//! list, the node of a tree, the cell of a table), named by the agent with
//! the component's number and the part's place below it. Its node: the
//! application `java:<link>`, the path `<component>/<index>/…`.

use crate::java_wire::{self as wire, Ask, Reader};
use crate::link_pump::{pump, Question, Terms};
use auri_atspi::lock::LockScreen;
use auri_ax::{AxError, AxEvent, AxResult, ChangedText, EventKind, NodeId};
use auri_core::EventQueue;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot};

/// How long the agent may take to answer: it gives a busy program a second and a half itself.
const ANSWER: Duration = Duration::from_millis(2500);
/// Longer frames end the connection: the agent sends none that long.
pub(crate) const MAX_FRAME: usize = 4 * 1024 * 1024;
/// Questions that may wait for one agent at once: more are refused, not kept.
const MOST_WAITING: usize = 512;
/// Links one program may have at once: its agent makes one, and one more
/// while an old one ends. More are refused.
const LINKS_OF_ONE: usize = 4;

/// What the agent says of its program when it links (`Agent.hello`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    pub pid: u32,
    /// The toolkits it shows windows with: 1 Swing and AWT, 2 JavaFX.
    pub toolkits: u8,
    pub java: String,
    pub name: String,
}

impl Program {
    /// Read from the agent's first message: a version, the process, the toolkits, the Java, the program's name.
    pub fn read(hello: &[u8]) -> Option<Program> {
        let mut r = Reader::new(hello, 0);
        let version = r.u8()?;
        let pid = u32::try_from(r.i32()?).ok().filter(|pid| *pid != 0)?;
        let toolkits = r.u8()?;
        let (java, name) = (r.text()?, r.text()?);
        (version == 1).then(|| Program { pid, toolkits, java: java.chars().take(64).collect(), name: name.chars().take(128).collect() })
    }
}

struct Link {
    requests: mpsc::Sender<Question>,
    program: Program,
}

/// The Java programs linked for reading.
pub struct JavaAccess {
    queue: Arc<EventQueue>,
    links: Mutex<BTreeMap<u32, Link>>,
    next: AtomicU32,
    /// The window an agent last said came to the front, until a window of another source does.
    front: Mutex<Option<NodeId>>,
    /// While a lock screen is up, every program is below it: nothing of them is read.
    lock: OnceLock<Arc<LockScreen>>,
    /// The objects asked to be followed, passed on to the agents in the order asked (`java_objects.rs`).
    pub(crate) watches: mpsc::UnboundedSender<(wire::Watched, Option<NodeId>)>,
    /// The applications of the accessibility bus that tell of a program read here (`java_mute.rs`).
    pub(crate) buses: crate::java_mute::Buses,
    /// Those of them not asked about yet, until the accessibility bus is there to ask.
    unknown_buses: Mutex<Option<mpsc::UnboundedReceiver<crate::java_mute::Asked>>>,
}

impl JavaAccess {
    pub fn new(queue: Arc<EventQueue>) -> Arc<JavaAccess> {
        let (watches, asked) = mpsc::unbounded_channel();
        let (buses, unknown) = crate::java_mute::Buses::new();
        let access = Arc::new(JavaAccess {
            buses,
            unknown_buses: Mutex::new(Some(unknown)),
            queue,
            links: Mutex::new(BTreeMap::new()),
            next: AtomicU32::new(1),
            front: Mutex::new(None),
            lock: OnceLock::new(),
            watches,
        });
        let passing = access.clone();
        tokio::spawn(async move { passing.pass_watches(asked).await });
        access
    }

    /// The lock screen whose being up withholds every Java program.
    pub fn below(&self, lock: Arc<LockScreen>) {
        let _ = self.lock.set(lock);
    }

    /// The accessibility bus is there: the applications on it that tell of a program read here are found by it.
    pub fn beside(self: &Arc<Self>, provider: Arc<auri_atspi::AtspiProvider>) {
        let unknown = self.unknown_buses.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(unknown) = unknown {
            self.answer_buses(provider, unknown);
        }
    }

    pub(crate) fn locked(&self) -> bool {
        self.lock.get().is_some_and(|l| l.is_up())
    }

    fn links(&self) -> MutexGuard<'_, BTreeMap<u32, Link>> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn front_now(&self) -> MutexGuard<'_, Option<NodeId>> {
        self.front.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether process `pid` is a Java program an agent reads.
    pub fn serves(&self, pid: u32) -> bool {
        self.links().values().any(|l| l.program.pid == pid)
    }

    /// Whether any Java program is read through an agent.
    pub fn linked(&self) -> bool {
        !self.links().is_empty()
    }

    /// The processes of the programs linked.
    pub fn processes(&self) -> Vec<u32> {
        self.links().values().map(|l| l.program.pid).collect()
    }

    /// The toolkits of the program of process `pid`, when an agent reads it (1 Swing and AWT, 2 JavaFX).
    pub fn toolkits_of(&self, pid: u32) -> Option<u8> {
        self.links().values().find(|l| l.program.pid == pid).map(|l| l.program.toolkits)
    }

    /// The link that reads process `pid`.
    pub fn link_serving(&self, pid: u32) -> Option<u32> {
        self.links().iter().find(|(_, l)| l.program.pid == pid).map(|(link, _)| *link)
    }

    /// What the program of a link said of itself.
    pub fn program(&self, link: u32) -> Option<Program> {
        self.links().get(&link).map(|l| l.program.clone())
    }

    /// The Java window in front, when the last window to come to the front was one (none below a lock screen).
    pub fn front(&self) -> Option<NodeId> {
        if self.locked() {
            return None;
        }
        self.front_now().clone()
    }

    /// A window of another source came to the front.
    pub fn other_in_front(&self) {
        *self.front_now() = None;
    }

    /// Ask the agent of `node` about it, with `arguments` after the object.
    pub async fn ask(&self, node: &NodeId, what: Ask, arguments: Vec<u8>) -> AxResult<Vec<u8>> {
        let link = wire::link_of(node).ok_or(AxError::Gone)?;
        let mut payload = wire::object(node).ok_or(AxError::Gone)?;
        payload.extend_from_slice(&arguments);
        self.ask_link(link, what, payload).await
    }

    /// Ask the agent of a link.
    pub async fn ask_link(&self, link: u32, what: Ask, payload: Vec<u8>) -> AxResult<Vec<u8>> {
        // Below a lock screen, whatever asks.
        if self.locked() {
            return Err(AxError::Gone);
        }
        let (answer, answered) = oneshot::channel();
        {
            let links = self.links();
            let sender = &links.get(&link).ok_or(AxError::Gone)?.requests;
            // An agent that does not read its questions is not given more to keep.
            sender.try_send(Question { body: [&[what as u8], payload.as_slice()].concat(), answer }).map_err(|e| match e {
                mpsc::error::TrySendError::Full(_) => AxError::Unresponsive,
                mpsc::error::TrySendError::Closed(_) => AxError::Gone,
            })?;
        }
        match tokio::time::timeout(ANSWER, answered).await {
            Ok(Ok((0, body))) => Ok(body),
            Ok(Ok((2, _))) => Err(AxError::NotSupported),
            Ok(Ok((3, _))) | Err(_) => Err(AxError::Unresponsive),
            Ok(Ok((4, body))) => Err(AxError::Application(Reader::new(&body, link).text().unwrap_or_default().chars().take(200).collect())),
            Ok(Ok(_)) | Ok(Err(_)) => Err(AxError::Gone),
        }
    }

    /// What an agent told, to the state owner.
    fn told(&self, link: u32, body: &[u8]) {
        let Some((&kind, rest)) = body.split_first() else { return };
        let mut r = Reader::new(rest, link);
        // The toolkits the program runs now: one more than when it linked.
        if kind == 14 {
            if let (Some(toolkits), Some(l)) = (r.u8(), self.links().get_mut(&link)) {
                l.program.toolkits = toolkits;
            }
            // What of the program is on the accessibility bus is asked about anew: it may show JavaFX now.
            self.buses.again();
            return;
        }
        let Some(Some(node)) = r.object() else { return };
        tracing::debug!(link, kind, node = %node.path, "a Java agent told");
        let kind = match kind {
            1 => EventKind::FocusGained(node),
            2 => {
                *self.front_now() = Some(node.clone());
                EventKind::WindowActivated(node)
            }
            3 => {
                let mut front = self.front_now();
                if front.as_ref() == Some(&node) {
                    *front = None;
                }
                EventKind::WindowDeactivated(node)
            }
            4 => match r.i32() {
                Some(offset) => EventKind::CaretMoved { node, offset },
                None => return,
            },
            5 | 6 => {
                let (Some(start), Some(length), Some(text)) = (r.i32(), r.i32(), r.text()) else { return };
                let changed = ChangedText::new(&text, length);
                if kind == 5 {
                    EventKind::TextInserted { node, start, length, inserted: changed }
                } else {
                    EventKind::TextDeleted { node, start, length, removed: changed }
                }
            }
            7 => EventKind::SelectionChanged(node),
            8 => EventKind::Changed(node),
            9 => match r.object() {
                Some(Some(child)) => EventKind::ActiveDescendantChanged { node, child },
                _ => return,
            },
            10 => EventKind::SelectedChildrenChanged(node),
            11 => {
                let Some(text) = r.text() else { return };
                EventKind::Announcement { node, text: text.chars().take(2000).collect(), assertive: r.u8() == Some(1), live: false }
            }
            12 => EventKind::Appeared(node),
            13 => EventKind::ProgressChanged(node),
            15 => EventKind::FocusLost(node),
            _ => return,
        };
        self.queue.push(AxEvent::now(kind));
    }

    /// Serve an agent's link, once it has greeted and said what its program is, until it ends.
    pub async fn serve<R, W>(&self, read: &mut R, write: &mut W, program: Program) -> std::io::Result<()>
    where
        R: AsyncRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        let link = self.next.fetch_add(1, Ordering::Relaxed);
        let (requests, mut asked) = mpsc::channel::<Question>(MOST_WAITING);
        {
            let mut links = self.links();
            if links.values().filter(|l| l.program.pid == program.pid).count() >= LINKS_OF_ONE {
                return Err(std::io::Error::other("the program has enough links"));
            }
            tracing::info!(link, pid = program.pid, toolkits = program.toolkits, java = %program.java, name = %program.name, "a Java program is read through Auri's agent");
            links.insert(link, Link { requests, program });
        }
        // An application of the accessibility bus may tell of the same program from now on.
        self.buses.again();
        // A program that is stopped takes nothing: its link ends, and its windows are read as they are without the agent.
        let terms = Terms { longest: MAX_FRAME, chunk: 64 * 1024, patience: Some(ANSWER * 2) };
        let ended = pump(read, write, terms, &mut asked, |body| self.told(link, body)).await;
        self.links().remove(&link);
        self.buses.again();
        // Read as it is, a lock screen or not: what is in front after it must not be of this link.
        {
            let mut front = self.front_now();
            if front.as_ref().is_some_and(|f| wire::link_of(f) == Some(link)) {
                *front = None;
            }
        }
        self.queue.push(AxEvent::now(EventKind::ApplicationGone(wire::app(link).into())));
        tracing::info!(link, error = %ended, "a Java program's reading ended");
        Ok(())
    }
}

#[cfg(test)]
#[path = "java_access_tests.rs"]
mod tests;
