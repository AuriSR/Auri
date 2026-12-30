//! Auri Agent's words: what it tells the user, the texts of its windows,
//! and its settings. Auri's own: NVDA has no such part. The Turkish follows
//! NVDA's catalog where it has the same word (Tamam, İptal, Kapat).

use crate::catalog::get;
use crate::{context, say};
use crate::settings::Words;
use crate::Language;

/// Why a provider could not be asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentFailure {
    KeyRefused,
    NotFound,
    Limit,
    Provider,
    Network,
    Timeout,
    Request,
    TooLong,
    Answer,
}

/// Something Auri Agent tells the user: said, and shown in the chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentMessage<'a> {
    /// The agent is turned off in the settings.
    Disabled,
    /// No API key is kept for the provider chosen.
    NoKey {
        provider: &'a str,
    },
    /// A request was taken: the model is being asked.
    Working,
    /// Something was asked while a task is worked on.
    StillWorking,
    NothingToStop,
    Stopped,
    NewConversation,
    NoAnswerYet,
    Locked,
    Asleep,
    /// One of Auri's own windows stayed in front.
    OwnWindow,
    /// The provider could not be asked; `detail` is what it said itself, if anything.
    Failed {
        why: AgentFailure,
        detail: &'a str,
    },
    Declined,
    CutShort,
    StepLimit,
    Stuck,
    /// The question that waits was not answered in time.
    Unanswered,
    /// An answer came for a question that waits no more.
    QuestionGone,
    /// The task ended, and the model said nothing.
    NoAnswer,
}

/// The words for `message` in `language`.
pub fn agent_text(language: Language, message: &AgentMessage<'_>) -> String {
    use AgentMessage::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match message {
        Disabled => fixed("Auri Agent is turned off. Turn it on in the settings, in the Auri Agent category."),
        NoKey { provider } => say!(language, "No API key is kept for {provider}. Enter one in the settings, in the Auri Agent category.", provider),
        Working => fixed("Auri Agent is working."),
        StillWorking => fixed("Auri Agent is still working. Stop it first, or wait."),
        NothingToStop => fixed("Auri Agent is not doing anything."),
        Stopped => fixed("Auri Agent stopped."),
        NewConversation => fixed("New conversation."),
        NoAnswerYet => fixed("Auri Agent has not answered anything yet."),
        Locked => fixed("Auri Agent does not work while the screen is locked."),
        Asleep => fixed("Auri Agent does not work in an application that is in sleep mode."),
        OwnWindow => {
            fixed("Go to the window Auri Agent is to work in, then ask again.")
        }
        Failed { why, detail } => {
            let said = match why {
                AgentFailure::KeyRefused => fixed("The provider refused the API key."),
                AgentFailure::NotFound => fixed("The model or the address was not found."),
                AgentFailure::Limit => {
                    fixed("The provider's limit was reached, or no credit is left.")
                }
                AgentFailure::Provider => fixed("The provider failed. Try again later."),
                AgentFailure::Network => fixed("The provider could not be reached."),
                AgentFailure::Timeout => fixed("The model took too long to answer."),
                AgentFailure::Request => fixed("The provider did not accept the request."),
                AgentFailure::TooLong => {
                    fixed("The conversation is too long for the model. Start a new one.")
                }
                AgentFailure::Answer => fixed("The provider's answer could not be understood."),
            };
            if detail.trim().is_empty() {
                said
            } else {
                format!("{said} {}", detail.trim())
            }
        }
        Declined => fixed("The model declined the request."),
        CutShort => fixed("The answer was cut short."),
        StepLimit => fixed("The task took more steps than it may. Ask again to go on."),
        Stuck => fixed("Auri Agent kept trying the same steps and was stopped."),
        Unanswered => fixed("The question was not answered."),
        QuestionGone => fixed("That question no longer waits for an answer. Nothing was done."),
        NoAnswer => fixed("Auri Agent finished without an answer."),
    }
}

/// What a step that waits for the user's word does, as Auri knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentStep<'a> {
    Activate {
        target: &'a str,
    },
    Focus {
        target: &'a str,
    },
    /// `text`: `None` when it goes into a password field.
    SetText {
        target: &'a str,
        text: Option<&'a str>,
    },
    TypeText {
        text: Option<&'a str>,
    },
    PressKey {
        keys: &'a str,
        times: u8,
    },
    ClickObject {
        target: &'a str,
        right: bool,
        double: bool,
    },
    ClickPoint {
        x: i32,
        y: i32,
        right: bool,
        double: bool,
        /// The text recognized at the point, when there is one.
        text: Option<&'a str>,
    },
    RunCommand {
        name: &'a str,
    },
}

/// The question whether a step may be done: what the model says it is
/// for (`note`, the model's own words), and what is done.
pub fn agent_approval(language: Language, note: &str, step: &AgentStep<'_>) -> String {
    use AgentStep::*;
    let fixed = |text: &'static str| get(language, text);
    let hidden = fixed("text that is not shown");
    let click = |right: bool, double: bool| match (right, double) {
        (true, _) => fixed(context!("agent step", "Right click")),
        (false, true) => fixed(context!("agent step", "Double click")),
        (false, false) => fixed(context!("agent step", "Click")),
    };
    let does = match *step {
        Activate { target } => say!(language, "Activate: {target}", target),
        Focus { target } => say!(language, "Move the focus to: {target}", target),
        SetText { target, text } => say!(language, "Write into {target}: {text}", target, text = text.unwrap_or(hidden)),
        TypeText { text } => say!(language, "Type: {text}", text = text.unwrap_or(hidden)),
        PressKey { keys, times: 0 | 1 } => say!(language, "Press the key: {keys}", keys),
        PressKey { keys, times } => say!(language, "Press the key {times} times: {keys}", times, keys),
        ClickObject { target, right, double } => format!("{}: {target}", click(right, double)),
        ClickPoint { x, y, right, double, text: None } => {
            say!(language, "{click} at the point {x}, {y} of the window", click = click(right, double), x, y)
        }
        ClickPoint { x, y, right, double, text: Some(text) } => {
            say!(language, "{click} on the recognized text \"{text}\", at the point {x}, {y} of the window", click = click(right, double), text, x, y)
        }
        RunCommand { name } => say!(language, "Run Auri's command: {name}", name),
    };
    match note.trim() {
        "" => say!(language, "Auri Agent asks to do a step.\n{step}", step = does),
        note => say!(language, "Auri Agent asks to do a step.\n{step}\nIt says: {note}", step = does, note),
    }
}

/// A text of Auri Agent's windows. A mnemonic is written with `_`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentUi<'a> {
    MenuItem,
    ChatTitle,
    /// The list of what was said.
    Conversation,
    Message,
    Send,
    Stop,
    NewConversation,
    /// Who said a line of the chat.
    You {
        text: &'a str,
    },
    Agent {
        text: &'a str,
    },
    Step {
        text: &'a str,
    },
    /// The line under the chat: who is asked.
    Asking {
        provider: &'a str,
        model: &'a str,
    },
    WorkingStatus,
    QuestionTitle,
    ApprovalTitle,
    Allow,
    AllowTask,
    Deny,
    Answer,
    /// The settings category: the key of the provider chosen.
    ApiKey {
        provider: &'a str,
    },
    SaveKey,
    RemoveKey,
    /// Asked before a key is removed: the provider does not show it again.
    RemoveKeyQuestion {
        provider: &'a str,
    },
    KeyKept {
        provider: &'a str,
    },
    KeyKeptUntilExit {
        provider: &'a str,
    },
    /// The key comes from this environment variable.
    KeyOfVariable {
        variable: &'a str,
    },
    NoKeyKept {
        provider: &'a str,
    },
    KeySaved,
    KeySavedUntilExit,
    KeyRemoved,
    KeyNotSaved,
    KeyNotRemoved,
    NoKeyNeeded,
    Test,
    TestWorks {
        models: usize,
    },
    TestTitle,
    /// What leaves the computer.
    Privacy,
}

/// The words for `text` in `language`.
pub fn agent_ui(language: Language, text: AgentUi<'_>) -> String {
    use AgentUi::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match text {
        MenuItem => fixed("Auri Agent..."),
        ChatTitle => fixed("Auri Agent"),
        Conversation => fixed("Conversation"),
        Message => fixed("_Message:"),
        Send => fixed("_Send"),
        Stop => fixed("S_top"),
        NewConversation => fixed("_New conversation"),
        You { text } => say!(language, "You: {text}", text),
        Agent { text } => say!(language, "Agent: {text}", text),
        Step { text } => say!(language, "Step: {text}", text),
        Asking { provider, model } => format!("{provider}, {model}"),
        WorkingStatus => fixed("Working..."),
        QuestionTitle => fixed("Auri Agent asks"),
        ApprovalTitle => fixed("Allow Auri Agent's step?"),
        // No access keys on these two: a key on its way to another window allows nothing.
        Allow => fixed("Allow"),
        AllowTask => fixed("Allow all steps of this task"),
        Deny => fixed("_Deny"),
        Answer => fixed("_Answer:"),
        ApiKey { provider } => say!(language, "API _key for {provider}:", provider),
        SaveKey => fixed("Sa_ve key"),
        RemoveKey => fixed("_Remove API key"),
        RemoveKeyQuestion { provider } => {
            say!(language, "Remove the API key for {provider}? To use the provider again, you will need to enter a key.", provider)
        }
        KeyKept { provider } => say!(language, "An API key is configured for {provider}. It is kept in the keyring.", provider),
        KeyKeptUntilExit { provider } => {
            say!(language, "An API key is configured for {provider} until Auri exits: no keyring answered.", provider)
        }
        KeyOfVariable { variable } => {
            say!(language, "The API key in the environment variable {variable} is used. A key you save here is used instead.", variable)
        }
        NoKeyKept { provider } => say!(language, "No API key is configured for {provider}.", provider),
        KeySaved => fixed("The key was saved in the keyring."),
        KeySavedUntilExit => fixed("The key is kept until Auri exits: no keyring answered."),
        KeyRemoved => fixed("The API key was removed."),
        KeyNotSaved => fixed("The key could not be saved."),
        KeyNotRemoved => fixed("The key could not be removed."),
        NoKeyNeeded => fixed("This provider needs no API key."),
        Test => fixed("_Test the connection"),
        TestWorks { models } => say!(language, "The connection works. The provider offers {models} models.", models),
        TestTitle => fixed("Auri Agent"),
        Privacy => fixed("When you ask the agent something, what the window in front shows is sent to the provider chosen here. With Ollama it stays on this computer. The API keys are kept in the keyring, never in the configuration file."),
    }
}

const fn words(key: &'static str, label: &'static str) -> Words {
    Words { key, category: "agent", label }
}

/// The settings of the Auri Agent category.
pub(crate) const SETTINGS: &[Words] = &[
    words("agent.enabled", "Enable Auri Agent"),
    words("agent.provider", "Provider"),
    words("agent.anthropic_model", "Claude model"),
    words("agent.openai_model", "OpenAI model"),
    words("agent.gemini_model", "Gemini model"),
    words("agent.ollama_model", "Ollama model"),
    words("agent.openai_address", "OpenAI address"),
    words("agent.ollama_address", "Ollama address"),
    words("agent.ollama_context", "Ollama context size (tokens)"),
    words("agent.effort", "Thinking effort"),
    words("agent.permission", "Ask before steps"),
    words("agent.speak_steps", "Speak each step"),
    words("agent.chat_returns", "Bring the chat back when the agent has answered"),
    words("agent.per_application", "A conversation of its own for each application"),
    words("agent.screenshots", "Allow pictures of the window"),
    words("agent.max_steps", "Most steps of a task"),
    words("agent.timeout", "Answer timeout (seconds)"),
    words("agent.instructions", "Your instructions for the agent"),
];

/// The labels of the choices.
pub(crate) const CHOICES: &[(&str, &str, &str)] = &[
    ("agent.provider", "anthropic", "Claude (Anthropic)"),
    ("agent.provider", "openai", "OpenAI"),
    ("agent.provider", "gemini", "Gemini (Google)"),
    ("agent.provider", "ollama", "Ollama (on this computer)"),
    ("agent.effort", "automatic", "Automatic"),
    ("agent.effort", "low", "Low"),
    ("agent.effort", "medium", "Medium"),
    ("agent.effort", "high", "High"),
    ("agent.permission", "always", "Before every step"),
    ("agent.permission", "risky", "Before steps that matter"),
    ("agent.permission", "automatic", "Never"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};
    use crate::{choice_label, setting_category, setting_category_name, setting_label};

    #[test]
    fn the_agent_speaks_both_languages() {
        assert_eq!(agent_text(English, &AgentMessage::Stopped), "Auri Agent stopped.");
        assert_eq!(agent_text(Turkish, &AgentMessage::NewConversation), "Yeni sohbet.");
        assert_eq!(
            agent_text(English, &AgentMessage::NoKey { provider: "Claude (Anthropic)" }),
            "No API key is kept for Claude (Anthropic). Enter one in the settings, in the Auri Agent category."
        );
        // What the provider said itself follows Auri's words.
        let failed = AgentMessage::Failed { why: AgentFailure::NotFound, detail: "model: no-such-model" };
        assert_eq!(agent_text(English, &failed), "The model or the address was not found. model: no-such-model");
        assert_eq!(agent_text(Turkish, &AgentMessage::Failed { why: AgentFailure::Network, detail: " " }), "Sağlayıcıya ulaşılamadı.");
    }

    #[test]
    fn a_step_that_waits_is_asked_about_as_auri_knows_it_and_as_the_model_says_it() {
        let asked = agent_approval(English, "Send the form", &AgentStep::Activate { target: "Send, button" });
        assert_eq!(asked, "Auri Agent asks to do a step.\nActivate: Send, button\nIt says: Send the form");
        // What goes into a password field is never shown.
        let secret = agent_approval(English, "", &AgentStep::SetText { target: "Password", text: None });
        assert_eq!(secret, "Auri Agent asks to do a step.\nWrite into Password: text that is not shown");
        let turkish = agent_approval(Turkish, "", &AgentStep::PressKey { keys: "control+s", times: 1 });
        assert_eq!(turkish, "Auri Ajanı bir adım yapmak istiyor.\nTuşa bas: control+s");
        assert!(
            agent_approval(English, "", &AgentStep::ClickPoint { x: 4, y: 5, right: false, double: true, text: None }).contains("Double click at the point 4, 5")
        );
    }

    #[test]
    fn the_settings_of_the_agent_are_in_a_category_of_their_own() {
        assert_eq!(setting_category("agent.provider"), "agent");
        assert_eq!(
            (setting_category_name(English, "agent"), setting_category_name(Turkish, "agent")),
            ("Auri Agent".to_string(), "Auri Ajanı".to_string())
        );
        assert_eq!(setting_label(Turkish, "agent.enabled"), "Auri Ajanını etkinleştir");
        assert_eq!(choice_label(English, "agent.permission", "risky"), "Before steps that matter");
        assert_eq!(choice_label(Turkish, "agent.provider", "ollama"), "Ollama (bu bilgisayarda)");
        assert_eq!(agent_ui(English, AgentUi::Send), "_Send");
    }
}
