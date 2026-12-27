//! The providers of models Auri Agent can ask, and what each is asked with
//! when the user chose nothing else.

/// Who runs the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    /// Claude, through Anthropic's API.
    Anthropic,
    /// OpenAI's Responses API, and a service that speaks it at another address.
    OpenAi,
    /// Google's Gemini API.
    Gemini,
    /// A model on this computer, run by Ollama.
    Ollama,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Provider::Anthropic, Provider::OpenAi, Provider::Gemini, Provider::Ollama];

    /// Its name in the settings and in the keyring.
    pub fn key(self) -> &'static str {
        match self {
            Provider::Anthropic => "anthropic",
            Provider::OpenAi => "openai",
            Provider::Gemini => "gemini",
            Provider::Ollama => "ollama",
        }
    }

    pub fn from_key(key: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|p| p.key() == key)
    }

    /// What it is called, in every language.
    pub fn name(self) -> &'static str {
        match self {
            Provider::Anthropic => "Claude (Anthropic)",
            Provider::OpenAi => "OpenAI",
            Provider::Gemini => "Gemini (Google)",
            Provider::Ollama => "Ollama",
        }
    }

    /// Where it is asked when the settings name no address.
    pub fn base_url(self) -> &'static str {
        match self {
            Provider::Anthropic => "https://api.anthropic.com/v1",
            Provider::OpenAi => "https://api.openai.com/v1",
            Provider::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Provider::Ollama => "http://localhost:11434",
        }
    }

    /// Whether it answers only with a key. A model on this computer needs none.
    pub fn needs_key(self) -> bool {
        self != Provider::Ollama
    }

    /// The model asked when the settings name none: the one that does the
    /// work reliably at the lowest price (see `docs/developer/agent.md`
    /// for how each was chosen).
    pub fn default_model(self) -> &'static str {
        match self {
            Provider::Anthropic => "claude-haiku-5-5",
            Provider::OpenAi => "gpt-6.1-terra",
            Provider::Gemini => "gemini-4-hydrogen",
            Provider::Ollama => "qwen3:8b",
        }
    }

    /// How hard the model is told to think when the settings leave it to
    /// Auri: the least at which the model did every task it was tried on.
    /// A local model thinks as it does by itself: told not to, it is fast
    /// and loses its way in long windows.
    pub fn chosen_effort(self) -> crate::message::Effort {
        match self {
            Provider::Ollama => crate::message::Effort::Default,
            _ => crate::message::Effort::Low,
        }
    }

    /// Models offered before the provider was asked for its list: the
    /// default first, then stronger ones.
    pub fn suggested_models(self) -> &'static [&'static str] {
        match self {
            Provider::Anthropic => &["claude-haiku-5-5", "claude-sonnet-5-5", "claude-opus-5-5"],
            Provider::OpenAi => &["gpt-6.1-terra", "gpt-6.2-sol", "gpt-6-luna"],
            Provider::Gemini => &["gemini-4-hydrogen", "gemini-4-neon", "gemini-3.5-flash-lite"],
            Provider::Ollama => &["qwen3:8b", "qwen3:14b"],
        }
    }

    /// How many tokens of conversation are kept before older turns are cut
    /// down, when the settings name no context length. The providers'
    /// models take far more: this bounds what a long task costs.
    pub fn conversation_budget(self, context: u32) -> usize {
        match self {
            // What a local model was given to keep in mind, less room for its answer.
            Provider::Ollama => (context as usize).saturating_mul(3) / 4,
            _ => 60_000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_provider_is_known_by_its_key_and_starts_with_its_default_model() {
        for provider in Provider::ALL {
            assert_eq!(Provider::from_key(provider.key()), Some(provider));
            assert_eq!(provider.suggested_models().first(), Some(&provider.default_model()));
            assert!(crate::http::allowed(provider.base_url()).is_ok());
        }
        assert_eq!(Provider::from_key("other"), None);
        assert!(Provider::Anthropic.needs_key() && !Provider::Ollama.needs_key());
        assert_eq!(Provider::Ollama.conversation_budget(16384), 12288);
    }
}
