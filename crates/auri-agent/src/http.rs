//! How a provider is reached: one request, one answer, over HTTPS. Behind
//! a trait, so that tests answer in a provider's place and none of them
//! reaches the network.
//!
//! A request waits for its whole answer (nothing is streamed) on a thread
//! of its own; whoever gives up on it stops waiting, and the thread ends
//! by its timeout.

use std::time::Duration;

/// The longest answer read, in bytes: a list of models, or a turn of a model.
const MOST_ANSWER: u64 = 16 * 1024 * 1024;

/// A request to a provider. Its headers may hold the user's API key:
/// nothing here writes them anywhere.
#[derive(Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// `None`: asked with GET.
    pub body: Option<Vec<u8>>,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub timeout: Duration,
}

impl std::fmt::Debug for HttpRequest {
    /// The address only: a header holds the key, and the body what is on the user's screen.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HttpRequest({})", without_query(&self.url))
    }
}

/// An address without what follows its `?`: a key may be written there.
pub fn without_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// A provider's answer, whatever its status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
    /// How many seconds the provider asked to wait before asking again.
    pub retry_after: Option<u64>,
}

/// Why there is no answer at all.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    #[error("the address is not one a key may be sent to: {0}")]
    Address(String),
    #[error("timed out")]
    Timeout,
    #[error("{0}")]
    Network(String),
    /// A failure that asking again does not change: a certificate that is
    /// not trusted, an address that is none, an answer that is too long.
    #[error("{0}")]
    Certain(String),
}

/// What sends a request and waits for its answer. Called on a thread that may wait.
pub trait Transport: Send + Sync + 'static {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError>;
}

/// Whether `url` may be asked: `https` anywhere; `http` only on this
/// computer, where a local model runs (Ollama). A key is never sent in the
/// clear to another computer.
pub fn allowed(url: &str) -> Result<(), TransportError> {
    let refuse = || TransportError::Address(without_query(url).to_string());
    let (scheme, rest) = url.split_once("://").ok_or_else(refuse)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // What stands before an `@` is a name and a password, not the host.
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = match host_port.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host_port.rsplit_once(':').map_or(host_port, |(host, _)| host),
    };
    if host.is_empty() {
        return Err(refuse());
    }
    match scheme.to_ascii_lowercase().as_str() {
        "https" => Ok(()),
        "http" if is_this_computer(host) => Ok(()),
        _ => Err(refuse()),
    }
}

fn is_this_computer(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "localhost" || host == "::1" || host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
}

/// The network, through `ureq`: the certificates the system trusts, no
/// redirects followed (a key in a header must not follow one to another
/// host), an answer of any status handed back.
pub struct Network {
    agent: ureq::Agent,
    /// For this computer: never through a proxy of the environment, which
    /// would carry what is sent in the clear to another computer.
    local: ureq::Agent,
}

impl Default for Network {
    fn default() -> Self {
        Network::new()
    }
}

impl Network {
    pub fn new() -> Network {
        let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        let made = || ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).tls_config(tls.clone()).user_agent("auri-agent");
        Network { agent: made().build().into(), local: made().proxy(None).build().into() }
    }
}

impl Transport for Network {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        allowed(&request.url)?;
        let failed = |e: ureq::Error| match e {
            ureq::Error::Timeout(_) => TransportError::Timeout,
            // Never the request: only what went wrong with it. What the network did may pass; the rest stays as it is.
            ureq::Error::Io(_) | ureq::Error::ConnectionFailed | ureq::Error::HostNotFound | ureq::Error::Protocol(_) => {
                TransportError::Network(e.to_string())
            }
            other => TransportError::Certain(other.to_string()),
        };
        // Plain http is this computer only (`allowed`).
        let agent = if request.url.get(..7).is_some_and(|scheme| scheme.eq_ignore_ascii_case("http://")) { &self.local } else { &self.agent };
        let answered = match &request.body {
            Some(body) => {
                let mut asked = agent.post(&request.url).config().timeout_global(Some(request.timeout)).build();
                for (name, value) in &request.headers {
                    asked = asked.header(*name, value);
                }
                asked.send(&body[..])
            }
            None => {
                let mut asked = agent.get(&request.url).config().timeout_global(Some(request.timeout)).build();
                for (name, value) in &request.headers {
                    asked = asked.header(*name, value);
                }
                asked.call()
            }
        };
        let mut response = answered.map_err(failed)?;
        let status = response.status().as_u16();
        let retry_after = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse().ok());
        let body = response.body_mut().with_config().limit(MOST_ANSWER).read_to_vec().map_err(failed)?;
        Ok(HttpResponse { status, body, retry_after })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_sent_over_https_or_to_this_computer_only() {
        for yes in [
            "https://api.anthropic.com/v1/messages",
            "HTTPS://example.org",
            "http://localhost:11434/api/chat",
            "http://127.0.0.1:11434/api/chat",
            "http://127.8.9.1/x",
            "http://[::1]:11434/api/chat",
        ] {
            assert_eq!(allowed(yes), Ok(()), "{yes}");
        }
        for no in [
            "http://example.org/v1",
            "http://192.168.1.5:11434/api/chat",
            "http://localhost.example.org/",
            "http://localhost@example.org/",
            "http://127.0.0.1@example.org/",
            "ftp://localhost/",
            "localhost:11434",
            "https:///v1",
            "",
        ] {
            assert!(allowed(no).is_err(), "{no}");
        }
    }

    #[test]
    fn what_is_written_of_a_request_holds_no_key() {
        let request = HttpRequest {
            body: Some(b"secret words".to_vec()),
            url: "https://example.org/v1/models?key=sk-123".into(),
            headers: vec![("x-api-key", "sk-123".into())],
            timeout: Duration::from_secs(1),
        };
        let written = format!("{request:?}");
        assert_eq!(written, "HttpRequest(https://example.org/v1/models)");
        // What an address is refused with names no key either.
        assert_eq!(
            allowed("http://example.org/v1?key=sk-123").unwrap_err().to_string(),
            "the address is not one a key may be sent to: http://example.org/v1"
        );
    }
}
