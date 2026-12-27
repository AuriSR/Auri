//! A model that can be asked for its next turn: one of the providers, over
//! the network; in tests, whatever answers in its place.

use crate::error::{ErrorKind, ModelError};
use crate::http::{HttpRequest, HttpResponse, Transport};
use crate::message::{Reply, Request};
use crate::provider::Provider;
use crate::{anthropic, gemini, ollama, openai};
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// What answers a conversation with its next turn.
pub trait Model: Send + Sync {
    /// Whose way of writing a turn its answers are kept in.
    fn provider(&self) -> Provider;
    fn ask(&self, request: Request<'_>) -> impl Future<Output = Result<Reply, ModelError>> + Send;
}

/// How often a request is sent again after a failure that may pass.
const MORE_TRIES: u32 = 2;
/// The longest wait before one, whatever the provider asked for.
const MOST_WAIT: Duration = Duration::from_secs(20);
/// How long listing the models may take.
const LIST_TIMEOUT: Duration = Duration::from_secs(20);

/// A provider's model, asked over the network.
pub struct Remote {
    provider: Provider,
    base: String,
    key: String,
    timeout: Duration,
    transport: Arc<dyn Transport>,
    /// Anthropic: name its fallback for a declined request, until it refuses that.
    fallback: AtomicBool,
    /// Ollama: say whether to think, until a model refuses that.
    think: AtomicBool,
}

impl std::fmt::Debug for Remote {
    /// Never the key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Remote({} at {})", self.provider.key(), crate::http::without_query(&self.base))
    }
}

impl Remote {
    /// `base`: where the provider is asked; empty for its own address.
    /// `key`: empty when there is none.
    pub fn new(provider: Provider, base: &str, key: String, timeout: Duration, transport: Arc<dyn Transport>) -> Remote {
        let base = match base.trim() {
            "" => provider.base_url().to_string(),
            given => given.trim_end_matches('/').to_string(),
        };
        Remote { provider, base, key, timeout, transport, fallback: AtomicBool::new(true), think: AtomicBool::new(true) }
    }

    fn keyed(&self) -> Result<(), ModelError> {
        if self.provider.needs_key() && self.key.is_empty() {
            return Err(ModelError::new(ErrorKind::NoKey, "no API key"));
        }
        Ok(())
    }

    /// Send on a thread that may wait: the transport blocks until the answer is whole.
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, ModelError> {
        let transport = Arc::clone(&self.transport);
        match tokio::task::spawn_blocking(move || transport.send(request)).await {
            Ok(answered) => answered.map_err(ModelError::from),
            Err(e) => Err(ModelError::new(ErrorKind::Network, format!("the request was not sent: {e}"))),
        }
    }

    async fn once(&self, request: &Request<'_>) -> Result<Reply, ModelError> {
        let (base, key) = (self.base.as_str(), self.key.as_str());
        match self.provider {
            Provider::Anthropic => {
                anthropic::reply(&self.send(anthropic::chat(base, key, request, self.timeout, self.fallback.load(Ordering::Relaxed))).await?)
            }
            Provider::OpenAi => openai::reply(&self.send(openai::chat(base, key, request, self.timeout)).await?),
            Provider::Gemini => gemini::reply(&self.send(gemini::chat(base, key, request, self.timeout)).await?),
            Provider::Ollama => ollama::reply(&self.send(ollama::chat(base, key, request, self.timeout, self.think.load(Ordering::Relaxed))).await?),
        }
    }

    /// The models the provider offers this key, sorted.
    pub async fn models(&self) -> Result<Vec<String>, ModelError> {
        self.keyed()?;
        let (base, key) = (self.base.as_str(), self.key.as_str());
        let mut names = match self.provider {
            Provider::Anthropic => anthropic::model_names(&self.send(anthropic::models(base, key, LIST_TIMEOUT)).await?),
            Provider::OpenAi => openai::model_names(&self.send(openai::models(base, key, LIST_TIMEOUT)).await?),
            Provider::Gemini => gemini::model_names(&self.send(gemini::models(base, key, LIST_TIMEOUT)).await?),
            Provider::Ollama => ollama::model_names(&self.send(ollama::models(base, key, LIST_TIMEOUT)).await?),
        }?;
        names.sort();
        names.dedup();
        Ok(names)
    }
}

impl Model for Remote {
    fn provider(&self) -> Provider {
        self.provider
    }

    async fn ask(&self, request: Request<'_>) -> Result<Reply, ModelError> {
        self.keyed()?;
        let mut tried = 0;
        loop {
            let error = match self.once(&request).await {
                Ok(reply) => return Ok(reply),
                Err(error) => error,
            };
            // What a provider does not take is left out from then on, and the request sent again at once.
            if self.provider == Provider::Anthropic && anthropic::refused_fallback(&error) && self.fallback.swap(false, Ordering::Relaxed) {
                continue;
            }
            if self.provider == Provider::Ollama && ollama::refused_think(&error) && self.think.swap(false, Ordering::Relaxed) {
                continue;
            }
            // A request that timed out is not sent again: the user has waited long enough.
            if !error.passing() || error.kind == ErrorKind::Timeout || tried == MORE_TRIES {
                return Err(error);
            }
            tried += 1;
            let wait = error.retry_after.map_or(Duration::from_secs(u64::from(tried) * 2 - 1), Duration::from_secs);
            tokio::time::sleep(wait.min(MOST_WAIT)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::TransportError;
    use crate::message::{Effort, Message, Stop};
    use serde_json::{json, Value};
    use std::collections::VecDeque;
    use std::sync::Mutex;

    /// Answers in a provider's place, and keeps what it was asked.
    #[derive(Default)]
    struct Answers {
        next: Mutex<VecDeque<Result<HttpResponse, TransportError>>>,
        asked: Mutex<Vec<HttpRequest>>,
    }

    impl Transport for Answers {
        fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
            self.asked.lock().unwrap().push(request);
            self.next.lock().unwrap().pop_front().expect("asked more often than the test answers")
        }
    }

    fn answers(next: Vec<Result<HttpResponse, TransportError>>) -> Arc<Answers> {
        Arc::new(Answers { next: Mutex::new(next.into()), asked: Mutex::default() })
    }

    fn status(status: u16, body: Value) -> Result<HttpResponse, TransportError> {
        Ok(HttpResponse { status, body: body.to_string().into_bytes(), retry_after: None })
    }

    fn said(text: &str) -> Value {
        json!({ "content": [{ "type": "text", "text": text }], "stop_reason": "end_turn" })
    }

    async fn ask(model: &Remote, name: &str) -> Result<Reply, ModelError> {
        let messages = [Message::user("hello")];
        model.ask(Request { model: name, system: "s", tools: &[], messages: &messages, effort: Effort::High, max_tokens: 100, context: 0 }).await
    }

    fn remote(provider: Provider, key: &str, transport: Arc<Answers>) -> Remote {
        Remote::new(provider, "", key.into(), Duration::from_secs(5), transport)
    }

    #[tokio::test(start_paused = true)]
    async fn a_failure_that_may_pass_is_asked_again_and_another_is_not() {
        let busy = answers(vec![
            status(529, json!({ "error": { "message": "Overloaded" } })),
            Err(TransportError::Network("reset".into())),
            status(200, said("Hi.")),
        ]);
        let reply = ask(&remote(Provider::Anthropic, "k", busy.clone()), "claude-haiku-5-5").await.unwrap();
        assert_eq!((reply.text.as_str(), reply.stop, busy.asked.lock().unwrap().len()), ("Hi.", Stop::End, 3));

        let wrong = answers(vec![status(401, json!({ "error": { "message": "invalid x-api-key" } }))]);
        assert_eq!(ask(&remote(Provider::Anthropic, "k", wrong.clone()), "m").await.unwrap_err().kind, ErrorKind::Key);
        assert_eq!(wrong.asked.lock().unwrap().len(), 1);

        let slow = answers(vec![Err(TransportError::Timeout)]);
        assert_eq!(ask(&remote(Provider::Anthropic, "k", slow), "m").await.unwrap_err().kind, ErrorKind::Timeout);

        let down = answers(vec![status(500, json!({})), status(500, json!({})), status(503, json!({}))]);
        assert_eq!(ask(&remote(Provider::OpenAi, "k", down.clone()), "m").await.unwrap_err().kind, ErrorKind::Provider);
        assert_eq!(down.asked.lock().unwrap().len(), 3, "asked three times, then given up");

        // What asking again does not change is asked once: a certificate that is not trusted, an answer that sends elsewhere.
        let untrusted = answers(vec![Err(TransportError::Certain("invalid peer certificate".into())), status(200, said("Hi."))]);
        assert_eq!(ask(&remote(Provider::Anthropic, "k", untrusted.clone()), "m").await.unwrap_err().kind, ErrorKind::Network);
        let elsewhere = answers(vec![status(302, json!({})), status(200, said("Hi."))]);
        assert_eq!(ask(&remote(Provider::Anthropic, "k", elsewhere.clone()), "m").await.unwrap_err().kind, ErrorKind::Request);
        assert_eq!((untrusted.asked.lock().unwrap().len(), elsewhere.asked.lock().unwrap().len()), (1, 1));
    }

    #[tokio::test]
    async fn no_key_is_told_before_anything_is_sent() {
        let never = answers(Vec::new());
        assert_eq!(ask(&remote(Provider::Anthropic, "", never.clone()), "m").await.unwrap_err().kind, ErrorKind::NoKey);
        assert_eq!(remote(Provider::Gemini, "", never.clone()).models().await.unwrap_err().kind, ErrorKind::NoKey);
        assert!(never.asked.lock().unwrap().is_empty());
        // A model on this computer needs none.
        let local = answers(vec![status(200, json!({ "message": { "role": "assistant", "content": "Hi." }, "done": true }))]);
        assert_eq!(ask(&remote(Provider::Ollama, "", local.clone()), "qwen3:8b").await.unwrap().text, "Hi.");
        assert_eq!(local.asked.lock().unwrap()[0].url, "http://localhost:11434/api/chat");
    }

    #[tokio::test]
    async fn what_a_provider_does_not_take_is_left_out_from_then_on() {
        let beta = json!({ "error": { "message": "Unexpected value for the `anthropic-beta` header" } });
        let anthropic = answers(vec![status(400, beta), status(200, said("One.")), status(200, said("Two."))]);
        let model = remote(Provider::Anthropic, "k", anthropic.clone());
        assert_eq!(ask(&model, "claude-sonnet-5-5").await.unwrap().text, "One.");
        assert_eq!(ask(&model, "claude-sonnet-5-5").await.unwrap().text, "Two.");
        let fallbacks: Vec<bool> =
            anthropic.asked.lock().unwrap().iter().map(|r| r.headers.iter().any(|(name, _)| *name == "anthropic-beta")).collect();
        assert_eq!(fallbacks, [true, false, false]);

        let local = answers(vec![
            status(400, json!({ "error": "\"m\" does not support thinking" })),
            status(200, json!({ "message": { "role": "assistant", "content": "Hi." } })),
        ]);
        assert_eq!(ask(&remote(Provider::Ollama, "", local.clone()), "m").await.unwrap().text, "Hi.");
        let thinks: Vec<bool> = local
            .asked
            .lock()
            .unwrap()
            .iter()
            .map(|r| serde_json::from_slice::<Value>(r.body.as_deref().unwrap()).unwrap().get("think").is_some())
            .collect();
        assert_eq!(thinks, [true, false]);
    }

    #[tokio::test]
    async fn the_models_of_each_provider_are_listed_sorted_at_the_address_given() {
        let listed = answers(vec![status(
            200,
            json!({ "data": [{ "id": "claude-sonnet-5-5" }, { "id": "claude-haiku-5-5" }, { "id": "claude-haiku-5-5" }] }),
        )]);
        let model = Remote::new(Provider::Anthropic, " https://proxy.example/v1/ ", "k".into(), Duration::from_secs(5), listed.clone());
        assert_eq!(model.models().await.unwrap(), ["claude-haiku-5-5", "claude-sonnet-5-5"]);
        assert_eq!(listed.asked.lock().unwrap()[0].url, "https://proxy.example/v1/models?limit=1000");
        assert_eq!(format!("{model:?}"), "Remote(anthropic at https://proxy.example/v1)");
    }
}
