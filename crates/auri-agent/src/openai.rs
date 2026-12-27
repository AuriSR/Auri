//! OpenAI's models, through its Responses API: its current models take
//! tools only there.
//!
//! Nothing is kept at OpenAI (`store: false`): each request carries the
//! conversation, and the items the model answered with go back as they
//! came, what it reasoned (encrypted) included.

use crate::error::{json, text_at, ErrorKind, ModelError};
use crate::http::{HttpRequest, HttpResponse};
use crate::message::{Call, Message, Part, Reply, Request, Stop, Usage};
use crate::provider::Provider;
use serde_json::{json, Value};
use std::time::Duration;

fn headers(key: &str) -> Vec<(&'static str, String)> {
    vec![("content-type", "application/json".into()), ("authorization", format!("Bearer {key}"))]
}

fn content(part: &Part) -> Value {
    match part {
        Part::Text(text) => json!({ "type": "input_text", "text": text }),
        Part::Image(image) => json!({ "type": "input_image", "image_url": format!("data:image/png;base64,{}", image.data), "detail": "auto" }),
    }
}

/// The items a message is in the input.
fn items(message: &Message, out: &mut Vec<Value>) {
    match message {
        Message::User(parts) => out.push(json!({ "role": "user", "content": parts.iter().map(content).collect::<Vec<_>>() })),
        Message::Assistant { text, calls, native } => match native {
            Some(native) if native.provider == Provider::OpenAi => out.extend(native.value.as_array().cloned().unwrap_or_default()),
            _ => {
                if !text.trim().is_empty() {
                    out.push(json!({ "role": "assistant", "content": [{ "type": "output_text", "text": text }] }));
                }
                out.extend(
                    calls.iter().map(|c| json!({ "type": "function_call", "call_id": c.id, "name": c.name, "arguments": c.input.to_string() })),
                );
            }
        },
        Message::Results(outputs) => out.extend(outputs.iter().map(|o| {
            let pictures = o.parts.iter().any(|p| matches!(p, Part::Image(_)));
            let output = if pictures {
                Value::Array(o.parts.iter().map(content).collect())
            } else {
                let text: Vec<&str> = o.parts.iter().filter_map(|p| if let Part::Text(t) = p { Some(t.as_str()) } else { None }).collect();
                Value::String(text.join("\n"))
            };
            json!({ "type": "function_call_output", "call_id": o.id, "output": output })
        })),
    }
}

/// The request for the model's next turn.
pub fn chat(base: &str, key: &str, request: &Request<'_>, timeout: Duration) -> HttpRequest {
    // The instructions stand first in the input, where they are read from the cache.
    let mut input = vec![json!({ "role": "developer", "content": [{ "type": "input_text", "text": request.system }] })];
    for message in request.messages {
        items(message, &mut input);
    }
    let mut body = json!({
        "model": request.model,
        "store": false,
        "include": ["reasoning.encrypted_content"],
        "max_output_tokens": request.max_tokens,
        "input": input,
    });
    if !request.tools.is_empty() {
        // Not strict: the tools have inputs that may be left out.
        body["tools"] = request
            .tools
            .iter()
            .map(|t| json!({ "type": "function", "name": t.name, "description": t.description, "parameters": t.parameters, "strict": false }))
            .collect();
    }
    if let Some(effort) = request.effort.word() {
        body["reasoning"] = json!({ "effort": effort });
    }
    HttpRequest {
        body: Some(body.to_string().into_bytes()),
        url: format!("{}/responses", base.trim_end_matches('/')),
        headers: headers(key),
        timeout,
    }
}

fn failure(response: &HttpResponse) -> ModelError {
    let message = json(&response.body).ok().and_then(|v| text_at(&v, &["error", "message"]).map(String::from));
    let mut error = ModelError::of_status(response, message);
    // No credit left is told with the status of too many requests: asking again does not help.
    if error.kind == ErrorKind::Limit && error.message.to_lowercase().contains("quota") {
        error.kind = ErrorKind::Request;
    }
    error
}

/// The model's turn in an answer.
pub fn reply(response: &HttpResponse) -> Result<Reply, ModelError> {
    if !(200..300).contains(&response.status) {
        return Err(failure(response));
    }
    let value = json(&response.body)?;
    // A response that failed comes with a status of success and no output: a failure, not an empty answer.
    if text_at(&value, &["status"]) == Some("failed") {
        return Err(ModelError::new(ErrorKind::Provider, text_at(&value, &["error", "message"]).unwrap_or("the response failed")));
    }
    let output = value.get("output").and_then(Value::as_array).ok_or_else(|| ModelError::new(ErrorKind::Answer, "the answer has no output"))?;
    let (mut text, mut calls, mut refusal) = (String::new(), Vec::new(), None);
    for item in output {
        match item.get("type").and_then(Value::as_str) {
            Some("message") => {
                for piece in item.get("content").and_then(Value::as_array).into_iter().flatten() {
                    match piece.get("type").and_then(Value::as_str) {
                        Some("output_text") => {
                            if let Some(words) = piece.get("text").and_then(Value::as_str) {
                                if !text.is_empty() && !words.is_empty() {
                                    text.push('\n');
                                }
                                text.push_str(words);
                            }
                        }
                        Some("refusal") => refusal = Some(piece.get("refusal").and_then(Value::as_str).unwrap_or_default().to_string()),
                        _ => {}
                    }
                }
            }
            Some("function_call") => calls.push(Call {
                id: item.get("call_id").and_then(Value::as_str).unwrap_or_default().to_string(),
                name: item.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
                // The input comes as JSON in a text; what is none is told to the model as missing input.
                input: item.get("arguments").and_then(Value::as_str).and_then(|a| serde_json::from_str(a).ok()).unwrap_or(Value::Null),
            }),
            // What the model reasoned, and whatever else: kept in the turn as it came.
            _ => {}
        }
    }
    let stop = match (refusal, text_at(&value, &["incomplete_details", "reason"])) {
        (Some(why), _) => Stop::Refused(why),
        (None, Some("content_filter")) => Stop::Refused("content_filter".into()),
        (None, Some(_)) => Stop::Length,
        (None, None) => Stop::End,
    };
    let count = |path: &[&str]| path.iter().try_fold(&value, |v, key| v.get(key)).and_then(Value::as_u64).unwrap_or(0);
    let usage = Usage {
        input: count(&["usage", "input_tokens"]),
        cached: count(&["usage", "input_tokens_details", "cached_tokens"]),
        output: count(&["usage", "output_tokens"]),
    };
    // A turn that holds neither words nor calls (what was thought, alone) is not kept as it came: sent back, it has nothing after it.
    let native = (!text.is_empty() || !calls.is_empty()).then(|| Value::Array(output.clone()));
    Ok(Reply { text, calls, native, stop, usage })
}

/// The request for the models the key may use.
pub fn models(base: &str, key: &str, timeout: Duration) -> HttpRequest {
    HttpRequest { body: None, url: format!("{}/models", base.trim_end_matches('/')), headers: headers(key), timeout }
}

/// What in a model's name says that it does not hold conversations.
const NOT_FOR_CHAT: [&str; 10] = ["embedding", "tts", "audio", "transcribe", "realtime", "image", "whisper", "dall-e", "moderation", "sora"];

/// The models in an answer to [`models`] that hold conversations.
pub fn model_names(response: &HttpResponse) -> Result<Vec<String>, ModelError> {
    if !(200..300).contains(&response.status) {
        return Err(failure(response));
    }
    let value = json(&response.body)?;
    let listed = value.get("data").and_then(Value::as_array).ok_or_else(|| ModelError::new(ErrorKind::Answer, "the answer lists no models"))?;
    Ok(listed
        .iter()
        .filter_map(|m| m.get("id").and_then(Value::as_str))
        .filter(|id| !NOT_FOR_CHAT.iter().any(|not| id.contains(not)))
        .map(String::from)
        .collect())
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

    #[test]
    fn a_request_is_written_as_the_responses_api_reads_it() {
        let came = json!([{ "type": "reasoning", "id": "rs_1", "encrypted_content": "abc" }, { "type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "activate", "arguments": "{\"object\":3}" }]);
        let messages = vec![
            Message::User(vec![Part::text("press OK"), Part::Image(Image { data: "QUJD".into() })]),
            Message::Assistant { text: String::new(), calls: Vec::new(), native: Some(Native { provider: Provider::OpenAi, value: came.clone() }) },
            Message::Results(vec![
                ToolOutput {
                    id: "call_1".into(),
                    name: "activate".into(),
                    parts: vec![Part::text("Activated."), Part::text("<screen>…")],
                    error: false,
                },
                ToolOutput {
                    id: "call_2".into(),
                    name: "take_screenshot".into(),
                    parts: vec![Part::text("A picture."), Part::Image(Image { data: "QUJD".into() })],
                    error: false,
                },
            ]),
        ];
        let tools = vec![ToolSpec {
            name: "activate",
            description: "Press it.".into(),
            parameters: json!({ "type": "object", "properties": {}, "required": [] }),
        }];
        let request = Request {
            model: "gpt-6.1-terra",
            system: "Be brief.",
            tools: &tools,
            messages: &messages,
            effort: Effort::Low,
            max_tokens: 8000,
            context: 0,
        };
        let sent = chat("https://api.openai.com/v1", "sk-test", &request, Duration::from_secs(30));
        assert_eq!(sent.url, "https://api.openai.com/v1/responses");
        assert!(sent.headers.contains(&("authorization", "Bearer sk-test".into())));
        let body = body(&sent);
        assert_eq!(
            (body["model"].as_str(), body["store"].as_bool(), body["max_output_tokens"].as_u64()),
            (Some("gpt-6.1-terra"), Some(false), Some(8000))
        );
        assert_eq!(body["reasoning"], json!({ "effort": "low" }));
        assert_eq!(
            body["tools"][0],
            json!({ "type": "function", "name": "activate", "description": "Press it.", "parameters": tools[0].parameters, "strict": false })
        );
        let input = body["input"].as_array().unwrap();
        assert_eq!(input[0], json!({ "role": "developer", "content": [{ "type": "input_text", "text": "Be brief." }] }));
        assert_eq!(
            input[1],
            json!({ "role": "user", "content": [{ "type": "input_text", "text": "press OK" }, { "type": "input_image", "image_url": "data:image/png;base64,QUJD", "detail": "auto" }] })
        );
        // The items of the model's turn go back as they came, in their order.
        assert_eq!(input[2..4], came.as_array().unwrap()[..]);
        assert_eq!(input[4], json!({ "type": "function_call_output", "call_id": "call_1", "output": "Activated.\n<screen>…" }));
        assert_eq!(input[5]["output"][1]["type"], "input_image");
        assert!(body.get("instructions").is_none() && body.get("temperature").is_none());
    }

    #[test]
    fn a_turn_of_another_provider_is_written_from_what_it_said_and_asked() {
        let messages = vec![Message::Assistant {
            text: "Looking.".into(),
            calls: vec![Call { id: "toolu_1".into(), name: "read_screen".into(), input: json!({ "page": 2 }) }],
            native: Some(Native { provider: Provider::Anthropic, value: json!([]) }),
        }];
        let request = Request { model: "m", system: "", tools: &[], messages: &messages, effort: Effort::Default, max_tokens: 10, context: 0 };
        let body = body(&chat("https://api.openai.com/v1/", "k", &request, Duration::from_secs(1)));
        assert_eq!(body["input"][1], json!({ "role": "assistant", "content": [{ "type": "output_text", "text": "Looking." }] }));
        assert_eq!(body["input"][2], json!({ "type": "function_call", "call_id": "toolu_1", "name": "read_screen", "arguments": "{\"page\":2}" }));
        assert!(body.get("reasoning").is_none() && body.get("tools").is_none());
    }

    #[test]
    fn an_answer_is_read_with_its_calls_and_kept_as_it_came() {
        let output = json!([
            { "type": "reasoning", "id": "rs_1", "encrypted_content": "abc" },
            { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Pressing it." }] },
            { "type": "function_call", "id": "fc_1", "call_id": "call_9", "name": "activate", "arguments": "{\"object\":4}" },
            { "type": "function_call", "id": "fc_2", "call_id": "call_10", "name": "focus", "arguments": "{not json" },
        ]);
        let got = reply(&answer(200, json!({ "status": "completed", "output": output, "usage": { "input_tokens": 900, "input_tokens_details": { "cached_tokens": 700 }, "output_tokens": 30 } }))).unwrap();
        assert_eq!(got.text, "Pressing it.");
        assert_eq!(got.calls[0], Call { id: "call_9".into(), name: "activate".into(), input: json!({ "object": 4 }) });
        assert_eq!(got.calls[1].input, Value::Null);
        assert_eq!((got.native, got.stop, got.usage), (Some(output), Stop::End, Usage { input: 900, cached: 700, output: 30 }));
    }

    #[test]
    fn a_cut_answer_a_refusal_and_a_failure_are_told_apart() {
        let cut =
            reply(&answer(200, json!({ "status": "incomplete", "incomplete_details": { "reason": "max_output_tokens" }, "output": [] }))).unwrap();
        assert_eq!(cut.stop, Stop::Length);
        let refused = reply(&answer(
            200,
            json!({ "output": [{ "type": "message", "content": [{ "type": "refusal", "refusal": "I can't help with that." }] }] }),
        ))
        .unwrap();
        assert_eq!(refused.stop, Stop::Refused("I can't help with that.".into()));
        let wrong =
            reply(&answer(401, json!({ "error": { "message": "Incorrect API key provided.", "type": "invalid_request_error" } }))).unwrap_err();
        assert_eq!((wrong.kind, wrong.message.as_str()), (ErrorKind::Key, "Incorrect API key provided."));
        let broke = reply(&answer(429, json!({ "error": { "message": "You exceeded your current quota." } }))).unwrap_err();
        assert!(broke.kind == ErrorKind::Request && !broke.passing(), "no credit is not a wait");
        assert!(reply(&answer(429, json!({ "error": { "message": "Rate limit reached." } }))).unwrap_err().passing());
    }

    #[test]
    fn the_models_that_hold_conversations_are_listed() {
        let names = model_names(&answer(
            200,
            json!({ "data": [{ "id": "gpt-6.1-terra" }, { "id": "text-embedding-3-small" }, { "id": "gpt-6-luna" }, { "id": "gpt-realtime" }] }),
        ))
        .unwrap();
        assert_eq!(names, ["gpt-6.1-terra", "gpt-6-luna"]);
        assert_eq!(models("https://api.openai.com/v1", "k", Duration::from_secs(1)).url, "https://api.openai.com/v1/models");
    }
}
