//! The settings of Remote Access as the settings window shows them: what
//! each can be changed with only, and what the automatic connection needs.

use super::{params, result, Json};
use auri_config::Settings;
use auri_protocol::SettingProblem;
use auri_protocol::{method, ErrorKind, RpcError};

/// What is wrong with the automatic connection of Remote Access, as
/// NVDA's panel says it: an existing server needs its host and the key, one
/// hosted here its port and the key.
pub(super) fn remote_problem(s: &Settings, language: auri_i18n::Language) -> Option<SettingProblem> {
    let r = &s.remote;
    if !(r.enabled && r.autoconnect) {
        return None;
    }
    let blank = |v: &Option<String>| v.as_deref().is_none_or(|t| t.trim().is_empty());
    let (key, text) = match r.server.as_str() {
        "local" if blank(&r.key) => ("remote.key", auri_i18n::RemoteUi::AutoconnectNeedsKey),
        "local" => return None,
        _ if blank(&r.host) => ("remote.host", auri_i18n::RemoteUi::AutoconnectNeedsHost),
        _ if blank(&r.key) => ("remote.key", auri_i18n::RemoteUi::AutoconnectNeedsHost),
        _ => return None,
    };
    Some(SettingProblem { key: key.to_string(), message: auri_i18n::remote_ui(language, text) })
}

/// The settings a setting can be changed with only, and the value each
/// must have: NVDA's Remote Access panel enables its group with "Enable
/// Remote Access" and the automatic connection with "Automatically connect",
/// and shows the host or the port by the server chosen. What only some of
/// the synthesizers have is shown only while one of them speaks, as NVDA
/// shows the settings of its driver only. Those of document formatting are
/// its own.
pub(super) fn requires(key: &str) -> Vec<(&'static str, Json)> {
    let on = |k: &'static str| (k, Json::Bool(true));
    match key {
        "remote.confirm_disconnect_as_follower" | "remote.mute_on_local_control" | "remote.autoconnect" => vec![on("remote.enabled")],
        "remote.mode" | "remote.server" | "remote.key" => vec![on("remote.enabled"), on("remote.autoconnect")],
        "remote.host" => vec![on("remote.enabled"), on("remote.autoconnect"), ("remote.server", Json::String("existing".into()))],
        "remote.port" => vec![on("remote.enabled"), on("remote.autoconnect"), ("remote.server", Json::String("local".into()))],
        "braille.cursor_blink" | "braille.cursor_shape_focus" | "braille.cursor_shape_review" => vec![on("braille.show_cursor")],
        "braille.cursor_blink_rate" => vec![on("braille.show_cursor"), on("braille.cursor_blink")],
        "braille.message_timeout" => vec![("braille.show_messages", Json::String("timeout".into()))],
        "braille.paragraph_start_marker" => vec![on("braille.read_by_paragraph")],
        "speech.module" => vec![("speech.synthesizer", Json::String("speech_dispatcher".into()))],
        "speech.rate_boost" | "speech.inflection" => vec![("speech.synthesizer", serde_json::json!({ "one_of": ["espeak", "eloquence"] }))],
        "speech.head_size" | "speech.roughness" | "speech.breathiness" | "speech.expand_abbreviations" | "speech.phrase_prediction"
        | "speech.shorten_pauses" | "speech.voice_tags" | "speech.sample_rate" => vec![("speech.synthesizer", Json::String("eloquence".into()))],
        _ => super::agent_requests::requires(key).unwrap_or_else(|| super::formatting::requires(key)),
    }
}

/// A request of the interface for Remote Access.
pub(super) async fn call(remote: Option<&crate::remote::RemoteHandle>, name: &str, value: Json) -> Result<Json, RpcError> {
    let Some(remote) = remote else { return Err(ErrorKind::Unavailable.error("Remote Access is not running")) };
    match name {
        method::REMOTE_DESCRIBE => result(remote.describe().await),
        method::REMOTE_CONNECT => result(remote.connect(params(value)?).await.map_err(|e| ErrorKind::Unavailable.error(e))?),
        method::REMOTE_GENERATE_KEY => {
            let asked: auri_protocol::RemoteKeyRequest = params(value)?;
            result(remote.generate_key(asked.host).await.map_err(|e| ErrorKind::Unavailable.error(e))?)
        }
        method::REMOTE_DISCONNECT => {
            remote.disconnect();
            result(())
        }
        method::REMOTE_FORGET => {
            remote.forget_trusted();
            result(())
        }
        method::REMOTE_TRUST => {
            let asked: auri_protocol::RemoteTrust = params(value)?;
            remote.trust(asked.accept);
            result(())
        }
        _ => Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}"))),
    }
}
