//! Google's Gemini models, through `generateContent`.
//!
//! The parts of the model's turn go back as they came: each call carries
//! a signature of what the model thought, valid only in the part it came in.
//! Written from Google's documentation; not run against Google here.

use crate::error::{json, text_at, ErrorKind, ModelError};
use crate::http::{HttpRequest, HttpResponse};
use crate::message::{fresh_id, Call, Message, Part, Reply, Request, Stop, Usage};
use crate::provider::Provider;
use serde_json::{json, Value};
use std::time::Duration;

/// What Google documents to stand for the signature of a call that the model did not write in this form.
const NO_SIGNATURE: &str = "skip_thought_signature_validator";

fn headers(key: &str) -> Vec<(&'static str, String)> {
    vec![("content-type", "application/json".into()), ("x-goog-api-key", key.into())]
}

fn part(part: &Part) -> Value {
    match part {
        Part::Text(text) => json!({ "text": text }),
        Part::Image(image) => json!({ "inlineData": { "mimeType": "image/png", "data": image.data } }),
    }
}

fn content(message: &Message) -> Value {
    match message {
        Message::User(parts) => json!({ "role": "user", "parts": parts.iter().map(part).collect::<Vec<_>>() }),
        Message::Assistant { text, calls, native } => {
            let parts = match native {
                Some(native) if native.provider == Provider::Gemini => native.value.clone(),
                _ => {
                    let mut parts = Vec::new();
                    if !text.trim().is_empty() {
                        parts.push(json!({ "text": text }));
                    }
                    for (at, call) in calls.iter().enumerate() {
                        let mut asked = json!({ "functionCall": { "id": call.id, "name": call.name, "args": call.input } });
                        // Of calls made together, the first carries the signature.
                        if at == 0 {
                            asked["thoughtSignature"] = NO_SIGNATURE.into();
                        }
                        parts.push(asked);
                    }
                    if parts.is_empty() {
                        parts.push(json!({ "text": "(nothing)" }));
                    }
                    Value::Array(parts)
                }
            };
            json!({ "role": "model", "parts": parts })
        }
        Message::Results(outputs) => {
            let answers: Vec<Value> = outputs
                .iter()
                .map(|o| {
                    let text: Vec<&str> = o.parts.iter().filter_map(|p| if let Part::Text(t) = p { Some(t.as_str()) } else { None }).collect();
                    let mut answer = json!({ "id": o.id, "name": o.name, "response": { if o.error { "error" } else { "result" }: text.join("\n") } });
                    // A picture stands inside the answer it belongs to.
                    let pictures: Vec<Value> = o.parts.iter().filter(|p| matches!(p, Part::Image(_))).map(part).collect();
                    if !pictures.is_empty() {
                        answer["parts"] = Value::Array(pictures);
                    }
                    json!({ "functionResponse": answer })
                })
                .collect();
            json!({ "role": "user", "parts": answers })
        }
    }
}

/// The request for the model's next turn.
pub fn chat(base: &str, key: &str, request: &Request<'_>, timeout: Duration) -> HttpRequest {
    let mut generation = json!({ "maxOutputTokens": request.max_tokens });
    if let Some(effort) = request.effort.word() {
        generation["thinkingConfig"] = json!({ "thinkingLevel": effort });
    }
    let mut body = json!({
        "systemInstruction": { "parts": [{ "text": request.system }] },
        "contents": request.messages.iter().map(content).collect::<Vec<_>>(),
        "generationConfig": generation,
    });
    if !request.tools.is_empty() {
        // A tool that takes nothing is declared without parameters: an object without properties is refused.
        let takes_nothing = |t: &crate::message::ToolSpec| t.parameters.get("properties").and_then(Value::as_object).is_none_or(|p| p.is_empty());
        let declared: Vec<Value> = request
            .tools
            .iter()
            .map(|t| match takes_nothing(t) {
                true => json!({ "name": t.name, "description": t.description }),
                false => json!({ "name": t.name, "description": t.description, "parameters": t.parameters }),
            })
            .collect();
        body["tools"] = json!([{ "functionDeclarations": declared }]);
        body["toolConfig"] = json!({ "functionCallingConfig": { "mode": "AUTO" } });
    }
    let model = request.model.trim_start_matches("models/");
    HttpRequest {
        body: Some(body.to_string().into_bytes()),
        url: format!("{}/models/{model}:generateContent", base.trim_end_matches('/')),
        headers: headers(key),
        timeout,
    }
}

fn failure(response: &HttpResponse) -> ModelError {
    let value = json(&response.body).ok();
    let message = value.as_ref().and_then(|v| text_at(v, &["error", "message"]).map(String::from));
    let mut error = ModelError::of_status(response, message);
    // Google answers a wrong key with the status of a wrong request.
    let status = value.as_ref().and_then(|v| text_at(v, &["error", "status"])).unwrap_or_default();
    if error.kind == ErrorKind::Request && (error.message.contains("API key") || status == "UNAUTHENTICATED") {
        error.kind = ErrorKind::Key;
    }
    error
}

/// The model's turn in an answer.
pub fn reply(response: &HttpResponse) -> Result<Reply, ModelError> {
    if !(200..300).contains(&response.status) {
        return Err(failure(response));
    }
    let value = json(&response.body)?;
    let count = |name: &str| value.get("usageMetadata").and_then(|u| u.get(name)).and_then(Value::as_u64).unwrap_or(0);
    let usage = Usage {
        input: count("promptTokenCount"),
        cached: count("cachedContentTokenCount"),
        output: count("candidatesTokenCount") + count("thoughtsTokenCount"),
    };
    let Some(candidate) = value.get("candidates").and_then(|c| c.get(0)) else {
        // No answer at all: the request itself was declined.
        return match text_at(&value, &["promptFeedback", "blockReason"]) {
            Some(why) => Ok(Reply { text: String::new(), calls: Vec::new(), native: None, stop: Stop::Refused(why.to_string()), usage }),
            None => Err(ModelError::new(ErrorKind::Answer, "the answer has no candidates")),
        };
    };
    let parts = candidate.get("content").and_then(|c| c.get("parts")).and_then(Value::as_array).cloned().unwrap_or_default();
    let (mut text, mut calls) = (String::new(), Vec::new());
    for part in &parts {
        if let Some(asked) = part.get("functionCall") {
            calls.push(Call {
                id: asked.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()).map_or_else(fresh_id, String::from),
                name: asked.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
                input: asked.get("args").cloned().unwrap_or(Value::Null),
            });
        } else if let Some(words) = part.get("text").and_then(Value::as_str) {
            // What the model thought is not what it says.
            if part.get("thought").and_then(Value::as_bool) != Some(true) {
                text.push_str(words);
            }
        }
    }
    let stop = match candidate.get("finishReason").and_then(Value::as_str) {
        Some("MAX_TOKENS") => Stop::Length,
        Some(why @ ("SAFETY" | "RECITATION" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" | "IMAGE_SAFETY")) => Stop::Refused(why.to_string()),
        Some(why @ ("MALFORMED_FUNCTION_CALL" | "UNEXPECTED_TOOL_CALL")) => {
            return Err(ModelError::new(ErrorKind::Answer, format!("the model wrote a call that cannot be read ({why})")))
        }
        _ => Stop::End,
    };
    // The ids made here for calls that came without one are not part of what goes back.
    Ok(Reply { text, calls, native: (!parts.is_empty()).then_some(Value::Array(parts)), stop, usage })
}

/// The request for the models the key may use.
pub fn models(base: &str, key: &str, timeout: Duration) -> HttpRequest {
    HttpRequest { body: None, url: format!("{}/models?pageSize=1000", base.trim_end_matches('/')), headers: headers(key), timeout }
}

/// The models in an answer to [`models`] that hold conversations.
pub fn model_names(response: &HttpResponse) -> Result<Vec<String>, ModelError> {
    if !(200..300).contains(&response.status) {
        return Err(failure(response));
    }
    let value = json(&response.body)?;
    let listed = value.get("models").and_then(Value::as_array).ok_or_else(|| ModelError::new(ErrorKind::Answer, "the answer lists no models"))?;
    let converses = |m: &&Value| {
        m.get("supportedGenerationMethods").and_then(Value::as_array).is_none_or(|methods| methods.iter().any(|x| x == "generateContent"))
    };
    Ok(listed
        .iter()
        .filter(converses)
        .filter_map(|m| m.get("name").and_then(Value::as_str))
        .map(|name| name.trim_start_matches("models/").to_string())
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
    fn a_request_is_written_as_generate_content_reads_it() {
        let came = json!([{ "functionCall": { "id": "f1", "name": "activate", "args": { "object": 3 } }, "thoughtSignature": "sig" }]);
        let messages = vec![
            Message::User(vec![Part::text("press OK"), Part::Image(Image { data: "QUJD".into() })]),
            Message::Assistant { text: String::new(), calls: Vec::new(), native: Some(Native { provider: Provider::Gemini, value: came.clone() }) },
            Message::Results(vec![
                ToolOutput { id: "f1".into(), name: "activate".into(), parts: vec![Part::text("Activated.")], error: false },
                ToolOutput {
                    id: "f2".into(),
                    name: "take_screenshot".into(),
                    parts: vec![Part::text("A picture."), Part::Image(Image { data: "QUJD".into() })],
                    error: true,
                },
            ]),
        ];
        let tools = vec![
            ToolSpec {
                name: "activate",
                description: "Press it.".into(),
                parameters: json!({ "type": "object", "properties": { "object": { "type": "integer" } }, "required": ["object"] }),
            },
            ToolSpec { name: "recognize_text", description: "Read it.".into(), parameters: json!({ "type": "object", "properties": {}, "required": [] }) },
        ];
        let request = Request {
            model: "gemini-4-hydrogen",
            system: "Be brief.",
            tools: &tools,
            messages: &messages,
            effort: Effort::Low,
            max_tokens: 8000,
            context: 0,
        };
        let sent = chat("https://generativelanguage.googleapis.com/v1beta/", "key-1", &request, Duration::from_secs(30));
        assert_eq!(sent.url, "https://generativelanguage.googleapis.com/v1beta/models/gemini-4-hydrogen:generateContent");
        assert!(sent.headers.contains(&("x-goog-api-key", "key-1".into())), "the key goes in a header, never in the address");
        let body = body(&sent);
        assert_eq!(body["systemInstruction"], json!({ "parts": [{ "text": "Be brief." }] }));
        assert_eq!(body["generationConfig"], json!({ "maxOutputTokens": 8000, "thinkingConfig": { "thinkingLevel": "low" } }));
        assert_eq!(
            body["tools"],
            json!([{ "functionDeclarations": [
                { "name": "activate", "description": "Press it.", "parameters": tools[0].parameters },
                // A tool that takes nothing: no parameters at all.
                { "name": "recognize_text", "description": "Read it." },
            ] }])
        );
        assert_eq!(
            body["contents"][0],
            json!({ "role": "user", "parts": [{ "text": "press OK" }, { "inlineData": { "mimeType": "image/png", "data": "QUJD" } }] })
        );
        // The model's parts go back as they came, each signature where it was.
        assert_eq!(body["contents"][1], json!({ "role": "model", "parts": came }));
        assert_eq!(
            body["contents"][2]["parts"][0],
            json!({ "functionResponse": { "id": "f1", "name": "activate", "response": { "result": "Activated." } } })
        );
        assert_eq!(
            body["contents"][2]["parts"][1],
            json!({ "functionResponse": { "id": "f2", "name": "take_screenshot", "response": { "error": "A picture." }, "parts": [{ "inlineData": { "mimeType": "image/png", "data": "QUJD" } }] } })
        );
    }

    #[test]
    fn a_turn_of_another_provider_is_written_with_the_signature_google_documents_for_it() {
        let messages = vec![Message::Assistant {
            text: "Looking.".into(),
            calls: vec![
                Call { id: "a".into(), name: "read_screen".into(), input: json!({}) },
                Call { id: "b".into(), name: "focus".into(), input: json!({ "object": 1 }) },
            ],
            native: None,
        }];
        let request = Request {
            model: "models/gemini-4-neon",
            system: "",
            tools: &[],
            messages: &messages,
            effort: Effort::Default,
            max_tokens: 10,
            context: 0,
        };
        let sent = chat("https://generativelanguage.googleapis.com/v1beta", "k", &request, Duration::from_secs(1));
        assert!(sent.url.ends_with("/v1beta/models/gemini-4-neon:generateContent"));
        let body = body(&sent);
        let parts = body["contents"][0]["parts"].as_array().unwrap();
        assert_eq!(parts[0], json!({ "text": "Looking." }));
        assert_eq!(parts[1], json!({ "functionCall": { "id": "a", "name": "read_screen", "args": {} }, "thoughtSignature": NO_SIGNATURE }));
        assert_eq!(parts[2], json!({ "functionCall": { "id": "b", "name": "focus", "args": { "object": 1 } } }));
        assert_eq!(body["generationConfig"], json!({ "maxOutputTokens": 10 }));
        assert!(body.get("tools").is_none());
    }

    #[test]
    fn an_answer_is_read_with_its_calls_and_kept_as_it_came() {
        let parts = json!([
            { "text": "thinking about it", "thought": true },
            { "text": "Pressing it." },
            { "functionCall": { "id": "f9", "name": "activate", "args": { "object": 4 } }, "thoughtSignature": "sig" },
            { "functionCall": { "name": "focus", "args": { "object": 1 } } },
        ]);
        let got = reply(&answer(
            200,
            json!({ "candidates": [{ "content": { "role": "model", "parts": parts }, "finishReason": "STOP" }],
                    "usageMetadata": { "promptTokenCount": 800, "cachedContentTokenCount": 500, "candidatesTokenCount": 20, "thoughtsTokenCount": 60 } }),
        ))
        .unwrap();
        assert_eq!(got.text, "Pressing it.");
        assert_eq!(got.calls[0], Call { id: "f9".into(), name: "activate".into(), input: json!({ "object": 4 }) });
        assert!(got.calls[1].id.starts_with("call-"), "a call without an id is given one");
        assert_eq!((got.native, got.stop, got.usage), (Some(parts), Stop::End, Usage { input: 800, cached: 500, output: 80 }));
    }

    #[test]
    fn a_cut_answer_a_refusal_and_a_failure_are_told_apart() {
        let cut =
            reply(&answer(200, json!({ "candidates": [{ "content": { "parts": [{ "text": "and" }] }, "finishReason": "MAX_TOKENS" }] }))).unwrap();
        assert_eq!(cut.stop, Stop::Length);
        let unsafe_ = reply(&answer(200, json!({ "candidates": [{ "finishReason": "SAFETY" }] }))).unwrap();
        assert_eq!((unsafe_.stop, unsafe_.native), (Stop::Refused("SAFETY".into()), None));
        let blocked = reply(&answer(200, json!({ "promptFeedback": { "blockReason": "PROHIBITED_CONTENT" } }))).unwrap();
        assert_eq!(blocked.stop, Stop::Refused("PROHIBITED_CONTENT".into()));
        assert_eq!(
            reply(&answer(200, json!({ "candidates": [{ "finishReason": "MALFORMED_FUNCTION_CALL" }] }))).unwrap_err().kind,
            ErrorKind::Answer
        );
        let wrong = reply(&answer(
            400,
            json!({ "error": { "code": 400, "message": "API key not valid. Please pass a valid API key.", "status": "INVALID_ARGUMENT" } }),
        ))
        .unwrap_err();
        assert_eq!(wrong.kind, ErrorKind::Key);
        assert_eq!(
            reply(&answer(403, json!({ "error": { "message": "Permission denied on the service.", "status": "PERMISSION_DENIED" } })))
                .unwrap_err()
                .kind,
            ErrorKind::Key
        );
        assert!(reply(&answer(503, json!({ "error": { "message": "The model is overloaded." } }))).unwrap_err().passing());
    }

    #[test]
    fn the_models_that_hold_conversations_are_listed() {
        let names = model_names(&answer(
            200,
            json!({ "models": [
                { "name": "models/gemini-4-hydrogen", "supportedGenerationMethods": ["generateContent", "countTokens"] },
                { "name": "models/gemini-embedding-2", "supportedGenerationMethods": ["embedContent"] },
            ] }),
        ))
        .unwrap();
        assert_eq!(names, ["gemini-4-hydrogen"]);
        assert_eq!(
            models("https://generativelanguage.googleapis.com/v1beta", "k", Duration::from_secs(1)).url,
            "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000"
        );
    }
}
