//! A control server against a stand-in for the state owner, and raw
//! connections to it, for the tests of the control server.
#![allow(dead_code)]
use auri_control::{serve, Config, CoreRequest, CoreStatus, OutputView, RunOutcome, Server};
use auri_protocol::{CommandInfo, OutputEntry, OutputKind, OutputPage, SeqRange, Settled, Tier};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::watch;

/// A private directory for one test, removed when the test ends.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new() -> Dir {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("auri-ctl-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    pub fn socket(&self) -> PathBuf {
        self.0.join("auri").join("control.sock")
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An output log with whatever the test puts in it.
pub struct FakeLog {
    pub entries: Mutex<Vec<OutputEntry>>,
    pub newest: watch::Sender<u64>,
}

impl FakeLog {
    pub fn new() -> Arc<FakeLog> {
        Arc::new(FakeLog { entries: Mutex::new(Vec::new()), newest: watch::channel(0).0 })
    }
    pub fn say(&self, text: &str) -> u64 {
        let mut e = self.entries.lock().unwrap();
        let seq = e.len() as u64 + 1;
        e.push(OutputEntry { seq, time_ms: 1, kind: OutputKind::Speech, text: text.into(), untrusted: true, fate: None, latency_ms: None });
        self.newest.send_replace(seq);
        seq
    }
}

impl OutputView for FakeLog {
    fn page(&self, since: u64, limit: usize, kinds: &[OutputKind]) -> OutputPage {
        let e = self.entries.lock().unwrap();
        let wanted: Vec<OutputEntry> = e.iter().filter(|x| x.seq > since && kinds.contains(&x.kind)).cloned().collect();
        OutputPage { more: wanted.len() > limit, entries: wanted.into_iter().take(limit).collect(), last: e.len() as u64, gap: false }
    }
    fn last_speech(&self) -> Option<OutputEntry> {
        self.entries.lock().unwrap().last().cloned()
    }
    fn watch(&self) -> watch::Receiver<u64> {
        self.newest.subscribe()
    }
}

pub fn commands() -> Vec<CommandInfo> {
    let c = |id: &str, tier| CommandInfo { id: id.into(), name: id.into(), description: "does it".into(), tier };
    vec![c("read.line", Tier::Control), c("auri.quit", Tier::Basic)]
}

pub struct Fixture {
    pub server: Server,
    pub log: Arc<FakeLog>,
    pub ran: Arc<Mutex<Vec<String>>>,
    /// The speech viewer, as the state owner would turn it on and off.
    pub viewer: auri_control::SpeechViewer,
    pub _dir: Dir,
}

/// How the stand-in state owner behaves.
#[derive(Clone, Copy, PartialEq)]
pub enum Core {
    Answers,
    /// Takes requests and never answers them.
    Silent,
    /// Never even takes a request.
    Stuck,
}

/// Stands in for whoever changes the settings: answers with the method it was asked.
pub struct Echo;
impl auri_control::Configurator for Echo {
    fn call<'a>(
        &'a self,
        method: &'a str,
        _params: Value,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value, auri_protocol::RpcError>> + Send + 'a>> {
        Box::pin(async move { Ok(json!({ "asked": method })) })
    }
}

pub fn fixture(automation: Tier, core: Core) -> Fixture {
    fixture_with(automation, core, auri_control::Interface::default())
}

/// `interface` says which process is Auri's own interface.
pub fn fixture_with(automation: Tier, core: Core, interface: auri_control::Interface) -> Fixture {
    let dir = Dir::new();
    let (link, mut requests) = auri_control::link(2);
    let ran = Arc::new(Mutex::new(Vec::new()));
    let seen = ran.clone();
    tokio::spawn(async move {
        if core == Core::Stuck {
            return std::future::pending::<()>().await;
        }
        let mut unanswered = Vec::new();
        while let Some(r) = requests.recv().await {
            if core == Core::Silent {
                unanswered.push(r);
                continue;
            }
            match r {
                CoreRequest::Status(reply) => {
                    let _ = reply.send(CoreStatus { uptime: Duration::from_secs(61), keyboard: "on", last_output: 7, ..Default::default() });
                }
                CoreRequest::Run { id, repeat, reply } => {
                    seen.lock().unwrap().push(format!("{id} x{repeat}"));
                    let _ =
                        reply.send(if id == "auri.quit" { RunOutcome::Done(None) } else { RunOutcome::Done(Some(SeqRange { first: 3, last: 4 })) });
                }
                CoreRequest::Barrier(reply) => {
                    let _ = reply.send(7);
                }
                CoreRequest::Settled { reply, .. } => {
                    let _ = reply.send(Settled { settled: true, seq: 7, unmet: None });
                }
                CoreRequest::Configure { reply, .. } => {
                    let _ = reply.send(());
                }
                CoreRequest::Voices(_)
                | CoreRequest::SayProfile(_)
                | CoreRequest::DialogPending
                | CoreRequest::WindowBehind
                | CoreRequest::ExitShown
                | CoreRequest::NotRestarted
                | CoreRequest::SynthesizerFailed(_)
                | CoreRequest::CurtainAnswer(_) => {}
                CoreRequest::ElementsList { kind, reply } => {
                    seen.lock().unwrap().push(format!("elements {}", kind.as_deref().unwrap_or("as last")));
                    let item = auri_protocol::ElementItem { label: "Docs".into(), level: None };
                    // Landmarks: more than a line of the protocol holds, once their quotes are escaped.
                    let items = match kind.as_deref() {
                        Some("landmark") => vec![auri_protocol::ElementItem { label: "\"".repeat(1000), level: None }; 100],
                        _ => vec![item],
                    };
                    let kind = kind.unwrap_or_else(|| "link".into());
                    let _ = reply.send(Ok(auri_protocol::ElementsListing { listing: 1, kind, items, selected: Some(0), more: false, kinds: Vec::new() }));
                }
                CoreRequest::ElementsAct { act, reply } => {
                    seen.lock().unwrap().push(format!("act {} {} {}", act.listing, act.item, act.activate));
                    let _ = reply.send(Ok(()));
                }
                CoreRequest::FindDescribe(reply) => {
                    let _ = reply.send(auri_protocol::FindDescription { text: "last".into(), case_sensitive: false, history: None });
                }
                CoreRequest::FindRun { run, reply } => {
                    seen.lock().unwrap().push(format!("find {:?} {}", run.text, run.case_sensitive));
                    let _ = reply.send(Ok(()));
                }
                CoreRequest::MessageDescribe(reply) => {
                    let message = auri_protocol::MessageDescription { title: "Destination of: Docs".into(), text: "https://example.org/".into() };
                    let _ = reply.send(Some(message));
                }
                CoreRequest::MessageCopy { text, reply } => {
                    seen.lock().unwrap().push(format!("message copied {text:?}"));
                    let _ = reply.send(true);
                }
                CoreRequest::NotificationsDescribe(reply) => {
                    let row = auri_protocol::NotificationRow { text: "Build done".into(), received: "5 seconds ago".into() };
                    let _ = reply.send(auri_protocol::NotificationsDescription { title: "1 notification".into(), notifications: vec![row] });
                }
                CoreRequest::NotificationsClear(reply) => {
                    seen.lock().unwrap().push("notifications cleared".into());
                    let _ = reply.send(());
                }
            }
        }
    });
    let log = FakeLog::new();
    let viewer = auri_control::SpeechViewer::default();
    let cfg = Config {
        socket: dir.socket(),
        automation,
        version: "9.9.9".into(),
        commands: commands(),
        speech_backend: "recording".into(),
        configurator: Some(Arc::new(Echo)),
        interface,
        speech_viewer: viewer.clone(),
    };
    let server = serve(cfg, link, log.clone()).expect("the server starts");
    Fixture { server, log, ran, viewer, _dir: dir }
}

/// A raw connection: lines in, lines out.
pub struct Raw {
    pub reader: BufReader<tokio::net::unix::OwnedReadHalf>,
    pub writer: tokio::net::unix::OwnedWriteHalf,
    pub id: u64,
}

impl Raw {
    pub async fn connect(path: &Path) -> Raw {
        let (r, w) = UnixStream::connect(path).await.expect("connects").into_split();
        Raw { reader: BufReader::new(r), writer: w, id: 0 }
    }
    /// A session that asked for `want`.
    pub async fn session(path: &Path, want: &[&str]) -> Raw {
        let mut raw = Raw::connect(path).await;
        let hello = raw.call("hello", json!({"protocol": "1", "client": {"name": "test"}, "want": want})).await;
        assert!(hello.get("result").is_some(), "{hello}");
        raw
    }
    pub async fn send(&mut self, line: &[u8]) {
        self.writer.write_all(line).await.unwrap();
        self.writer.write_all(b"\n").await.unwrap();
    }
    /// The next line, or `None` when the server closed the connection.
    pub async fn line(&mut self) -> Option<Value> {
        let mut s = String::new();
        match tokio::time::timeout(Duration::from_secs(5), self.reader.read_line(&mut s)).await.expect("an answer or a close within five seconds") {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(serde_json::from_str(&s).expect("the server writes JSON lines")),
        }
    }
    pub async fn call(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let id = self.id;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string().as_bytes()).await;
        let answer = self.line().await.expect("an answer");
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }
}

pub fn kind(answer: &Value) -> &str {
    answer["error"]["data"]["kind"].as_str().unwrap_or("")
}
