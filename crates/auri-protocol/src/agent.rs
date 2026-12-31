//! Auri Agent, for Auri's own windows: the chat, the question that waits
//! for the user's word, and the API keys of the settings window. All of
//! the `configure` tier: no other program reads the chat or speaks in it.

use serde::{Deserialize, Serialize};

/// `agent.state`: what the chat shows after the entry numbered `since`.
/// When nothing changed since the state numbered `revision`, a change is
/// waited for at most `wait_ms`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStateRequest {
    #[serde(default)]
    pub since: u64,
    #[serde(default)]
    pub wait_ms: u64,
    /// The conversation `since` is of; of another, everything is new.
    #[serde(default)]
    pub conversation: u64,
    #[serde(default)]
    pub revision: u64,
    /// Only the status and the question that waits: none of what was said.
    #[serde(default)]
    pub no_entries: bool,
}

/// Who said an entry of the chat, or what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AgentEntryKind {
    /// What the user wrote.
    User,
    /// What the agent answered.
    Agent,
    /// A step the agent did.
    Step,
    /// What Auri tells about the task: stopped, failed, a step refused.
    Notice,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentEntry {
    pub number: u64,
    pub kind: AgentEntryKind,
    pub text: String,
}

/// What waits for the user's word: a question of the agent, or a step it
/// may do only when allowed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentQuestion {
    pub id: u64,
    /// A step waits to be allowed: answered with 0 (allow), 1 (allow all
    /// of this task) or 2 (deny). Otherwise a question, answered with one
    /// of `choices` or, when there are none, with a text.
    pub approval: bool,
    pub text: String,
    /// What is typed is hidden: it goes into a password field.
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub choices: Vec<String>,
}

/// What `agent.state` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentState {
    pub enabled: bool,
    /// Why nothing can be asked now (no API key), in the user's language; empty when it can.
    #[serde(default)]
    pub unready: String,
    /// The provider and the model asked, for the window's status line.
    pub provider: String,
    pub model: String,
    /// The number of this state: another one after anything changed.
    #[serde(default)]
    pub revision: u64,
    /// The number of the conversation: a new one starts the entries anew.
    pub conversation: u64,
    /// The number of the last entry; with `more`, of the last one given here.
    pub last: u64,
    pub entries: Vec<AgentEntry>,
    /// There are entries after these: one answer holds only so much, the
    /// rest is asked for with `since` at `last`.
    #[serde(default)]
    pub more: bool,
    /// A task is being worked on.
    pub working: bool,
    #[serde(default)]
    pub question: Option<AgentQuestion>,
}

/// `agent.send`: what the user wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSend {
    pub text: String,
}

/// `agent.answer`: the user's word about the question `id`. Neither a
/// choice nor a text: closed without an answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentAnswer {
    pub id: u64,
    #[serde(default)]
    pub choice: Option<usize>,
    #[serde(default)]
    pub text: Option<String>,
}

/// A provider, for the settings window.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentProvider {
    /// `anthropic`, `openai`, `gemini`, `ollama`.
    pub id: String,
    pub name: String,
    pub needs_key: bool,
    /// A key is kept for it. The key itself is never told.
    pub has_key: bool,
    /// The environment variable that has a key for it, used while none is kept.
    #[serde(default)]
    pub variable: Option<String>,
    /// The model Auri asks when none is set.
    pub default_model: String,
}

/// What `agent.describe` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentDescription {
    pub providers: Vec<AgentProvider>,
    /// The keys are kept in the keyring; false: only until Auri exits.
    pub keyring: bool,
}

/// `agent.key-set`: keep this API key for the provider; an empty one forgets it.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentKeySet {
    pub provider: String,
    pub key: String,
}

impl std::fmt::Debug for AgentKeySet {
    /// Never the key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentKeySet").field("provider", &self.provider).field("key", &"…").finish()
    }
}

/// What `agent.key-set` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentKeyKept {
    /// Kept in the keyring; false: only until Auri exits (no keyring answers).
    pub lasting: bool,
}

/// `agent.models`: the models the provider offers with the key kept for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentModelsRequest {
    pub provider: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentModels {
    pub models: Vec<String>,
}
