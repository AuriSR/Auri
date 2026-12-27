//! What Auri's interface asks of Remote Access: the Connect dialog, and
//! the question about a server's certificate.

use serde::{Deserialize, Serialize};

/// The role in a session, as the Connect dialog offers it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RemoteMode {
    /// Allow this computer to be controlled.
    #[default]
    Follower,
    /// Control another computer.
    Leader,
}

/// Where the session's server is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RemoteServer {
    /// A server somewhere else, by its host name.
    #[default]
    Existing,
    /// One hosted on this computer.
    Local,
}

/// A session to make: the fields of the Connect dialog.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteConnect {
    pub mode: RemoteMode,
    pub server: RemoteServer,
    /// The host of an existing server ("host", "host:port").
    #[serde(default)]
    pub host: String,
    /// The port a server hosted here listens on.
    #[serde(default)]
    pub port: u16,
    pub key: String,
}

/// What `remote.describe` answers: what the Connect dialog starts with,
/// and whether a session is going on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteDescription {
    /// The connection made last, or what NVDA starts with.
    pub last: RemoteConnect,
    pub connected: bool,
    /// A server's certificate waits for the user's word: its host and fingerprint.
    #[serde(default)]
    pub untrusted: Option<(String, String)>,
    /// Remote Access is enabled in the settings.
    #[serde(default)]
    pub enabled: bool,
    /// The role of this computer in the session going on.
    #[serde(default)]
    pub mode: Option<RemoteMode>,
    /// The other computer's speech is muted here (a controlling computer).
    #[serde(default)]
    pub muted: bool,
    /// How many server certificates the user trusts.
    #[serde(default)]
    pub trusted: usize,
}

/// `remote.generate-key`: ask a server for a key.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteKeyRequest {
    pub host: String,
}

/// `remote.trust`: the user's word about the certificate that waits.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTrust {
    pub accept: bool,
}
