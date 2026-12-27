//! A connection to a Remote Access server, as NVDA keeps one: it says its
//! protocol version and joins the channel (or asks for a key), passes on
//! what it is sent, sends what it is given, and connects again five seconds
//! after it was lost or could not be made. A server whose certificate is
//! not trusted ends the connection for good: the user is to be asked
//! whether to trust it, and a new connection made with the answer.

use crate::lines::{Lines, Read};
use crate::message::{self, Incoming, MAX_LINE};
use crate::protocol::Mode;
use crate::tls::{self, Trust};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};

/// How long after a loss, or a failed try, the next try is made (NVDA: 5 s).
pub const RECONNECT_DELAY: Duration = Duration::from_secs(5);
/// How long a try to connect may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Where to connect, and as what.
#[derive(Clone, Debug)]
pub struct Target {
    pub host: String,
    pub port: u16,
    /// The channel's key; `None` to ask the server for one.
    pub key: Option<String>,
    pub mode: Mode,
    pub trust: Trust,
}

/// What happens to a connection.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Connected; the channel is being joined.
    Connected,
    /// A message, with the number of the client it came from.
    Message(Incoming, Option<u64>),
    /// The server's certificate is not trusted: it shows this fingerprint.
    /// The connection ends here.
    Untrusted { fingerprint: String },
    /// A try to connect failed; the next one comes after [`RECONNECT_DELAY`].
    Failed(String),
    /// The connection was lost; it is made again after [`RECONNECT_DELAY`].
    Lost,
}

/// A connection, and the one task that keeps it.
pub struct Connection {
    outgoing: mpsc::UnboundedSender<Vec<u8>>,
    stop: watch::Sender<bool>,
}

impl Connection {
    /// Start connecting. What happens is told on `events`, until [`Connection::close`].
    pub fn open(target: Target, events: mpsc::UnboundedSender<Event>) -> Connection {
        let (outgoing, rx) = mpsc::unbounded_channel();
        let (stop, stopped) = watch::channel(false);
        tokio::spawn(keep(target, events, rx, stopped));
        Connection { outgoing, stop }
    }

    /// Send a message (a line made by [`crate::message`]). Dropped while not connected.
    pub fn send(&self, line: Vec<u8>) {
        let _ = self.outgoing.send(line);
    }

    /// What sends on this connection, for those that send from elsewhere.
    pub fn sender(&self) -> mpsc::UnboundedSender<Vec<u8>> {
        self.outgoing.clone()
    }

    /// Close the connection and make no new one.
    pub fn close(&self) {
        let _ = self.stop.send(true);
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.close();
    }
}

enum Ended {
    Stopped,
    Lost,
}

async fn keep(target: Target, events: mpsc::UnboundedSender<Event>, mut outgoing: mpsc::UnboundedReceiver<Vec<u8>>, mut stopped: watch::Receiver<bool>) {
    loop {
        // What was given while not connected is not sent late.
        while outgoing.try_recv().is_ok() {}
        let attempt = tokio::select! {
            _ = stopped.changed() => return,
            attempt = connect(&target) => attempt,
        };
        match attempt {
            Ok(stream) => {
                let _ = events.send(Event::Connected);
                match session(stream, &target, &events, &mut outgoing, &mut stopped).await {
                    Ended::Stopped => return,
                    Ended::Lost => {
                        let _ = events.send(Event::Lost);
                    }
                }
            }
            Err(Failure::Untrusted(fingerprint)) => {
                let _ = events.send(Event::Untrusted { fingerprint });
                return;
            }
            Err(Failure::Other(why)) => {
                let _ = events.send(Event::Failed(why));
            }
        }
        tokio::select! {
            _ = stopped.changed() => return,
            _ = tokio::time::sleep(RECONNECT_DELAY) => {}
        }
    }
}

enum Failure {
    Untrusted(String),
    Other(String),
}

type Stream = tokio_rustls::client::TlsStream<TcpStream>;

async fn connect(target: &Target) -> Result<Stream, Failure> {
    let (config, seen) = tls::client_config(target.trust.clone()).map_err(|e| Failure::Other(e.to_string()))?;
    let tcp = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect((target.host.as_str(), target.port)))
        .await
        .map_err(|_| Failure::Other("timed out".into()))?
        .map_err(|e| Failure::Other(e.to_string()))?;
    let _ = tcp.set_nodelay(true);
    // NVDA's keep-alive: the first probe after a minute without traffic,
    // then every 2 s, the connection dropped after 10 without answer.
    let keepalive = socket2::TcpKeepalive::new().with_time(Duration::from_secs(60)).with_interval(Duration::from_secs(2)).with_retries(10);
    let _ = socket2::SockRef::from(&tcp).set_tcp_keepalive(&keepalive);
    let connector = tokio_rustls::TlsConnector::from(config);
    match tokio::time::timeout(CONNECT_TIMEOUT, connector.connect(tls::server_name(&target.host), tcp)).await {
        Ok(Ok(stream)) => Ok(stream),
        Ok(Err(e)) => {
            let shown = seen.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            let refused_certificate = e.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>()).is_some_and(|tls| {
                matches!(tls, rustls::Error::InvalidCertificate(_) | rustls::Error::General(_))
            });
            match shown {
                Some(fingerprint) if refused_certificate => Err(Failure::Untrusted(fingerprint)),
                _ => Err(Failure::Other(e.to_string())),
            }
        }
        Err(_) => Err(Failure::Other("timed out".into())),
    }
}

async fn session(
    stream: Stream,
    target: &Target,
    events: &mpsc::UnboundedSender<Event>,
    outgoing: &mut mpsc::UnboundedReceiver<Vec<u8>>,
    stopped: &mut watch::Receiver<bool>,
) -> Ended {
    let (reader, mut writer) = tokio::io::split(stream);
    let mut hello = message::protocol_version();
    hello.extend(match &target.key {
        Some(key) => message::join(key, target.mode),
        None => message::generate_key(),
    });
    if writer.write_all(&hello).await.is_err() {
        return Ended::Lost;
    }
    let mut lines = Lines::new(reader);
    loop {
        tokio::select! {
            _ = stopped.changed() => {
                let _ = writer.shutdown().await;
                return Ended::Stopped;
            }
            line = outgoing.recv() => {
                let Some(line) = line else { return Ended::Stopped };
                if writer.write_all(&line).await.is_err() {
                    return Ended::Lost;
                }
            }
            read = lines.next(MAX_LINE) => match read {
                Ok(Read::Line(bytes)) => {
                    if let Some((incoming, origin)) = message::read(&bytes) {
                        // Pings only keep the connection: nothing to do. What only the
                        // server says, from another client, is a forgery: passed by.
                        if incoming != Incoming::Ping && !incoming.forged(origin) {
                            let _ = events.send(Event::Message(incoming, origin));
                        }
                    }
                }
                Ok(Read::Closed | Read::TooLong) | Err(_) => return Ended::Lost,
            }
        }
    }
}
