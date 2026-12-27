//! Remote Access: the session with another computer, kept beside the state
//! owner. This task holds the connection (and a relay server, when one is
//! hosted here), runs the session's decisions, and does what they ask: it
//! types keys and holds the keyboard itself, forwards what Auri says while
//! a controlling computer listens, and hands the state owner what is to be
//! said and played here.

use crate::keyboard::Keyboard;
use crate::remote_store::{self, Letters, OneKey, Store};
use auri_config::RemoteSettings;
use auri_core::{RemoteOutput, RemoteRequest};
use auri_i18n::RemoteMessage;
use auri_protocol::{RemoteConnect, RemoteDescription, RemoteMode, RemoteServer};
use auri_remote::client::{Connection, Event, Target};
use auri_remote::relay::Relay;
use auri_remote::{protocol, Action, Incoming, Mode, Notice, Session, Trust};
use auri_rules::Cue;
use auri_speech::SpeechHandle;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

#[path = "remote_act.rs"]
mod act;
#[path = "remote_commands.rs"]
mod commands;

/// Where Auri's sounds are mirrored to while a controlling computer listens.
pub(crate) type CueMirror = Arc<RwLock<Option<Arc<dyn Fn(Cue) + Send + Sync>>>>;

/// The value of `--remote-link-file`: a file, or `-` for standard input.
/// A link given in its place is refused, before Auri starts with the key of
/// a session on its command line, where every user of the computer reads it.
pub(crate) fn link_file(value: &str) -> Result<std::path::PathBuf, String> {
    if value.trim_start().to_ascii_lowercase().starts_with(protocol::URL_PREFIX) {
        return Err("give a file that holds the link, or - to read it from standard input: \
                    a command line can be read by every user of this computer, and the key in the link lets one into the session"
            .into());
    }
    Ok(value.into())
}

/// The link in a file given with `--remote-link-file` (`-`: standard input): its first line that is not empty.
pub(crate) fn read_link(from: &std::path::Path) -> std::io::Result<String> {
    use std::io::BufRead;
    let first = |lines: &mut dyn Iterator<Item = std::io::Result<String>>| -> std::io::Result<String> {
        for line in lines {
            let line = line?;
            if !line.trim().is_empty() {
                return Ok(line.trim().to_string());
            }
        }
        Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "no link in it"))
    };
    if from == std::path::Path::new("-") {
        first(&mut std::io::stdin().lock().lines())
    } else {
        first(&mut std::io::BufReader::new(std::fs::File::open(from)?).lines())
    }
}

/// What the interface asks, through the control socket.
enum Ask {
    Describe(oneshot::Sender<RemoteDescription>),
    Connect(RemoteConnect, oneshot::Sender<Result<(), String>>),
    /// A link: joined as it says, its server's certificate unchecked when it says so.
    Link(RemoteConnect, bool, oneshot::Sender<Result<(), String>>),
    GenerateKey(String, oneshot::Sender<Result<String, String>>),
    Trust(bool),
    /// The user said yes to disconnecting.
    Disconnect,
    /// Forget every trusted fingerprint.
    Forget,
    /// The settings of Remote Access changed.
    Settings(RemoteSettings),
}

/// What the interface talks to.
#[derive(Clone)]
pub(crate) struct RemoteHandle(mpsc::UnboundedSender<Ask>);

impl RemoteHandle {
    /// Join the session a link names, as NVDA does when one is opened.
    pub(crate) async fn open_link(&self, url: &str) -> Result<(), String> {
        let link = protocol::Link::from_url(url).ok_or("not a Remote Access link")?;
        let what = RemoteConnect {
            mode: if link.mode == Mode::Leader { RemoteMode::Leader } else { RemoteMode::Follower },
            server: RemoteServer::Existing,
            host: protocol::address_text(&link.host, link.port),
            port: link.port,
            key: link.key,
        };
        let (tx, rx) = oneshot::channel();
        let _ = self.0.send(Ask::Link(what, link.insecure, tx));
        rx.await.unwrap_or_else(|_| Err("Remote Access is not running".into()))
    }

    pub(crate) async fn describe(&self) -> RemoteDescription {
        let (tx, rx) = oneshot::channel();
        let _ = self.0.send(Ask::Describe(tx));
        rx.await.unwrap_or_default()
    }

    pub(crate) async fn connect(&self, what: RemoteConnect) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        let _ = self.0.send(Ask::Connect(what, tx));
        rx.await.unwrap_or_else(|_| Err("Remote Access is not running".into()))
    }

    pub(crate) async fn generate_key(&self, host: String) -> Result<String, String> {
        let (tx, rx) = oneshot::channel();
        let _ = self.0.send(Ask::GenerateKey(host, tx));
        rx.await.unwrap_or_else(|_| Err("Remote Access is not running".into()))
    }

    pub(crate) fn trust(&self, accept: bool) {
        let _ = self.0.send(Ask::Trust(accept));
    }

    pub(crate) fn disconnect(&self) {
        let _ = self.0.send(Ask::Disconnect);
    }

    pub(crate) fn forget_trusted(&self) {
        let _ = self.0.send(Ask::Forget);
    }

    pub(crate) fn settings(&self, settings: RemoteSettings) {
        let _ = self.0.send(Ask::Settings(settings));
    }
}

/// What the task works with.
pub(crate) struct Parts {
    pub keyboard: Option<Keyboard>,
    pub speech: SpeechHandle,
    pub cues: CueMirror,
    /// Where it keeps what it remembers; `None`: nowhere.
    pub dir: Option<std::path::PathBuf>,
    /// The X display, for the clipboard and the layout; `None` in a Wayland session.
    pub display: Option<String>,
    /// The settings of Remote Access as Auri starts.
    pub settings: RemoteSettings,
}

/// Start the task.
pub(crate) fn spawn(parts: Parts, requests: mpsc::UnboundedReceiver<RemoteRequest>, outputs: mpsc::Sender<RemoteOutput>) -> RemoteHandle {
    let (tx, asks) = mpsc::unbounded_channel();
    let store = Store::open(parts.dir.clone());
    let settings = parts.settings.clone();
    let manager = Manager { parts, outputs: act::Outputs::new(outputs), store, live: None, untrusted: None, settings, display: ("noBraille".into(), 0) };
    tokio::spawn(manager.run(requests, asks));
    RemoteHandle(tx)
}

/// A session that is going on.
struct Live {
    session: Session,
    connection: Connection,
    events: mpsc::UnboundedReceiver<Event>,
    target: Target,
    /// The relay hosted here for it.
    relay: Option<Relay>,
    /// The link to give the other computer.
    link: protocol::Link,
    /// "Retrying" was said for this run of failures.
    retry_said: bool,
    /// What the keys of the layout type, for the keys a leader sends.
    letters: Letters,
}

struct Manager {
    parts: Parts,
    /// Bounded: see [`auri_core::REMOTE_OUTPUTS`] and `remote_act.rs`.
    outputs: act::Outputs,
    store: Store,
    live: Option<Live>,
    /// A connection given up on, as its server's certificate waits for the user's word.
    untrusted: Option<(Target, String, Option<Relay>, protocol::Link)>,
    settings: RemoteSettings,
    /// The braille display here, for the computers this one controls: its driver and its cells.
    display: (String, u32),
}

async fn next_event(live: &mut Option<Live>) -> Event {
    match live {
        Some(l) => match l.events.recv().await {
            Some(e) => e,
            None => std::future::pending().await,
        },
        None => std::future::pending().await,
    }
}

impl Manager {
    async fn run(mut self, mut requests: mpsc::UnboundedReceiver<RemoteRequest>, mut asks: mpsc::UnboundedReceiver<Ask>) {
        self.autoconnect().await;
        loop {
            // The relay hosted here tells when many wrong keys were given.
            let wrong_keys = self.live.as_ref().and_then(|l| l.relay.as_ref()).map(Relay::wrong_keys);
            let outputs = self.outputs.sender();
            tokio::select! {
                // Auri's own that waits for room goes as soon as there is some.
                Ok(room) = outputs.reserve(), if self.outputs.holding() => self.outputs.flush(room),
                request = requests.recv() => match request {
                    Some(r) => self.request(r).await,
                    None => break,
                },
                Some(ask) = asks.recv() => self.ask(ask).await,
                event = next_event(&mut self.live) => self.event(event),
                () = async {
                    match &wrong_keys {
                        Some(n) => n.notified().await,
                        None => std::future::pending().await,
                    }
                } => self.tell(RemoteMessage::WrongKeys),
            }
        }
        self.end(false);
    }

    pub(super) fn tell(&mut self, message: RemoteMessage) {
        self.outputs.own(RemoteOutput::Tell(message));
    }

    async fn request(&mut self, request: RemoteRequest) {
        match request {
            RemoteRequest::Command(id) => self.command(&id).await,
            RemoteRequest::Key { code, pressed, num_lock, first_level } => {
                let Some(live) = &mut self.live else { return };
                if let Some(line) = live.session.local_key(code, pressed, num_lock, &OneKey(code, first_level)) {
                    live.connection.send(line);
                }
            }
            RemoteRequest::KeyboardReleased => {
                // The grab is gone already: the session hears that the keys are home.
                if let Some(live) = &mut self.live {
                    if live.session.sending_keys() {
                        let actions = live.session.switch_control();
                        self.act(actions);
                    }
                }
            }
            RemoteRequest::Display { name, cells } => {
                self.display = (name, cells);
                if let Some(live) = &mut self.live {
                    let actions = live.session.set_display(&self.display.0, self.display.1);
                    self.act(actions);
                }
            }
            RemoteRequest::Braille(cells) => {
                if let Some(live) = &self.live {
                    if let Some(line) = live.session.display_line(&cells) {
                        live.connection.send(line);
                    }
                }
            }
            RemoteRequest::BrailleKey(gesture) => {
                if let Some(live) = &self.live {
                    if let Some(line) = live.session.braille_line(&gesture) {
                        live.connection.send(line);
                    }
                }
            }
        }
    }

    pub(super) fn open(&mut self, window: &str) {
        self.outputs.own(RemoteOutput::Open(window.to_string()));
    }

    async fn ask(&mut self, ask: Ask) {
        match ask {
            Ask::Describe(reply) => {
                let last = self.store.data.last.clone().unwrap_or_else(|| RemoteConnect { port: protocol::SERVER_PORT, ..Default::default() });
                let untrusted = self.untrusted.as_ref().map(|(t, print, _, _)| (protocol::address_text(&t.host, t.port), print.clone()));
                let mode = self.live.as_ref().map(|l| if l.session.mode == Mode::Leader { RemoteMode::Leader } else { RemoteMode::Follower });
                let _ = reply.send(RemoteDescription {
                    last,
                    connected: self.live.is_some(),
                    untrusted,
                    enabled: self.settings.enabled,
                    mode,
                    muted: self.live.as_ref().is_some_and(|l| l.session.is_muted()),
                    trusted: self.store.data.trusted.len(),
                });
            }
            Ask::Connect(what, reply) => {
                let _ = reply.send(self.connect(what, false).await);
            }
            Ask::Link(what, insecure, reply) => {
                let _ = reply.send(self.connect(what, insecure).await);
            }
            Ask::GenerateKey(host, reply) => {
                // On a task of its own: the session's keys and commands do not wait for the server.
                let trusted = self.store.data.trusted.clone();
                tokio::spawn(async move {
                    let _ = reply.send(generate_key(&host, |address| trusted.get(address).cloned()).await);
                });
            }
            Ask::Disconnect => self.end(true),
            Ask::Forget => {
                self.store.data.trusted.clear();
                self.store.save();
            }
            Ask::Settings(settings) => {
                // Remote Access switched off: a session going on ends, as in NVDA.
                if self.settings.enabled && !settings.enabled {
                    self.end(true);
                    self.forget_untrusted();
                }
                self.settings = settings;
            }
            Ask::Trust(accept) => {
                let Some((mut target, print, relay, link)) = self.untrusted.take() else { return };
                // Another session was started meanwhile: the question is no longer the user's.
                if !accept || self.live.is_some() {
                    if let Some(r) = relay {
                        r.stop();
                    }
                    return;
                }
                self.store.data.trusted.insert(protocol::address_text(&target.host, target.port), print.clone());
                self.store.save();
                target.trust.fingerprint = Some(print);
                self.start(target, relay, link);
            }
        }
    }

    pub(super) async fn connect(&mut self, what: RemoteConnect, insecure: bool) -> Result<(), String> {
        if self.live.is_some() {
            self.tell(RemoteMessage::AlreadyConnected);
            return Err("already connected".into());
        }
        let key = what.key.trim().to_string();
        if key.is_empty() {
            return Err("no key".into());
        }
        let mode = match what.mode {
            RemoteMode::Leader => Mode::Leader,
            RemoteMode::Follower => Mode::Follower,
        };
        let (target, relay, link) = match what.server {
            RemoteServer::Local => {
                let port = if what.port == 0 { protocol::SERVER_PORT } else { what.port };
                let identity = self.store.identity().ok_or("no certificate for the server")?;
                let tls = identity.server_config().map_err(|e| e.to_string())?;
                let relay = Relay::start(port, key.clone(), tls).await.map_err(|e| e.to_string())?;
                let trust = Trust { fingerprint: identity.fingerprint(), insecure: true };
                let target = Target { host: "127.0.0.1".into(), port, key: Some(key.clone()), mode, trust };
                let link = protocol::Link { host: remote_store::host_name(), port, key, mode: mode.other(), insecure: true };
                (target, Some(relay), link)
            }
            RemoteServer::Existing => {
                let (host, port) = protocol::parse_address(&what.host).ok_or("no host")?;
                let fingerprint = self.store.data.trusted.get(&protocol::address_text(&host, port)).cloned();
                let target = Target { host: host.clone(), port, key: Some(key.clone()), mode, trust: Trust { fingerprint, insecure } };
                let link = protocol::Link { host, port, key, mode: mode.other(), insecure };
                (target, None, link)
            }
        };
        self.store.data.last = Some(what);
        self.store.save();
        self.start(target, relay, link);
        Ok(())
    }

    /// A certificate question that waits is no longer asked: the server hosted for it stops.
    fn forget_untrusted(&mut self) {
        if let Some((_, _, Some(relay), _)) = self.untrusted.take() {
            relay.stop();
        }
    }

    fn start(&mut self, target: Target, relay: Option<Relay>, link: protocol::Link) {
        // A new session: one that waited for the user's word about a certificate is given up.
        self.forget_untrusted();
        let (tx, events) = mpsc::unbounded_channel();
        let connection = Connection::open(target.clone(), tx);
        let mut session = Session::new(target.mode);
        session.set_display(&self.display.0, self.display.1);
        let letters = Letters(remote_store::layout_letters(self.parts.display.as_deref()));
        self.live = Some(Live { session, connection, events, target, relay, link, retry_said: false, letters });
    }

    /// End the session; `say`: as the user asked, which is said.
    pub(super) fn end(&mut self, say: bool) {
        let Some(mut live) = self.live.take() else { return };
        let mut actions = live.session.lost();
        if !say {
            actions.retain(|a| !matches!(a, Action::Tell(_) | Action::Cue(_)));
        } else if !actions.iter().any(|a| matches!(a, Action::Tell(Notice::Disconnected))) {
            actions.extend([Action::Tell(Notice::Disconnected), Action::Cue(auri_remote::Cue::Disconnected)]);
        }
        self.live = Some(live);
        self.act(actions);
        if let Some(live) = self.live.take() {
            live.connection.close();
            if let Some(r) = &live.relay {
                r.stop();
            }
        }
        self.forward(false);
    }

    fn event(&mut self, event: Event) {
        let Some(live) = &mut self.live else { return };
        let mut by = act::By::Here;
        let actions = match event {
            Event::Connected => Vec::new(),
            Event::Message(incoming, _) => {
                by = act::By::Peer;
                // A key is typed in the layout in use as it comes: the user may have switched it.
                if matches!(incoming, Incoming::Key { pressed: true, .. }) {
                    if let Some(now) = self.parts.keyboard.as_ref().and_then(|k| k.layout_letters()) {
                        live.letters = Letters(now);
                    }
                }
                live.session.receive(incoming, &live.letters)
            }
            Event::Failed(why) => {
                tracing::info!(%why, "remote access: could not connect; trying again");
                if live.retry_said {
                    Vec::new()
                } else {
                    live.retry_said = true;
                    vec![Action::Tell(Notice::Retrying)]
                }
            }
            Event::Lost => {
                live.retry_said = false;
                live.session.lost()
            }
            Event::Untrusted { fingerprint } => {
                let Some(live) = self.live.take() else { return };
                live.connection.close();
                self.untrusted = Some((live.target, fingerprint, live.relay, live.link));
                self.open("remote-trust");
                return;
            }
        };
        self.act_by(actions, by);
    }
}

/// Ask a server for a key, on a connection of its own.
async fn generate_key(host: &str, trusted: impl Fn(&str) -> Option<String>) -> Result<String, String> {
    let (host, port) = protocol::parse_address(host).ok_or("no host")?;
    let fingerprint = trusted(&protocol::address_text(&host, port));
    let target = Target { host, port, key: None, mode: Mode::Leader, trust: Trust { fingerprint, insecure: false } };
    let (tx, mut events) = mpsc::unbounded_channel();
    let connection = Connection::open(target, tx);
    let answer = tokio::time::timeout(Duration::from_secs(15), async {
        while let Some(event) = events.recv().await {
            match event {
                Event::Message(Incoming::KeyGenerated(key), _) if !key.is_empty() => return Ok(key),
                Event::Untrusted { .. } => return Err("the server's certificate is not trusted".to_string()),
                Event::Failed(why) => return Err(why),
                _ => {}
            }
        }
        Err("the connection ended".to_string())
    })
    .await
    .unwrap_or_else(|_| Err("timed out".into()));
    connection.close();
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_read_from_a_file_and_never_taken_from_the_command_line() {
        assert!(link_file("nvdaremote://example.org?key=4711&mode=slave").is_err());
        assert!(link_file(" NVDAREMOTE://example.org?key=4711&mode=slave").is_err());
        assert_eq!(link_file("-").unwrap(), std::path::PathBuf::from("-"));
        let file = std::env::temp_dir().join(format!("auri-remote-link-{}", std::process::id()));
        std::fs::write(&file, "\n  nvdaremote://example.org?key=4711&mode=slave  \nsecond\n").unwrap();
        assert_eq!(read_link(&file).unwrap(), "nvdaremote://example.org?key=4711&mode=slave");
        std::fs::write(&file, "\n\n").unwrap();
        assert!(read_link(&file).is_err());
        let _ = std::fs::remove_file(&file);
    }
}
