//! The socket, and the one loop of the helper.
//!
//! Everything that happens comes to this loop, one thing at a time: a
//! connection, a message, a key, a notice of the admission, a timer. Each
//! is handed to the core with the time it happened at, and what the core
//! wants done about it is done before the next is looked at. Nothing in the
//! loop waits for anything but the next thing to happen: a client that does
//! not read, a bus that does not answer, are somebody else's task.

mod connection;

use crate::admission::{Admission, Notice, Peer};
use crate::core::{Action, ConnId, Core, Input, Timing, MAX_WAITING, MAX_WAITING_PER_USER};
use crate::devices::{DeviceEvent, Devices};
use crate::service::{Notifier, Pulse};
use connection::{Connection, Heard};
use std::collections::{BTreeMap, VecDeque};
use std::future::{poll_fn, Future};
use std::io;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{debug, error, info, trace, warn};

/// The most connections at once of users not in front, those that are
/// closed and still writing their goodbye among them: those that may wait,
/// the one that is served, and one that is just being told that there is no
/// room. The user in front has room of their own besides.
const MAX_CONNECTIONS: usize = MAX_WAITING + 2;
/// The most of them that may be one user's: a user whose programs connect
/// without end cannot keep another user's client from being heard.
const MAX_CONNECTIONS_PER_USER: usize = MAX_WAITING_PER_USER + 2;
/// How long no connection is accepted after accepting one failed: what
/// makes it fail (no room for another file) does not pass at once, and the
/// loop has better things to do than to try without end.
const ACCEPT_PAUSE: Duration = Duration::from_secs(1);
/// What the connections have read and the loop has not yet looked at.
const HEARD_WAITING: usize = 256;
/// How often the loop turns at least while a keyboard is held, so that the
/// watch on it (`service::Pulse`) sees it alive.
const TURN_AT_LEAST: Duration = Duration::from_millis(250);
/// The time the connections are given to write their goodbyes when the
/// helper stops.
const GOODBYE_TIME: Duration = Duration::from_secs(1);
/// The most that is done in answer to one thing that happened. What one
/// input sets off is a handful of steps; this only keeps a mistake from
/// turning the loop for ever.
const MAX_STEPS: usize = 4096;

/// How a server is run.
#[derive(Debug)]
pub struct Options {
    /// The times of the protocol.
    pub timing: Timing,
    /// The line to the service manager.
    pub notifier: Notifier,
    /// The sign of life of the loop, if anything watches it.
    pub pulse: Option<Pulse>,
}

impl Default for Options {
    fn default() -> Self {
        Options { timing: Timing::default(), notifier: Notifier::silent(), pulse: None }
    }
}

/// The helper: a socket, the devices, the admission, and the core that
/// decides.
pub struct Server<D, A> {
    core: Core,
    devices: D,
    admission: A,
    listener: UnixListener,
    path: PathBuf,
    connections: BTreeMap<ConnId, Connection>,
    /// Connections that were closed and may still be writing their goodbye,
    /// each with the user it belongs to.
    leaving: Vec<(u32, JoinHandle<()>)>,
    /// Since when connections are accepted (again).
    accept_from: Instant,
    next_conn: ConnId,
    tell: mpsc::Sender<Heard>,
    heard: mpsc::Receiver<Heard>,
    /// A write to the virtual keyboard failed, and the core has been told.
    virtual_broken: bool,
    /// The same of the virtual pointing device.
    pointer_broken: bool,
    options: Options,
    fed: Instant,
}

/// What woke the loop.
enum Woke {
    Stop,
    Accepted(io::Result<UnixStream>),
    Heard(Heard),
    Device(DeviceEvent),
    Notice(Notice),
    Time,
}

fn now() -> Instant {
    tokio::time::Instant::now().into_std()
}

impl<D: Devices, A: Admission> Server<D, A> {
    /// Listens at `path`. Any user of the machine may connect: who is
    /// served is the admission's to say, not the file system's.
    pub fn bind(path: &Path, devices: D, admission: A, options: Options) -> io::Result<Server<D, A>> {
        match std::fs::symlink_metadata(path) {
            // A socket that nobody answers on was left by a helper that is
            // gone. Anything else there is not the helper's to remove.
            Ok(there) if there.file_type().is_socket() => {
                if std::os::unix::net::UnixStream::connect(path).is_ok() {
                    return Err(io::Error::new(io::ErrorKind::AddrInUse, format!("another helper listens at {}", path.display())));
                }
                std::fs::remove_file(path)?;
            }
            Ok(_) => return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} is there and is no socket", path.display()))),
            Err(_) => {}
        }
        let listener = UnixListener::bind(path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o666))?;
        let (tell, heard) = mpsc::channel(HEARD_WAITING);
        Ok(Server {
            core: Core::new(options.timing),
            devices,
            admission,
            listener,
            path: path.to_owned(),
            connections: BTreeMap::new(),
            leaving: Vec::new(),
            accept_from: now(),
            next_conn: 0,
            tell,
            heard,
            virtual_broken: false,
            pointer_broken: false,
            options,
            fed: now(),
        })
    }

    /// Serves until `stop` is done, then says goodbye and gives everything
    /// back.
    pub async fn run(mut self, stop: impl Future<Output = ()>) {
        tokio::pin!(stop);
        self.options.notifier.ready();
        info!("listening at {}", self.path.display());
        loop {
            let wake = self.turn();
            let woke = tokio::select! {
                () = &mut stop => Woke::Stop,
                accepted = self.listener.accept(), if self.accept_from <= now() => Woke::Accepted(accepted.map(|(stream, _)| stream)),
                Some(heard) = self.heard.recv() => Woke::Heard(heard),
                event = poll_fn(|cx| self.devices.poll_event(cx)) => Woke::Device(event),
                notice = poll_fn(|cx| self.admission.poll_notice(cx)) => Woke::Notice(notice),
                () = tokio::time::sleep_until(wake.into()) => Woke::Time,
            };
            match woke {
                Woke::Stop => break,
                Woke::Accepted(Ok(stream)) => self.accepted(stream),
                Woke::Accepted(Err(e)) => {
                    warn!("a connection could not be accepted: {e}");
                    self.accept_from = now() + ACCEPT_PAUSE;
                }
                Woke::Heard(heard) => self.heard(heard),
                Woke::Device(event) => self.take_in(of_device(event)),
                Woke::Notice(Notice::Answer { conn, answer }) => self.take_in(Input::Admission { conn, answer }),
                Woke::Notice(Notice::Session { conn, front }) => self.take_in(Input::Session { conn, front }),
                Woke::Notice(Notice::Sleep { coming, hold }) => {
                    self.take_in(Input::Sleep { coming });
                    // Only now, with the keyboards given back, may the
                    // machine go to sleep.
                    drop(hold);
                }
                Woke::Time => {}
            }
            if self.core.deadline().is_some_and(|due| due <= now()) {
                self.take_in(Input::Tick);
            }
        }
        self.stop().await;
    }

    /// What is done at every turn of the loop, whatever woke it: the signs
    /// of life. Returns when the loop must turn next at the latest.
    fn turn(&mut self) -> Instant {
        let now = now();
        let holding = self.core.holds_keyboards();
        if let Some(pulse) = &self.options.pulse {
            pulse.beat(now, holding);
        }
        let alive_every = self.options.notifier.alive_every();
        if alive_every.is_some_and(|every| now.saturating_duration_since(self.fed) >= every) {
            self.options.notifier.alive();
            self.fed = now;
        }
        let far = now + Duration::from_secs(3600);
        let pulse = if holding { now + TURN_AT_LEAST } else { far };
        let feed = alive_every.map_or(far, |every| self.fed + every);
        let accept = if self.accept_from > now { self.accept_from } else { far };
        self.core.deadline().unwrap_or(far).min(pulse).min(feed).min(accept)
    }

    fn accepted(&mut self, stream: UnixStream) {
        let peer = match stream.peer_cred() {
            Ok(cred) => Peer { pid: cred.pid(), uid: cred.uid() },
            Err(e) => {
                warn!("the kernel does not say who connected: {e}");
                return;
            }
        };
        self.leaving.retain(|(_, task)| !task.is_finished());
        let in_front = self.admission.front_user();
        let front = in_front == Some(peer.uid);
        let count = |of: &dyn Fn(u32) -> bool| {
            self.connections.values().filter(|c| of(c.peer().uid)).count() + self.leaving.iter().filter(|(uid, _)| of(*uid)).count()
        };
        let of_user = count(&|uid| uid == peer.uid);
        let of_others = count(&|uid| Some(uid) != in_front);
        if (!front && of_others >= MAX_CONNECTIONS) || of_user >= MAX_CONNECTIONS_PER_USER {
            // Dropped without a word: there is no room even to say so.
            debug!("a connection of user {} is turned away: too many are open", peer.uid);
            return;
        }
        self.next_conn += 1;
        let conn = self.next_conn;
        debug!("connection {conn}: user {}", peer.uid);
        self.connections.insert(conn, Connection::start(conn, peer, stream, self.tell.clone()));
        self.take_in(Input::Connected { conn, uid: peer.uid, front });
    }

    fn heard(&mut self, heard: Heard) {
        let (conn, input) = match heard {
            Heard::Message(conn, message) => (conn, Input::Message { conn, message }),
            Heard::Malformed(conn) => (conn, Input::Malformed { conn }),
            Heard::Gone(conn) => (conn, Input::Disconnected { conn }),
        };
        // A connection that the loop has closed may still have had
        // something on its way.
        if self.connections.contains_key(&conn) {
            self.take_in(input);
        }
    }

    /// Hands `input` to the core, does what the core wants done, and hands
    /// back to the core what came of that, until nothing is left to do.
    fn take_in(&mut self, input: Input) {
        let mut inputs = VecDeque::from([input]);
        let mut steps = 0;
        while let Some(input) = inputs.pop_front() {
            for action in self.core.handle(input, now()) {
                self.carry_out(action, &mut inputs);
            }
            steps += 1;
            if steps > MAX_STEPS {
                error!("one input set off more than {MAX_STEPS} steps: the rest is dropped");
                break;
            }
        }
    }

    fn carry_out(&mut self, action: Action, inputs: &mut VecDeque<Input>) {
        match action {
            Action::Send { conn, message } => {
                let Some(connection) = self.connections.get(&conn) else { return };
                if !connection.send(&message) {
                    // It does not read what it is sent. It is not waited for.
                    warn!("connection {conn} does not read: it is closed");
                    if let Some(connection) = self.connections.remove(&conn) {
                        connection.cut();
                    }
                    self.admission.forget(conn);
                    inputs.push_back(Input::Disconnected { conn });
                }
            }
            Action::Close { conn } => {
                self.admission.forget(conn);
                if let Some(connection) = self.connections.remove(&conn) {
                    debug!("connection {conn} is closed");
                    self.leaving.push((connection.peer().uid, connection.close()));
                }
            }
            Action::Admit { conn } => {
                if let Some(connection) = self.connections.get(&conn) {
                    self.admission.admit(conn, connection.peer());
                }
            }
            Action::Watch => self.devices.watch(),
            Action::Unwatch => self.devices.unwatch(),
            Action::Grab { device } => {
                let outcome = self.devices.grab(device);
                inputs.push_back(Input::Grab { device, outcome });
            }
            Action::Ungrab { device } => self.devices.ungrab(device),
            Action::MakeVirtual => {
                self.virtual_broken = false;
                let made = self.devices.make_virtual();
                if let Err(e) = &made {
                    error!("the virtual keyboard cannot be made: {e}");
                }
                inputs.push_back(Input::Virtual { ready: made.is_ok() });
            }
            Action::DropVirtual => {
                self.virtual_broken = false;
                self.devices.drop_virtual();
            }
            Action::Turn { turns } => {
                if self.virtual_broken {
                    return;
                }
                if let Err(e) = self.devices.turn(&turns) {
                    error!("the virtual keyboard cannot be written: {e}");
                    self.virtual_broken = true;
                    inputs.push_back(Input::Virtual { ready: false });
                }
            }
            Action::MakePointer => {
                self.pointer_broken = false;
                let made = self.devices.make_pointer();
                if let Err(e) = &made {
                    error!("the virtual pointing device cannot be made: {e}");
                }
                inputs.push_back(Input::Pointer { ready: made.is_ok() });
            }
            Action::DropPointer => {
                self.pointer_broken = false;
                self.devices.drop_pointer();
            }
            Action::Point { act } => {
                if self.pointer_broken {
                    return;
                }
                if let Err(e) = self.devices.point(act) {
                    error!("the virtual pointing device cannot be written: {e}");
                    self.pointer_broken = true;
                    inputs.push_back(Input::Pointer { ready: false });
                }
            }
            Action::Write { code, pressed } => {
                // Which key it is goes to no log, at any level: a log is
                // kept, and nothing that is typed may be.
                trace!(pressed, "a key is typed");
                if self.virtual_broken {
                    return;
                }
                if let Err(e) = self.devices.write_key(code, pressed) {
                    error!("the virtual keyboard cannot be written: {e}");
                    self.virtual_broken = true;
                    inputs.push_back(Input::Virtual { ready: false });
                }
            }
        }
    }

    async fn stop(mut self) {
        info!("stopping");
        self.options.notifier.stopping();
        self.take_in(Input::Shutdown);
        // Whatever the core left open is closed all the same.
        for (_, connection) in std::mem::take(&mut self.connections) {
            self.leaving.push((connection.peer().uid, connection.close()));
        }
        let goodbyes = async {
            for (_, task) in self.leaving.drain(..) {
                let _ = task.await;
            }
        };
        let _ = tokio::time::timeout(GOODBYE_TIME, goodbyes).await;
        self.devices.unwatch();
        self.devices.drop_virtual();
        self.devices.drop_pointer();
        let _ = std::fs::remove_file(&self.path);
    }
}

fn of_device(event: DeviceEvent) -> Input {
    match event {
        DeviceEvent::Appeared { device, name, kind } => Input::Appeared { device, name, kind },
        DeviceEvent::Vanished { device } => Input::Vanished { device },
        DeviceEvent::Key { device, code, value } => Input::Key { device, code, value },
        DeviceEvent::Turned { device, turns } => Input::Turned { device, turns },
        DeviceEvent::Lights { num, caps, scroll } => Input::Lights { num, caps, scroll },
    }
}
