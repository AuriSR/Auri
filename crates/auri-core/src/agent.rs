//! Auri Agent in the state owner (docs/developer/agent.md). The agent itself, the model
//! it asks and the conversation are kept by a task of their own (in the
//! `auri` program). The state owner does for it what only it can: it tells
//! which window is in front and what objects it shows, it acts on an object,
//! types, and runs a command of Auri; and it says what the agent tells the
//! user, which is then in the output log as everything else Auri says.
//!
//! Nothing is told and nothing is done behind a lock screen or in an
//! application that is in sleep mode. Looking at a window takes long: it is
//! done beside the state owner, which goes on serving the user meanwhile.

use super::addons::{kebab, STATES};
use super::*;
use auri_ax::{AxResult, PointerAction, Protection, Role, State};
use tokio::sync::oneshot;

#[path = "agent_types.rs"]
mod types;
pub use types::*;
#[path = "agent_keys.rs"]
mod keys;
use keys::{key_writes, keys_as_auri_names};

/// How many requests of the agent may wait for the state owner.
pub const AGENT_ASKS: usize = 64;
/// How much of an object's text the agent is given when it asks for all of it.
const MOST_TEXT: i32 = 12_000;
/// How many characters are typed for the agent at once.
const MOST_TYPED: usize = 4000;
/// How many times a key is pressed for the agent at once.
const MOST_PRESSES: u8 = 30;
/// How many commands one answer names.
const MOST_COMMANDS: usize = 30;
/// Commands the agent never runs: what ends Auri or silences it for the
/// application in front, the curtain, its own commands, what connects this
/// computer to another, and the keys of the Resource Monitor, which would
/// take the letters the user types next. Each of its reports is a command too.
const NOT_FOR_THE_AGENT: [&str; 6] = ["auri.quit", "auri.restart", "auri.restart-debug", "app.sleep", "screen-curtain.toggle", "resources.layer"];
const NOT_FOR_THE_AGENT_FAMILIES: [&str; 3] = ["agent.", "remote.", "addons."];

/// The value of an object as the agent is told it.
fn value_of(value: &auri_ax::Value) -> String {
    match value.text.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() => text.to_string(),
        _ => format!("{}", value.current),
    }
}

/// An object the walk found, as the agent is told of it.
fn object_of(seen: review::Seen, focus: Option<&NodeId>) -> AgentObject {
    let o = seen.outline;
    let name = o.name.split_whitespace().collect::<Vec<_>>().join(" ");
    // A field that shows only what stands for hidden characters holds a secret, whatever it calls itself.
    let masked = seen.text.as_deref().is_some_and(|text| matches!(auri_text::classify(text, false), auri_text::Content::Masked(_)));
    let secret = o.role == Role::PasswordEntry || masked;
    let text = seen.text.map(|text| text.trim().to_string()).filter(|text| !text.is_empty() && *text != name);
    let value = match (secret, text) {
        (true, _) => None,
        (false, Some(text)) => Some(text),
        (false, None) => o.value.as_ref().map(value_of),
    };
    AgentObject {
        focused: focus == Some(&o.node) || o.states.contains(State::Focused),
        depth: seen.depth,
        role: kebab(&format!("{:?}", o.role)),
        name,
        value,
        states: STATES.iter().filter(|(state, _)| o.states.contains(*state)).map(|(_, word)| (*word).to_string()).collect(),
        secret,
        rect: o.rect,
        node: o.node,
    }
}

/// True when the agent may run the command `id`: also asked by the
/// keyboard, before a key pressed for the agent runs a command of Auri.
pub fn agent_runs(id: &str) -> bool {
    crate::lookup_command(id).is_some() && !NOT_FOR_THE_AGENT.contains(&id) && !NOT_FOR_THE_AGENT_FAMILIES.iter().any(|family| id.starts_with(family))
}

/// The commands the agent may run that hold every word of `query`.
fn agent_commands(query: &str) -> Vec<(String, String, String)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    crate::commands::COMMANDS
        .iter()
        .filter(|c| agent_runs(c.id))
        .filter(|c| {
            let all = format!("{} {} {}", c.id, c.name, c.description).to_lowercase();
            words.iter().all(|word| all.contains(word.as_str()))
        })
        .take(MOST_COMMANDS)
        .map(|c| (c.id.to_string(), c.name.to_string(), c.description.to_string()))
        .collect()
}

impl<P: Provider> Core<P> {
    /// Attach the agent's task: where its commands go, and where what it asks comes from.
    pub fn with_agent(mut self, requests: mpsc::UnboundedSender<AgentRequest>, asks: mpsc::Receiver<AgentAsk>) -> Self {
        self.agent = Some(requests);
        self.agent_asks = Some(asks);
        self
    }

    /// A command of the agent, for its task.
    pub(super) fn agent_command(&mut self, id: &str, at: Instant) {
        match &self.agent {
            Some(tx) if tx.send(AgentRequest::Command(id.to_string())).is_ok() => {}
            _ => self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)),
        }
    }

    /// Why nothing of the screen is for the agent now, if so.
    fn agent_blocked(&self) -> Option<AgentBlocked> {
        if self.lock.up {
            Some(AgentBlocked::Locked)
        } else if self.focus_asleep() {
            Some(AgentBlocked::Asleep)
        } else {
            None
        }
    }

    /// Whether `node` may be read or acted on for the agent now; why not, in English.
    fn agent_may(&self, node: &NodeId) -> Result<(), String> {
        match self.agent_blocked() {
            Some(AgentBlocked::Locked) => Err("The screen is locked.".into()),
            Some(AgentBlocked::Asleep) => Err("The application is in sleep mode.".into()),
            None if self.asleep.contains(&node.app) => Err("The application is in sleep mode.".into()),
            None => Ok(()),
        }
    }

    /// The window in front and the name of its application; `None` when
    /// none that tells a screen reader anything is.
    async fn agent_front(&mut self) -> Result<Option<(NodeId, String)>, AgentBlocked> {
        if let Some(blocked) = self.agent_blocked() {
            return Err(blocked);
        }
        // A window that tells a screen reader nothing is in front: the window that was active before it is not.
        if self.plain_window.is_some() {
            return Ok(None);
        }
        let window = match self.provider.active_window().await.ok().flatten() {
            Some(window) => Some(window),
            None => self.window_title.as_ref().map(|(window, _)| window.clone()),
        };
        let Some(window) = window else { return Ok(None) };
        if self.asleep.contains(&window.app) {
            return Err(AgentBlocked::Asleep);
        }
        let application = self.provider.application_name(&window).await.unwrap_or_default();
        Ok(Some((window, application)))
    }

    /// The application the user is in: the one of the window in front, and
    /// with one of Auri's own windows in front the one before it.
    async fn agent_application(&mut self) -> Option<AgentApplication> {
        // A window that tells nothing was told apart when it came to the front.
        if self.plain_window.is_none() {
            if let Ok(Some((_, application))) = self.agent_front().await {
                if application != pronounce::INTERFACE {
                    self.agent_application = Some(AgentApplication::Named(application.trim().to_string()));
                }
            }
        }
        self.agent_application.clone()
    }

    /// The window in front, looked at beside the state owner.
    async fn agent_look(&mut self, reply: oneshot::Sender<Result<AgentWindow, AgentBlocked>>) {
        let (window, application) = match self.agent_front().await {
            Ok(Some(front)) => front,
            Ok(None) => {
                let plain = self.plain_window.as_ref().map(|(_, title)| title.clone());
                let window = self.plain_window.as_ref().map(|(id, _)| AgentWindowId::Plain(*id));
                let _ = reply.send(Ok(AgentWindow { window, none: true, plain: plain.is_some(), title: plain.unwrap_or_default(), ..Default::default() }));
                return;
            }
            Err(blocked) => {
                let _ = reply.send(Err(blocked));
                return;
            }
        };
        if application == pronounce::INTERFACE {
            let _ = reply.send(Ok(AgentWindow { own: true, ..Default::default() }));
            return;
        }
        let focus = self.tracker.focus.clone();
        let provider = self.provider.clone();
        tokio::spawn(async move {
            let answer = match review::objects(&*provider, &window).await {
                Ok(sight) => {
                    let title = provider.snapshot(&window).await.map(|s| s.name.trim().to_string()).unwrap_or_default();
                    AgentWindow {
                        window: Some(AgentWindowId::Accessible(window)),
                        application,
                        title,
                        size: sight.rect.map(|r| (r.width, r.height)),
                        partial: sight.partial,
                        objects: sight.objects.into_iter().map(|seen| object_of(seen, focus.as_ref())).collect(),
                        own: false,
                        none: false,
                        plain: false,
                    }
                }
                // A window that went away, or an application that does not answer: nothing is known of it.
                Err(_) => AgentWindow { application, none: true, ..Default::default() },
            };
            let _ = reply.send(Ok(answer));
        });
    }

    /// All the text of an object. Nothing of a field made for passwords,
    /// and nothing of one that shows only the characters that stand for hidden ones.
    async fn agent_text(&mut self, node: &NodeId, from: usize) -> Result<String, String> {
        self.agent_may(node)?;
        let gone = || "The object is not there any more.".to_string();
        let subject = self.provider.snapshot(node).await.map_err(|_| gone())?;
        if subject.protection == Protection::Protected || subject.role == Some(Role::PasswordEntry) {
            return Err("This is a password field: what it holds is never read.".into());
        }
        // As much as is given at once and a character more, which says that the text goes on.
        let start = i32::try_from(from).unwrap_or(i32::MAX);
        let text = match self.provider.text_state(node).await {
            Ok(state) if state.length > start => {
                self.provider.text_range(node, start, state.length.min(start.saturating_add(MOST_TEXT + 1))).await.map_err(|_| gone())?
            }
            Ok(_) => String::new(),
            // No text of its own: what is read of it in a document, the objects inside it with it.
            Err(_) => self.provider.reading_text(node).await.unwrap_or_default().chars().skip(from).take(MOST_TEXT as usize + 1).collect(),
        };
        if subject.protection != Protection::None && matches!(auri_text::classify(&text, false), auri_text::Content::Masked(_)) {
            return Err("This field hides what it holds: it is never read.".into());
        }
        Ok(if text.trim().is_empty() && from == 0 { subject.name.trim().to_string() } else { text })
    }

    /// What has the focus, for the agent: its name, and whether it is a
    /// password field (or shows only the characters that stand for hidden ones).
    async fn agent_focus(&mut self) -> Option<AgentFocus> {
        let focus = self.tracker.focus.clone()?;
        let subject = self.provider.snapshot(&focus).await.ok()?;
        let mut secret = subject.protection == Protection::Protected || subject.role == Some(Role::PasswordEntry);
        if !secret && subject.protection != Protection::None {
            let shown = match self.provider.text_state(&focus).await {
                Ok(state) if state.length > 0 => self.provider.text_range(&focus, 0, state.length.min(64)).await.unwrap_or_default(),
                _ => String::new(),
            };
            secret = matches!(auri_text::classify(&shown, false), auri_text::Content::Masked(_));
        }
        Some(AgentFocus { name: subject.name.split_whitespace().collect::<Vec<_>>().join(" "), secret })
    }

    /// Whether the focus is in `node`: on it, or on an object inside it (the text of a field).
    async fn agent_focus_in(&mut self, node: &NodeId) -> bool {
        let Some(focus) = self.tracker.focus.clone() else { return false };
        focus == *node || self.provider.ancestors(&focus).await.is_ok_and(|above| above.iter().any(|one| one.node.as_ref() == Some(node)))
    }

    /// What is done for the agent is done in the window it looked at, while
    /// that one is in front, and never in a window of Auri's own.
    async fn agent_in_window(&mut self, looked_at: Option<&AgentWindowId>) -> Result<(), String> {
        let front = match self.agent_front().await {
            Err(AgentBlocked::Locked) => return Err("The screen is locked.".into()),
            Err(AgentBlocked::Asleep) => return Err("The application is in sleep mode.".into()),
            Ok(Some((_, application))) if application == pronounce::INTERFACE => {
                return Err("Not done: one of Auri's own windows is in front, and nothing is done in those.".into());
            }
            Ok(Some((window, _))) => Some(AgentWindowId::Accessible(window)),
            // One that tells a screen reader nothing is known by the window system's number for it.
            Ok(None) => self.plain_window.as_ref().map(|(id, _)| AgentWindowId::Plain(*id)),
        };
        if front.as_ref() != looked_at {
            return Err("Not done: another window is in front than the one that was looked at. Look at what is in front now, then go on.".into());
        }
        Ok(())
    }

    /// Typing for the agent goes into a password field only with the user's word (`allowed`).
    async fn agent_types(&mut self, allowed: bool) -> Result<(), String> {
        if !allowed && self.agent_focus().await.is_some_and(|focus| focus.secret) {
            return Err("Not typed: a password field has the focus, and nothing is typed into one without the user's word. Ask for the step again: the user is then asked.".into());
        }
        Ok(())
    }

    /// Do what the agent asks; why it was not done, in English for the model.
    async fn agent_act(&mut self, act: AgentAct) -> Result<(), String> {
        let refused = |done: AxResult<bool>, what: &str| match done {
            Ok(true) => Ok(()),
            Ok(false) => Err(format!("The application refused to {what} this object.")),
            Err(AxError::Unresponsive) => Err("The application does not answer.".into()),
            Err(_) => Err("The object is not there any more.".to_string()),
        };
        match act {
            AgentAct::Activate(node) => {
                self.agent_may(&node)?;
                refused(self.provider.activate(&node).await, "activate")
            }
            AgentAct::Focus(node) => {
                self.agent_may(&node)?;
                refused(self.provider.grab_focus(&node).await, "focus")
            }
            AgentAct::Click { node, right, double } => {
                self.agent_may(&node)?;
                if !self.may_point() {
                    return Err("The pointer cannot be used in this session.".into());
                }
                let rect = self.provider.location(&node).await.ok().flatten().filter(|r| r.width > 0 && r.height > 0);
                let Some(rect) = rect else { return Err("The application does not say where this object is.".into()) };
                let (x, y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
                let action = if right { PointerAction::RightClick } else { PointerAction::LeftClick };
                refused(self.point(&node, x, y, action).await, "be clicked at")?;
                if double && !right {
                    refused(self.point(&node, x, y, action).await, "be clicked at")?;
                }
                Ok(())
            }
            AgentAct::Type { text, secret } => {
                self.agent_unblocked()?;
                self.agent_types(secret).await?;
                let text: String = text.chars().take(MOST_TYPED).collect();
                if text.is_empty() {
                    return Err("There is nothing to type.".into());
                }
                if self.types(Typing::Text(text.clone())) {
                    return Ok(());
                }
                // A character no key of the layout types, or no keyboard to type with: put into the text that has the focus, as the application's own editing would.
                let no_way = "The text could not be typed: the keyboard layout has no key for some of its characters, and what has the focus takes no text another way.";
                let Some(focus) = self.tracker.focus.clone() else { return Err("The text could not be typed: nothing has the focus.".into()) };
                let state = self.provider.text_state(&focus).await.ok();
                let mut at = state.map_or(0, |state| state.caret);
                // What is selected goes, as it goes when a key is typed over it.
                if let Some((start, end)) = state.and_then(|state| state.selection).filter(|(start, end)| end > start) {
                    if !matches!(self.provider.delete_text(&focus, start, end).await, Ok(true)) {
                        return Err(no_way.into());
                    }
                    at = start;
                }
                match self.provider.insert_text(&focus, at, &text).await {
                    Ok(true) => Ok(()),
                    _ => Err(no_way.into()),
                }
            }
            AgentAct::Key { keys, times, secret } => {
                self.agent_unblocked()?;
                let Some((modifiers, key)) = addons::keys_of(&keys_as_auri_names(&keys)) else {
                    return Err(format!("\"{keys}\" is no key that can be pressed. Write it like control+s, alt+f4, enter, tab, down."));
                };
                // A character, a space and what is pasted are written into what has the focus.
                if key_writes(&modifiers, &key) {
                    self.agent_types(secret).await?;
                }
                for _ in 0..times.clamp(1, MOST_PRESSES) {
                    let pressed = self.types(Typing::AgentKey { key: key.clone(), modifiers: modifiers.clone() });
                    if !pressed {
                        return Err(format!("The key \"{keys}\" could not be pressed."));
                    }
                }
                Ok(())
            }
            AgentAct::Pointer => {
                self.agent_unblocked()?;
                if !self.may_point() {
                    return Err("The pointer cannot be used in this session.".into());
                }
                self.pointer_own(false);
                Ok(())
            }
            // Run where it does not hold the state owner's answer back: see `on_agent_ask`.
            AgentAct::Command(_) => Ok(()),
        }
    }

    fn agent_unblocked(&self) -> Result<(), String> {
        match self.agent_blocked() {
            Some(AgentBlocked::Locked) => Err("The screen is locked.".into()),
            Some(AgentBlocked::Asleep) => Err("The application is in sleep mode.".into()),
            None => Ok(()),
        }
    }

    /// What the agent's task asks. False when a command it ran ends Auri (none it may run does).
    pub(super) async fn on_agent_ask(&mut self, ask: AgentAsk) -> bool {
        match ask {
            AgentAsk::Look(reply) => self.agent_look(reply).await,
            AgentAsk::Front(reply) => {
                let front = self.agent_front().await;
                let _ = reply.send(front.map(|front| front.is_some_and(|(_, application)| application == pronounce::INTERFACE)));
            }
            AgentAsk::Text { node, from, reply } => {
                let _ = reply.send(self.agent_text(&node, from).await);
            }
            AgentAsk::Focused(reply) => {
                let focus = if self.agent_blocked().is_some() { None } else { self.agent_focus().await };
                let _ = reply.send(focus);
            }
            AgentAsk::FocusIn { node, reply } => {
                let _ = reply.send(self.agent_blocked().is_none() && self.agent_focus_in(&node).await);
            }
            AgentAsk::Where { node, reply } => {
                let place = match self.agent_may(&node) {
                    Ok(()) => self.provider.location(&node).await.ok().flatten().filter(|rect| rect.width > 0 && rect.height > 0),
                    Err(_) => None,
                };
                let _ = reply.send(place);
            }
            // A command acts where Auri is (the object with the focus, a cursor): in the window looked at, as every step.
            AgentAsk::Act { act: AgentAct::Command(id), window, reply } => {
                let allowed = match self.agent_in_window(window.as_ref()).await {
                    Ok(()) if agent_runs(&id) => Ok(()),
                    Ok(()) => Err(format!("\"{id}\" is no command the agent can run. Look for one with auri_commands.")),
                    Err(why) => Err(why),
                };
                let run = allowed.is_ok();
                let _ = reply.send(allowed);
                if run {
                    return self.run_command(&id, 1, Instant::now()).await;
                }
            }
            AgentAsk::Act { act, window, reply } => {
                let done = match self.agent_in_window(window.as_ref()).await {
                    Ok(()) => self.agent_act(act).await,
                    Err(why) => Err(why),
                };
                let _ = reply.send(done);
            }
            AgentAsk::Commands { query, reply } => {
                let _ = reply.send(agent_commands(&query));
            }
            AgentAsk::Say { text, interrupt } => {
                let priority = if interrupt { Priority::Interrupt } else { Priority::Normal };
                self.say_message(&text, priority, false);
            }
            AgentAsk::Application(reply) => {
                let _ = reply.send(self.agent_application().await);
            }
            AgentAsk::Open(what) => {
                if !self.interface.as_ref().is_some_and(|open| open(&what)) {
                    tracing::warn!(what, "a window of the agent could not be opened");
                }
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "agent_tests.rs"]
mod tests;
