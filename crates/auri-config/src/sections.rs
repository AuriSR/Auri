//! The settings of the sections that are kept together, as NVDA's
//! settings have them: Remote Access, Braille, Mouse and Screen Curtain;
//! and Auri Agent's, which are Auri's own.

/// Remote Access, as NVDA's settings have it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemoteSettings {
    pub enabled: bool,
    pub confirm_disconnect_as_follower: bool,
    pub mute_on_local_control: bool,
    pub autoconnect: bool,
    /// `follower` or `leader`.
    pub mode: String,
    /// `existing` or `local`.
    pub server: String,
    pub host: Option<String>,
    pub port: u16,
    pub key: Option<String>,
}

/// Auri Agent: a language model that works in the window in front for the
/// user. The API keys are not settings: they are kept in the keyring.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentSettings {
    pub enabled: bool,
    /// `anthropic`, `openai`, `gemini` or `ollama`.
    pub provider: String,
    /// The model asked of each provider; `None`: the one Auri chose for it.
    pub anthropic_model: Option<String>,
    pub openai_model: Option<String>,
    pub gemini_model: Option<String>,
    pub ollama_model: Option<String>,
    /// Where OpenAI's API is asked; `None`: at OpenAI.
    pub openai_address: Option<String>,
    /// Where Ollama runs; `None`: on this computer.
    pub ollama_address: Option<String>,
    /// How many tokens a local model keeps in mind.
    pub ollama_context: u32,
    /// `automatic`, `low`, `medium` or `high`.
    pub effort: String,
    /// `always`, `risky` or `automatic`.
    pub permission: String,
    /// Each step is said as it is done.
    pub speak_steps: bool,
    /// The chat window comes back when the agent has answered.
    pub chat_returns: bool,
    /// Each application has a conversation of its own.
    pub per_application: bool,
    /// Pictures of the window may be sent to the model.
    pub screenshots: bool,
    /// How many turns a task may take.
    pub max_steps: u16,
    /// How long the model may take to answer, in seconds.
    pub timeout: u16,
    /// What the user tells the model beside Auri's own instructions.
    pub instructions: Option<String>,
}

/// What only Eloquence has: how its voices sound (0: as each has it), what it does with a text, the sound it makes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EloquenceSettings {
    pub head_size: i8,
    pub roughness: i8,
    pub breathiness: i8,
    pub expand_abbreviations: bool,
    pub phrase_prediction: bool,
    /// `never`, `end` or `always`.
    pub shorten_pauses: String,
    pub voice_tags: bool,
    /// In samples a second.
    pub sample_rate: u32,
}

impl EloquenceSettings {
    /// The value of the setting `key`; `None` when it is none of these.
    pub(crate) fn value(&self, key: &str) -> Option<crate::Value> {
        use crate::Value;
        let number = |n: i8| Value::Integer(i64::from(n));
        Some(match key {
            "speech.head_size" => number(self.head_size),
            "speech.roughness" => number(self.roughness),
            "speech.breathiness" => number(self.breathiness),
            "speech.expand_abbreviations" => Value::Bool(self.expand_abbreviations),
            "speech.phrase_prediction" => Value::Bool(self.phrase_prediction),
            "speech.shorten_pauses" => Value::Text(self.shorten_pauses.clone()),
            "speech.voice_tags" => Value::Bool(self.voice_tags),
            "speech.sample_rate" => Value::Text(self.sample_rate.to_string()),
            _ => return None,
        })
    }
}

/// Braille, as NVDA's settings have it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrailleSettings {
    /// `automatic` or `off`.
    pub display: String,
    /// A liblouis table; `None`: the table of Auri's language.
    pub table: Option<String>,
    /// The liblouis table typing on the display is read in; `None`: the table of Auri's language.
    pub input_table: Option<String>,
    pub expand_at_cursor: bool,
    /// `follow_cursors` or `speech_output`.
    pub mode: String,
    pub show_cursor: bool,
    pub cursor_blink: bool,
    /// In milliseconds.
    pub cursor_blink_rate: u16,
    /// `dots_7_and_8`, `dot_8` or `all_dots`.
    pub cursor_shape_focus: String,
    pub cursor_shape_review: String,
    /// `timeout`, `indefinitely` or `off`.
    pub show_messages: String,
    /// In seconds.
    pub message_timeout: u8,
    /// `auto`, `focus` or `review`.
    pub tether: String,
    /// `never`, `automatic` or `always`.
    pub routing_moves_caret: String,
    pub read_by_paragraph: bool,
    /// `none`, `space` or `pilcrow`.
    pub paragraph_start_marker: String,
    /// `changed`, `fill` or `scroll`.
    pub focus_context: String,
    pub interrupt_speech: bool,
    pub show_selection: bool,
    pub speak_on_routing: bool,
    pub speak_on_navigating: bool,
    /// In cells a second.
    pub auto_scroll_rate: u8,
    /// `word`, `syllable`, `mark` or `off`.
    pub text_wrap: String,
    pub unicode_normalization: bool,
    /// `off`, `liblouis` or `tags`.
    pub formatting_display: String,
    pub spelling_errors: bool,
    pub live_regions: bool,
}

/// The mouse, as NVDA's Mouse settings have it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MouseSettings {
    /// The pointer's new shape is said.
    pub report_shape: bool,
    /// What is under the pointer is said as it moves.
    pub tracking: bool,
    /// `character`, `word`, `line` or `paragraph`.
    pub text_unit: String,
    /// The object the pointer comes onto is said before its text.
    pub report_object: bool,
    /// Moves and clicks that programs send are left alone.
    pub ignore_injected: bool,
}

/// NVDA's Visual Highlight, of its Vision settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VisualHighlightSettings {
    /// Frames are drawn.
    pub enabled: bool,
    /// Around the object that has the focus.
    pub focus: bool,
    /// Around the navigator object.
    pub navigator: bool,
    /// Around the browse mode cursor.
    pub browse_mode: bool,
}

/// The Resource Monitor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResourceMonitorSettings {
    /// `once` or `repeatedly`: how often its command is pressed for its keys to stay on.
    pub lock_layer: String,
    /// `celsius` or `fahrenheit`.
    pub temperature_unit: String,
    /// `off`, `message`, `sound` or `both`.
    pub wifi_notices: String,
    /// `traditional`, `alternative`, `verbose`, `iec` or `si`.
    pub size_notation: String,
}

/// NVDA's Windows OCR settings, for Tesseract.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OcrSettings {
    /// Tesseract's code of the language; empty: Auri's language.
    pub language: String,
    /// The result is recognized again while it is read.
    pub auto_refresh: bool,
    /// The result is read from start to end as it comes.
    pub auto_say_all: bool,
}

/// The Screen Curtain, as NVDA's Privacy and Security settings have it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenCurtainSettings {
    /// The screen is black from when Auri starts.
    pub enabled: bool,
    /// Auri asks before it makes the screen black.
    pub warn_on_load: bool,
    /// A sound is played as it is made black and shown again.
    pub play_toggle_sounds: bool,
}

/// The settings of NVDA's Math panel, in MathCAT's words, or `auto`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MathSettings {
    pub language: String,
    pub speech_style: String,
    pub speech_verbosity: String,
    pub navigation_mode: String,
    pub navigation_verbosity: String,
    pub auto_zoom_out: bool,
    pub copy_as: String,
    pub braille_code: String,
}

impl MathSettings {
    /// The value of the setting `key` of this section, as the schema types it.
    pub(crate) fn value(&self, key: &str) -> crate::schema::Value {
        use crate::schema::Value;
        let text = |t: &str| Value::Text(t.to_string());
        match key {
            "math.language" => text(&self.language),
            "math.speech_style" => text(&self.speech_style),
            "math.speech_verbosity" => text(&self.speech_verbosity),
            "math.navigation_mode" => text(&self.navigation_mode),
            "math.navigation_verbosity" => text(&self.navigation_verbosity),
            "math.auto_zoom_out" => Value::Bool(self.auto_zoom_out),
            "math.copy_as" => text(&self.copy_as),
            "math.braille_code" => text(&self.braille_code),
            _ => Value::Unset,
        }
    }
}

impl AgentSettings {
    /// The value of the setting `key` of this section, as the schema types it.
    pub(crate) fn value(&self, key: &str) -> crate::schema::Value {
        use crate::schema::Value;
        let text = |t: &str| Value::Text(t.to_string());
        let optional = |t: &Option<String>| t.as_deref().map_or(Value::Unset, text);
        match key {
            "agent.enabled" => Value::Bool(self.enabled),
            "agent.provider" => text(&self.provider),
            "agent.anthropic_model" => optional(&self.anthropic_model),
            "agent.openai_model" => optional(&self.openai_model),
            "agent.gemini_model" => optional(&self.gemini_model),
            "agent.ollama_model" => optional(&self.ollama_model),
            "agent.openai_address" => optional(&self.openai_address),
            "agent.ollama_address" => optional(&self.ollama_address),
            "agent.ollama_context" => Value::Integer(i64::from(self.ollama_context)),
            "agent.effort" => text(&self.effort),
            "agent.permission" => text(&self.permission),
            "agent.speak_steps" => Value::Bool(self.speak_steps),
            "agent.chat_returns" => Value::Bool(self.chat_returns),
            "agent.per_application" => Value::Bool(self.per_application),
            "agent.screenshots" => Value::Bool(self.screenshots),
            "agent.max_steps" => Value::Integer(i64::from(self.max_steps)),
            "agent.timeout" => Value::Integer(i64::from(self.timeout)),
            "agent.instructions" => optional(&self.instructions),
            _ => Value::Unset,
        }
    }
}
