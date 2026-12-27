//! Claude, through Anthropic's Messages API.
//!
//! The turns of the model go back as they came (its thinking blocks are
//! valid only unchanged, and only while what stands before them is
//! unchanged too): the conversation is only ever added to. The instructions
//! and the conversation so far are read from Anthropic's cache.

use crate::error::{json, text_at, ErrorKind, ModelError};
use crate::http::{HttpRequest, HttpResponse};
use crate::message::{Call, Message, Part, Reply, Request, Stop, Usage};
use crate::provider::Provider;
use serde_json::{json, Value};
use std::time::Duration;

const VERSION: &str = "2026-10-21";
/// What lets Anthropic answer with another model when a safety classifier
/// declines a request of one of the models below.
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

/// The models whose requests may name a fallback (Claude Haiku has none).
fn has_fallback(model: &str) -> bool {
    ["claude-sonnet-5-5", "claude-opus-5", "claude-fable-5", "claude-mythos-5"].iter().any(|family| model.starts_with(family))
}

fn headers(key: &str) -> Vec<(&'static str, String)> {
    vec![("content-type", "application/json".into()), ("x-api-key", key.into()), ("anthropic-version", VERSION.into())]
}

fn block(part: &Part) -> Value {
    match part {
        Part::Text(text) => json!({ "type": "text", "text": text }),
        Part::Image(image) => json!({ "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": image.data } }),
    }
}

fn message(message: &Message) -> Value {
    match message {
        Message::User(parts) => json!({ "role": "user", "content": parts.iter().map(block).collect::<Vec<_>>() }),
        Message::Assistant { text, calls, native } => {
            let content = match native {
                Some(native) if native.provider == Provider::Anthropic => native.value.clone(),
                _ => {
                    let mut blocks = Vec::new();
                    if !text.trim().is_empty() {
                        blocks.push(json!({ "type": "text", "text": text }));
                    }
                    blocks.extend(calls.iter().map(|c| json!({ "type": "tool_use", "id": c.id, "name": c.name, "input": c.input })));
                    if blocks.is_empty() {
                        blocks.push(json!({ "type": "text", "text": "(nothing)" }));
                    }
                    Value::Array(blocks)
                }
            };
            json!({ "role": "assistant", "content": content })
        }
        Message::Results(outputs) => {
            let results: Vec<Value> = outputs
                .iter()
                .map(|o| {
                    let mut result = json!({ "type": "tool_result", "tool_use_id": o.id, "content": o.parts.iter().map(block).collect::<Vec<_>>() });
                    if o.error {
                        result["is_error"] = Value::Bool(true);
                    }
                    result
                })
                .collect();
            json!({ "role": "user", "content": results })
        }
    }
}

/// The request for the model's next turn. `fallback`: name Anthropic's
/// default fallback, for the models that have one.
pub fn chat(base: &str, key: &str, request: &Request<'_>, timeout: Duration, fallback: bool) -> HttpRequest {
    let mut body = json!({
        "model": request.model,
        "max_tokens": request.max_tokens,
        // Read from the cache from the second request on: the instructions by
        // their own mark, the conversation by the one Anthropic places itself.
        "system": [{ "type": "text", "text": request.system, "cache_control": { "type": "ephemeral" } }],
        "cache_control": { "type": "ephemeral" },
        "messages": request.messages.iter().map(message).collect::<Vec<_>>(),
    });
    if !request.tools.is_empty() {
        body["tools"] = request.tools.iter().map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.parameters })).collect();
    }
    if let Some(effort) = request.effort.word() {
        body["output_config"] = json!({ "effort": effort });
    }
    let mut headers = headers(key);
    if fallback && has_fallback(request.model) {
        body["fallbacks"] = json!("default");
        headers.push(("anthropic-beta", FALLBACK_BETA.into()));
    }
    HttpRequest { body: Some(body.to_string().into_bytes()), url: format!("{}/messages", base.trim_end_matches('/')), headers, timeout }
}

/// Whether a request was refused for naming a fallback: asked once more without one.
pub fn refused_fallback(error: &ModelError) -> bool {
    let lower = error.message.to_lowercase();
    error.kind == ErrorKind::Request && (lower.contains("fallback") || lower.contains("anthropic-beta"))
}

fn failure(response: &HttpResponse) -> ModelError {
    let message = json(&response.body).ok().and_then(|v| text_at(&v, &["error", "message"]).map(String::from));
    // Anthropic's own status for "overloaded" is a failure of the provider, as every 5xx.
    ModelError::of_status(response, message)
}

/// The model's turn in an answer.
pub fn reply(response: &HttpResponse) -> Result<Reply, ModelError> {
    if !(200..300).contains(&response.status) {
        return Err(failure(response));
    }
    let value = json(&response.body)?;
    let blocks = value.get("content").and_then(Value::as_array).ok_or_else(|| ModelError::new(ErrorKind::Answer, "the answer has no content"))?;
    let (mut text, mut calls) = (String::new(), Vec::new());
    for block in blocks {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(words) = block.get("text").and_then(Value::as_str) {
                    if !text.is_empty() && !words.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(words);
                }
            }
            Some("tool_use") => calls.push(Call {
                id: block.get("id").and_then(Value::as_str).unwrap_or_default().to_string(),
                name: block.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
                input: block.get("input").cloned().unwrap_or(Value::Null),
            }),
            // What the model thought, and whatever else: kept in the turn as it came.
            _ => {}
        }
    }
    let stop = match value.get("stop_reason").and_then(Value::as_str) {
        Some("refusal") => Stop::Refused(text_at(&value, &["stop_details", "category"]).unwrap_or_default().to_string()),
        Some("max_tokens" | "model_context_window_exceeded") => Stop::Length,
        _ => Stop::End,
    };
    let count = |name: &str| value.get("usage").and_then(|u| u.get(name)).and_then(Value::as_u64).unwrap_or(0);
    let cached = count("cache_read_input_tokens");
    let usage = Usage { input: count("input_tokens") + count("cache_creation_input_tokens") + cached, cached, output: count("output_tokens") };
    // An answer of nothing is not kept as it came: sent back, an empty turn is refused.
    let native = (!blocks.is_empty()).then(|| Value::Array(blocks.clone()));
    Ok(Reply { text, calls, native, stop, usage })
}

/// The request for the models the key may use.
pub fn models(base: &str, key: &str, timeout: Duration) -> HttpRequest {
    HttpRequest { body: None, url: format!("{}/models?limit=1000", base.trim_end_matches('/')), headers: headers(key), timeout }
}

/// The models in an answer to [`models`].
pub fn model_names(response: &HttpResponse) -> Result<Vec<String>, ModelError> {
    if !(200..300).contains(&response.status) {
        return Err(failure(response));
    }
    let value = json(&response.body)?;
    let listed = value.get("data").and_then(Value::as_array).ok_or_else(|| ModelError::new(ErrorKind::Answer, "the answer lists no models"))?;
    Ok(listed.iter().filter_map(|m| m.get("id").and_then(Value::as_str)).map(String::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::{Effort, Image, Native, ToolOutput, ToolSpec};

    fn body(request: &HttpRequest) -> Value {
        serde_json::from_slice(request.body.as_deref().unwrap()).unwrap()
    }

    fn answer(status: u16, body: Value) -> HttpResponse {
        HttpResponse { status, body: body.to_string().into_bytes(), retry_after: None }
    }

    fn tools() -> Vec<ToolSpec> {
        vec![ToolSpec {
            name: "activate",
            description: "Press it.".into(),
            parameters: json!({ "type": "object", "properties": { "element": { "type": "integer" } }, "required": ["element"] }),
        }]
    }

    #[test]
    fn a_request_is_written_as_the_messages_api_reads_it() {
        let thought = json!([{ "type": "thinking", "thinking": "", "signature": "sig" }, { "type": "tool_use", "id": "toolu_1", "name": "activate", "input": { "element": 3 } }]);
        let messages = vec![
            Message::user("press OK"),
            Message::Assistant {
                text: String::new(),
                calls: vec![Call { id: "toolu_1".into(), name: "activate".into(), input: json!({ "element": 3 }) }],
                native: Some(Native { provider: Provider::Anthropic, value: thought.clone() }),
            },
            Message::Results(vec![ToolOutput {
                id: "toolu_1".into(),
                name: "activate".into(),
                parts: vec![Part::text("done"), Part::Image(Image { data: "QUJD".into() })],
                error: true,
            }]),
        ];
        let tools = tools();
        let request = Request {
            model: "claude-haiku-5-5",
            system: "Be brief.",
            tools: &tools,
            messages: &messages,
            effort: Effort::Low,
            max_tokens: 16000,
            context: 0,
        };
        let sent = chat("https://api.anthropic.com/v1/", "sk-test", &request, Duration::from_secs(30), true);
        assert_eq!(sent.url, "https://api.anthropic.com/v1/messages");
        assert!(sent.headers.contains(&("x-api-key", "sk-test".into())) && sent.headers.contains(&("anthropic-version", VERSION.into())));
        assert!(!sent.headers.iter().any(|(name, _)| *name == "anthropic-beta"), "Claude Haiku names no fallback");
        let body = body(&sent);
        assert_eq!(body["model"], "claude-haiku-5-5");
        assert_eq!(body["max_tokens"], 16000);
        assert_eq!(body["system"], json!([{ "type": "text", "text": "Be brief.", "cache_control": { "type": "ephemeral" } }]));
        assert_eq!(body["cache_control"], json!({ "type": "ephemeral" }));
        assert_eq!(body["output_config"], json!({ "effort": "low" }));
        assert_eq!(body["tools"][0], json!({ "name": "activate", "description": "Press it.", "input_schema": tools[0].parameters }));
        assert_eq!(body["messages"][0], json!({ "role": "user", "content": [{ "type": "text", "text": "press OK" }] }));
        // The model's turn goes back as it came, what it thought included.
        assert_eq!(body["messages"][1], json!({ "role": "assistant", "content": thought }));
        assert_eq!(
            body["messages"][2],
            json!({ "role": "user", "content": [{
                "type": "tool_result", "tool_use_id": "toolu_1", "is_error": true,
                "content": [{ "type": "text", "text": "done" }, { "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": "QUJD" } }],
            }] })
        );
        // Nothing that the newest version of the API refuses.
        for gone in ["temperature", "top_p", "top_k", "thinking", "tool_choice", "fallbacks"] {
            assert!(body.get(gone).is_none(), "{gone}");
        }
    }

    #[test]
    fn a_turn_of_another_provider_is_written_from_what_it_said_and_asked() {
        let messages = vec![
            Message::Assistant {
                text: "Looking.".into(),
                calls: vec![Call { id: "c1".into(), name: "read_screen".into(), input: json!({}) }],
                native: Some(Native { provider: Provider::Gemini, value: json!([{ "text": "x" }]) }),
            },
            Message::Assistant { text: " ".into(), calls: Vec::new(), native: None },
        ];
        let request =
            Request { model: "claude-sonnet-5-5", system: "", tools: &[], messages: &messages, effort: Effort::Default, max_tokens: 100, context: 0 };
        let sent = chat("https://api.anthropic.com/v1", "k", &request, Duration::from_secs(1), true);
        let body = body(&sent);
        assert_eq!(
            body["messages"][0]["content"],
            json!([{ "type": "text", "text": "Looking." }, { "type": "tool_use", "id": "c1", "name": "read_screen", "input": {} }])
        );
        assert_eq!(body["messages"][1]["content"], json!([{ "type": "text", "text": "(nothing)" }]), "a turn is never empty");
        assert!(body.get("output_config").is_none() && body.get("tools").is_none());
        // A model with a fallback names Anthropic's default one, unless told not to.
        assert_eq!(body["fallbacks"], "default");
        assert!(sent.headers.contains(&("anthropic-beta", FALLBACK_BETA.into())));
        let plain = chat("https://api.anthropic.com/v1", "k", &request, Duration::from_secs(1), false);
        assert!(body_has_no_fallback(&plain));
    }

    fn body_has_no_fallback(request: &HttpRequest) -> bool {
        body(request).get("fallbacks").is_none() && !request.headers.iter().any(|(name, _)| *name == "anthropic-beta")
    }

    #[test]
    fn an_answer_is_read_with_its_calls_and_kept_as_it_came() {
        let content = json!([
            { "type": "thinking", "thinking": "", "signature": "s" },
            { "type": "text", "text": "I will press it." },
            { "type": "tool_use", "id": "toolu_9", "name": "activate", "input": { "element": 4 } },
        ]);
        let got = reply(&answer(
            200,
            json!({ "content": content, "stop_reason": "tool_use", "usage": { "input_tokens": 10, "cache_creation_input_tokens": 200, "cache_read_input_tokens": 3000, "output_tokens": 42 } }),
        ))
        .unwrap();
        assert_eq!(got.text, "I will press it.");
        assert_eq!(got.calls, [Call { id: "toolu_9".into(), name: "activate".into(), input: json!({ "element": 4 }) }]);
        assert_eq!(got.native, Some(content));
        assert_eq!(got.stop, Stop::End);
        assert_eq!(got.usage, Usage { input: 3210, cached: 3000, output: 42 });
    }

    #[test]
    fn a_refusal_and_a_cut_answer_are_told_apart() {
        let refused =
            reply(&answer(200, json!({ "content": [], "stop_reason": "refusal", "stop_details": { "type": "refusal", "category": "cyber" } })))
                .unwrap();
        assert_eq!(refused.stop, Stop::Refused("cyber".into()));
        let cut = reply(&answer(200, json!({ "content": [{ "type": "text", "text": "and then" }], "stop_reason": "max_tokens" }))).unwrap();
        assert_eq!((cut.stop, cut.text.as_str()), (Stop::Length, "and then"));
    }

    #[test]
    fn a_failure_is_told_in_the_providers_words_and_by_its_kind() {
        let wrong_key =
            reply(&answer(401, json!({ "type": "error", "error": { "type": "authentication_error", "message": "invalid x-api-key" } }))).unwrap_err();
        assert_eq!((wrong_key.kind, wrong_key.message.as_str()), (ErrorKind::Key, "invalid x-api-key"));
        let busy = reply(&HttpResponse { status: 529, body: b"<html>".to_vec(), retry_after: Some(3) }).unwrap_err();
        assert_eq!((busy.kind, busy.message.as_str(), busy.retry_after), (ErrorKind::Provider, "HTTP 529", Some(3)));
        assert_eq!(reply(&answer(200, json!({ "nothing": true }))).unwrap_err().kind, ErrorKind::Answer);
        let beta = reply(&answer(
            400,
            json!({ "error": { "message": "Unexpected value(s) `server-side-fallback-2026-07-01` for the `anthropic-beta` header" } }),
        ))
        .unwrap_err();
        assert!(refused_fallback(&beta) && !refused_fallback(&wrong_key));
    }

    #[test]
    fn the_models_of_a_key_are_listed() {
        let asked = models("https://api.anthropic.com/v1", "k", Duration::from_secs(5));
        assert_eq!((asked.url.as_str(), asked.body.is_none()), ("https://api.anthropic.com/v1/models?limit=1000", true));
        let names = model_names(&answer(
            200,
            json!({ "data": [{ "id": "claude-haiku-5-5", "display_name": "Claude Haiku 5.5" }, { "id": "claude-sonnet-5-5" }] }),
        ))
        .unwrap();
        assert_eq!(names, ["claude-haiku-5-5", "claude-sonnet-5-5"]);
    }
    #[test]
    fn an_answer_of_nothing_is_not_sent_back_as_an_empty_turn() {
        let came = HttpResponse { status: 200, body: json!({ "content": [], "stop_reason": "end_turn", "usage": {} }).to_string().into_bytes(), retry_after: None };
        let got = reply(&came).unwrap();
        assert_eq!((got.text.as_str(), got.calls.len(), got.native.clone()), ("", 0, None));
        // Sent back, the turn holds something: an empty one is refused by the API.
        let turn = message(&got.into_message(Provider::Anthropic));
        assert_eq!(turn, json!({ "role": "assistant", "content": [{ "type": "text", "text": "(nothing)" }] }));
    }
}
