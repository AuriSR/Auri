//! BRLTTY's BrlAPI, spoken over its socket: the protocol of
//! `brlapi_protocol.h` (version 8), written here instead of linking the
//! client library, which blocks and needs code outside Rust's safety.
//!
//! A connection says its version, authenticates the way the server offers
//! (none; the key in BrlAPI's key file; the process's credentials, which
//! the server checks with polkit), asks for the size of the display, and
//! takes the display for the terminal Auri's session is on (the path of
//! `WINDOWPATH`, else `XDG_VTNR`), as `brlapi_enterTtyModeWithPath` does.
//! Of the keys, only the commands [`crate::keys::accepted`] names come to Auri;
//! BRLTTY handles the rest itself. Cells are written as dots.
//!
//! Every packet is a header of two big-endian 32-bit words, its size and
//! its type, then the packet.

use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;

const PROTOCOL_VERSION: u32 = 8;
const MAX_PACKET: usize = 4096;
/// BrlAPI's sockets directory, where socket N is the server's `:N`.
pub const SOCKET_DIRECTORY: &str = "/var/lib/BrlAPI";
/// Where newer and some distributions' BRLTTY has them: looked in first.
const RUN_DIRECTORY: &str = "/run/BrlAPI";
/// The TCP port of the server's `host:0`; `host:N` is this plus N.
const PORT: u16 = 4101;
/// The key file of BrlAPI's default authentication.
pub const KEY_FILE: &str = "/etc/brlapi.key";
/// How long the server may take to answer: one that answers at all does in milliseconds.
pub const ANSWER_TIMEOUT: Duration = Duration::from_secs(3);

mod packet {
    pub const VERSION: u32 = b'v' as u32;
    pub const AUTH: u32 = b'a' as u32;
    pub const DRIVER_NAME: u32 = b'n' as u32;
    pub const DISPLAY_SIZE: u32 = b's' as u32;
    pub const ENTER_TTY_MODE: u32 = b't' as u32;
    pub const LEAVE_TTY_MODE: u32 = b'L' as u32;
    pub const KEY: u32 = b'k' as u32;
    pub const IGNORE_KEY_RANGES: u32 = b'm' as u32;
    pub const ACCEPT_KEY_RANGES: u32 = b'u' as u32;
    pub const WRITE: u32 = b'w' as u32;
    pub const ACK: u32 = b'A' as u32;
    pub const ERROR: u32 = b'e' as u32;
    pub const EXCEPTION: u32 = b'E' as u32;
}

const AUTH_NONE: u32 = b'N' as u32;
const AUTH_KEY: u32 = b'K' as u32;
const AUTH_CREDENTIALS: u32 = b'C' as u32;

/// The write packet's fields that are present.
const WRITE_REGION: u32 = 0x02;
const WRITE_TEXT: u32 = 0x04;
const WRITE_AND: u32 = 0x08;
const WRITE_OR: u32 = 0x10;
const WRITE_CURSOR: u32 = 0x20;

/// Where the server listens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    Local(PathBuf),
    Tcp(String, u16),
}

impl Address {
    /// The address `BRLAPI_HOST` names, as the client library reads it:
    /// `:N` is local socket N, `host` and `host:N` are TCP; unset, local socket 0.
    pub fn from_env() -> Address {
        Address::parse(&std::env::var("BRLAPI_HOST").unwrap_or_default())
    }

    pub fn parse(host: &str) -> Address {
        let (name, number) = match host.rsplit_once(':') {
            Some((name, number)) => (name, number.parse::<u16>().unwrap_or(0)),
            None => (host, 0),
        };
        if name.is_empty() {
            Address::Local(Path::new(SOCKET_DIRECTORY).join(number.to_string()))
        } else {
            Address::Tcp(name.to_string(), PORT.saturating_add(number))
        }
    }
}

/// How the client may prove it may use the display, in the order tried.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Auth {
    /// The key, read from a key file, when it could be read.
    pub key: Option<Vec<u8>>,
    /// Whether the process's credentials may be offered (polkit).
    pub credentials: bool,
}

impl Auth {
    /// What `BRLAPI_AUTH` says, as the client library reads it: the key
    /// file it names (`keyfile:PATH`, or a bare path), BrlAPI's when unset.
    /// The credentials are offered whenever the server asks for them, as
    /// the client library offers them.
    pub fn from_env() -> Auth {
        Auth::from_setting(std::env::var("BRLAPI_AUTH").ok().as_deref())
    }

    pub fn from_setting(setting: Option<&str>) -> Auth {
        let mut auth = Auth { key: None, credentials: true };
        for part in setting.unwrap_or(KEY_FILE).split('+') {
            let bare = !part.is_empty() && !part.contains(':') && !matches!(part, "none" | "polkit");
            if let Some(path) = part.strip_prefix("keyfile:").or(bare.then_some(part)) {
                // As the file holds it, every byte: the server reads it so. No more than a packet holds.
                use std::io::Read;
                let mut key = Vec::new();
                let read = std::fs::File::open(path).and_then(|f| f.take(MAX_PACKET as u64).read_to_end(&mut key));
                auth.key = read.ok().map(|_| key);
            }
        }
        auth
    }
}

/// A braille display BRLTTY drives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    /// BRLTTY's driver for it.
    pub driver: String,
    pub columns: u16,
    pub rows: u16,
}

#[derive(Debug)]
pub enum Error {
    /// No server listens there, or it went away.
    Io(std::io::Error),
    /// The server did not answer in time.
    Timeout,
    /// The server allows no way of proving the client may use it that the client has.
    NotAllowed,
    /// What listens at the local socket runs as another user, not as BRLTTY: its uid.
    Stranger(u32),
    /// The server answers, but drives no display.
    NoDisplay,
    /// The server said something the protocol does not.
    Protocol(String),
    /// The server refused a request: its error code and the packet's type.
    Refused { code: u32, packet: u32 },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Timeout => write!(f, "BRLTTY did not answer"),
            Error::NotAllowed => write!(f, "BRLTTY does not allow this user to use the display"),
            Error::Stranger(uid) => write!(f, "a program of user {uid}, not BRLTTY, listens at BrlAPI's socket"),
            Error::NoDisplay => write!(f, "BRLTTY drives no braille display"),
            Error::Protocol(what) => write!(f, "BRLTTY said something unexpected: {what}"),
            Error::Refused { code, packet } => write!(f, "BRLTTY refused request {packet} with error {code}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

async fn read_packet(stream: &mut (impl AsyncRead + Unpin)) -> Result<(u32, Vec<u8>)> {
    let mut header = [0u8; 8];
    stream.read_exact(&mut header).await?;
    let size = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
    let kind = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
    if size > MAX_PACKET {
        return Err(Error::Protocol(format!("a packet of {size} bytes")));
    }
    let mut body = vec![0u8; size];
    stream.read_exact(&mut body).await?;
    Ok((kind, body))
}

fn encode(kind: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind.to_be_bytes());
    out.extend_from_slice(body);
    out
}

fn word(body: &[u8], at: usize) -> Option<u32> {
    body.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn refused(body: &[u8]) -> Error {
    Error::Refused { code: word(body, 0).unwrap_or(0), packet: word(body, 4).unwrap_or(0) }
}

/// The handshake and the requests before the display is taken: one
/// packet out, the answer back, nothing else in between.
struct Talk<S> {
    stream: S,
}

impl<S: Stream> Talk<S> {
    async fn send(&mut self, kind: u32, body: &[u8]) -> Result<()> {
        self.stream.write_all(&encode(kind, body)).await?;
        Ok(())
    }

    async fn receive(&mut self) -> Result<(u32, Vec<u8>)> {
        match tokio::time::timeout(ANSWER_TIMEOUT, read_packet(&mut self.stream)).await {
            Ok(packet) => packet,
            Err(_) => Err(Error::Timeout),
        }
    }

    /// The answer to a request, of type `kind`.
    async fn expect(&mut self, kind: u32) -> Result<Vec<u8>> {
        loop {
            let (got, body) = self.receive().await?;
            match got {
                _ if got == kind => return Ok(body),
                packet::ERROR | packet::EXCEPTION => return Err(refused(&body)),
                // A key pressed meanwhile, which the display was not taken for yet.
                packet::KEY => continue,
                other => return Err(Error::Protocol(format!("packet {other} for {kind}"))),
            }
        }
    }

    async fn request(&mut self, kind: u32, body: &[u8], answer: u32) -> Result<Vec<u8>> {
        self.send(kind, body).await?;
        self.expect(answer).await
    }

    async fn authenticate(&mut self, auth: &Auth) -> Result<()> {
        let version = self.expect(packet::VERSION).await?;
        if word(&version, 0) != Some(PROTOCOL_VERSION) {
            return Err(Error::Protocol(format!("protocol version {:?}", word(&version, 0))));
        }
        self.send(packet::VERSION, &PROTOCOL_VERSION.to_be_bytes()).await?;
        let offered = self.expect(packet::AUTH).await?;
        for kind in offered.as_chunks::<4>().0.iter().map(|b| u32::from_be_bytes(*b)) {
            match kind {
                AUTH_NONE => return Ok(()),
                AUTH_KEY => {
                    let Some(key) = &auth.key else { continue };
                    let mut body = AUTH_KEY.to_be_bytes().to_vec();
                    body.extend_from_slice(key);
                    if self.request(packet::AUTH, &body, packet::ACK).await.is_ok() {
                        return Ok(());
                    }
                }
                AUTH_CREDENTIALS if auth.credentials && self.request(packet::AUTH, &AUTH_CREDENTIALS.to_be_bytes(), packet::ACK).await.is_ok() => {
                    return Ok(())
                }
                _ => {}
            }
        }
        Err(Error::NotAllowed)
    }
}

/// The terminal path of the session, as `brlapi_enterTtyModeWithPath`
/// finds it: `WINDOWPATH`, else `XDG_VTNR`.
pub fn tty_path() -> Vec<u32> {
    let numbers = |v: String| v.split(':').filter_map(|n| n.parse().ok()).collect::<Vec<u32>>();
    match std::env::var("WINDOWPATH") {
        Ok(path) if !path.is_empty() => numbers(path),
        _ => std::env::var("XDG_VTNR").map(numbers).unwrap_or_default(),
    }
}

fn ranges(ranges: &[(u64, u64)]) -> Vec<u8> {
    let mut body = Vec::with_capacity(ranges.len() * 16);
    for (first, last) in ranges {
        for value in [first, last] {
            body.extend_from_slice(&((value >> 32) as u32).to_be_bytes());
            body.extend_from_slice(&(*value as u32).to_be_bytes());
        }
    }
    body
}

/// A display taken: cells go out through it, and its keys come in through
/// the receiver [`connect`] gives with it. The display is let go when this
/// is closed or dropped, or the server goes away.
pub struct Link {
    write: Box<dyn AsyncWrite + Send + Unpin>,
    cells: usize,
}

impl Link {
    /// Show `cells`, one byte of dots each (dot 1 the lowest bit), on the
    /// display: as many as it has; fewer are filled with blank cells.
    pub async fn write(&mut self, cells: &[u8]) -> Result<()> {
        let size = self.cells;
        let mut dots = cells.to_vec();
        dots.resize(size, 0);
        let mut body = (WRITE_REGION | WRITE_TEXT | WRITE_AND | WRITE_OR | WRITE_CURSOR).to_be_bytes().to_vec();
        body.extend_from_slice(&1u32.to_be_bytes());
        body.extend_from_slice(&(size as u32).to_be_bytes());
        // Blank text whose dots are all taken away, and then the cells' put on.
        body.extend_from_slice(&(size as u32).to_be_bytes());
        body.extend(std::iter::repeat_n(b' ', size));
        body.extend(std::iter::repeat_n(0u8, size));
        body.extend_from_slice(&dots);
        // The cursor is drawn in the cells: BRLTTY draws none.
        body.extend_from_slice(&0u32.to_be_bytes());
        self.write.write_all(&encode(packet::WRITE, &body)).await?;
        Ok(())
    }

    /// Take these key codes from now on, and no others ([`crate::keys::accepted`]).
    /// The server's answers are read with the keys, and not waited for.
    pub async fn accept(&mut self, taken: &[(u64, u64)]) -> Result<()> {
        self.write.write_all(&encode(packet::IGNORE_KEY_RANGES, &ranges(&[(0, u64::MAX)]))).await?;
        self.write.write_all(&encode(packet::ACCEPT_KEY_RANGES, &ranges(taken))).await?;
        Ok(())
    }

    /// Let the display go, and close the connection.
    pub async fn close(mut self) {
        let _ = self.write.write_all(&encode(packet::LEAVE_TTY_MODE, &[])).await;
        let _ = self.write.shutdown().await;
    }
}

/// Take the display of the server at `address` for the terminal `tty`,
/// and the keys `taken` ([`crate::keys::accepted`]). The keys come as BrlAPI key
/// codes; the receiver ends when the server goes away.
pub async fn connect(address: &Address, auth: &Auth, tty: &[u32], taken: &[(u64, u64)]) -> Result<(Link, Display, mpsc::UnboundedReceiver<u64>)> {
    match address {
        Address::Local(path) => {
            let path = &socket_of(path, Path::new(RUN_DIRECTORY));
            let stream = tokio::time::timeout(ANSWER_TIMEOUT, tokio::net::UnixStream::connect(path)).await.map_err(|_| Error::Timeout)??;
            // BrlAPI's directory is one every user may make sockets in: whoever listens
            // there is BRLTTY only if it runs as root, as BRLTTY's own user or as this one.
            let peer = stream.peer_cred()?.uid();
            if !server_allowed(peer, own_uid(), directory_owner(path)) {
                return Err(Error::Stranger(peer));
            }
            open(stream, auth, tty, taken).await
        }
        Address::Tcp(host, port) => {
            let stream =
                tokio::time::timeout(ANSWER_TIMEOUT, tokio::net::TcpStream::connect((host.as_str(), *port))).await.map_err(|_| Error::Timeout)??;
            let _ = stream.set_nodelay(true);
            open(stream, auth, tty, taken).await
        }
    }
}

/// Where the socket of BrlAPI's directory at `path` is now: in `run` when
/// it is there. Looked at for each connection, as BRLTTY may start after Auri.
fn socket_of(path: &Path, run: &Path) -> PathBuf {
    let moved = path.strip_prefix(SOCKET_DIRECTORY).ok().map(|number| run.join(number));
    moved.filter(|p| p.exists()).unwrap_or_else(|| path.to_path_buf())
}

/// Whether a server whose process runs as `peer` may be BRLTTY: root, this
/// user, or the owner of the socket's directory (BRLTTY's own user, which
/// the system made it for).
fn server_allowed(peer: u32, own: Option<u32>, directory_owner: Option<u32>) -> bool {
    peer == 0 || Some(peer) == own || Some(peer) == directory_owner
}

fn own_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").map(|m| m.uid()).ok()
}

/// The owner of the directory `socket` is in, when only root could have
/// given it to them: a real directory inside one that is root's and that
/// nobody else may write to, as `/var/lib` holds `BrlAPI`.
fn directory_owner(socket: &Path) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    let directory = socket.parent()?;
    let made_by_root = std::fs::symlink_metadata(directory.parent()?).is_ok_and(|m| m.is_dir() && m.uid() == 0 && m.mode() & 0o022 == 0);
    let own = std::fs::symlink_metadata(directory).ok().filter(|m| m.is_dir())?;
    made_by_root.then_some(own.uid())
}

/// The most cells a braille display has, in a row and in rows: more is no display.
const MAX_COLUMNS: u32 = 1024;
const MAX_ROWS: u32 = 64;

/// The same over a stream already open to the server.
pub async fn open<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
    stream: S,
    auth: &Auth,
    tty: &[u32],
    taken: &[(u64, u64)],
) -> Result<(Link, Display, mpsc::UnboundedReceiver<u64>)> {
    let mut talk = Talk { stream };
    talk.authenticate(auth).await?;
    let size = talk.request(packet::DISPLAY_SIZE, &[], packet::DISPLAY_SIZE).await?;
    let (columns, rows) = (word(&size, 0).unwrap_or(0), word(&size, 4).unwrap_or(0));
    if columns == 0 || rows == 0 || columns > MAX_COLUMNS || rows > MAX_ROWS {
        return Err(Error::NoDisplay);
    }
    let name = talk.request(packet::DRIVER_NAME, &[], packet::DRIVER_NAME).await?;
    let driver = String::from_utf8_lossy(name.split(|b| *b == 0).next().unwrap_or_default()).into_owned();
    let mut body = (tty.len() as u32).to_be_bytes().to_vec();
    for t in tty {
        body.extend_from_slice(&t.to_be_bytes());
    }
    // No driver of the display's own: Auri asks BRLTTY for its commands, not the display's raw keys.
    body.push(0);
    talk.request(packet::ENTER_TTY_MODE, &body, packet::ACK).await?;
    talk.request(packet::IGNORE_KEY_RANGES, &ranges(&[(0, u64::MAX)]), packet::ACK).await?;
    talk.request(packet::ACCEPT_KEY_RANGES, &ranges(taken), packet::ACK).await?;
    let (mut read, write) = tokio::io::split(talk.stream);
    let (keys, key_codes) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            match read_packet(&mut read).await {
                Ok((packet::KEY, body)) if body.len() == 8 => {
                    let code = (u64::from(word(&body, 0).unwrap_or(0)) << 32) | u64::from(word(&body, 4).unwrap_or(0));
                    if keys.send(code).is_err() {
                        return;
                    }
                }
                // Writes are acknowledged; that is all an answer says here.
                Ok((packet::ACK, _)) => {}
                Ok((packet::ERROR, body)) => tracing::debug!(error = %refused(&body), "BRLTTY refused a write"),
                Ok((packet::EXCEPTION, body)) => return tracing::warn!(error = %refused(&body), "BRLTTY ended the connection"),
                Ok(_) => {}
                Err(_) => return,
            }
        }
    });
    let cells = columns as usize * rows as usize;
    Ok((Link { write: Box::new(write), cells }, Display { driver, columns: columns as u16, rows: rows as u16 }, key_codes))
}

#[cfg(test)]
#[path = "brlapi_tests.rs"]
mod tests;
