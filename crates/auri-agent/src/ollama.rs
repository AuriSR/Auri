//! A model on this computer, run by Ollama, through its own chat API.
//!
//! Nothing leaves the computer. A local model keeps far less in mind than
//! a provider's: every request says how much (`num_ctx`), since what Ollama
//! takes by itself on a small graphics card is too little for a window.

use crate::error::{json, ErrorKind, ModelError};
use crate::http::{HttpRequest, HttpResponse};
use crate::message::{fresh_id, Call, Effort, Message, Part, Reply, Request, Stop, Usage};
use crate::provider::Provider;
use serde_json::{json, Value};
use std::time::Duration;

fn headers(key: &str) -> Vec<(&'static str, String)> {
    let mut headers = vec![("content-type", "application/json".to_string())];
    // An Ollama behind a key (its cloud, a proxy) takes it so.
    if !key.is_empty() {
        headers.push(("authorization", format!("Bearer {key}")));
    }
    headers
}

fn words(parts: &[Part]) -> String {
    let text: Vec<&str> = parts.iter().filter_map(|p| if let Part::Text(t) = p { Some(t.as_str()) } else { None }).collect();
    text.join("\n")
}

fn pictures(parts: &[Part]) -> Vec<&str> {
    parts.iter().filter_map(|p| if let Part::Image(i) = p { Some(i.data.as_str()) } else { None }).collect()
}

fn messages(message: &Message, out: &mut Vec<Value>) {
    match message {
        Message::User(parts) => {
            let mut said = json!({ "role": "user", "content": words(parts) });
            let pictures = pictures(parts);
            if !pictures.is_empty() {
                said["images"] = json!(pictures);
            }
            out.push(said);
        }
        Message::Assistant { text, calls, native } => match native {
            Some(native) if native.provider == Provider::Ollama => out.push(native.value.clone()),
            _ => {
                let mut turn = json!({ "role": "assistant", "content": text });
                if !calls.is_empty() {
                    turn["tool_calls"] =
                        calls.iter().map(|c| json!({ "type": "function", "function": { "name": c.name, "arguments": c.input } })).collect();
                }
                out.push(turn);
            }
        },
        Message::Results(outputs) => {
            // Answers are matched to their calls by name and order.
            out.extend(outputs.iter().map(|o| json!({ "role": "tool", "tool_name": o.name, "content": words(&o.parts) })));
            // A picture is shown by the user's side: a tool's answer holds text only.
            let shown: Vec<&str> = outputs.iter().flat_map(|o| pictures(&o.parts)).collect();
            if !shown.is_empty() {
                out.push(json!({ "role": "user", "content": "The picture the tool returned.", "images": shown }));
            }
        }
    }
}

/// The request for the model's next turn. `think`: say whether the model
/// is to think first, as the effort asks; a model that cannot be told is
/// asked without.
pub fn chat(base: &str, key: &str, request: &Request<'_>, timeout: Duration, think: bool) -> HttpRequest {
    let mut said = vec![json!({ "role": "system", "content": request.system })];
    for message in request.messages {
        messages(message, &mut said);
    }
    let mut options = json!({ "num_predict": request.max_tokens });
    if request.context > 0 {
        options["num_ctx"] = request.context.into();
    }
    let mut body = json!({ "model": request.model, "stream": false, "options": options, "messages": said });
    if !request.tools.is_empty() {
        body["tools"] = request
            .tools
            .iter()
            .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.parameters } }))
            .collect();
    }
    if think {
        match request.effort {
            Effort::Default => {}
            Effort::Low => body["think"] = false.into(),
            Effort::Medium | Effort::High => body["think"] = true.into(),
        }
    }
    HttpRequest { body: Some(body.to_string().into_bytes()), url: format!("{}/api/chat", base.trim_end_matches('/')), headers: headers(key), timeout }
}

/// Whether a request was refused for saying whether to think: asked once more without.
pub fn refused_think(error: &ModelError) -> bool {
    error.kind == ErrorKind::Request && error.message.to_lowercase().contains("think")
}

fn failure(response: &HttpResponse) -> ModelError {
    let message = json(&response.body).ok().and_then(|v| v.get("error").and_then(Value::as_str).map(String::from));
    ModelError::of_status(response, message)
}

/// The model's turn in an answer.
pub fn reply(response: &HttpResponse) -> Result<Reply, ModelError> {
    if !(200..300).contains(&response.status) {
        return Err(failure(response));
    }
    let value = json(&response.body)?;
    let turn = value.get("message").filter(|m| m.is_object()).ok_or_else(|| ModelError::new(ErrorKind::Answer, "the answer has no message"))?;
    let text = turn.get("content").and_then(Value::as_str).unwrap_or_default().to_string();
    let calls = turn
        .get("tool_calls")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| c.get("function"))
        .map(|f| Call {
            id: fresh_id(),
            name: f.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
            // Some models write the input as JSON in a text.
            input: match f.get("arguments") {
                Some(Value::String(written)) => serde_json::from_str(written).unwrap_or(Value::Null),
                Some(other) => other.clone(),
                None => Value::Null,
            },
        })
        .collect();
    let stop = if value.get("done_reason").and_then(Value::as_str) == Some("length") { Stop::Length } else { Stop::End };
    let count = |name: &str| value.get(name).and_then(Value::as_u64).unwrap_or(0);
    let usage = Usage { input: count("prompt_eval_count"), cached: 0, output: count("eval_count") };
    Ok(Reply { text, calls, native: Some(turn.clone()), stop, usage })
}

/// The request for the models Ollama has.
pub fn models(base: &str, key: &str, timeout: Duration) -> HttpRequest {
    HttpRequest { body: None, url: format!("{}/api/tags", base.trim_end_matches('/')), headers: headers(key), timeout }
}

/// The models in an answer to [`models`].
pub fn model_names(response: &HttpResponse) -> Result<Vec<String>, ModelError> {
    if !(200..300).contains(&response.status) {
        return Err(failure(response));
    }
    let value = json(&response.body)?;
    let listed = value.get("models").and_then(Value::as_array).ok_or_else(|| ModelError::new(ErrorKind::Answer, "the answer lists no models"))?;
    Ok(listed.iter().filter_map(|m| m.get("name").and_then(Value::as_str)).map(String::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::{Image, Native, ToolOutput, ToolSpec};

    fn body(request: &HttpRequest) -> Value {
        serde_json::from_slice(request.body.as_deref().unwrap()).unwrap()
    }

    fn answer(status: u16, body: Value) -> HttpResponse {
        HttpResponse { status, body: body.to_string().into_bytes(), retry_after: None }
    }

    #[test]
    fn a_request_is_written_as_ollama_reads_it() {
        let came = json!({ "role": "assistant", "content": "", "thinking": "hm", "tool_calls": [{ "function": { "name": "activate", "arguments": { "object": 3 } } }] });
        let messages = vec![
            Message::User(vec![Part::text("press OK"), Part::text("<screen>…"), Part::Image(Image { data: "QUJD".into() })]),
            Message::Assistant { text: String::new(), calls: Vec::new(), native: Some(Native { provider: Provider::Ollama, value: came.clone() }) },
            Message::Results(vec![ToolOutput {
                id: "call-1".into(),
                name: "activate".into(),
                parts: vec![Part::text("Activated."), Part::Image(Image { data: "QUJD".into() })],
                error: false,
            }]),
        ];
        let tools = vec![ToolSpec {
            name: "activate",
            description: "Press it.".into(),
            parameters: json!({ "type": "object", "properties": {}, "required": [] }),
        }];
        let request = Request {
            model: "qwen3:8b",
            system: "Be brief.",
            tools: &tools,
            messages: &messages,
            effort: Effort::Low,
            max_tokens: 4000,
            context: 16384,
        };
        let sent = chat("http://localhost:11434/", "", &request, Duration::from_secs(30), true);
        assert_eq!(sent.url, "http://localhost:11434/api/chat");
        assert!(!sent.headers.iter().any(|(name, _)| *name == "authorization"), "no key, no header for one");
        let body = body(&sent);
        assert_eq!((body["model"].as_str(), body["stream"].as_bool(), body["think"].as_bool()), (Some("qwen3:8b"), Some(false), Some(false)));
        assert_eq!(body["options"], json!({ "num_predict": 4000, "num_ctx": 16384 }));
        assert_eq!(
            body["tools"][0],
            json!({ "type": "function", "function": { "name": "activate", "description": "Press it.", "parameters": tools[0].parameters } })
        );
        let said = body["messages"].as_array().unwrap();
        assert_eq!(said[0], json!({ "role": "system", "content": "Be brief." }));
        assert_eq!(said[1], json!({ "role": "user", "content": "press OK\n<screen>…", "images": ["QUJD"] }));
        assert_eq!(said[2], came);
        assert_eq!(said[3], json!({ "role": "tool", "tool_name": "activate", "content": "Activated." }));
        assert_eq!(said[4], json!({ "role": "user", "content": "The picture the tool returned.", "images": ["QUJD"] }));
    }

    #[test]
    fn thinking_is_said_only_where_the_effort_and_the_model_have_it() {
        let ask = |effort: Effort, think: bool| {
            let request = Request { model: "m", system: "", tools: &[], messages: &[], effort, max_tokens: 10, context: 0 };
            body(&chat("http://localhost:11434", "k", &request, Duration::from_secs(1), think))
        };
        assert!(ask(Effort::Default, true).get("think").is_none());
        assert_eq!(ask(Effort::High, true)["think"], true);
        assert!(ask(Effort::High, false).get("think").is_none());
        assert_eq!(ask(Effort::Default, true)["options"], json!({ "num_predict": 10 }), "no context length said: Ollama's own");
        let refused = reply(&answer(400, json!({ "error": "\"gemma3\" does not support thinking" }))).unwrap_err();
        assert!(refused_think(&refused));
        assert!(!refused_think(&reply(&answer(404, json!({ "error": "model 'x' not found" }))).unwrap_err()));
    }

    #[test]
    fn a_turn_of_another_provider_is_written_from_what_it_said_and_asked() {
        let messages = vec![Message::Assistant {
            text: "Looking.".into(),
            calls: vec![Call { id: "toolu_1".into(), name: "read_screen".into(), input: json!({}) }],
            native: None,
        }];
        let request = Request { model: "m", system: "", tools: &[], messages: &messages, effort: Effort::Default, max_tokens: 10, context: 0 };
        let sent = chat("http://localhost:11434", "secret", &request, Duration::from_secs(1), true);
        assert!(sent.headers.contains(&("authorization", "Bearer secret".into())));
        assert_eq!(
            body(&sent)["messages"][1],
            json!({ "role": "assistant", "content": "Looking.", "tool_calls": [{ "type": "function", "function": { "name": "read_screen", "arguments": {} } }] })
        );
    }

    #[test]
    fn an_answer_is_read_with_its_calls() {
        let turn = json!({ "role": "assistant", "content": "Pressing it.", "thinking": "…", "tool_calls": [
            { "type": "function", "function": { "index": 0, "name": "activate", "arguments": { "object": 4 } } },
            { "type": "function", "function": { "name": "focus", "arguments": "{\"object\": 2}" } },
        ] });
        let got = reply(&answer(
            200,
            json!({ "model": "qwen3:8b", "message": turn, "done": true, "done_reason": "stop", "prompt_eval_count": 1200, "eval_count": 50 }),
        ))
        .unwrap();
        assert_eq!(got.text, "Pressing it.");
        assert_eq!((got.calls[0].name.as_str(), &got.calls[0].input), ("activate", &json!({ "object": 4 })));
        assert_eq!(got.calls[1].input, json!({ "object": 2 }));
        assert_ne!(got.calls[0].id, got.calls[1].id);
        assert_eq!((got.native, got.stop, got.usage), (Some(turn), Stop::End, Usage { input: 1200, cached: 0, output: 50 }));
        let cut = reply(&answer(200, json!({ "message": { "role": "assistant", "content": "and" }, "done_reason": "length" }))).unwrap();
        assert_eq!(cut.stop, Stop::Length);
    }

    #[test]
    fn a_failure_and_the_models_are_read() {
        let missing = reply(&answer(404, json!({ "error": "model 'nope' not found" }))).unwrap_err();
        assert_eq!((missing.kind, missing.message.as_str()), (ErrorKind::NotFound, "model 'nope' not found"));
        assert_eq!(reply(&answer(200, json!({ "done": true }))).unwrap_err().kind, ErrorKind::Answer);
        let names = model_names(&answer(200, json!({ "models": [{ "name": "qwen3:8b", "size": 1 }, { "name": "qwen3:14b" }] }))).unwrap();
        assert_eq!(names, ["qwen3:8b", "qwen3:14b"]);
        assert_eq!(models("http://localhost:11434", "", Duration::from_secs(1)).url, "http://localhost:11434/api/tags");
    }
}
