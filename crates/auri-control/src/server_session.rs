//! Sessions: what a connection may do, and how it comes to be allowed it.
//!
//! The tiers a session gets are bounded by what automation allows, except
//! for Auri's own interface (docs/developer/user-interface.md). Whether a connection is that
//! interface is decided once, when it is accepted, from the process that
//! made it; neither `hello` nor `session.elevate` asks again, because the
//! number that named that process may name another one later.

use super::{result, Shared, RATE};
use auri_protocol::{AuriInfo, ClientInfo, Elevate, ErrorKind, Hello, HelloResult, RpcError, SessionInfo, Tier, CAPABILITIES, PROTOCOL};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::PoisonError;
use tokio::time::Instant;

pub(super) const ONLY_THE_INTERFACE: &str =
    "Only Auri's own interface, opened from Auri, may change settings and shortcuts and show the windows of browse mode";
pub(super) const HOW_TO_ENABLE: &str = "Automation is chosen when Auri is started: --automation observe or --automation control";
/// Characters of the client's name that are kept.
const MAX_CLIENT_NAME: usize = 64;
/// Characters of the client's version that are kept.
const MAX_CLIENT_VERSION: usize = 32;

/// A token bucket on the tokio clock.
struct Bucket {
    tokens: f64,
    at: Instant,
}

impl Bucket {
    fn take(&mut self) -> bool {
        let now = Instant::now();
        self.tokens = (self.tokens + now.duration_since(self.at).as_secs_f64() * RATE).min(RATE);
        self.at = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

pub(super) struct Session {
    /// Set by `hello`.
    pub(super) info: Option<SessionInfo>,
    bucket: Bucket,
    /// Messages in a row that were not requests.
    pub(super) bad: u32,
    pub(super) close: bool,
    /// Whether the connection was made by Auri's own interface, as decided when it was accepted.
    interface: bool,
}

impl Session {
    pub(super) fn new(interface: bool) -> Self {
        Session { info: None, bucket: Bucket { tokens: RATE, at: Instant::now() }, bad: 0, close: false, interface }
    }

    pub(super) fn tier(&self) -> Option<Tier> {
        self.info.as_ref().and_then(|i| i.granted.iter().copied().max())
    }

    /// Whether the session may make one more request now.
    pub(super) fn allowed(&mut self) -> bool {
        self.bucket.take()
    }
}

/// Removes the session from the list however its task ends.
pub(super) struct Registered<'a>(pub(super) &'a Shared, pub(super) Option<String>);

impl Drop for Registered<'_> {
    fn drop(&mut self) {
        if let Some(id) = self.1.take() {
            self.0.sessions.lock().unwrap_or_else(PoisonError::into_inner).remove(&id);
            tracing::debug!(session = %id, "control session closed");
        }
    }
}

impl Shared {
    /// The highest tier a session may have: every tier for Auri's own
    /// interface, and no more than automation allows for anything else.
    fn limit(&self, session: &Session) -> Tier {
        if session.interface {
            Tier::Configure
        } else {
            self.cfg.automation.min(Tier::Control)
        }
    }

    /// The tiers a session that asks for `want` gets: every tier up to the
    /// highest one asked for, and no further than its limit.
    fn grant(&self, session: &Session, want: &[Tier]) -> Vec<Tier> {
        let top = want.iter().copied().max().unwrap_or(Tier::Basic).min(self.limit(session));
        [Tier::Basic, Tier::Observe, Tier::Control, Tier::Configure].into_iter().filter(|t| *t <= top).collect()
    }

    pub(super) fn hello(&self, session: &mut Session, hello: Hello) -> Result<Value, RpcError> {
        if session.info.is_some() {
            return Err(ErrorKind::InvalidRequest.error("this connection already is a session"));
        }
        if hello.protocol != PROTOCOL {
            let mut e = ErrorKind::Version.error(format!("protocol {:?} is not spoken here; supported: {PROTOCOL}", hello.protocol));
            e.data = Some(json!({ "kind": ErrorKind::Version.name(), "supported": [PROTOCOL] }));
            return Err(e);
        }
        let id = format!("s{}", self.next_session.fetch_add(1, Ordering::Relaxed));
        let client = ClientInfo {
            name: hello.client.name.chars().take(MAX_CLIENT_NAME).collect(),
            version: hello.client.version.chars().take(MAX_CLIENT_VERSION).collect(),
        };
        let info = SessionInfo { session: id.clone(), client, granted: self.grant(session, &hello.want) };
        tracing::debug!(session = %id, client = %info.client.name, granted = ?info.granted, "control session opened");
        // Auri's own interface is part of Auri, not a program the user runs:
        // it is not counted among the programs connected.
        if !session.interface {
            self.sessions.lock().unwrap_or_else(PoisonError::into_inner).insert(id.clone(), info.clone());
        }
        session.info = Some(info.clone());
        result(HelloResult {
            protocol: PROTOCOL.into(),
            auri: AuriInfo { version: self.cfg.version.clone() },
            session: id,
            granted: info.granted,
            capabilities: CAPABILITIES.iter().map(|c| c.to_string()).collect(),
        })
    }

    /// Grant more tiers to a session that is one. A tier beyond its limit is
    /// refused as a whole; asking for less than it has takes nothing away.
    pub(super) fn elevate(&self, session: &mut Session, want: Elevate) -> Result<Value, RpcError> {
        if let Some(over) = want.want.iter().copied().filter(|t| *t > self.limit(session)).max() {
            let how = if over == Tier::Configure { ONLY_THE_INTERFACE } else { HOW_TO_ENABLE };
            return Err(RpcError::denied(over, format!("The {} tier is not available. {how}", over.name())));
        }
        let granted = self.grant(session, &want.want);
        let info = session.info.as_mut().expect("a session has its information");
        if granted.len() > info.granted.len() {
            info.granted = granted;
            if !session.interface {
                self.sessions.lock().unwrap_or_else(PoisonError::into_inner).insert(info.session.clone(), info.clone());
            }
        }
        result(info.clone())
    }
}
