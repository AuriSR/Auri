//! A small blocking client: one connection, one request at a time.

use crate::{method, ClientInfo, Hello, HelloResult, Request, Response, RpcError, Tier, MAX_LINE, PROTOCOL};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

#[derive(Debug)]
pub enum ClientError {
    /// Nothing is listening: Auri is not running in this session.
    NotRunning(io::Error),
    /// The connection failed, closed, or did not answer in time.
    Io(io::Error),
    /// The other side sent something that is not this protocol.
    Protocol(String),
    /// The request was understood and refused.
    Rpc(RpcError),
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientError::NotRunning(_) => write!(f, "Auri is not running"),
            ClientError::Io(e) if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut => {
                write!(f, "Auri did not answer in time")
            }
            ClientError::Io(e) => write!(f, "connection to Auri failed: {e}"),
            ClientError::Protocol(m) => write!(f, "unexpected answer from Auri: {m}"),
            ClientError::Rpc(e) => write!(f, "{}", e.message),
        }
    }
}

impl std::error::Error for ClientError {}

/// How long a request may take unless the caller says otherwise.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// A session with the running screen reader.
pub struct Client {
    reader: BufReader<UnixStream>,
    next_id: u64,
    /// What the server answered to `hello`.
    pub hello: HelloResult,
}

impl Client {
    /// Connect and say hello as `name`, asking for the tiers in `want`.
    /// What was granted is in `hello.granted`; asking is never an error.
    pub fn connect(path: &Path, name: &str, want: &[Tier]) -> Result<Client, ClientError> {
        let stream = UnixStream::connect(path).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => ClientError::NotRunning(e),
            _ => ClientError::Io(e),
        })?;
        let empty = HelloResult {
            protocol: String::new(),
            auri: crate::AuriInfo { version: String::new() },
            session: String::new(),
            granted: Vec::new(),
            capabilities: Vec::new(),
        };
        let mut client = Client { reader: BufReader::new(stream), next_id: 1, hello: empty };
        let hello = Hello {
            protocol: PROTOCOL.into(),
            client: ClientInfo { name: name.into(), version: env!("CARGO_PKG_VERSION").into() },
            want: want.to_vec(),
        };
        client.hello = client.call(method::HELLO, hello)?;
        Ok(client)
    }

    /// True when the session was granted `tier`.
    pub fn has(&self, tier: Tier) -> bool {
        self.hello.granted.contains(&tier)
    }

    /// Call a method and wait up to five seconds for the answer.
    pub fn call<T: DeserializeOwned>(&mut self, method: &str, params: impl Serialize) -> Result<T, ClientError> {
        self.call_within(method, params, DEFAULT_TIMEOUT)
    }

    /// Call a method and wait up to `timeout` for the answer.
    pub fn call_within<T: DeserializeOwned>(&mut self, method: &str, params: impl Serialize, timeout: Duration) -> Result<T, ClientError> {
        let id = self.next_id;
        self.next_id += 1;
        let params = serde_json::to_value(params).map_err(|e| ClientError::Protocol(e.to_string()))?;
        let mut line = serde_json::to_string(&Request::new(id, method, params)).map_err(|e| ClientError::Protocol(e.to_string()))?;
        line.push('\n');
        let stream = self.reader.get_mut();
        stream.set_write_timeout(Some(DEFAULT_TIMEOUT)).map_err(ClientError::Io)?;
        stream.set_read_timeout(Some(timeout.max(Duration::from_millis(1)))).map_err(ClientError::Io)?;
        stream.write_all(line.as_bytes()).map_err(ClientError::Io)?;
        loop {
            let mut answer = Vec::new();
            let n = (&mut self.reader).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut answer).map_err(ClientError::Io)?;
            if n == 0 {
                return Err(ClientError::Io(io::Error::new(io::ErrorKind::UnexpectedEof, "Auri closed the connection")));
            }
            if answer.last() != Some(&b'\n') {
                return Err(ClientError::Protocol("answer too long".into()));
            }
            let value: Value = serde_json::from_slice(&answer).map_err(|e| ClientError::Protocol(e.to_string()))?;
            // Anything that is not the answer to this request (a notification) is skipped.
            if value.get("id") != Some(&Value::from(id)) && !(value.get("id") == Some(&Value::Null) && value.get("error").is_some()) {
                continue;
            }
            let response: Response = serde_json::from_value(value).map_err(|e| ClientError::Protocol(e.to_string()))?;
            if let Some(e) = response.error {
                return Err(ClientError::Rpc(e));
            }
            return serde_json::from_value(response.result.unwrap_or(Value::Null)).map_err(|e| ClientError::Protocol(e.to_string()));
        }
    }
}
