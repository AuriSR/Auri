//! Why a model gave no answer, in kinds the user can be told of in a
//! sentence: the key is wrong, there is no such model, the provider is busy.

use crate::http::{HttpResponse, TransportError};
use serde_json::Value;

/// The kinds of failure the user is told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// No key is kept for the provider.
    NoKey,
    /// The provider refused the key.
    Key,
    /// No such model, or no such address.
    NotFound,
    /// Too many requests, or no credit left.
    Limit,
    /// The provider is overloaded or failed.
    Provider,
    /// The provider could not be reached.
    Network,
    Timeout,
    /// The provider did not accept the request as it was written.
    Request,
    /// The conversation is longer than the model takes.
    TooLong,
    /// The answer was not what a provider answers.
    Answer,
}

/// A failure, with the provider's own words where it gave some. Never
/// holds a key: a provider's message is cut and names none.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ModelError {
    pub kind: ErrorKind,
    pub message: String,
    /// How many seconds the provider asked to wait before asking again.
    pub retry_after: Option<u64>,
    /// Asking again does not change it, whatever its kind.
    pub certain: bool,
}

/// As much of a provider's message as is kept.
const MOST_MESSAGE: usize = 300;

impl ModelError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> ModelError {
        let mut message: String = message.into();
        if let Some((end, _)) = message.char_indices().nth(MOST_MESSAGE) {
            message.truncate(end);
        }
        ModelError { kind, message, retry_after: None, certain: false }
    }

    /// Whether asking once more may give an answer.
    pub fn passing(&self) -> bool {
        !self.certain && matches!(self.kind, ErrorKind::Limit | ErrorKind::Provider | ErrorKind::Network | ErrorKind::Timeout)
    }

    /// The failure a status that is no success stands for; `message` is
    /// what the provider wrote about it.
    pub fn of_status(response: &HttpResponse, message: Option<String>) -> ModelError {
        let kind = match response.status {
            401 | 403 => ErrorKind::Key,
            404 => ErrorKind::NotFound,
            408 => ErrorKind::Timeout,
            413 => ErrorKind::TooLong,
            429 => ErrorKind::Limit,
            // An answer that sends elsewhere is not followed (a key must not go there), and is the same when asked again.
            300..=499 => ErrorKind::Request,
            _ => ErrorKind::Provider,
        };
        let mut error = ModelError::new(kind, message.unwrap_or_else(|| format!("HTTP {}", response.status)));
        error.retry_after = response.retry_after;
        // A request refused because it is too long is told apart, whatever its status.
        let lower = error.message.to_lowercase();
        if kind == ErrorKind::Request
            && (lower.contains("too long")
                || lower.contains("context length")
                || lower.contains("context window")
                || lower.contains("maximum context"))
        {
            error.kind = ErrorKind::TooLong;
        }
        error
    }
}

impl From<TransportError> for ModelError {
    fn from(e: TransportError) -> Self {
        match e {
            TransportError::Timeout => ModelError::new(ErrorKind::Timeout, "timed out"),
            TransportError::Address(_) => ModelError::new(ErrorKind::Request, e.to_string()),
            TransportError::Network(why) => ModelError::new(ErrorKind::Network, why),
            TransportError::Certain(why) => ModelError { certain: true, ..ModelError::new(ErrorKind::Network, why) },
        }
    }
}

/// The JSON of an answer; what is none is a failure of the kind [`ErrorKind::Answer`].
pub fn json(body: &[u8]) -> Result<Value, ModelError> {
    serde_json::from_slice(body).map_err(|e| ModelError::new(ErrorKind::Answer, format!("the answer is not JSON: {e}")))
}

/// The text at `path` in `value`, when there is one.
pub fn text_at<'v>(value: &'v Value, path: &[&str]) -> Option<&'v str> {
    path.iter().try_fold(value, |v, key| v.get(key))?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(status: u16) -> HttpResponse {
        HttpResponse { status, body: Vec::new(), retry_after: None }
    }

    #[test]
    fn a_status_is_a_kind_of_failure_the_user_can_be_told() {
        let kind = |s: u16| ModelError::of_status(&status(s), None).kind;
        assert_eq!((kind(401), kind(403)), (ErrorKind::Key, ErrorKind::Key));
        assert_eq!(kind(404), ErrorKind::NotFound);
        assert_eq!(kind(429), ErrorKind::Limit);
        assert_eq!((kind(500), kind(529), kind(503)), (ErrorKind::Provider, ErrorKind::Provider, ErrorKind::Provider));
        assert_eq!(kind(400), ErrorKind::Request);
        assert_eq!(ModelError::of_status(&status(400), Some("prompt is too long: 250000 tokens".into())).kind, ErrorKind::TooLong);
        assert!(ModelError::of_status(&status(429), None).passing() && !ModelError::of_status(&status(401), None).passing());
        let waited = ModelError::of_status(&HttpResponse { retry_after: Some(7), ..status(429) }, None);
        assert_eq!(waited.retry_after, Some(7));
    }

    #[test]
    fn a_long_message_of_a_provider_is_cut() {
        let error = ModelError::new(ErrorKind::Request, "é".repeat(1000));
        assert_eq!(error.message.chars().count(), MOST_MESSAGE);
    }
}
