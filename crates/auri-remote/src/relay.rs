//! A relay server hosted on this computer, as NVDA's "Host locally": the
//! computers of a session connect to it, and it passes what each sends to
//! the others. One channel, whose key is the server's password.
//!
//! As NVDA's server does: a client says its protocol version and joins with
//! the key; a wrong key is answered with an error and the connection is
//! closed. The client that joins is told who is there (`channel_joined`),
//! the others that it came (`client_joined`); everything it sends after
//! that goes to the others with its number as `origin`, but for what only
//! the server says; when it leaves, the others are told (`client_left`).
//! Every five minutes each client is pinged. Lines are at most 64 KB before
//! joining, 10 MB after. Clients of the first version of the protocol get
//! no `origin`, `clients` or `client`.
//!
//! Unlike NVDA's server, it keeps its key from being guessed (see
//! `relay_guard.rs`), closes a connection that has not joined in half a minute, and
//! closes one that does not read what it is sent rather than keep it all.

use crate::lines::{Lines, Read};
use crate::message::{line, MAX_LINE, MAX_UNJOINED_LINE};
use crate::protocol::kind;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Notify};
use tokio_rustls::TlsAcceptor;

#[path = "relay_guard.rs"]
mod guard;

/// How often clients are pinged (NVDA's server: 300 seconds).
pub const PING_INTERVAL: Duration = Duration::from_secs(300);
/// How long a connection may take to join, its TLS handshake aside (in tests, less).
const JOIN_DEADLINE: Duration = if cfg!(test) { Duration::from_millis(500) } else { Duration::from_secs(30) };
/// The most a client may have waiting to be written to it: two of the longest lines.
const QUEUE_BUDGET: usize = 2 * MAX_LINE;
/// How long what waits for a client that is closed may take to go out.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);

/// What waits to be written to one client, within [`QUEUE_BUDGET`]: a client
/// that does not read is closed, not kept more for.
#[derive(Clone, Debug)]
struct Outbox {
    tx: mpsc::UnboundedSender<Vec<u8>>,
    queued: Arc<AtomicUsize>,
    /// Told when the client is to be closed.
    kick: Arc<Notify>,
}

impl Outbox {
    fn push(&self, bytes: Vec<u8>) {
        let n = bytes.len();
        if self.queued.fetch_add(n, Ordering::Relaxed) + n > QUEUE_BUDGET {
            self.queued.fetch_sub(n, Ordering::Relaxed);
            self.kick.notify_one();
            return;
        }
        if self.tx.send(bytes).is_err() {
            self.queued.fetch_sub(n, Ordering::Relaxed);
        }
    }
}

#[derive(Debug)]
struct Client {
    outbox: Outbox,
    joined: bool,
    mode: Option<String>,
    version: u64,
}

#[derive(Default, Debug)]
struct State {
    clients: BTreeMap<u64, Client>,
    next_id: u64,
    guard: guard::Guard,
}

/// What the tasks of a relay share.
struct Shared {
    state: Mutex<State>,
    key: String,
    wrong_keys: Arc<Notify>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A relay server that is listening. Dropping it does not stop it: [`Relay::stop`] does.
pub struct Relay {
    stop: tokio::sync::watch::Sender<bool>,
    wrong_keys: Arc<Notify>,
    /// The addresses it listens on.
    pub addresses: Vec<SocketAddr>,
}

impl Relay {
    /// Listen on `port` of every address of this computer, v4 and v6, with
    /// this TLS configuration and `key` as the channel's password. Fails
    /// when neither can be listened on.
    pub async fn start(port: u16, key: String, tls: Arc<rustls::ServerConfig>) -> std::io::Result<Relay> {
        let mut listeners = Vec::new();
        let mut last_error = None;
        for address in [SocketAddr::from(([0, 0, 0, 0], port)), SocketAddr::from(([0u16; 8], port))] {
            match listen(address) {
                Ok(l) => listeners.push(l),
                Err(e) => last_error = Some(e),
            }
        }
        if listeners.is_empty() {
            return Err(last_error.unwrap_or_else(|| std::io::Error::other("nothing to listen on")));
        }
        Self::serve(listeners, key, tls)
    }

    /// Serve on listeners already made (a test listens on a port of its own choosing).
    pub fn serve(listeners: Vec<TcpListener>, key: String, tls: Arc<rustls::ServerConfig>) -> std::io::Result<Relay> {
        let (stop, stopped) = tokio::sync::watch::channel(false);
        let wrong_keys = Arc::new(Notify::new());
        let state = Mutex::new(State { next_id: 1, ..State::default() });
        let shared = Arc::new(Shared { state, key, wrong_keys: wrong_keys.clone() });
        let acceptor = TlsAcceptor::from(tls);
        let mut addresses = Vec::new();
        for listener in listeners {
            addresses.push(listener.local_addr()?);
            let (shared, acceptor, mut stopped) = (shared.clone(), acceptor.clone(), stopped.clone());
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = stopped.changed() => break,
                        accepted = listener.accept() => {
                            let (stream, from) = match accepted {
                                Ok(accepted) => accepted,
                                // Out of descriptors, say: a moment before the next try, not a loop that spins.
                                Err(e) => {
                                    tracing::debug!(%e, "remote access: the relay could not accept a connection");
                                    tokio::time::sleep(Duration::from_millis(100)).await;
                                    continue;
                                }
                            };
                            let place = guard::place(from.ip());
                            if !shared.lock().guard.admit(place) {
                                tracing::debug!(%from, "remote access: the relay has too many connections; this one is closed");
                                continue;
                            }
                            let counted = Counted { shared: shared.clone(), place, joined: false };
                            let _ = stream.set_nodelay(true);
                            tracing::info!(%from, "remote access: a client connects to the relay");
                            tokio::spawn(client(stream, acceptor.clone(), counted, stopped.clone()));
                        }
                    }
                }
            });
        }
        let (pinged, mut stopped_ping) = (shared, stopped);
        tokio::spawn(async move {
            let mut every = tokio::time::interval(PING_INTERVAL);
            every.tick().await;
            loop {
                tokio::select! {
                    _ = stopped_ping.changed() => break,
                    _ = every.tick() => {
                        let state = pinged.lock();
                        for c in state.clients.values().filter(|c| c.joined) {
                            c.outbox.push(line(kind::PING, json!({})));
                        }
                    }
                }
            }
        });
        Ok(Relay { stop, wrong_keys, addresses })
    }

    /// Stop listening and close every connection.
    pub fn stop(&self) {
        let _ = self.stop.send(true);
    }

    /// Told when many wrong keys were given: someone may be trying to guess the key.
    pub fn wrong_keys(&self) -> Arc<Notify> {
        self.wrong_keys.clone()
    }
}

fn listen(address: SocketAddr) -> std::io::Result<TcpListener> {
    let domain = if address.is_ipv6() { socket2::Domain::IPV6 } else { socket2::Domain::IPV4 };
    let socket = socket2::Socket::new(domain, socket2::Type::STREAM, Some(socket2::Protocol::TCP))?;
    // A server that has just stopped can listen on its port again at once,
    // and the v6 socket leaves v4 to the other one, as on Windows.
    socket.set_reuse_address(true)?;
    if address.is_ipv6() {
        socket.set_only_v6(true)?;
    }
    socket.set_nonblocking(true)?;
    socket.bind(&address.into())?;
    socket.listen(16)?;
    TcpListener::from_std(socket.into())
}

/// A connection the guard counts, from where it was accepted until it ends.
struct Counted {
    shared: Arc<Shared>,
    place: IpAddr,
    joined: bool,
}

impl Counted {
    fn join(&mut self) {
        if !self.joined {
            self.joined = true;
            self.shared.lock().guard.joined(self.place);
        }
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.shared.lock().guard.ended(self.place, self.joined);
    }
}

/// The message as it goes to client `to`: with the sender's number, and the
/// fields a client of the first version does not know left out.
fn for_client(mut object: Map<String, Value>, origin: Option<u64>, to: &Client) -> Vec<u8> {
    object.remove("origin");
    if to.version > 1 {
        if let Some(origin) = origin {
            object.insert("origin".into(), json!(origin));
        }
    } else {
        object.remove("clients");
        object.remove("client");
    }
    let mut bytes = serde_json::to_vec(&Value::Object(object)).unwrap_or_default();
    bytes.push(b'\n');
    bytes
}

fn send_to_others(state: &State, from: u64, object: &Map<String, Value>) {
    for (id, c) in &state.clients {
        if *id != from && c.joined {
            c.outbox.push(for_client(object.clone(), Some(from), c));
        }
    }
}

fn describe(id: u64, c: &Client) -> Value {
    json!({ "id": id, "connection_type": c.mode })
}

/// What becomes of a connection after one of its lines.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    Go,
    Joined,
    Close,
}

/// One message from client `id`, from `place`.
fn handle(shared: &Shared, id: u64, place: IpAddr, outbox: &Outbox, object: Map<String, Value>, kind: &str) -> Next {
    let mut s = shared.lock();
    let joined = s.clients.get(&id).is_some_and(|c| c.joined);
    if joined {
        // What only the server says is not passed on: from a client it is a forgery.
        if !kind::SERVER_ONLY.contains(&kind) {
            send_to_others(&s, id, &object);
        }
        return Next::Go;
    }
    match kind {
        kind::PROTOCOL_VERSION => {
            if let (Some(version), Some(c)) = (object.get("version").and_then(Value::as_u64).filter(|v| *v > 0), s.clients.get_mut(&id)) {
                c.version = version;
            }
        }
        kind::JOIN => {
            let key = shared.key.as_str();
            if object.get("channel").and_then(Value::as_str) != Some(key) {
                tracing::warn!(id, "remote access: a client gave the relay a wrong key");
                outbox.push(line(kind::ERROR, json!({ "message": "incorrect_password" })));
                if s.guard.wrong(std::time::Instant::now()) {
                    shared.wrong_keys.notify_one();
                }
                return Next::Close;
            }
            s.guard.let_in(place);
            let mode = object.get("connection_type").and_then(Value::as_str).map(str::to_string);
            let others: Vec<(u64, Value)> =
                s.clients.iter().filter(|(other, c)| **other != id && c.joined).map(|(other, c)| (*other, describe(*other, c))).collect();
            let Some(me) = s.clients.get_mut(&id) else { return Next::Close };
            me.joined = true;
            me.mode = mode;
            let joined_message = json!({
                "type": kind::CHANNEL_JOINED,
                "channel": key,
                "user_ids": others.iter().map(|(o, _)| *o).collect::<Vec<_>>(),
                "clients": others.into_iter().map(|(_, d)| d).collect::<Vec<_>>(),
            });
            let me = &s.clients[&id];
            if let Value::Object(o) = joined_message {
                outbox.push(for_client(o, None, me));
            }
            if let Value::Object(o) = json!({ "type": kind::CLIENT_JOINED, "user_id": id, "client": describe(id, me) }) {
                send_to_others(&s, id, &o);
            }
            return Next::Joined;
        }
        _ => {}
    }
    Next::Go
}

async fn client(stream: TcpStream, acceptor: TlsAcceptor, mut counted: Counted, mut stopped: tokio::sync::watch::Receiver<bool>) {
    let Ok(Ok(tls)) = tokio::time::timeout(Duration::from_secs(30), acceptor.accept(stream)).await else { return };
    let shared = counted.shared.clone();
    let (reader, mut writer) = tokio::io::split(tls);
    let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let outbox = Outbox { tx, queued: Arc::new(AtomicUsize::new(0)), kick: Arc::new(Notify::new()) };
    let id = {
        let mut s = shared.lock();
        let id = s.next_id;
        s.next_id += 1;
        s.clients.insert(id, Client { outbox: outbox.clone(), joined: false, mode: None, version: 1 });
        id
    };
    let queued = outbox.queued.clone();
    let mut writing = tokio::spawn(async move {
        while let Some(bytes) = rx.recv().await {
            let written = writer.write_all(&bytes).await.is_ok();
            queued.fetch_sub(bytes.len(), Ordering::Relaxed);
            if !written {
                break;
            }
        }
        let _ = writer.shutdown().await;
    });
    let deadline = tokio::time::Instant::now() + JOIN_DEADLINE;
    let mut lines = Lines::new(reader);
    loop {
        let limit = if counted.joined { MAX_LINE } else { MAX_UNJOINED_LINE };
        let read = tokio::select! {
            _ = stopped.changed() => break,
            // Sent more than it reads: closed.
            _ = outbox.kick.notified() => break,
            _ = tokio::time::sleep_until(deadline), if !counted.joined => break,
            read = lines.next(limit) => read,
        };
        let Ok(Read::Line(bytes)) = read else { break };
        let Ok(Value::Object(object)) = serde_json::from_slice::<Value>(&bytes) else { continue };
        let Some(kind) = object.get("type").and_then(Value::as_str).map(str::to_string) else { continue };
        if !counted.joined && kind == kind::JOIN {
            // Its turn comes before its key is looked at, right or wrong.
            // One whose turn is too far away is closed, its key not looked at.
            let Some(wait) = shared.lock().guard.wait(counted.place, std::time::Instant::now()) else {
                tracing::debug!(id, "remote access: a try to join the relay came too soon after many others");
                break;
            };
            if !wait.is_zero() {
                tokio::select! {
                    _ = stopped.changed() => break,
                    _ = tokio::time::sleep_until(deadline) => break,
                    _ = tokio::time::sleep(wait) => {}
                }
            }
        }
        match handle(&shared, id, counted.place, &outbox, object, &kind) {
            Next::Go => {}
            Next::Joined => counted.join(),
            Next::Close => break,
        }
    }
    {
        let mut s = shared.lock();
        if let Some(gone) = s.clients.remove(&id) {
            if gone.joined {
                if let Value::Object(o) = json!({ "type": kind::CLIENT_LEFT, "user_id": id, "client": describe(id, &gone) }) {
                    send_to_others(&s, id, &o);
                }
            }
        }
    }
    drop(outbox);
    // What was queued for it goes out before the connection is closed (a wrong
    // key's error), for a short while: a peer that does not read keeps nothing.
    if tokio::time::timeout(FLUSH_TIMEOUT, &mut writing).await.is_err() {
        writing.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outbox() -> (Outbox, mpsc::UnboundedReceiver<Vec<u8>>) {
        let (tx, rx) = mpsc::unbounded_channel();
        (Outbox { tx, queued: Arc::new(AtomicUsize::new(0)), kick: Arc::new(Notify::new()) }, rx)
    }

    #[tokio::test]
    async fn a_client_that_does_not_read_is_closed_once_too_much_waits_for_it() {
        let (outbox, mut rx) = outbox();
        let big = vec![b'a'; MAX_LINE];
        outbox.push(big.clone());
        outbox.push(big.clone());
        assert_eq!(outbox.queued.load(Ordering::Relaxed), 2 * MAX_LINE);
        // Over the budget: not kept, and the client is told to close.
        outbox.push(b"more\n".to_vec());
        assert_eq!(outbox.queued.load(Ordering::Relaxed), 2 * MAX_LINE);
        tokio::time::timeout(Duration::from_secs(1), outbox.kick.notified()).await.expect("the client is to be closed");
        assert_eq!(rx.recv().await.map(|b| b.len()), Some(MAX_LINE));
        assert_eq!(rx.recv().await.map(|b| b.len()), Some(MAX_LINE));
        assert!(rx.try_recv().is_err(), "nothing past the budget was queued");
    }

    #[tokio::test]
    async fn a_connection_that_does_not_join_in_time_is_closed() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let identity = crate::Identity::generate().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let relay = Relay::serve(vec![listener], "k".into(), identity.server_config().unwrap()).unwrap();
        let (config, _) = crate::tls::client_config(crate::Trust { fingerprint: None, insecure: true }).unwrap();
        let tcp = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let mut tls = tokio_rustls::TlsConnector::from(config).connect(crate::tls::server_name("127.0.0.1"), tcp).await.unwrap();
        tls.write_all(&crate::message::protocol_version()).await.unwrap();
        let mut rest = Vec::new();
        let read = tokio::time::timeout(Duration::from_secs(5), tls.read_to_end(&mut rest)).await;
        assert!(read.is_ok(), "the relay closed the connection that did not join");
        assert!(rest.is_empty(), "and said nothing to it");
        relay.stop();
    }

    #[test]
    fn what_only_the_server_says_is_not_passed_on_from_a_client() {
        let shared = Shared { state: Mutex::new(State { next_id: 3, ..State::default() }), key: "k".into(), wrong_keys: Arc::new(Notify::new()) };
        let (sender, _) = outbox();
        let (other, mut heard) = outbox();
        for (id, outbox) in [(1, sender.clone()), (2, other)] {
            shared.lock().clients.insert(id, Client { outbox, joined: true, mode: None, version: 2 });
        }
        let place = IpAddr::from([127, 0, 0, 1]);
        for forged in kind::SERVER_ONLY {
            let Value::Object(o) = json!({ "type": forged, "motd": "forged", "message": "incorrect_password" }) else { unreachable!() };
            assert_eq!(handle(&shared, 1, place, &sender, o, forged), Next::Go);
        }
        assert!(heard.try_recv().is_err(), "no forgery reached the other client");
        let Value::Object(o) = json!({ "type": kind::SPEAK, "sequence": ["hello"] }) else { unreachable!() };
        handle(&shared, 1, place, &sender, o, kind::SPEAK);
        let passed: Value = serde_json::from_slice(&heard.try_recv().unwrap()).unwrap();
        assert_eq!(passed, json!({ "type": "speak", "sequence": ["hello"], "origin": 1 }));
    }
}
