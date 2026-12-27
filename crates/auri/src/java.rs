//! The bridge Auri's agents in Java programs connect to.
//!
//! An agent (`java/impl/auri/java/Link.java`) is given where the bridge is
//! when Auri loads it into a program that runs (`java_attach.rs`), or reads
//! it from `$XDG_RUNTIME_DIR/auri/java.json`, which only the user can read,
//! when the program was started with the agent. The bridge is a TCP port on
//! the loopback, as the one for Wine is (`wine.rs`), so that a program in a
//! sandbox that shares the network reaches it; any user can reach the port,
//! and another may listen on it once Auri has stopped: each end proves to
//! the other that it knows the secret, which neither sends, before anything
//! else is said.
//!
//! Every message is a frame: a kind (one byte), the length of what follows
//! (four bytes, least significant first), and that many bytes. The
//! greeting is that of Wine's hosts with other words: the agent sends `H`
//! with a nonce of its own; Auri answers `O` with its nonce and the proof
//! for the agent's (`proof("auri", …)`); the agent sends `A` with the proof
//! for Auri's (`proof("agent", …)`), and Auri answers `A`. Then the agent
//! says `J` and what its program is, and the connection is for reading that
//! program from then on (`java_access.rs`).

use crate::java_access::{JavaAccess, Program};
use crate::wine::{proof, read_frame_of, same_secret, secret, write_frame, write_info};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;

/// The greeting an agent opens with, before its nonce.
const GREETING: &str = "auri-java 1 ";
/// A nonce: 32 random bytes in hexadecimal; a proof is as long.
const NONCE: usize = 64;
/// How many connections may be greeting at once.
const GREETING_AT_ONCE: usize = 8;
/// How many connections may be open at once, greeting, waiting to or
/// linked: more are closed as they come, so that the port costs Auri no
/// more files than these, whoever connects.
pub(crate) const CONNECTIONS_AT_ONCE: usize = 64;
/// The longest frame of a greeting.
const GREETING_FRAME: usize = 4096;
/// How long an agent may take to greet.
const GREETING_TIMEOUT: Duration = Duration::from_secs(3);

/// The bridge: where it listens, its secret, and its file, removed when Auri stops.
pub struct Bridge {
    pub port: u16,
    pub token: String,
    info: PathBuf,
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.info);
    }
}

/// Where the bridge is named: `$XDG_RUNTIME_DIR/auri/java.json`.
pub fn info_path() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("auri").join("java.json"))
}

/// Open the bridge and serve the agents that connect to it.
pub async fn serve(info: PathBuf, access: Arc<JavaAccess>) -> std::io::Result<Bridge> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let token = secret()?;
    write_info(&info, port, &token)?;
    tracing::debug!(port, "the bridge for Java programs is open");
    let greeting = Arc::new(tokio::sync::Semaphore::new(GREETING_AT_ONCE));
    let open = Arc::new(tokio::sync::Semaphore::new(CONNECTIONS_AT_ONCE));
    let secret = token.clone();
    tokio::spawn(async move {
        loop {
            let stream = match listener.accept().await {
                Ok((stream, _)) => stream,
                Err(e) => {
                    // Out of files, say: the connection waits, and asking again at once would spin.
                    tracing::debug!(error = %e, "a connection from a Java program was not taken");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            };
            let Ok(connection) = open.clone().try_acquire_owned() else { continue };
            let _ = stream.set_nodelay(true);
            let (token, access, greeting) = (secret.clone(), access.clone(), greeting.clone());
            tokio::spawn(async move {
                let _connection = connection;
                // Many greeting at once wait their turn for a while; one that holds a place and says nothing
                // loses it when its time is up.
                let Ok(Ok(permit)) = tokio::time::timeout(GREETING_TIMEOUT * 2, greeting.acquire_owned()).await else { return };
                let (mut read, mut write) = stream.into_split();
                let greeted = greet(&mut read, &mut write, &token).await;
                drop(permit);
                let served = match greeted {
                    Ok(program) => access.serve(&mut read, &mut write, program).await,
                    Err(e) => Err(e),
                };
                if let Err(e) = served {
                    tracing::debug!(error = %e, "a Java agent left");
                }
            });
        }
    });
    Ok(Bridge { port, token, info })
}

/// The secret of one program: made of the bridge's and the process's number, and given to that process alone.
pub fn secret_of(token: &str, pid: u32) -> String {
    proof("program", token, pid.to_string().as_bytes())
}

/// The greeting, in time: each end proves it knows the secret, and the agent says what its program is.
pub(crate) async fn greet<R, W>(read: &mut R, write: &mut W, token: &str) -> std::io::Result<Program>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let wrong = || std::io::Error::other("a wrong greeting");
    let greeting = async {
        let (kind, hello) = read_frame_of(read, GREETING_FRAME).await?;
        let said = hello.strip_prefix(GREETING.as_bytes()).filter(|n| kind == b'H' && n.len() >= NONCE).ok_or_else(wrong)?;
        // A program Auri gave its agent to names itself, and proves it with the secret made for it alone.
        let (theirs, named) = said.split_at(NONCE);
        let named = match named {
            [] => None,
            [b' ', digits @ ..] if digits.len() <= 10 => {
                Some(std::str::from_utf8(digits).ok().and_then(|d| d.parse::<u32>().ok()).filter(|pid| *pid != 0).ok_or_else(wrong)?)
            }
            _ => return Err(wrong()),
        };
        let own = named.map(|pid| secret_of(token, pid));
        let token = own.as_deref().unwrap_or(token);
        let ours = secret()?;
        write_frame(write, b'O', format!("{ours}{}", proof("auri", token, theirs)).as_bytes()).await?;
        let (kind, given) = read_frame_of(read, GREETING_FRAME).await?;
        if kind != b'A' || !same_secret(&given, &proof("agent", token, ours.as_bytes())) {
            return Err(wrong());
        }
        write_frame(write, b'A', &[]).await?;
        let (kind, said) = read_frame_of(read, GREETING_FRAME).await?;
        Program::read(&said).filter(|program| kind == b'J' && named.is_none_or(|pid| pid == program.pid)).ok_or_else(wrong)
    };
    tokio::time::timeout(GREETING_TIMEOUT, greeting).await.map_err(|_| std::io::Error::other("no greeting"))?
}
