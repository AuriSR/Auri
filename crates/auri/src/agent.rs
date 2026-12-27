//! Auri Agent's task (docs/developer/agent.md): beside the state owner it keeps the
//! conversation, asks the model, and does the model's steps through the
//! state owner (`agent_host.rs`). The chat window and the question window
//! read what is kept here through the control socket (`configure_agent.rs`).
//!
//! The API keys are in the keyring of the desktop, read when a provider is
//! first asked. Nothing of a conversation is written anywhere: it is gone
//! when Auri exits or a new one is started. Each application has a
//! conversation of its own (`agent_apps.rs`), unless the settings say one for all.

use crate::agent_apps::Apps;
use crate::agent_chat::Chat;
use crate::agent_host::ScreenHost;
use crate::agent_keys::failure;
use auri_agent::http::Network;
use auri_agent::keyring::Keys;
use auri_agent::prompt::{system, Instructions};
use auri_agent::{Abilities, Blocked, Cancel, Conversation, Effort, Outcome, Permission, Provider, Remote, With};
use auri_config::AgentSettings;
use auri_core::{AgentAsk, AgentRequest, Recognizer};
use auri_i18n::{agent_text, AgentFailure, AgentMessage, Language};
use auri_protocol::{AgentEntryKind, AgentState, AgentStateRequest};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, OnceCell};
use tokio::task::JoinHandle;

/// How long one request for the chat's state waits at most.
const LONGEST_WAIT: Duration = Duration::from_secs(30);
/// How many objects of a window a page of the list holds: fewer for a
/// local model, which keeps less in mind.
const PER_PAGE: usize = 150;
const PER_PAGE_LOCAL: usize = 80;
/// How long an answer may be, in tokens.
const MAX_TOKENS: u32 = 16_000;
const MAX_TOKENS_LOCAL: u32 = 4000;
/// How long a request may be, in characters.
const MOST_REQUEST: usize = 8000;

/// What the agent works with besides its settings.
pub(crate) struct Parts {
    pub settings: AgentSettings,
    pub language: Language,
    /// The language content recognition is set to; empty: Auri's own.
    pub ocr_language: String,
    /// The X display, in an X11 session: pictures and clicks at a point are done there.
    pub display: Option<String>,
    pub recognizer: Option<Arc<dyn Recognizer>>,
    /// The pointer can be clicked in this session.
    pub pointer: bool,
}

/// The settings in force, changed by the settings window while Auri runs.
#[derive(Clone)]
pub(crate) struct Config {
    pub settings: AgentSettings,
    pub language: Language,
    pub ocr_language: String,
}

enum Tell {
    Send(String),
    Stop,
    New,
    /// The chat is opened from Auri's menu.
    Open,
    /// The settings changed.
    Settings,
    /// An answer came for a question that waits no more.
    QuestionGone,
}

/// The agent's task, for the settings and for Auri's windows.
#[derive(Clone)]
pub struct AgentHandle {
    tell: mpsc::UnboundedSender<Tell>,
    pub(crate) chat: Arc<Chat>,
    pub(crate) config: Arc<Mutex<Config>>,
    pub(crate) keys: Arc<OnceCell<Keys>>,
}

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The provider the settings choose.
fn provider_of(settings: &AgentSettings) -> Provider {
    Provider::from_key(&settings.provider).unwrap_or(Provider::Anthropic)
}

/// The model asked of `provider`: the one set, or the one Auri chose.
fn model_of(settings: &AgentSettings, provider: Provider) -> String {
    let set = match provider {
        Provider::Anthropic => &settings.anthropic_model,
        Provider::OpenAi => &settings.openai_model,
        Provider::Gemini => &settings.gemini_model,
        Provider::Ollama => &settings.ollama_model,
    };
    set.as_deref().map(str::trim).filter(|m| !m.is_empty()).unwrap_or(provider.default_model()).to_string()
}

/// Where `provider` is asked: an address of the settings, or its own (empty).
pub(crate) fn address_of(settings: &AgentSettings, provider: Provider) -> String {
    let set = match provider {
        Provider::OpenAi => &settings.openai_address,
        Provider::Ollama => &settings.ollama_address,
        _ => &None,
    };
    set.as_deref().map(str::trim).unwrap_or_default().to_string()
}

impl AgentHandle {
    /// The settings changed (the settings window, a profile, a reset).
    pub fn settings(&self, settings: AgentSettings, language: Language, ocr_language: String) {
        *locked(&self.config) = Config { settings, language, ocr_language };
        let _ = self.tell.send(Tell::Settings);
    }

    /// What the chat shows, waited for when nothing changed since what the window has.
    pub async fn state(&self, asked: AgentStateRequest) -> AgentState {
        let wait = Duration::from_millis(asked.wait_ms).min(LONGEST_WAIT);
        self.chat.changed_since(asked.revision, wait).await;
        let config = locked(&self.config).clone();
        let provider = provider_of(&config.settings);
        let mut state = self.chat.state(asked.since, asked.conversation, !asked.no_entries);
        state.enabled = config.settings.enabled;
        state.provider = provider.name().to_string();
        state.model = model_of(&config.settings, provider);
        if !state.enabled {
            state.unready = agent_text(config.language, &AgentMessage::Disabled);
        } else if provider.needs_key() && !self.has_key(provider).await {
            state.unready = agent_text(config.language, &AgentMessage::NoKey { provider: provider.name() });
        }
        state
    }

    /// What the user wrote in the chat.
    pub fn send(&self, text: String) {
        let _ = self.tell.send(Tell::Send(text));
    }

    pub fn stop(&self) {
        let _ = self.tell.send(Tell::Stop);
    }

    pub fn new_conversation(&self) {
        let _ = self.tell.send(Tell::New);
    }

    /// Open the chat, as its key does: with the conversation of the application the user is in.
    pub fn open_chat(&self) {
        let _ = self.tell.send(Tell::Open);
    }

    /// The user's word about the question that waits. About one that waits
    /// no more (its window stayed up): the user is told that nothing came of it.
    pub fn answer(&self, answer: auri_protocol::AgentAnswer) {
        let said = answer.choice.is_some() || answer.text.is_some();
        if !self.chat.answer(answer) && said {
            let _ = self.tell.send(Tell::QuestionGone);
        }
    }

}

/// A task that is worked on.
struct Running {
    task: JoinHandle<(Conversation, Outcome)>,
    cancel: Cancel,
    provider: Provider,
    /// The conversation as it was before the task: what is left of it should the task break down.
    before: Conversation,
    /// Its conversation was given up for a new one: nothing it leaves is kept or told.
    forgotten: bool,
}

struct Manager {
    requests: mpsc::UnboundedReceiver<AgentRequest>,
    told: mpsc::UnboundedReceiver<Tell>,
    core: mpsc::Sender<AgentAsk>,
    handle: AgentHandle,
    display: Option<String>,
    recognizer: Option<Arc<dyn Recognizer>>,
    pointer: bool,
    conversation: Conversation,
    /// The conversations of the other applications.
    apps: Apps,
    running: Option<Running>,
}

/// Start the agent's task. `requests`: the commands the state owner hands
/// it; `core`: where what it asks of the state owner goes.
pub(crate) fn spawn(parts: Parts, requests: mpsc::UnboundedReceiver<AgentRequest>, core: mpsc::Sender<AgentAsk>) -> AgentHandle {
    let (tell, told) = mpsc::unbounded_channel();
    let handle = AgentHandle {
        tell,
        chat: Arc::new(Chat::default()),
        config: Arc::new(Mutex::new(Config { settings: parts.settings, language: parts.language, ocr_language: parts.ocr_language })),
        keys: Arc::new(OnceCell::new()),
    };
    let manager = Manager {
        requests,
        told,
        core,
        handle: handle.clone(),
        display: parts.display,
        recognizer: parts.recognizer,
        pointer: parts.pointer,
        conversation: Conversation::default(),
        apps: Apps::default(),
        running: None,
    };
    tokio::spawn(manager.run());
    handle
}

/// Give the state owner the agent's task. None in secure mode: no model is
/// asked for whoever stands at a login screen.
pub(crate) fn attach<P: auri_ax::Provider>(
    core: auri_core::Core<P>,
    settings: &auri_config::Settings,
    language: Language,
    session: &crate::session::Session,
    secure: bool,
) -> (auri_core::Core<P>, Option<AgentHandle>) {
    if secure {
        return (core, None);
    }
    // Pictures, recognized text and clicks at a point are done on an X display (under gamescope it is not the screen's).
    let display = match &session.display {
        crate::session::Display::X11(name) if std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_none() => Some(name.clone()),
        _ => None,
    };
    let recognizer = display.as_deref().map(|name| Arc::new(crate::ocr::TesseractRecognizer::new(name)) as Arc<dyn Recognizer>);
    let (requests, commands) = mpsc::unbounded_channel();
    let (asks, asked) = mpsc::channel(auri_core::AGENT_ASKS);
    let parts = Parts {
        settings: settings.agent.clone(),
        language,
        ocr_language: settings.ocr.language.clone(),
        pointer: display.is_some() && !session.is_wayland(),
        display,
        recognizer,
    };
    (core.with_agent(requests, asked), Some(spawn(parts, commands, asks)))
}

/// The task that is worked on, when it ends; never, without one.
async fn ended(running: &mut Option<Running>) -> Option<(Conversation, Outcome)> {
    match running {
        Some(running) => (&mut running.task).await.ok(),
        None => std::future::pending().await,
    }
}

impl Manager {
    async fn run(mut self) {
        loop {
            tokio::select! {
                request = self.requests.recv() => match request {
                    Some(AgentRequest::Command(id)) => self.command(&id).await,
                    // The state owner is gone: Auri exits.
                    None => break,
                },
                told = self.told.recv() => match told {
                    Some(Tell::Send(text)) => self.start(text).await,
                    Some(Tell::Stop) => self.stop(true),
                    Some(Tell::New) => self.new_conversation(),
                    Some(Tell::Open) => self.open_chat().await,
                    Some(Tell::QuestionGone) => self.notice(&AgentMessage::QuestionGone),
                    Some(Tell::Settings) => {
                        let settings = self.config().settings;
                        if !settings.enabled {
                            self.stop(false);
                        }
                        if !settings.per_application {
                            self.apps.forget();
                        }
                        self.handle.chat.touch();
                    }
                    None => break,
                },
                done = ended(&mut self.running) => self.finished(done),
            }
        }
        if let Some(running) = self.running.take() {
            running.cancel.cancel();
        }
    }

    fn config(&self) -> Config {
        locked(&self.handle.config).clone()
    }

    fn say(&self, text: &str, interrupt: bool) {
        if self.core.try_send(AgentAsk::Say { text: text.to_string(), interrupt }).is_err() {
            tracing::debug!("the state owner had no room for what the agent says");
        }
    }

    /// Tell the user something about the agent itself: said, and in the chat.
    fn notice(&self, message: &AgentMessage<'_>) {
        let text = agent_text(self.config().language, message);
        self.handle.chat.push(AgentEntryKind::Notice, &text);
        self.say(&text, false);
    }

    /// A command of the agent, as the user's key or the menu asked for it.
    async fn command(&mut self, id: &str) {
        let config = self.config();
        match id {
            "agent.chat" if !config.settings.enabled => self.say(&agent_text(config.language, &AgentMessage::Disabled), true),
            "agent.chat" => self.open_chat().await,
            "agent.stop" => self.stop(true),
            "agent.new" => self.new_conversation(),
            "agent.say-last" => match self.handle.chat.last_answer() {
                Some(answer) => self.say(&answer, true),
                None => self.say(&agent_text(config.language, &AgentMessage::NoAnswerYet), true),
            },
            other => tracing::debug!(command = other, "no command of the agent"),
        }
    }

    /// Open the chat (its key, Auri's menu), with the conversation of the application the user is in.
    async fn open_chat(&mut self) {
        self.follow_application().await;
        if self.core.send(AgentAsk::Open("agent-chat".into())).await.is_err() {
            tracing::debug!("the state owner is gone: the chat is not opened");
        }
    }

    /// The chat is opened: it shows the conversation of the application
    /// the user is in, an empty one in an application it was not used in
    /// yet. Not while a task is worked on: the chat shows that task.
    async fn follow_application(&mut self) {
        if !self.config().settings.per_application || self.running.is_some() {
            return;
        }
        let (reply, answer) = oneshot::channel();
        if self.core.send(AgentAsk::Application(reply)).await.is_err() {
            return;
        }
        if let Ok(Some(application)) = answer.await {
            self.apps.come_to(application, &mut self.conversation, &self.handle.chat);
        }
    }

    /// Stop what is worked on. That it stopped is said when the task has ended.
    fn stop(&mut self, tell: bool) {
        match &self.running {
            Some(running) => running.cancel.cancel(),
            None if tell => self.say(&agent_text(self.config().language, &AgentMessage::NothingToStop), true),
            None => {}
        }
    }

    fn new_conversation(&mut self) {
        // A task under way is told to stop. It may be in the middle of a step: until it has
        // ended no other is started, so that two never act at once.
        if let Some(running) = &mut self.running {
            running.cancel.cancel();
            running.forgotten = true;
        }
        self.conversation = Conversation::default();
        self.handle.chat.reset();
        self.handle.chat.working(self.running.is_some());
        self.say(&agent_text(self.config().language, &AgentMessage::NewConversation), true);
    }

    /// What the user wrote: a task is started with it.
    async fn start(&mut self, text: String) {
        let text: String = text.trim().chars().take(MOST_REQUEST).collect();
        if text.is_empty() {
            return;
        }
        let config = self.config();
        if !config.settings.enabled {
            return self.notice(&AgentMessage::Disabled);
        }
        if self.running.is_some() {
            return self.notice(&AgentMessage::StillWorking);
        }
        let settings = &config.settings;
        let provider = provider_of(settings);
        let key = match self.handle.key(provider, true).await {
            Some(key) => key,
            None if provider.needs_key() => return self.notice(&AgentMessage::NoKey { provider: provider.name() }),
            None => String::new(),
        };
        let local = provider == Provider::Ollama;
        let abilities =
            Abilities { recognize: self.recognizer.is_some(), screenshots: settings.screenshots && self.display.is_some(), pointer: self.pointer };
        let instructions = Instructions {
            language: match config.language {
                Language::English => "English",
                Language::Turkish => "Turkish",
            },
            recognize: abilities.recognize,
            screenshots: abilities.screenshots,
            pointer: abilities.pointer,
            extra: settings.instructions.as_deref().unwrap_or_default(),
        };
        let context = if local { settings.ollama_context } else { 0 };
        let with = auri_agent::Settings {
            model: model_of(settings, provider),
            system: system(&instructions),
            effort: match settings.effort.as_str() {
                "low" | "medium" | "high" => Effort::from_key(&settings.effort),
                _ => provider.chosen_effort(),
            },
            permission: Permission::from_key(&settings.permission),
            abilities,
            most_steps: usize::from(settings.max_steps),
            per_page: if local { PER_PAGE_LOCAL } else { PER_PAGE },
            budget: provider.conversation_budget(context),
            max_tokens: if local { MAX_TOKENS_LOCAL } else { MAX_TOKENS },
            context,
        };
        let model =
            Remote::new(provider, &address_of(settings, provider), key, Duration::from_secs(u64::from(settings.timeout)), Arc::new(Network::new()));
        let mut host = ScreenHost::new(
            self.core.clone(),
            self.handle.chat.clone(),
            crate::agent_host::Means {
                display: self.display.clone(),
                recognizer: self.recognizer.clone(),
                language: config.language,
                ocr_language: config.ocr_language.clone(),
                speak_steps: settings.speak_steps,
            },
        );
        self.handle.chat.push(AgentEntryKind::User, &text);
        self.handle.chat.working(true);
        self.say(&agent_text(config.language, &AgentMessage::Working), false);
        let cancel = Cancel::new();
        let before = self.conversation.clone();
        let (stopper, mut conversation) = (cancel.clone(), std::mem::take(&mut self.conversation));
        let task = tokio::spawn(async move {
            let outcome = auri_agent::run(With { host: &mut host, model: &model, cancel: &stopper }, &with, &mut conversation, &text).await;
            (conversation, outcome)
        });
        self.running = Some(Running { task, cancel, provider, before, forgotten: false });
    }

    /// The task ended: what came of it is said and put in the chat.
    fn finished(&mut self, done: Option<(Conversation, Outcome)>) {
        let Some(running) = self.running.take() else { return };
        let config = self.config();
        self.handle.chat.working(false);
        if running.forgotten {
            return;
        }
        // A task that broke down leaves the conversation as it was before it.
        let Some((conversation, outcome)) = done else {
            tracing::error!("the agent's task broke down");
            self.conversation = running.before;
            return self.notice(&AgentMessage::Failed { why: AgentFailure::Answer, detail: "" });
        };
        self.conversation = conversation;
        tracing::debug!(usage = ?self.conversation.usage, "a task of the agent ended");
        let message = match outcome {
            // The model ended its turn with nothing: the user hears that the task is over.
            Outcome::Answer(answer) if answer.trim().is_empty() => AgentMessage::NoAnswer,
            Outcome::Answer(answer) => {
                self.handle.chat.answered(&answer);
                self.say(&answer, false);
                if config.settings.chat_returns && self.core.try_send(AgentAsk::Open("agent-chat".into())).is_err() {
                    tracing::debug!("the state owner had no room to bring the chat back");
                }
                return;
            }
            Outcome::Failed(error) => {
                let text = failure(config.language, running.provider, &error);
                self.handle.chat.push(AgentEntryKind::Notice, &text);
                return self.say(&text, false);
            }
            Outcome::Stopped => AgentMessage::Stopped,
            Outcome::Blocked(Blocked::Locked) => AgentMessage::Locked,
            Outcome::Blocked(Blocked::Asleep) => AgentMessage::Asleep,
            Outcome::Blocked(Blocked::Own) => AgentMessage::OwnWindow,
            Outcome::Refused(_) => AgentMessage::Declined,
            Outcome::CutShort => AgentMessage::CutShort,
            Outcome::StepLimit => AgentMessage::StepLimit,
            Outcome::Stuck => AgentMessage::Stuck,
        };
        self.notice(&message);
    }
}
