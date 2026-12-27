//! A conversation with a model, as every provider is told it: what the
//! user said, what the model answered and which tools it asked for, and
//! what the tools gave back. Each provider writes it in its own way.

use crate::provider::Provider;
use serde_json::Value;

/// A picture for the model: a PNG, as base64.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    pub data: String,
}

impl Image {
    /// The picture of `width` by `height` pixels, three bytes a pixel (red,
    /// green, blue) row by row, as a PNG. `None` when the bytes are not that many.
    pub fn png(width: u32, height: u32, rgb: &[u8]) -> Option<Image> {
        use base64::Engine;
        if width == 0 || height == 0 || rgb.len() != (width as usize).checked_mul(height as usize)?.checked_mul(3)? {
            return None;
        }
        let mut file = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut file, width, height);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().ok()?;
            writer.write_image_data(rgb).ok()?;
        }
        Some(Image { data: base64::engine::general_purpose::STANDARD.encode(file) })
    }
}

impl std::fmt::Debug for Image {
    /// Never the picture itself: it is of the user's screen.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image({} bytes of base64)", self.data.len())
    }
}

/// A piece of what is said to the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Text(String),
    Image(Image),
}

impl Part {
    pub fn text(text: impl Into<String>) -> Part {
        Part::Text(text.into())
    }
}

/// A tool the model asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// The provider's name for this call; made here for a provider that gives none.
    pub id: String,
    pub name: String,
    pub input: Value,
}

/// A name for a call of a provider that names none: not used before in this run of Auri.
pub fn fresh_id() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    format!("call-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// What a tool gave back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolOutput {
    /// The call it answers.
    pub id: String,
    /// The tool's name: some providers match the answer by it.
    pub name: String,
    pub parts: Vec<Part>,
    /// The tool could not do what was asked.
    pub error: bool,
}

/// The model's turn as its provider gave it, kept to be sent back as it
/// came: a provider may hang what the model thought on it (Claude's
/// thinking blocks, Gemini's thought signatures), which is only valid unchanged.
#[derive(Clone, Debug, PartialEq)]
pub struct Native {
    pub provider: Provider,
    pub value: Value,
}

/// One turn of the conversation.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    User(Vec<Part>),
    Assistant {
        text: String,
        calls: Vec<Call>,
        native: Option<Native>,
    },
    /// The answers to the calls of the turn before, one for each, in their order.
    Results(Vec<ToolOutput>),
}

impl Message {
    pub fn user(text: impl Into<String>) -> Message {
        Message::User(vec![Part::text(text)])
    }

    /// The parts that hold text or pictures, for counting and for cutting down.
    pub fn parts(&self) -> Vec<&Part> {
        match self {
            Message::User(parts) => parts.iter().collect(),
            Message::Assistant { .. } => Vec::new(),
            Message::Results(outputs) => outputs.iter().flat_map(|o| o.parts.iter()).collect(),
        }
    }
}

/// A tool as the model is told of it.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: String,
    /// The JSON Schema of its input: an object.
    pub parameters: Value,
}

/// How hard the model is to think, where a provider lets one say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Effort {
    /// As the provider has it.
    #[default]
    Default,
    Low,
    Medium,
    High,
}

impl Effort {
    pub fn from_key(key: &str) -> Effort {
        match key {
            "low" => Effort::Low,
            "medium" => Effort::Medium,
            "high" => Effort::High,
            _ => Effort::Default,
        }
    }

    /// The word the providers have for it; `None`: nothing is said.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Effort::Default => None,
            Effort::Low => Some("low"),
            Effort::Medium => Some("medium"),
            Effort::High => Some("high"),
        }
    }
}

/// What a model is asked.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub model: &'a str,
    pub system: &'a str,
    pub tools: &'a [ToolSpec],
    pub messages: &'a [Message],
    pub effort: Effort,
    /// The most the model may write in this turn, what it thinks included.
    pub max_tokens: u32,
    /// How much a local model keeps in mind (Ollama's `num_ctx`); 0: as it has it.
    pub context: u32,
}

/// Why the model stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// It is done, or waits for its tools.
    End,
    /// It ran out of what it may write.
    Length,
    /// It declined; the provider's word for why, when it gave one.
    Refused(String),
}

/// How much was read and written, as the provider counted it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Everything read, what came from the provider's cache included.
    pub input: u64,
    /// Of that, what came from the cache.
    pub cached: u64,
    pub output: u64,
}

impl Usage {
    pub fn add(&mut self, other: Usage) {
        self.input += other.input;
        self.cached += other.cached;
        self.output += other.output;
    }
}

/// The model's answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<Call>,
    /// The turn as the provider gave it, when it must go back unchanged.
    pub native: Option<Value>,
    pub stop: Stop,
    pub usage: Usage,
}

impl Reply {
    /// The turn this answer is in the conversation.
    pub fn into_message(self, provider: Provider) -> Message {
        Message::Assistant { text: self.text, calls: self.calls, native: self.native.map(|value| Native { provider, value }) }
    }
}
