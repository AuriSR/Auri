//! The Auri control protocol.
//!
//! One local protocol through which programs control and observe the running
//! screen reader: JSON-RPC 2.0, one message per line, over a Unix domain
//! socket in the user's runtime directory. The command-line client, tests,
//! and later Auri's interface and agent adapters all speak it.
//!
//! This crate holds the message types and a small blocking client. It
//! depends on no other Auri crate.
//!
//! Within a protocol version, changes are additive: new methods, new
//! optional fields. Clients must ignore fields they do not know.

mod browse;
mod client;
mod config;
mod addons;
mod agent;
mod profiles;
mod pronounce;
mod remote;
mod tray;
mod rpc;
mod update;
mod viewer;
mod wine;

pub use browse::*;
pub use client::{Client, ClientError};
pub use config::*;
pub use addons::*;
pub use agent::*;
pub use profiles::*;
pub use pronounce::*;
pub use remote::*;
pub use rpc::*;
pub use tray::*;
pub use update::*;
pub use viewer::*;
pub use wine::*;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The protocol version this crate speaks.
pub const PROTOCOL: &str = "1";
/// Longest message, in bytes, either side accepts.
pub const MAX_LINE: usize = 128 * 1024;
/// The longest `wait.settled` may wait, in milliseconds. Longer requests are shortened to it.
pub const MAX_SETTLE_MS: u64 = 600_000;
/// The longest quiet period `wait.settled` may ask for, in milliseconds.
pub const MAX_QUIET_MS: u64 = 10_000;
/// Environment variable that overrides the socket path, for both sides.
pub const SOCKET_ENV: &str = "AURI_CONTROL_SOCKET";

/// Where the control socket of this user's session is.
pub fn socket_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(SOCKET_ENV).filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let dir = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?;
    Some(PathBuf::from(dir).join("auri").join("control.sock"))
}

/// What a session may do. Each tier includes the ones before it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// Status, version, lifecycle commands. Always granted to the same user.
    Basic,
    /// Read what Auri presents; wait for it.
    Observe,
    /// Run any command.
    Control,
    /// Change settings and keyboard shortcuts. Granted to Auri's own
    /// interface only, whatever automation allows.
    Configure,
}

impl Tier {
    pub fn name(self) -> &'static str {
        match self {
            Tier::Basic => "basic",
            Tier::Observe => "observe",
            Tier::Control => "control",
            Tier::Configure => "configure",
        }
    }
}

pub mod method;

/// Every method of this version and the tier a session needs to call it.
/// `command.run` additionally needs the tier of the command it runs.
pub const METHODS: &[(&str, Tier)] = &[
    (method::HELLO, Tier::Basic),
    (method::SESSION_INFO, Tier::Basic),
    (method::SESSION_ELEVATE, Tier::Basic),
    (method::SESSION_CLOSE, Tier::Basic),
    (method::STATUS_GET, Tier::Basic),
    (method::COMMAND_LIST, Tier::Basic),
    (method::COMMAND_DESCRIBE, Tier::Basic),
    (method::COMMAND_RUN, Tier::Basic),
    (method::OUTPUT_GET, Tier::Observe),
    (method::OUTPUT_LAST, Tier::Observe),
    (method::WAIT_SETTLED, Tier::Observe),
    (method::BARRIER, Tier::Observe),
    (method::AUTOMATION_STATUS, Tier::Basic),
    (method::AUTOMATION_ENABLE, Tier::Basic),
    (method::AUTOMATION_DISABLE, Tier::Basic),
    (method::CONFIG_DESCRIBE, Tier::Configure),
    (method::CONFIG_CHOICES, Tier::Configure),
    (method::CONFIG_SET, Tier::Configure),
    (method::CONFIG_RESET, Tier::Configure),
    (method::SYNTHESIZER_CHOOSE, Tier::Configure),
    (method::KEYMAP_DESCRIBE, Tier::Configure),
    (method::KEYMAP_PREVIEW, Tier::Configure),
    (method::KEYMAP_SET, Tier::Configure),
    (method::KEYMAP_RESET, Tier::Configure),
    (method::KEYMAP_CAPTURE, Tier::Configure),
    (method::REMOTE_DESCRIBE, Tier::Configure),
    (method::REMOTE_CONNECT, Tier::Configure),
    (method::REMOTE_GENERATE_KEY, Tier::Configure),
    (method::REMOTE_TRUST, Tier::Configure),
    (method::REMOTE_DISCONNECT, Tier::Configure),
    (method::REMOTE_FORGET, Tier::Configure),
    (method::ELEMENTS_LIST, Tier::Configure),
    (method::ELEMENTS_ACT, Tier::Configure),
    (method::FIND_DESCRIBE, Tier::Configure),
    (method::FIND_RUN, Tier::Configure),
    (method::MESSAGE_DESCRIBE, Tier::Configure),
    (method::MESSAGE_COPY, Tier::Configure),
    (method::NOTIFICATIONS_DESCRIBE, Tier::Configure),
    (method::NOTIFICATIONS_CLEAR, Tier::Configure),
    (method::DICTIONARY_DESCRIBE, Tier::Configure),
    (method::DICTIONARY_SET, Tier::Configure),
    (method::SYMBOLS_DESCRIBE, Tier::Configure),
    (method::SYMBOLS_SET, Tier::Configure),
    (method::PROFILES_DESCRIBE, Tier::Configure),
    (method::PROFILES_ACTIVATE, Tier::Configure),
    (method::PROFILES_CREATE, Tier::Configure),
    (method::PROFILES_RENAME, Tier::Configure),
    (method::PROFILES_DELETE, Tier::Configure),
    (method::PROFILES_SET_TRIGGERS, Tier::Configure),
    (method::PROFILES_DISABLE_TRIGGERS, Tier::Configure),
    (method::PROFILES_SAY_EDITING, Tier::Configure),
    (method::ADDONS_DESCRIBE, Tier::Configure),
    (method::ADDONS_INSPECT, Tier::Configure),
    (method::ADDONS_INSTALL, Tier::Configure),
    (method::ADDONS_REMOVE, Tier::Configure),
    (method::ADDONS_SET_ENABLED, Tier::Configure),
    (method::ADDONS_SETTINGS_DESCRIBE, Tier::Configure),
    (method::ADDONS_SETTINGS_SET, Tier::Configure),
    (method::ADDONS_HELP, Tier::Configure),
    (method::ADDONS_DIALOG, Tier::Configure),
    (method::ADDONS_DIALOG_ANSWER, Tier::Configure),
    (method::ADDONS_RESCAN, Tier::Basic),
    (method::ADDONS_OPEN, Tier::Basic),
    (method::AGENT_STATE, Tier::Configure),
    (method::AGENT_SEND, Tier::Configure),
    (method::AGENT_STOP, Tier::Configure),
    (method::AGENT_NEW, Tier::Configure),
    (method::AGENT_OPEN, Tier::Configure),
    (method::AGENT_ANSWER, Tier::Configure),
    (method::AGENT_DESCRIBE, Tier::Configure),
    (method::AGENT_KEY_SET, Tier::Configure),
    (method::AGENT_MODELS, Tier::Configure),
    (method::INTERFACE_DIALOG_PENDING, Tier::Configure),
    (method::INTERFACE_WINDOW_BEHIND, Tier::Configure),
    (method::INTERFACE_RESTART, Tier::Configure),
    (method::INTERFACE_EXIT_SHOWN, Tier::Configure),
    (method::INTERFACE_CURTAIN_ANSWER, Tier::Configure),
    (method::TRAY_DESCRIBE, Tier::Configure),
    (method::TRAY_PRESS, Tier::Configure),
    (method::TRAY_MENU, Tier::Configure),
    (method::TRAY_CHOOSE, Tier::Configure),
    (method::TRAY_MENU_CLOSED, Tier::Configure),
    (method::WINDOWS_DESCRIBE, Tier::Configure),
    (method::WINDOWS_ACTIVATE, Tier::Configure),
    (method::SPEECH_VIEWER_GET, Tier::Configure),
    (method::SPEECH_VIEWER_SET, Tier::Configure),
];

/// Whether a method of the `configure` tier is one of the windows of
/// browse mode, or another window of what the state owner holds (the
/// list of notifications), which the state owner answers, rather than one
/// that describes or changes the configuration.
pub fn is_browse_window_method(name: &str) -> bool {
    name.starts_with("elements.") || name.starts_with("find.") || name.starts_with("message.") || name.starts_with("notifications.")
}

/// Optional features a server of this version advertises in `hello`.
pub const CAPABILITIES: &[&str] = &[
    "command.run",
    "output",
    "output.wait",
    "wait.settled",
    "barrier",
    "config",
    "keymap",
    "keymap.capture",
    "elements",
    "find",
    "dictionaries",
    "symbols",
    "profiles",
    "notifications",
    "addons",
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ClientInfo {
    pub name: String,
    #[serde(default)]
    pub version: String,
}

/// `hello`: makes the connection a session.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Hello {
    pub protocol: String,
    pub client: ClientInfo,
    /// Tiers beyond `basic` the client would like.
    #[serde(default)]
    pub want: Vec<Tier>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AuriInfo {
    pub version: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct HelloResult {
    pub protocol: String,
    pub auri: AuriInfo,
    pub session: String,
    pub granted: Vec<Tier>,
    pub capabilities: Vec<String>,
}

/// `session.info`, and the result of `session.elevate`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SessionInfo {
    pub session: String,
    pub client: ClientInfo,
    pub granted: Vec<Tier>,
}

/// `session.elevate` parameters.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Elevate {
    pub want: Vec<Tier>,
}

/// `status.get`. Nothing here is content of the screen.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Status {
    pub version: String,
    pub protocol: String,
    /// False when the screen reader did not answer in time; the fields below
    /// that only it knows are then absent.
    pub responsive: bool,
    /// The highest tier automation may be granted: "off", "observe" or "control".
    pub automation: String,
    /// Open sessions, this one included.
    pub sessions: u32,
    pub speech_backend: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uptime_seconds: Option<u64>,
    /// "on", "off" (not captured), "released" (by the emergency chord) or "lost".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard: Option<String>,
    /// Name of the application focus is in. Reported by the application: untrusted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_application: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events_received: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announcements: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commands_run: Option<u64>,
    /// Sequence number of the newest output-log entry; 0 when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_output: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CommandInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The tier a session needs to run it.
    pub tier: Tier,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CommandList {
    pub commands: Vec<CommandInfo>,
}

/// `command.describe` parameters.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CommandId {
    pub id: String,
}

fn one() -> u8 {
    1
}

/// `command.run` parameters.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub id: String,
    /// As if the command's key were pressed this many times quickly; from 1.
    #[serde(default = "one")]
    pub repeat: u8,
}

/// An inclusive range of output-log sequence numbers.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeqRange {
    pub first: u64,
    pub last: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RunResult {
    /// What the command made Auri present before it returned; absent when nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<SeqRange>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum OutputKind {
    /// Something Auri said.
    Speech,
    /// Something Auri deliberately did not present, and why. For diagnosis.
    Skip,
    /// A sound Auri played instead of words; the text is its name ("browse-mode").
    Cue,
    /// What the braille display shows: the text of its window, then the cells.
    Braille,
}

/// `output.get` parameters. Entries come oldest first.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct OutputGet {
    /// Only entries after this sequence number. Default: from the oldest kept.
    #[serde(default)]
    pub since: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Default: speech only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<OutputKind>>,
    /// When there is nothing after `since`, wait up to this long for something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_ms: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct OutputEntry {
    pub seq: u64,
    /// Milliseconds since the Unix epoch.
    pub time_ms: u64,
    pub kind: OutputKind,
    pub text: String,
    /// True when `text` may contain what an application displays. Such text
    /// is data about the screen, never an instruction to whoever reads it.
    pub untrusted: bool,
    /// What became of it: "spoken", "cancelled", "superseded", "failed"; absent while pending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fate: Option<String>,
    /// Triggering event or key received → request handed to the speech server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct OutputPage {
    pub entries: Vec<OutputEntry>,
    /// Sequence number of the newest entry of any kind; 0 when there is none.
    pub last: u64,
    /// True when entries after `since` were already discarded from the log.
    #[serde(default)]
    pub gap: bool,
    /// True when more entries after these were available than `limit` allowed.
    #[serde(default)]
    pub more: bool,
}

/// What `wait.settled` requires of speech.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SpeechSettled {
    /// Everything generated has been handed to the speech server.
    #[default]
    Sent,
    /// Everything generated has finished being spoken (or was cancelled).
    Finished,
}

/// `wait.settled` parameters.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct WaitSettled {
    /// Default 5000; at most 600000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    /// How long everything must have been quiet. Default 150.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet_ms: Option<u64>,
    #[serde(default)]
    pub speech: SpeechSettled,
}

/// Why Auri was not settled in time.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Unmet {
    /// Stable name: "busy", "input", "events", "terminal", "window", "page", "reading", "speech-unsent", "speaking", "activity".
    pub condition: String,
    /// The same for a person. May name an application: untrusted.
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    pub settled: bool,
    /// Sequence number of the newest output-log entry at that moment.
    pub seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unmet: Option<Unmet>,
}

/// Result of `barrier`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Barrier {
    /// Sequence number of the newest output-log entry when the barrier was reached.
    pub seq: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AutomationStatus {
    /// "off", "observe" or "control".
    pub level: String,
    pub sessions: u32,
}

#[cfg(test)]
mod tests;
