//! The API keys of Auri Agent's providers, for the manager and for the
//! settings window: kept in the keyring of the desktop, never in the
//! configuration file, and never told to a window.

use crate::agent::{address_of, locked, AgentHandle};
use auri_agent::http::Network;
use auri_agent::keyring::Keys;
use auri_agent::{ErrorKind, ModelError, Provider, Remote};
use auri_i18n::{agent_text, AgentFailure, AgentMessage, Language};
use auri_protocol::{AgentDescription, AgentKeyKept, AgentModels, AgentProvider};
use std::sync::Arc;
use std::time::Duration;

/// How long a provider may take to list its models.
const MODELS_WAIT: Duration = Duration::from_secs(20);

/// The environment variable a provider's key is also taken from, as the
/// provider's own tools name it: for whoever keeps keys there already.
fn key_variable(provider: Provider) -> Option<&'static str> {
    match provider {
        Provider::Anthropic => Some("ANTHROPIC_API_KEY"),
        Provider::OpenAi => Some("OPENAI_API_KEY"),
        Provider::Gemini => Some("GEMINI_API_KEY"),
        Provider::Ollama => None,
    }
}

/// The key an environment variable has.
fn key_in(variable: &str) -> Option<String> {
    std::env::var(variable).ok().map(|key| key.trim().to_string()).filter(|key| !key.is_empty())
}

/// Why the provider could not be asked, in the user's language.
pub(crate) fn failure(language: Language, provider: Provider, error: &ModelError) -> String {
    let why = match error.kind {
        ErrorKind::NoKey => return agent_text(language, &AgentMessage::NoKey { provider: provider.name() }),
        ErrorKind::Key => AgentFailure::KeyRefused,
        ErrorKind::NotFound => AgentFailure::NotFound,
        ErrorKind::Limit => AgentFailure::Limit,
        ErrorKind::Provider => AgentFailure::Provider,
        ErrorKind::Network => AgentFailure::Network,
        ErrorKind::Timeout => AgentFailure::Timeout,
        ErrorKind::Request => AgentFailure::Request,
        ErrorKind::TooLong => AgentFailure::TooLong,
        ErrorKind::Answer => AgentFailure::Answer,
    };
    agent_text(language, &AgentMessage::Failed { why, detail: &error.message })
}

impl AgentHandle {
    /// The keys: in the keyring of the desktop, or in memory where none
    /// answers (and where `AURI_AGENT_KEYRING=off` says so: tests).
    pub(crate) async fn keys(&self) -> &Keys {
        self.keys
            .get_or_init(|| async {
                match std::env::var("AURI_AGENT_KEYRING").as_deref() {
                    Ok("off") => Keys::in_memory(),
                    _ => Keys::open().await,
                }
            })
            .await
    }

    /// The API key of a provider: the one kept for it, or else the one of
    /// the environment. `again`: a keyring that had none is asked anew
    /// (something is about to be asked of the provider).
    pub(crate) async fn key(&self, provider: Provider, again: bool) -> Option<String> {
        match self.keys().await.get(provider, again).await {
            Ok(Some(key)) => return Some(key),
            Ok(None) => {}
            // A keyring that stayed locked or failed: said in the log, by the name of what failed.
            Err(error) => tracing::warn!(%error, "the keyring could not be read for the key"),
        }
        key_variable(provider).and_then(key_in)
    }

    /// Whether there is a key for the provider, for what only shows it: no keyring is unlocked for this.
    pub(crate) async fn has_key(&self, provider: Provider) -> bool {
        self.keys().await.has(provider).await || key_variable(provider).and_then(key_in).is_some()
    }

    /// The providers, and whether a key is kept for each.
    pub async fn describe(&self) -> AgentDescription {
        let keys = self.keys().await;
        let mut providers = Vec::new();
        for provider in [Provider::Anthropic, Provider::OpenAi, Provider::Gemini, Provider::Ollama] {
            providers.push(AgentProvider {
                id: provider.key().to_string(),
                name: provider.name().to_string(),
                needs_key: provider.needs_key(),
                // What is kept, which the window can forget: not a key of the environment.
                has_key: keys.has(provider).await,
                variable: key_variable(provider).filter(|name| key_in(name).is_some()).map(str::to_string),
                default_model: provider.default_model().to_string(),
            });
        }
        AgentDescription { providers, keyring: keys.lasting() }
    }

    /// Keep an API key for a provider; an empty one forgets it.
    pub async fn key_set(&self, provider: &str, key: &str) -> Result<AgentKeyKept, String> {
        let provider = Provider::from_key(provider).ok_or_else(|| format!("no provider {provider:?}"))?;
        let keys = self.keys().await;
        let lasting = keys.set(provider, key.trim()).await.map_err(|e| e.to_string())?;
        self.chat.touch();
        Ok(AgentKeyKept { lasting })
    }

    /// The models a provider offers with the key kept for it; why it could
    /// not be asked, in the user's language.
    pub async fn models(&self, provider: &str) -> Result<AgentModels, String> {
        let provider = Provider::from_key(provider).ok_or_else(|| format!("no provider {provider:?}"))?;
        let config = locked(&self.config).clone();
        let key = self.key(provider, true).await.unwrap_or_default();
        let remote = Remote::new(provider, &address_of(&config.settings, provider), key, MODELS_WAIT, Arc::new(Network::new()));
        match remote.models().await {
            Ok(models) => Ok(AgentModels { models }),
            Err(error) => Err(failure(config.language, provider, &error)),
        }
    }
}
