//! The tools the model is given, and what it asked for read into what
//! Auri does. The names, the descriptions and the inputs are Auri's own.
//!
//! What the model sends is checked here before anything is done with it: a
//! call that names no such tool, or lacks what the tool needs, is answered
//! with what is wrong, and the model asks again.

use crate::message::{Call, ToolSpec};
use serde_json::{json, Value};

/// What of the tools can be offered here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Abilities {
    /// The text on the screen can be recognized (OCR).
    pub recognize: bool,
    /// Pictures of the window may be sent to the model.
    pub screenshots: bool,
    /// The mouse can be clicked at a place.
    pub pointer: bool,
}

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// Where a click goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The middle of an object of the list (its place in the list, from 0).
    Object(usize),
    /// A point of the window, counted from its top left corner.
    Point(i32, i32),
}

/// Something done in the window, or with Auri.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Activate {
        object: usize,
    },
    Focus {
        object: usize,
    },
    /// Replace what an editable field holds.
    SetText {
        object: usize,
        text: String,
    },
    /// Type where the keyboard focus is.
    TypeText {
        text: String,
    },
    PressKey {
        keys: String,
        times: u8,
    },
    Click {
        place: Place,
        button: Button,
        double: bool,
    },
    /// Run one of Auri's own commands.
    RunCommand {
        command: String,
    },
}

impl Action {
    /// The object of the list it is done to.
    pub fn object(&self) -> Option<usize> {
        match self {
            Action::Activate { object }
            | Action::Focus { object }
            | Action::SetText { object, .. }
            | Action::Click { place: Place::Object(object), .. } => Some(*object),
            _ => None,
        }
    }
}

/// What the model said of a step: a sentence for the user, and whether it
/// holds the step for one that matters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub note: String,
    pub risky: bool,
}

/// What the model asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Tool {
    ReadScreen { page: Option<usize> },
    Find { text: String, role: Option<String> },
    ReadText { object: usize, from: usize },
    RecognizeText,
    Screenshot,
    Wait { seconds: f64 },
    AskUser { question: String, choices: Vec<String> },
    Commands { query: String },
    Act(Action, Step),
}

/// The longest text typed or set at once (what Auri types for the agent
/// at once), and the longest question.
const MOST_TEXT: usize = 4000;
/// How many times a key is pressed at once, at most (as Auri presses it).
const MOST_TIMES: i64 = 30;
const MOST_QUESTION: usize = 1000;
/// The longest wait, in seconds.
pub const MOST_WAIT: f64 = 15.0;

fn object_schema(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

const NOTE: &str = "One short sentence, in the language the user writes in, saying what this step does, as it is said aloud to the user: for example \"Pressing the Save button\".";
const RISKY: &str = "true when this step sends or submits something to other people, deletes, buys or pays, publishes, installs or removes software, discards unsaved work, or otherwise cannot be undone; otherwise leave it out. Saving, opening, moving about, typing and ticking a box are not risky.";
const OBJECT: &str = "The number of the object in the latest list of the window.";

fn with_step(mut properties: Value) -> Value {
    properties["note"] = json!({ "type": "string", "description": NOTE });
    properties["risky"] = json!({ "type": "boolean", "description": RISKY });
    properties
}

/// The tools, as the model is told of them. Always in the same order, so
/// that what a provider keeps of earlier requests stays valid.
pub fn specs(abilities: Abilities) -> Vec<ToolSpec> {
    let tool = |name: &'static str, description: &str, parameters: Value| ToolSpec { name, description: description.to_string(), parameters };
    let mut tools = vec![
        tool(
            "read_screen",
            "Without `page`: read the window in front again and get its list; do that when the window may have changed by itself (something was loading). With `page`: another page of the list you already have; the window is not read again. Each user message and each result of a step already comes with the current list.",
            object_schema(json!({ "page": { "type": "integer", "description": "A page of the list you have, from 1. Left out: the window is read again, and the page with the focus told." } }), &[]),
        ),
        tool(
            "find_objects",
            "Search every object of the window in front, whatever page it is on, for those whose name, value or description holds every word of `text`. Use it in a long list instead of reading page after page.",
            object_schema(
                json!({
                    "text": { "type": "string", "description": "Words to look for; case does not matter. May be empty when a role is given." },
                    "role": { "type": "string", "description": "Only objects of this role, for example button, link, entry, check-box, menu-item." },
                }),
                &["text"],
            ),
        ),
        tool(
            "read_text",
            "Read the text of one object: a document, a terminal, a long field or paragraph whose line in the list is cut. A long text comes 12000 characters at a time: the result says where to read on.",
            object_schema(
                json!({
                    "object": { "type": "integer", "description": OBJECT },
                    "from": { "type": "integer", "description": "The character to start at, from 0; left out: the start of the text." },
                }),
                &["object"],
            ),
        ),
    ];
    if abilities.recognize {
        tools.push(tool(
            "recognize_text",
            "Recognize the text visible in the window in front (OCR). Use it when the list of objects is empty or lacks what the user talks about: the window draws itself and is not accessible. Each line comes with the point of its middle, to click it.",
            object_schema(json!({}), &[]),
        ));
    }
    if abilities.screenshots {
        tools.push(tool(
            "take_screenshot",
            "Look at a picture of the window in front. Use it when neither the list of objects nor the recognized text shows what is needed: pictures, icons, a game, a drawn interface. A point of the picture is a point of the window.",
            object_schema(json!({}), &[]),
        ));
    }
    tools.extend([
        tool(
            "activate",
            "Do what an object is for, as Enter or a click on it would: press a button, follow a link, tick a check box, open a menu, choose an item. Prefer this to clicking a point.",
            object_schema(with_step(json!({ "object": { "type": "integer", "description": OBJECT } })), &["object", "note"]),
        ),
        tool(
            "focus",
            "Give an object the keyboard focus without activating it.",
            object_schema(with_step(json!({ "object": { "type": "integer", "description": OBJECT } })), &["object", "note"]),
        ),
        tool(
            "set_text",
            "Write a text into an editable field, in place of what it holds.",
            object_schema(with_step(json!({ "object": { "type": "integer", "description": OBJECT }, "text": { "type": "string", "description": "The text the field is to hold." } })), &["object", "text", "note"]),
        ),
        tool(
            "type_text",
            "Type a text on the keyboard, where the keyboard focus is. For a field of the list, set_text is surer.",
            object_schema(with_step(json!({ "text": { "type": "string", "description": "The text to type." } })), &["text", "note"]),
        ),
        tool(
            "press_key",
            "Press a key or a key combination, where the keyboard focus is: for example enter, tab, escape, space, down, pagedown, home, f6, delete, backspace, control+s, alt+f4, shift+tab.",
            object_schema(
                with_step(json!({
                    "keys": { "type": "string", "description": "The key, with the keys held with it joined by +. Modifiers: control, alt, shift, super." },
                    "times": { "type": "integer", "description": "How many times to press it, 30 at most; left out: once." },
                })),
                &["keys", "note"],
            ),
        ),
    ]);
    if abilities.pointer {
        tools.push(tool(
            "click",
            "Click the mouse on an object of the list, or on a point of the window in pixels from its top left corner (as recognize_text and take_screenshot give them). Use it when activate does nothing or the window is not accessible.",
            object_schema(
                with_step(json!({
                    "object": { "type": "integer", "description": "The number of the object to click in its middle. Give either this, or x and y." },
                    "x": { "type": "integer", "description": "Pixels from the left edge of the window." },
                    "y": { "type": "integer", "description": "Pixels from the top edge of the window." },
                    "button": { "type": "string", "enum": ["left", "right"], "description": "Left out: left." },
                    "double": { "type": "boolean", "description": "true for a double click." },
                })),
                &["note"],
            ),
        ));
    }
    tools.extend([
        tool(
            "wait",
            "Wait while the application works (a page loads, a program starts), then get the list of the window again.",
            object_schema(json!({ "seconds": { "type": "number", "description": "How long to wait, at most 15." } }), &["seconds"]),
        ),
        tool(
            "ask_user",
            "Ask the user a question and wait for the answer. Use it when the request can be understood in more than one way, when a choice is the user's to make, or to get something only the user knows. Do not use it to report: the final answer does that.",
            object_schema(
                json!({
                    "question": { "type": "string", "description": "The question, in the language the user writes in." },
                    "choices": { "type": "array", "items": { "type": "string" }, "description": "Answers to choose from; left out: the user types the answer." },
                }),
                &["question"],
            ),
        ),
        tool(
            "auri_commands",
            "Search the commands of the Auri screen reader itself (speech, braille, navigation, reading, settings windows) by words. Use it when the user asks for something Auri does, then run the command with run_auri_command.",
            object_schema(json!({ "query": { "type": "string", "description": "Words of what the command does, in English." } }), &["query"]),
        ),
        tool(
            "run_auri_command",
            "Run a command of the Auri screen reader by its identifier, as its key would.",
            object_schema(with_step(json!({ "command": { "type": "string", "description": "The identifier, as auri_commands gave it." } })), &["command", "note"]),
        ),
    ]);
    tools
}

/// A whole number the model gave, as a number or as digits in a text.
fn whole(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 1e12).map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn truth(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.trim().eq_ignore_ascii_case("true"),
        _ => false,
    }
}

fn words(input: &Value, name: &str) -> Option<String> {
    input.get(name).and_then(Value::as_str).map(String::from)
}

/// The place in the list of the object the model numbered.
fn object(input: &Value, name: &str) -> Result<usize, String> {
    let number = whole(input.get(name)).ok_or_else(|| format!("`{name}` must be the number of an object of the list"))?;
    number
        .checked_sub(1)
        .and_then(|at| usize::try_from(at).ok())
        .ok_or_else(|| format!("`{name}` must be the number of an object of the list, from 1"))
}

fn needed(input: &Value, name: &str, most: usize) -> Result<String, String> {
    let text = words(input, name).ok_or_else(|| format!("`{name}` is missing"))?;
    if text.chars().count() > most {
        return Err(format!("`{name}` is longer than {most} characters: write it in parts"));
    }
    Ok(text)
}

/// What a call asks for; or what is wrong with it, in words for the model.
pub fn parse(call: &Call, abilities: Abilities) -> Result<Tool, String> {
    let input = &call.input;
    let step = || Step { note: words(input, "note").unwrap_or_default().trim().to_string(), risky: truth(input.get("risky")) };
    let act = |action: Action| Ok(Tool::Act(action, step()));
    match call.name.as_str() {
        "read_screen" => Ok(Tool::ReadScreen { page: whole(input.get("page")).and_then(|p| usize::try_from(p).ok()).filter(|p| *p > 0) }),
        "find_objects" => {
            let text = words(input, "text").unwrap_or_default();
            let role = words(input, "role").filter(|r| !r.trim().is_empty());
            if text.trim().is_empty() && role.is_none() {
                return Err("give `text` or `role`".into());
            }
            Ok(Tool::Find { text, role })
        }
        "read_text" => {
            let from = whole(input.get("from")).and_then(|from| usize::try_from(from).ok()).unwrap_or(0);
            Ok(Tool::ReadText { object: object(input, "object")?, from })
        }
        "recognize_text" if abilities.recognize => Ok(Tool::RecognizeText),
        "take_screenshot" if abilities.screenshots => Ok(Tool::Screenshot),
        "activate" => act(Action::Activate { object: object(input, "object")? }),
        "focus" => act(Action::Focus { object: object(input, "object")? }),
        "set_text" => act(Action::SetText { object: object(input, "object")?, text: needed(input, "text", MOST_TEXT)? }),
        "type_text" => {
            let text = needed(input, "text", MOST_TEXT)?;
            if text.is_empty() {
                return Err("`text` is empty".into());
            }
            act(Action::TypeText { text })
        }
        "press_key" => {
            let keys = needed(input, "keys", 60)?.trim().to_string();
            if keys.is_empty() {
                return Err("`keys` is empty".into());
            }
            let times = whole(input.get("times")).unwrap_or(1).clamp(1, MOST_TIMES) as u8;
            act(Action::PressKey { keys, times })
        }
        "click" if abilities.pointer => {
            let place = match (input.get("object").filter(|v| !v.is_null()), whole(input.get("x")), whole(input.get("y"))) {
                (Some(_), None, None) => Place::Object(object(input, "object")?),
                (None, Some(x), Some(y)) => match (i32::try_from(x), i32::try_from(y)) {
                    (Ok(x), Ok(y)) if x >= 0 && y >= 0 => Place::Point(x, y),
                    _ => return Err("`x` and `y` must be pixels inside the window".into()),
                },
                _ => return Err("give either `object`, or `x` and `y`".into()),
            };
            let button = match words(input, "button").as_deref().map(str::trim) {
                None | Some("" | "left") => Button::Left,
                Some("right") => Button::Right,
                Some(other) => return Err(format!("no mouse button `{other}`: left or right")),
            };
            act(Action::Click { place, button, double: truth(input.get("double")) })
        }
        "wait" => {
            let seconds = input.get("seconds").and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))).unwrap_or(1.0);
            Ok(Tool::Wait { seconds: if seconds.is_finite() { seconds.clamp(0.1, MOST_WAIT) } else { 1.0 } })
        }
        "ask_user" => {
            let question = needed(input, "question", MOST_QUESTION)?.trim().to_string();
            if question.is_empty() {
                return Err("`question` is empty".into());
            }
            let choices = match input.get("choices") {
                Some(Value::Array(items)) => {
                    items.iter().filter_map(Value::as_str).map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).take(20).collect()
                }
                _ => Vec::new(),
            };
            Ok(Tool::AskUser { question, choices })
        }
        "auri_commands" => Ok(Tool::Commands { query: words(input, "query").unwrap_or_default() }),
        "run_auri_command" => {
            let command = needed(input, "command", 100)?.trim().to_string();
            if command.is_empty() {
                return Err("`command` is empty".into());
            }
            act(Action::RunCommand { command })
        }
        other => Err(format!("there is no tool `{other}`")),
    }
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
