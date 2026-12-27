//! The JSON-RPC 2.0 envelope: requests, responses, and the errors a
//! request can end in, each with a stable name.

use crate::Tier;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A request, or a notification when `id` is absent.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Request {
    pub jsonrpc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub params: Value,
}

impl Request {
    pub fn new(id: u64, method: &str, params: Value) -> Self {
        Request { jsonrpc: "2.0".into(), id: Some(Value::from(id)), method: method.into(), params }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Response {
    pub jsonrpc: String,
    pub id: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl Response {
    pub fn ok(id: Value, result: Value) -> Self {
        Response { jsonrpc: "2.0".into(), id, result: Some(result), error: None }
    }

    pub fn err(id: Value, error: RpcError) -> Self {
        Response { jsonrpc: "2.0".into(), id, result: None, error: Some(error) }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RpcError {
    pub code: i32,
    pub message: String,
    /// Always carries `kind`, the stable name of the error; `denied` also
    /// carries `tier`, the tier that would have been needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// Why a request failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Parse,
    InvalidRequest,
    MethodNotFound,
    InvalidParams,
    Internal,
    /// A method other than `hello` before `hello`.
    NoSession,
    /// The session's tier does not allow it.
    Denied,
    /// Too many requests, or the screen reader has no room for this one now.
    Busy,
    UnknownCommand,
    /// Not possible in this version or this state.
    Unavailable,
    /// The server does not speak the protocol version asked for.
    Version,
    TooLarge,
}

impl ErrorKind {
    pub const ALL: &'static [ErrorKind] = &[
        ErrorKind::Parse,
        ErrorKind::InvalidRequest,
        ErrorKind::MethodNotFound,
        ErrorKind::InvalidParams,
        ErrorKind::Internal,
        ErrorKind::NoSession,
        ErrorKind::Denied,
        ErrorKind::Busy,
        ErrorKind::UnknownCommand,
        ErrorKind::Unavailable,
        ErrorKind::Version,
        ErrorKind::TooLarge,
    ];

    pub fn code(self) -> i32 {
        match self {
            ErrorKind::Parse => -32700,
            ErrorKind::InvalidRequest => -32600,
            ErrorKind::MethodNotFound => -32601,
            ErrorKind::InvalidParams => -32602,
            ErrorKind::Internal => -32603,
            ErrorKind::NoSession => -32001,
            ErrorKind::Denied => -32002,
            ErrorKind::Busy => -32003,
            ErrorKind::UnknownCommand => -32004,
            ErrorKind::Unavailable => -32005,
            ErrorKind::Version => -32006,
            ErrorKind::TooLarge => -32007,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ErrorKind::Parse => "parse",
            ErrorKind::InvalidRequest => "invalid-request",
            ErrorKind::MethodNotFound => "method-not-found",
            ErrorKind::InvalidParams => "invalid-params",
            ErrorKind::Internal => "internal",
            ErrorKind::NoSession => "no-session",
            ErrorKind::Denied => "denied",
            ErrorKind::Busy => "busy",
            ErrorKind::UnknownCommand => "unknown-command",
            ErrorKind::Unavailable => "unavailable",
            ErrorKind::Version => "version",
            ErrorKind::TooLarge => "too-large",
        }
    }

    pub fn from_code(code: i32) -> Option<ErrorKind> {
        Self::ALL.iter().copied().find(|k| k.code() == code)
    }

    pub fn error(self, message: impl Into<String>) -> RpcError {
        RpcError { code: self.code(), message: message.into(), data: Some(serde_json::json!({ "kind": self.name() })) }
    }
}

impl RpcError {
    pub fn kind(&self) -> Option<ErrorKind> {
        ErrorKind::from_code(self.code)
    }

    /// A `denied` error naming the tier that was needed.
    pub fn denied(tier: Tier, message: impl Into<String>) -> RpcError {
        RpcError {
            code: ErrorKind::Denied.code(),
            message: message.into(),
            data: Some(serde_json::json!({ "kind": ErrorKind::Denied.name(), "tier": tier })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn error_codes_are_distinct_and_reversible() {
        for (i, k) in ErrorKind::ALL.iter().enumerate() {
            assert_eq!(ErrorKind::from_code(k.code()), Some(*k));
            assert!(ErrorKind::ALL[i + 1..].iter().all(|o| o.code() != k.code() && o.name() != k.name()));
            assert_eq!(k.error("x").data.unwrap()["kind"], k.name());
        }
        let denied = RpcError::denied(Tier::Control, "no");
        assert_eq!(denied.kind(), Some(ErrorKind::Denied));
        assert_eq!(denied.data.unwrap()["tier"], "control");
    }

    #[test]
    fn a_response_carries_either_a_result_or_an_error() {
        let ok = serde_json::to_string(&Response::ok(json!(3), json!({"a": 1}))).unwrap();
        assert!(ok.contains("\"result\"") && !ok.contains("\"error\"") && !ok.contains('\n'));
        let err = serde_json::to_string(&Response::err(Value::Null, ErrorKind::Parse.error("bad"))).unwrap();
        assert!(err.contains("-32700") && !err.contains("\"result\""));
    }
}
