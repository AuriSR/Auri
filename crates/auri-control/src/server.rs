use crate::{Config, CoreLink, CoreRequest, CoreStatus, OutputView, RunOutcome};
use auri_protocol::{
    method, AutomationStatus, Barrier, CommandId, CommandList, ErrorKind, OutputGet, OutputKind, Request, Response, RpcError, Run, RunResult,
    SessionInfo, Settled, Status, Tier, WaitSettled, MAX_LINE, METHODS, PROTOCOL,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::oneshot;
use tokio::task::JoinSet;
use tokio::time::Instant;

#[path = "server_page.rs"]
mod page;
#[path = "server_session.rs"]
mod session;
#[path = "server_viewer.rs"]
mod viewer;
#[path = "server_window.rs"]
mod window;

use page::{fit, shorten, PAGE_ENVELOPE};
use session::{Registered, Session, HOW_TO_ENABLE, ONLY_THE_INTERFACE};

/// Connections served at once; one more is told `busy` and closed.
const MAX_CONNECTIONS: usize = 32;
/// Requests a session may make in a burst, and per second after it.
const RATE: f64 = 200.0;
/// Messages in a row that are not requests before the connection is closed.
const MAX_BAD: u32 = 8;
/// How long a connection may stay silent before its `hello`.
const HELLO_DEADLINE: Duration = Duration::from_secs(10);
/// How long the state owner may take to answer a status request.
const STATUS_WAIT: Duration = Duration::from_secs(1);
/// How long the state owner may take to run a command or reach a barrier.
const CORE_WAIT: Duration = Duration::from_secs(30);
const DEFAULT_PAGE: usize = 200;
const MAX_PAGE: usize = 1000;
const MAX_OUTPUT_WAIT: Duration = Duration::from_secs(30);
const DEFAULT_SETTLE: Duration = Duration::from_secs(5);
const MAX_SETTLE: Duration = Duration::from_millis(auri_protocol::MAX_SETTLE_MS);
const DEFAULT_QUIET: Duration = Duration::from_millis(150);
const MAX_QUIET: Duration = Duration::from_millis(auri_protocol::MAX_QUIET_MS);

struct Shared {
    cfg: Config,
    core: CoreLink,
    output: Arc<dyn OutputView>,
    sessions: Mutex<HashMap<String, SessionInfo>>,
    next_session: AtomicU64,
}

/// The running server. Dropping it stops it and removes the socket.
pub struct Server {
    path: PathBuf,
    shared: Arc<Shared>,
    accept: tokio::task::JoinHandle<()>,
}

impl Server {
    /// Sessions of programs open right now; Auri's own interface is not one.
    pub fn sessions(&self) -> usize {
        self.shared.sessions.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len()
    }

    pub fn socket(&self) -> &Path {
        &self.path
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Ends every session with it: they live in the accept task.
        self.accept.abort();
        let _ = std::fs::remove_file(&self.path);
    }
}

/// The user this process runs as, from what the kernel publishes about it.
fn own_uid() -> io::Result<u32> {
    Ok(std::fs::metadata("/proc/self")?.uid())
}

/// Start serving on `cfg.socket`. Must be called inside a tokio runtime.
///
/// The socket is reachable by its owner only, and every connection's peer is
/// checked to be the same user. A socket file nobody listens on is replaced;
/// one that answers means another Auri is serving, and is left alone.
pub fn serve(cfg: Config, core: CoreLink, output: Arc<dyn OutputView>) -> io::Result<Server> {
    let uid = own_uid()?;
    let path = cfg.socket.clone();
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        let meta = std::fs::metadata(dir)?;
        if meta.uid() != uid {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("{} belongs to another user", dir.display())));
        }
        // Auri's own directory is for the user alone.
        if dir.file_name().is_some_and(|n| n == "auri") && meta.permissions().mode() & 0o077 != 0 {
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    if let Ok(meta) = std::fs::symlink_metadata(&path) {
        // Only a socket nobody serves is ever removed; never some other file that happens to be there.
        if !meta.file_type().is_socket() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} exists and is not a socket", path.display())));
        }
        if std::os::unix::net::UnixStream::connect(&path).is_ok() {
            return Err(io::Error::new(io::ErrorKind::AddrInUse, format!("something is already serving {}", path.display())));
        }
        std::fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    let shared = Arc::new(Shared { cfg, core, output, sessions: Mutex::new(HashMap::new()), next_session: AtomicU64::new(1) });
    let accept = tokio::spawn(accept_loop(listener, shared.clone(), uid));
    Ok(Server { path, shared, accept })
}

async fn accept_loop(listener: UnixListener, shared: Arc<Shared>, uid: u32) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
            accepted = listener.accept() => {
                let stream = match accepted {
                    Ok((s, _)) => s,
                    Err(e) => {
                        tracing::warn!(error = %e, "control socket: accept failed");
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        continue;
                    }
                };
                // The socket's mode already keeps other users out; this is the second lock.
                let peer = match stream.peer_cred() {
                    Ok(cred) if cred.uid() == uid => cred.pid().and_then(|p| u32::try_from(p).ok()),
                    _ => {
                        tracing::warn!("control socket: connection from another user refused");
                        continue;
                    }
                };
                if connections.len() >= MAX_CONNECTIONS {
                    connections.spawn(refuse(stream));
                    continue;
                }
                // Whether this is Auri's own interface is decided now and never
                // asked again: the number that names the process at the other
                // end may name another process once that one has ended.
                let interface = peer.is_some_and(|pid| shared.cfg.interface.is(pid));
                connections.spawn(connection(shared.clone(), stream, interface));
            }
        }
    }
}

async fn refuse(mut stream: UnixStream) {
    let line = encode(&Response::err(Value::Null, ErrorKind::Busy.error("too many connections")));
    let _ = tokio::time::timeout(Duration::from_secs(1), stream.write_all(line.as_bytes())).await;
}

fn encode(response: &Response) -> String {
    let written = |r: &Response| {
        serde_json::to_string(r).unwrap_or_else(|_| r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32603,"message":"internal"}}"#.into())
    };
    let mut line = written(response);
    // An answer longer than the other side reads would end its connection:
    // the request is refused instead.
    if line.len() >= MAX_LINE {
        line = written(&Response::err(response.id.clone(), ErrorKind::TooLarge.error("the answer is too long")));
    }
    line.push('\n');
    line
}

async fn connection(shared: Arc<Shared>, stream: UnixStream, interface: bool) {
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let mut session = Session::new(interface);
    let mut registered = Registered(&shared, None);
    loop {
        let mut line = Vec::new();
        let mut bounded = (&mut reader).take(MAX_LINE as u64 + 1);
        let read = bounded.read_until(b'\n', &mut line);
        let n = if session.info.is_none() {
            match tokio::time::timeout(HELLO_DEADLINE, read).await {
                Ok(r) => r,
                Err(_) => break,
            }
        } else {
            read.await
        };
        match n {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if line.len() > MAX_LINE {
            let _ = write.write_all(encode(&Response::err(Value::Null, ErrorKind::TooLarge.error("message too long"))).as_bytes()).await;
            break;
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let response = shared.handle(&mut session, &line).await;
        if registered.1.is_none() {
            registered.1 = session.info.as_ref().map(|i| i.session.clone());
        }
        if let Some(r) = response {
            if write.write_all(encode(&r).as_bytes()).await.is_err() {
                break;
            }
        }
        if session.close || session.bad >= MAX_BAD {
            break;
        }
    }
}

fn params<T: DeserializeOwned>(value: &Value) -> Result<T, RpcError> {
    let value = if value.is_null() { json!({}) } else { value.clone() };
    serde_json::from_value(value).map_err(|e| ErrorKind::InvalidParams.error(e.to_string()))
}

fn result<T: serde::Serialize>(value: T) -> Result<Value, RpcError> {
    serde_json::to_value(value).map_err(|e| ErrorKind::Internal.error(e.to_string()))
}

impl Shared {
    /// Answer one message. `None` for a notification.
    async fn handle(&self, session: &mut Session, line: &[u8]) -> Option<Response> {
        let value: Value = match serde_json::from_slice(line) {
            Ok(v) => v,
            Err(_) => {
                session.bad += 1;
                return Some(Response::err(Value::Null, ErrorKind::Parse.error("not JSON")));
            }
        };
        let id = value.get("id").cloned();
        let request: Request = match serde_json::from_value(value) {
            Ok(r) => r,
            Err(_) => {
                session.bad += 1;
                return Some(Response::err(id.unwrap_or(Value::Null), ErrorKind::InvalidRequest.error("not a request")));
            }
        };
        let answerable = !matches!(request.id, None | Some(Value::Null));
        let id = request.id.clone().unwrap_or(Value::Null);
        if request.jsonrpc != "2.0" || matches!(id, Value::Array(_) | Value::Object(_) | Value::Bool(_)) {
            session.bad += 1;
            return Some(Response::err(Value::Null, ErrorKind::InvalidRequest.error("not a JSON-RPC 2.0 request")));
        }
        session.bad = 0;
        let outcome = if session.allowed() { self.dispatch(session, &request).await } else { Err(ErrorKind::Busy.error("too many requests")) };
        answerable.then(|| match outcome {
            Ok(v) => Response::ok(id, v),
            Err(e) => Response::err(id, e),
        })
    }

    fn level(&self) -> &'static str {
        match self.cfg.automation {
            Tier::Basic => "off",
            t => t.name(),
        }
    }

    fn session_count(&self) -> u32 {
        self.sessions.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len() as u32
    }

    async fn ask<T>(&self, make: impl FnOnce(oneshot::Sender<T>) -> CoreRequest, wait: Duration) -> Result<T, RpcError> {
        let (tx, rx) = oneshot::channel();
        self.core.0.try_send(make(tx)).map_err(|e| match e {
            tokio::sync::mpsc::error::TrySendError::Full(_) => ErrorKind::Busy.error("Auri is busy"),
            tokio::sync::mpsc::error::TrySendError::Closed(_) => ErrorKind::Unavailable.error("Auri is stopping"),
        })?;
        match tokio::time::timeout(wait, rx).await {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(_)) => Err(ErrorKind::Unavailable.error("Auri is stopping")),
            Err(_) => Err(ErrorKind::Unavailable.error("Auri is not responding")),
        }
    }

    async fn dispatch(&self, session: &mut Session, request: &Request) -> Result<Value, RpcError> {
        let name = request.method.as_str();
        let Some((_, needed)) = METHODS.iter().find(|(m, _)| *m == name) else {
            return Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}")));
        };
        if name == method::HELLO {
            return self.hello(session, params(&request.params)?);
        }
        let Some(tier) = session.tier() else {
            return Err(ErrorKind::NoSession.error("say hello first"));
        };
        if tier < *needed {
            let how = if *needed == Tier::Configure { ONLY_THE_INTERFACE } else { HOW_TO_ENABLE };
            return Err(RpcError::denied(*needed, format!("{name} needs the {} tier. {how}", needed.name())));
        }
        if *needed == Tier::Configure {
            if auri_protocol::is_browse_window_method(name) {
                return self.browse_window(name, &request.params).await;
            }
            if name.starts_with("speech-viewer.") {
                return self.speech_viewer(name, &request.params).await;
            }
            return match &self.cfg.configurator {
                Some(configurator) => configurator.call(name, request.params.clone()).await,
                None => Err(ErrorKind::Unavailable.error("this Auri cannot be configured while it runs")),
            };
        }
        match name {
            // What the `auri addon` commands of the same user tell the add-ons' keeper.
            method::ADDONS_RESCAN | method::ADDONS_OPEN => match &self.cfg.configurator {
                Some(configurator) => configurator.call(name, request.params.clone()).await,
                None => Err(ErrorKind::Unavailable.error("this Auri runs no add-ons")),
            },
            method::SESSION_INFO => result(session.info.clone()),
            method::SESSION_ELEVATE => self.elevate(session, params(&request.params)?),
            method::SESSION_CLOSE => {
                session.close = true;
                Ok(Value::Null)
            }
            method::STATUS_GET => {
                let core = self.ask(CoreRequest::Status, STATUS_WAIT).await.ok();
                result(self.status(core))
            }
            method::COMMAND_LIST => result(CommandList { commands: self.cfg.commands.clone() }),
            method::COMMAND_DESCRIBE => {
                let wanted: CommandId = params(&request.params)?;
                match self.cfg.commands.iter().find(|c| c.id == wanted.id) {
                    Some(c) => result(c),
                    None => Err(ErrorKind::UnknownCommand.error(format!("no command {:?}", wanted.id))),
                }
            }
            method::COMMAND_RUN => {
                let run: Run = params(&request.params)?;
                // A command of an add-on is in no list here: whether there is one, the state owner says.
                let needed = match self.cfg.commands.iter().find(|c| c.id == run.id) {
                    Some(command) => command.tier,
                    None if crate::addon_command_parts(&run.id).is_some() => Tier::Control,
                    None => return Err(ErrorKind::UnknownCommand.error(format!("no command {:?}", run.id))),
                };
                if tier < needed {
                    return Err(RpcError::denied(needed, format!("{} needs the {} tier. {HOW_TO_ENABLE}", run.id, needed.name())));
                }
                // The audit trail: who ran what. Never what it produced.
                let who = session.info.as_ref().map(|i| (i.session.as_str(), i.client.name.as_str())).unwrap_or_default();
                tracing::info!(session = who.0, client = who.1, command = %run.id, "command run through the control socket");
                let (id, repeat) = (run.id.clone(), run.repeat.clamp(1, 9));
                match self.ask(|reply| CoreRequest::Run { id, repeat, reply }, CORE_WAIT).await? {
                    RunOutcome::Unknown => Err(ErrorKind::UnknownCommand.error(format!("no command {:?}", run.id))),
                    RunOutcome::Unavailable => Err(ErrorKind::Unavailable.error(format!("{} is unavailable in secure mode", run.id))),
                    RunOutcome::Done(output) => result(RunResult { output }),
                }
            }
            method::OUTPUT_GET => {
                let get: OutputGet = params(&request.params)?;
                let limit = get.limit.map_or(DEFAULT_PAGE, |l| (l as usize).clamp(1, MAX_PAGE));
                let kinds = get.kinds.unwrap_or_else(|| vec![OutputKind::Speech]);
                let deadline = Instant::now() + Duration::from_millis(get.wait_ms.unwrap_or(0)).min(MAX_OUTPUT_WAIT);
                let mut news = self.output.watch();
                loop {
                    // Seen before reading, so that nothing added in between is missed.
                    news.borrow_and_update();
                    let page = fit(self.output.page(get.since, limit, &kinds));
                    if !page.entries.is_empty() || page.gap {
                        return result(page);
                    }
                    match tokio::time::timeout_at(deadline, news.changed()).await {
                        Ok(Ok(())) => {}
                        _ => return result(page),
                    }
                }
            }
            method::OUTPUT_LAST => result(self.output.last_speech().map(|mut entry| {
                shorten(&mut entry, MAX_LINE - PAGE_ENVELOPE);
                entry
            })),
            method::WAIT_SETTLED => {
                let wait: WaitSettled = params(&request.params)?;
                let timeout = wait.timeout_ms.map_or(DEFAULT_SETTLE, Duration::from_millis).min(MAX_SETTLE);
                let quiet = wait.quiet_ms.map_or(DEFAULT_QUIET, Duration::from_millis).min(MAX_QUIET);
                let speech = wait.speech;
                let settled: Settled = self.ask(|reply| CoreRequest::Settled { timeout, quiet, speech, reply }, timeout + CORE_WAIT).await?;
                result(settled)
            }
            method::BARRIER => result(Barrier { seq: self.ask(CoreRequest::Barrier, CORE_WAIT).await? }),
            method::AUTOMATION_STATUS => result(AutomationStatus { level: self.level().into(), sessions: self.session_count() }),
            method::AUTOMATION_ENABLE | method::AUTOMATION_DISABLE => Err(ErrorKind::Unavailable.error(HOW_TO_ENABLE)),
            _ => Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}"))),
        }
    }

    fn status(&self, core: Option<CoreStatus>) -> Status {
        Status {
            version: self.cfg.version.clone(),
            protocol: PROTOCOL.into(),
            responsive: core.is_some(),
            automation: self.level().into(),
            sessions: self.session_count(),
            speech_backend: self.cfg.speech_backend.clone(),
            uptime_seconds: core.as_ref().map(|c| c.uptime.as_secs()),
            keyboard: core.as_ref().map(|c| c.keyboard.to_string()),
            active_application: core.as_ref().and_then(|c| c.active_application.clone()),
            events_received: core.as_ref().map(|c| c.events_received),
            announcements: core.as_ref().map(|c| c.announcements),
            commands_run: core.as_ref().map(|c| c.commands_run),
            last_output: core.as_ref().map(|c| c.last_output),
        }
    }
}
