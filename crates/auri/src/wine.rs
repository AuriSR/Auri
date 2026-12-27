//! Programs written for NVDA, run under Wine, speak through Auri.
//!
//! Such a program calls NVDA through the client library NVDA gives it;
//! inside its prefix Auri's host (`wine/host.c`, `auri-wine-host*.exe`)
//! answers in NVDA's place and passes what is asked on to Auri over this
//! bridge: a TCP port on the loopback (Wine gives Windows programs no Unix
//! sockets), named with a secret in `$XDG_RUNTIME_DIR/auri/wine/wine.json`,
//! which only the user can read (a directory of its own, the only one of
//! Auri's that `auri wine run` shows a container). Any user can reach the port, and another
//! may listen on it once Auri has stopped: each end proves to the other that
//! it knows the secret, which neither sends, before anything else is said.
//!
//! Every message is a frame: a kind (one byte), the length of what follows
//! (four bytes, least significant first), and that many bytes of UTF-8.
//! The greeting: the host sends `H` with a nonce of its own; Auri answers
//! `O` with its nonce and the proof for the host's (`proof("auri", …)`);
//! the host sends `A` with the proof for Auri's (`proof("host", …)`), and
//! Auri answers `A`. A connection that does not prove itself in time is
//! closed. Then, from the host: `P` are you there (answered `P`), `S`
//! speak (NVDA's speakText), `C` stop speaking (cancelSpeech), `B` a braille
//! message (brailleMessage), `Y` SSML (speakSsml: whether asynchronous, the
//! priority, the symbol level, the SSML; when not asynchronous answered `Y`
//! once it has been spoken, with one byte, 1 when it was cancelled; `X` is
//! the same without the symbol level, from a host before it; `M` the same
//! waited for, whose marks the program's callback is told of: answered `K`
//! with the name of each mark as it is reached, then `Y`), `Q` whether Auri is
//! speaking (isSpeaking: answered `Q` and one byte), `W` the connection is
//! for reading the prefix's programs from now on (`wine_access.rs`; a
//! version byte, then the prefix the host serves). A host waits for SSML
//! to be spoken on a connection of its own, so that the program's other
//! calls go on meanwhile.

use auri_core::{HostNews, MarkNews, Reached};
use auri_pronounce::SymbolLevel;
use auri_speech::{Priority, SpeechHandle};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc::UnboundedSender;

#[path = "wine_ssml.rs"]
mod ssml;
#[cfg(test)]
#[path = "wine_tests.rs"]
mod tests;

/// The greeting a host opens with, before its nonce.
const GREETING: &str = "auri-wine 2 ";
/// A nonce: 32 random bytes in hexadecimal; a proof is as long.
const NONCE: usize = 64;
/// How many connections may be greeting at once: a host greets at once, and
/// another user of the computer cannot hold many of Auri's files open.
const GREETING_AT_ONCE: usize = 8;
/// Longer frames end the connection: nothing a host sends is that long.
pub(crate) const MAX_FRAME: usize = 64 * 1024;
/// What is spoken of one message at most, as of Orca's.
const MAX_TEXT: usize = 10_000;
/// The longest name of a mark told back, in bytes: the host keeps 1023 characters of it.
const MAX_MARK: usize = 1023;
/// How long a host may take to greet.
const GREETING_TIMEOUT: Duration = Duration::from_secs(3);
/// SSML spoken while the program waits: how long it may take to begin, and to be spoken.
const SPEECH_BEGINS: Duration = Duration::from_secs(1);
const SPEECH_ENDS: Duration = Duration::from_secs(60);

/// The bridge's file, removed when Auri stops, with its copies in the prefixes set up.
pub struct Bridge {
    pub info: PathBuf,
    mirrored: bool,
}

impl Bridge {
    /// Copy the file into the prefixes `auri wine setup` was run for.
    pub fn mirror(&mut self) {
        crate::wine_records::mirror(Some(&self.info));
        self.mirrored = true;
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.info);
        if self.mirrored {
            crate::wine_records::mirror(None);
        }
    }
}

/// Where the bridge is named: `$XDG_RUNTIME_DIR/auri/wine/wine.json`, apart from Auri's other files there.
pub fn info_path() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("auri").join("wine").join("wine.json"))
}

/// Serve the bridge: what hosts ask comes to the state owner as `news`.
pub async fn serve(
    info: PathBuf,
    news: UnboundedSender<HostNews>,
    speech: SpeechHandle,
    access: Option<Arc<crate::wine_access::WineAccess>>,
) -> std::io::Result<Bridge> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let token = secret()?;
    write_info(&info, port, &token)?;
    tracing::debug!(port, "the bridge for programs under Wine is open");
    let (greeting, cancels) = (Arc::new(tokio::sync::Semaphore::new(GREETING_AT_ONCE)), Arc::new(AtomicU64::new(0)));
    tokio::spawn(async move {
        loop {
            let stream = match listener.accept().await {
                Ok((stream, _)) => stream,
                Err(e) => {
                    // Out of files, say: the connection waits, and asking again at once would spin.
                    tracing::debug!(error = %e, "a connection from Wine was not taken");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            };
            let Ok(permit) = greeting.clone().try_acquire_owned() else { continue };
            let _ = stream.set_nodelay(true);
            let (news, speech, token, cancels, access) = (news.clone(), speech.clone(), token.clone(), cancels.clone(), access.clone());
            tokio::spawn(async move {
                let (mut read, mut write) = stream.into_split();
                let greeted = greet(&mut read, &mut write, &token).await;
                drop(permit);
                let served = match greeted {
                    Ok(()) => serve_host(&mut read, &mut write, &news, &speech, &cancels, access.as_deref()).await,
                    Err(e) => Err(e),
                };
                if let Err(e) = served {
                    tracing::debug!(error = %e, "a host under Wine left");
                }
            });
        }
    });
    Ok(Bridge { info, mirrored: false })
}

/// 32 bytes from the system's random source, in hexadecimal.
pub(crate) fn secret() -> std::io::Result<String> {
    use std::io::Read;
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// The file, readable by the user alone, written whole or not at all.
pub(crate) fn write_info(path: &Path, port: u16, token: &str) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let dir = path.parent().ok_or_else(|| std::io::Error::other("no directory"))?;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("bridge.json");
    let temporary = dir.join(format!(".{name}.{}", std::process::id()));
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&temporary)?;
    writeln!(f, "{{\"port\": {port}, \"token\": \"{token}\", \"pid\": {}}}", std::process::id())?;
    f.sync_all()?;
    std::fs::rename(&temporary, path)
}

async fn read_frame<R: AsyncRead + Unpin>(read: &mut R) -> std::io::Result<(u8, Vec<u8>)> {
    read_frame_of(read, MAX_FRAME).await
}

/// A frame no longer than `most`.
pub(crate) async fn read_frame_of<R: AsyncRead + Unpin>(read: &mut R, most: usize) -> std::io::Result<(u8, Vec<u8>)> {
    let mut head = [0u8; 5];
    read.read_exact(&mut head).await?;
    let length = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if length > most {
        return Err(std::io::Error::other("frame too long"));
    }
    let mut body = vec![0; length];
    read.read_exact(&mut body).await?;
    Ok((head[0], body))
}

pub(crate) async fn write_frame<W: AsyncWrite + Unpin>(write: &mut W, kind: u8, payload: &[u8]) -> std::io::Result<()> {
    let mut frame = vec![kind];
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(payload);
    write.write_all(&frame).await
}

/// Equal, in a time that does not tell how much of it was.
pub(crate) fn same_secret(given: &[u8], token: &str) -> bool {
    given.len() == token.len() && given.iter().zip(token.as_bytes()).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0
}

/// What proves that `who` knows the secret, for the other end's `nonce`:
/// SHA-256 of the three, in hexadecimal.
pub(crate) fn proof(who: &str, token: &str, nonce: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::new().chain_update(who).chain_update(token).chain_update(nonce).finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The greeting, in time: each end proves it knows the secret.
async fn greet<R, W>(read: &mut R, write: &mut W, token: &str) -> std::io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let wrong = || std::io::Error::other("a wrong greeting");
    let greeting = async {
        let (kind, hello) = read_frame(read).await?;
        let theirs = hello.strip_prefix(GREETING.as_bytes()).filter(|n| kind == b'H' && n.len() == NONCE).ok_or_else(wrong)?;
        let ours = secret()?;
        write_frame(write, b'O', format!("{ours}{}", proof("auri", token, theirs)).as_bytes()).await?;
        let (kind, given) = read_frame(read).await?;
        if kind != b'A' || !same_secret(&given, &proof("host", token, ours.as_bytes())) {
            return Err(wrong());
        }
        write_frame(write, b'A', &[]).await
    };
    tokio::time::timeout(GREETING_TIMEOUT, greeting).await.map_err(|_| std::io::Error::other("no greeting"))?
}

/// The text of a message: valid UTF-8, at most `MAX_TEXT` characters.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).chars().take(MAX_TEXT).collect()
}

/// What a host asks, once it has greeted; `cancels` counts NVDA's cancelSpeech, from every host.
async fn serve_host<R, W>(
    read: &mut R,
    write: &mut W,
    news: &UnboundedSender<HostNews>,
    speech: &SpeechHandle,
    cancels: &AtomicU64,
    access: Option<&crate::wine_access::WineAccess>,
) -> std::io::Result<()>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    loop {
        let (kind, body) = read_frame(read).await?;
        match kind {
            b'P' => write_frame(write, b'P', &[]).await?,
            b'S' => {
                let _ = news.send(HostNews::Speak { text: text(&body), priority: Priority::Normal, symbol_level: None });
            }
            b'C' => {
                cancels.fetch_add(1, Ordering::Relaxed);
                let _ = news.send(HostNews::Interrupt);
            }
            b'B' => {
                let _ = news.send(HostNews::Braille(text(&body)));
            }
            kind @ (b'X' | b'Y') if body.len() >= if kind == b'Y' { 3 } else { 2 } => {
                let (asynchronous, priority) = (body[0] != 0, body[1]);
                let (symbol_level, ssml) = if kind == b'Y' { (symbol_level(body[2]), &body[3..]) } else { (None, &body[2..]) };
                let said = ssml::text(&String::from_utf8_lossy(ssml));
                let priority = nvda_priority(priority);
                let cancelled_before = cancels.load(Ordering::Relaxed);
                let _ = news.send(HostNews::Speak { text: said.chars().take(MAX_TEXT).collect(), priority, symbol_level });
                if !asynchronous {
                    spoken(speech).await;
                    // NVDA answers a wait that a cancel ended that it was cancelled.
                    write_frame(write, kind, &[u8::from(cancels.load(Ordering::Relaxed) != cancelled_before)]).await?;
                }
            }
            b'M' if body.len() >= 3 => {
                let (priority, symbol_level) = (nvda_priority(body[1]), symbol_level(body[2]));
                let mut left = MAX_TEXT;
                let parts = ssml::marked(&String::from_utf8_lossy(&body[3..]))
                    .into_iter()
                    .map(|(text, mark)| {
                        let text: String = text.chars().take(left).collect();
                        left -= text.chars().count();
                        (text, mark)
                    })
                    .collect();
                let (reached, mut told) = Reached::channel();
                let _ = news.send(HostNews::SpeakMarked { parts, priority, symbol_level, reached });
                // Each mark as it is reached; then the end, or that it was stopped.
                let cancelled = loop {
                    match tokio::time::timeout(SPEECH_BEGINS + SPEECH_ENDS, told.recv()).await {
                        Ok(Some(MarkNews::Reached(mark))) => write_frame(write, b'K', &cut(mark.as_bytes(), MAX_MARK)).await?,
                        Ok(Some(MarkNews::Done { cancelled })) => break cancelled,
                        _ => break false,
                    }
                };
                write_frame(write, b'Y', &[u8::from(cancelled)]).await?;
            }
            b'Q' => write_frame(write, b'Q', &[u8::from(speech.is_speaking())]).await?,
            // The host reads its programs for Auri on this connection from now on (wine_access.rs).
            b'W' => {
                return match access {
                    Some(access) => access.serve(read, write, &body).await,
                    None => Ok(()),
                }
            }
            _ => {}
        }
    }
}

/// NVDA's priorities as Auri's: normal (0) queued, next (1) after what is being said, now (2) cutting that off.
fn nvda_priority(byte: u8) -> Priority {
    match byte {
        2 => Priority::Interrupt,
        1 => Priority::Next,
        _ => Priority::Normal,
    }
}

/// UTF-8 cut to at most `most` bytes, at a character's end.
fn cut(text: &[u8], most: usize) -> Vec<u8> {
    let text = String::from_utf8_lossy(text);
    let end = (0..=most.min(text.len())).rev().find(|e| text.is_char_boundary(*e)).unwrap_or(0);
    text.as_bytes()[..end].to_vec()
}

/// NVDA's symbol level as the host sends it: none, some, most, all, character;
/// anything else (255) is the user's.
fn symbol_level(byte: u8) -> Option<SymbolLevel> {
    match byte {
        0 => Some(SymbolLevel::None),
        1 => Some(SymbolLevel::Some),
        2 => Some(SymbolLevel::Most),
        3 => Some(SymbolLevel::All),
        4 => Some(SymbolLevel::Char),
        _ => None,
    }
}

/// Once what was just asked to be said has been: it begins, then nothing is spoken.
async fn spoken(speech: &SpeechHandle) {
    let step = Duration::from_millis(20);
    let _ = tokio::time::timeout(SPEECH_BEGINS, async {
        while !speech.is_speaking() {
            tokio::time::sleep(step).await;
        }
    })
    .await;
    let _ = tokio::time::timeout(SPEECH_ENDS, async {
        while speech.is_speaking() {
            tokio::time::sleep(step).await;
        }
    })
    .await;
}
