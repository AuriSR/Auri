//! What Auri's windows ask about Auri Agent: the chat as it stands, what
//! the user wrote in it, the answer to a question that waits, and the API
//! keys of the settings window.

use super::{params, result};
use auri_protocol::{method, AgentAnswer, AgentKeySet, AgentModelsRequest, AgentSend, AgentStateRequest, ErrorKind, RpcError};
use serde_json::Value as Json;

/// The settings a setting of the agent can be changed with only, and the
/// value each must have: all of them need the agent enabled, and those of
/// a provider are shown while that provider is chosen.
pub(super) fn requires(key: &str) -> Option<Vec<(&'static str, Json)>> {
    let on = ("agent.enabled", Json::Bool(true));
    let with = |provider: &str| vec![on.clone(), ("agent.provider", Json::String(provider.into()))];
    Some(match key {
        "agent.enabled" => return None,
        "agent.anthropic_model" => with("anthropic"),
        "agent.openai_model" | "agent.openai_address" => with("openai"),
        "agent.gemini_model" => with("gemini"),
        "agent.ollama_model" | "agent.ollama_address" | "agent.ollama_context" => with("ollama"),
        _ if key.starts_with("agent.") => vec![on],
        _ => return None,
    })
}

/// A request of the interface for the agent.
pub(super) async fn call(agent: Option<&crate::agent::AgentHandle>, name: &str, value: Json) -> Result<Json, RpcError> {
    let Some(agent) = agent else { return Err(ErrorKind::Unavailable.error("Auri Agent is not running")) };
    match name {
        method::AGENT_STATE => {
            let asked: AgentStateRequest = if value.is_null() { AgentStateRequest::default() } else { params(value)? };
            result(agent.state(asked).await)
        }
        method::AGENT_SEND => {
            let sent: AgentSend = params(value)?;
            agent.send(sent.text);
            result(())
        }
        method::AGENT_STOP => {
            agent.stop();
            result(())
        }
        method::AGENT_NEW => {
            agent.new_conversation();
            result(())
        }
        method::AGENT_OPEN => {
            agent.open_chat();
            result(())
        }
        method::AGENT_ANSWER => {
            let answer: AgentAnswer = params(value)?;
            agent.answer(answer);
            result(())
        }
        method::AGENT_DESCRIBE => result(agent.describe().await),
        method::AGENT_KEY_SET => {
            let set: AgentKeySet = params(value)?;
            result(agent.key_set(&set.provider, &set.key).await.map_err(|e| ErrorKind::Unavailable.error(e))?)
        }
        method::AGENT_MODELS => {
            let asked: AgentModelsRequest = params(value)?;
            result(agent.models(&asked.provider).await.map_err(|e| ErrorKind::Unavailable.error(e))?)
        }
        _ => Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_of_a_provider_are_shown_while_it_is_chosen() {
        let on = ("agent.enabled", Json::Bool(true));
        assert_eq!(requires("agent.enabled"), None);
        assert_eq!(requires("agent.provider"), Some(vec![on.clone()]));
        assert_eq!(requires("agent.permission"), Some(vec![on.clone()]));
        assert_eq!(requires("agent.ollama_context"), Some(vec![on.clone(), ("agent.provider", Json::String("ollama".into()))]));
        assert_eq!(requires("agent.anthropic_model"), Some(vec![on, ("agent.provider", Json::String("anthropic".into()))]));
        assert_eq!(requires("speech.rate"), None);
    }
}
