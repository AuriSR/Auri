//! What the model's tools are done with in Auri: the state owner reads
//! the window in front and acts in it; pictures of the window, recognized
//! text and clicks at a point are done on the X display, for windows that
//! tell a screen reader nothing.
//!
//! A picture is at most so large (see `agent_screen::scale_of`): the points
//! the model is told, and the points it names, are points of the picture,
//! made points of the window here.

use crate::agent_chat::Chat;
use crate::agent_screen::{self as on_screen, lines_of, FrontWindow};
use auri_agent::{Action, Blocked, Button, Element, Focused, Host, Image, Line, Pending, Place, Reason, Screen, Shot, Verdict};
use auri_ax::{NodeId, Rect};
use auri_core::{AgentAct, AgentAsk, AgentBlocked, AgentObject, AgentWindow, AgentWindowId, RecognitionError, Recognizer, ScreenArea};
use auri_i18n::{agent_approval, agent_text, AgentMessage, AgentStep, Language};
use auri_protocol::{AgentAnswer, AgentEntryKind, AgentQuestion};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{sleep, Instant};

/// How long one of Auri's own windows may stay in front (the chat that
/// closes, a question that was answered) before the task gives up.
const OWN_WAIT: Duration = Duration::from_secs(4);
const OWN_LOOK: Duration = Duration::from_millis(120);
/// How often a window is looked for again when none is in front: the
/// desktop takes a moment to bring the window behind a closed one forward.
const NONE_TRIES: usize = 4;
const NONE_LOOK: Duration = Duration::from_millis(200);
/// How long a window is left alone after a step before it is read again.
const SETTLE: Duration = Duration::from_millis(400);
/// Between the focus being asked into a field and looking whether it came;
/// how many times it is looked for (the application tells of it a moment later).
const AFTER_FOCUS: Duration = Duration::from_millis(150);
const FOCUS_LOOKS: usize = 4;
const AFTER_KEY: Duration = Duration::from_millis(60);
/// How long a question waits for the user's word.
const QUESTION_WAIT: Duration = Duration::from_secs(600);
/// How many commands' worth of text one answer holds.
const MOST_COMMANDS_TEXT: usize = 6000;

/// What the tools are done with besides the state owner.
pub(crate) struct Means {
    pub front: Option<Arc<dyn FrontWindow>>,
    pub recognizer: Option<Arc<dyn Recognizer>>,
    pub language: Language,
    pub ocr_language: String,
    pub speak_steps: bool,
}

pub(crate) struct ScreenHost {
    core: mpsc::Sender<AgentAsk>,
    chat: Arc<Chat>,
    means: Means,
    /// The conversation the task is of: what it tells is for no other.
    of: u64,
    /// The window read last (`None`: none was in front), and its objects.
    window: Option<AgentWindowId>,
    objects: Vec<AgentObject>,
    /// How many pixels of the window one pixel of its picture is.
    scale: f64,
}

/// Takes the question out of the chat when it waits no more, also when
/// the task that asked it is stopped.
struct Asked<'a> {
    chat: &'a Chat,
    id: u64,
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        self.chat.asked_no_more(self.id);
    }
}

fn blocked(why: AgentBlocked) -> Blocked {
    match why {
        AgentBlocked::Locked => Blocked::Locked,
        AgentBlocked::Asleep => Blocked::Asleep,
    }
}

fn blocked_words(why: Blocked) -> String {
    match why {
        Blocked::Locked => "The screen is locked.",
        Blocked::Asleep => "The application in front is in sleep mode.",
        Blocked::Own => "One of Auri's own windows is in front.",
    }
    .to_string()
}

/// An object as the list has it.
fn element(object: &AgentObject) -> Element {
    Element {
        depth: u8::try_from(object.depth).unwrap_or(u8::MAX),
        role: object.role.clone(),
        name: object.name.clone(),
        value: object.value.clone(),
        description: String::new(),
        states: object.states.clone(),
        secret: object.secret,
    }
}

/// An object as a result names it: `"OK" (button)`.
fn named(object: &AgentObject) -> String {
    format!("\"{}\" ({})", auri_agent::screen::tame(&object.name, 80), object.role)
}

impl ScreenHost {
    pub(crate) fn new(core: mpsc::Sender<AgentAsk>, chat: Arc<Chat>, means: Means) -> ScreenHost {
        let of = chat.conversation();
        ScreenHost { core, chat, means, of, window: None, objects: Vec::new(), scale: 1.0 }
    }

    /// Ask the state owner; `None` when it is gone (Auri exits).
    async fn ask_core<T>(&self, ask: impl FnOnce(oneshot::Sender<T>) -> AgentAsk) -> Option<T> {
        let (reply, answer) = oneshot::channel();
        self.core.send(ask(reply)).await.ok()?;
        answer.await.ok()
    }

    /// Done only while the window read last is still in front: the state owner sees to that.
    async fn do_act(&self, act: AgentAct) -> Result<(), String> {
        let window = self.window.clone();
        self.ask_core(|reply| AgentAsk::Act { act, window, reply }).await.unwrap_or_else(|| Err("Auri is ending.".into()))
    }

    /// Whether the focus came into the object, looked for until the application told of it.
    async fn focus_came(&self, node: &NodeId) -> bool {
        for _ in 0..FOCUS_LOOKS {
            sleep(AFTER_FOCUS).await;
            if self.ask_core(|reply| AgentAsk::FocusIn { node: node.clone(), reply }).await == Some(true) {
                return true;
            }
        }
        false
    }

    /// Wait until none of Auri's own windows is in front.
    async fn leave_own(&self) -> Result<(), Blocked> {
        let until = Instant::now() + OWN_WAIT;
        loop {
            match self.ask_core(AgentAsk::Front).await {
                None => return Err(Blocked::Locked),
                Some(Err(why)) => return Err(blocked(why)),
                Some(Ok(false)) => return Ok(()),
                Some(Ok(true)) if Instant::now() >= until => return Err(Blocked::Own),
                Some(Ok(true)) => sleep(OWN_LOOK).await,
            }
        }
    }

    async fn look(&self) -> Result<AgentWindow, Blocked> {
        match self.ask_core(AgentAsk::Look).await {
            None => Err(Blocked::Locked),
            Some(Err(why)) => Err(blocked(why)),
            // The window was read beside the state owner: a lock screen that came up or sleep mode
            // turned on meanwhile keeps what was read from the model, as it would have before.
            Some(Ok(window)) => match self.ask_core(AgentAsk::Front).await {
                None => Err(Blocked::Locked),
                Some(Err(why)) => Err(blocked(why)),
                Some(Ok(_)) => Ok(window),
            },
        }
    }

    /// The active window as the desktop tells it.
    async fn window_in_front(&self) -> Option<on_screen::Front> {
        self.means.front.as_ref()?.front().await
    }

    fn object(&self, at: usize) -> Result<&AgentObject, String> {
        self.objects.get(at).ok_or_else(|| "There is no object with this number in the list read last.".to_string())
    }

    /// A point of the picture as a point of the window.
    fn in_window(&self, x: i32, y: i32) -> (i32, i32) {
        ((f64::from(x) * self.scale).round() as i32, (f64::from(y) * self.scale).round() as i32)
    }

    /// Click at a point of the window on the screen.
    async fn click_at(&self, x: i32, y: i32, right: bool, double: bool) -> Result<(), String> {
        let Some(window) = self.means.front.clone() else { return Err("The pointer cannot be used in this session.".into()) };
        // The state owner says whether the agent may, and takes what comes back of the pointer as Auri's own.
        self.do_act(AgentAct::Pointer).await?;
        window.click(x, y, right, double).await.then_some(()).ok_or_else(|| "The point is outside the window, or the click could not be made.".to_string())
    }

    /// Whether the screen may be pictured or recognized now; why not, for the model.
    async fn may_see(&self) -> Result<(), String> {
        match self.ask_core(AgentAsk::Front).await {
            None => Err("Auri is ending.".into()),
            Some(Err(why)) => Err(blocked_words(blocked(why))),
            Some(Ok(true)) => Err(blocked_words(Blocked::Own)),
            Some(Ok(false)) => Ok(()),
        }
    }

    /// The languages text is recognized in: the one set; without one, Auri's
    /// own and English, as far as Tesseract has them.
    async fn ocr_language(&self, recognizer: &Arc<dyn Recognizer>) -> String {
        let set = self.means.ocr_language.trim();
        if !set.is_empty() {
            return set.to_string();
        }
        let installed = recognizer.languages().await;
        let own = self.means.language.tesseract();
        let has = |code: &str| installed.iter().any(|l| l == code);
        match (has(own), has("eng")) {
            (true, true) if own != "eng" => format!("{own}+eng"),
            (true, _) => own.to_string(),
            (false, _) => installed.first().cloned().unwrap_or_else(|| own.to_string()),
        }
    }

    /// Put a question to the user in Auri's question window, and wait for the answer.
    async fn question(&self, question: AgentQuestion) -> Option<AgentAnswer> {
        let (reply, answer) = oneshot::channel();
        let asked = Asked { chat: &self.chat, id: self.chat.ask(question, reply) };
        if self.core.send(AgentAsk::Open("agent-ask".into())).await.is_err() {
            return None;
        }
        let answered = tokio::time::timeout(QUESTION_WAIT, answer).await;
        drop(asked);
        match answered {
            Ok(Ok(answer)) => {
                // The question window closes: the window worked in comes back before anything is done in it.
                // Should it not, the state owner does not do the step: nothing is done in a window of Auri's.
                let _ = self.leave_own().await;
                Some(answer)
            }
            Ok(Err(_)) => None,
            Err(_) => {
                let text = agent_text(self.means.language, &AgentMessage::Unanswered);
                self.chat.push(AgentEntryKind::Notice, &text);
                None
            }
        }
    }

    /// The step that waits, as the user is asked about it.
    fn approval_text(&self, step: &Pending) -> String {
        // The object by its name, as the user knows it; one without a name by what it is.
        let target = match step.action.object().and_then(|at| self.objects.get(at)) {
            Some(object) if object.name.trim().is_empty() => object.role.clone(),
            Some(object) => format!("\"{}\"", auri_agent::screen::tame(&object.name, 80)),
            None => step.target.clone().unwrap_or_default(),
        };
        fn shown(secret: bool, text: &str) -> Option<&str> {
            (!secret).then_some(text)
        }
        let asked = match &step.action {
            Action::Activate { .. } => AgentStep::Activate { target: &target },
            Action::Focus { .. } => AgentStep::Focus { target: &target },
            Action::SetText { text: written, .. } => AgentStep::SetText { target: &target, text: shown(step.secret, written) },
            Action::TypeText { text: written } => AgentStep::TypeText { text: shown(step.secret, written) },
            Action::PressKey { keys, times } => AgentStep::PressKey { keys, times: *times },
            Action::Click { place: Place::Object(_), button, double } => {
                AgentStep::ClickObject { target: &target, right: *button == Button::Right, double: *double }
            }
            Action::Click { place: Place::Point(x, y), button, double } => {
                AgentStep::ClickPoint { x: *x, y: *y, right: *button == Button::Right, double: *double, text: step.target.as_deref() }
            }
            Action::RunCommand { command } => AgentStep::RunCommand { name: command },
        };
        // The model's own words about the step: kept short, they are not Auri's.
        agent_approval(self.means.language, &auri_agent::screen::tame(&step.note, 300), &asked)
    }
}

impl Host for ScreenHost {
    async fn screen(&mut self) -> Result<Screen, Blocked> {
        self.leave_own().await?;
        let mut window = self.look().await?;
        for _ in 0..NONE_TRIES {
            // A window that tells nothing is there at once; one that does may take a moment to say so.
            if !((window.none && !window.plain) || window.own) {
                break;
            }
            sleep(NONE_LOOK).await;
            window = self.look().await?;
        }
        if window.own {
            return Err(Blocked::Own);
        }
        let front = self.window_in_front().await;
        let size = match (&front, window.size) {
            (Some(front), _) if front.width > 0 && front.height > 0 => Some((front.width, front.height)),
            (_, Some((width, height))) if width > 0 && height > 0 => Some((width, height)),
            _ => None,
        };
        self.scale = size.map_or(1.0, |(width, height)| on_screen::scale_of(width, height));
        let title = match front {
            Some(front) if window.title.is_empty() => front.title,
            _ => window.title,
        };
        let scaled = |side: i32| (f64::from(side) / self.scale).floor().max(0.0) as u32;
        let screen = Screen {
            application: window.application,
            title,
            elements: window.objects.iter().map(element).collect(),
            focus: window.objects.iter().position(|o| o.focused),
            partial: window.partial,
            size: size.map(|(width, height)| (scaled(width), scaled(height))),
        };
        (self.window, self.objects) = (window.window, window.objects);
        Ok(screen)
    }

    async fn text_of(&mut self, object: usize, from: usize) -> Result<String, String> {
        let node = self.object(object)?.node.clone();
        self.ask_core(|reply| AgentAsk::Text { node, from, reply }).await.unwrap_or_else(|| Err("Auri is ending.".into()))
    }

    async fn focused(&mut self) -> Option<Focused> {
        let focus = self.ask_core(AgentAsk::Focused).await??;
        Some(Focused { name: focus.name, secret: focus.secret })
    }

    async fn recognize(&mut self) -> Result<Vec<Line>, String> {
        let Some(recognizer) = self.means.recognizer.clone() else { return Err("Text cannot be recognized in this session.".into()) };
        self.may_see().await?;
        let Some(front) = self.window_in_front().await.filter(|f| f.width > 0 && f.height > 0) else {
            return Err("The window in front was not found on the screen.".into());
        };
        self.scale = on_screen::scale_of(front.width, front.height);
        let language = self.ocr_language(&recognizer).await;
        let area = ScreenArea::ActiveWindow(Rect::new(0, 0, front.width, front.height));
        let found = recognizer.recognize(area, &language).await;
        // The user may have been asked for the picture and be elsewhere by now.
        self.may_see().await?;
        match found {
            // All of the screen, where nothing told the place of the window: what else is there is not for the model.
            Ok(found) if found.area != area => Err("The window in front was not found on the screen.".into()),
            Ok(found) => Ok(lines_of(&found.lines, self.scale)),
            Err(RecognitionError::NotInstalled) => Err("No text recognition is installed here (Tesseract).".into()),
            Err(RecognitionError::NoLanguage) => Err("Tesseract has no data for the recognition language.".into()),
            Err(RecognitionError::NotAllowed) => Err("The desktop did not allow a picture of the screen.".into()),
            Err(RecognitionError::Curtain) => Err("The Screen Curtain is on, and it hides the screen from pictures of it too.".into()),
            Err(RecognitionError::Failed) => Err("The text could not be recognized.".into()),
        }
    }

    async fn screenshot(&mut self) -> Result<Shot, String> {
        let Some(window) = self.means.front.clone() else { return Err("Pictures cannot be taken in this session.".into()) };
        self.may_see().await?;
        let Some(whole) = window.picture().await else { return Err("The window could not be pictured.".into()) };
        self.may_see().await?;
        let taken = tokio::task::spawn_blocking(move || {
            let scale = on_screen::scale_of(whole.width as i32, whole.height as i32);
            let small = on_screen::smaller(&whole, scale);
            Some((Image::png(small.width, small.height, &small.rgb)?, small.width, small.height, scale))
        })
        .await
        .ok()
        .flatten();
        let Some((image, width, height, scale)) = taken else { return Err("The window could not be pictured.".into()) };
        self.scale = scale;
        Ok(Shot { image, width, height })
    }

    async fn act(&mut self, action: &Action, secret: bool) -> Result<String, String> {
        match action {
            Action::Activate { object } => {
                let object = self.object(*object)?.clone();
                self.do_act(AgentAct::Activate(object.node.clone())).await?;
                Ok(format!("Activated {}.", named(&object)))
            }
            Action::Focus { object } => {
                let object = self.object(*object)?.clone();
                self.do_act(AgentAct::Focus(object.node.clone())).await?;
                Ok(format!("{} has the focus.", named(&object)))
            }
            Action::SetText { object, text } => {
                let object = self.object(*object)?.clone();
                // The focus is asked for; an application that refuses, or says yes and leaves it where it was, is
                // clicked into. What is typed goes to what has the focus: nothing is typed before it is there.
                let mut there = self.do_act(AgentAct::Focus(object.node.clone())).await.is_ok() && self.focus_came(&object.node).await;
                if !there {
                    let clicked = self.do_act(AgentAct::Click { node: object.node.clone(), right: false, double: false }).await;
                    there = clicked.is_ok() && self.focus_came(&object.node).await;
                }
                if !there {
                    return Err(format!("{} could not be given the focus: nothing was written.", named(&object)));
                }
                // What it holds is selected, so that what is typed takes its place. Not in a terminal, where Control+A is another key.
                if object.role != "terminal" {
                    self.do_act(AgentAct::Key { keys: "control+a".into(), times: 1, secret }).await?;
                    sleep(AFTER_KEY).await;
                }
                if text.is_empty() {
                    self.do_act(AgentAct::Key { keys: "delete".into(), times: 1, secret }).await?;
                } else {
                    self.do_act(AgentAct::Type { text: text.clone(), secret }).await?;
                }
                Ok(format!("The text was written into {}.", named(&object)))
            }
            Action::TypeText { text } => {
                self.do_act(AgentAct::Type { text: text.clone(), secret }).await?;
                Ok("The text was typed.".into())
            }
            Action::PressKey { keys, times } => {
                self.do_act(AgentAct::Key { keys: keys.clone(), times: *times, secret }).await?;
                Ok(if *times > 1 { format!("Pressed {keys} {times} times.") } else { format!("Pressed {keys}.") })
            }
            Action::Click { place: Place::Object(object), button, double } => {
                let object = self.object(*object)?.clone();
                let right = *button == Button::Right;
                let through_auri = self.do_act(AgentAct::Click { node: object.node.clone(), right, double: *double }).await;
                if let Err(why) = through_auri {
                    // The application did not take the click: at the place it gives for the object now, on the screen
                    // itself. An object that is there no more has no place: never at where it once was, where
                    // something else may be by now.
                    let node = object.node.clone();
                    let Some(rect) = self.ask_core(|reply| AgentAsk::Where { node, reply }).await.flatten() else { return Err(why) };
                    self.click_at(rect.x + rect.width / 2, rect.y + rect.height / 2, right, *double).await.map_err(|_| why)?;
                }
                Ok(format!("Clicked {}.", named(&object)))
            }
            Action::Click { place: Place::Point(x, y), button, double } => {
                let (at_x, at_y) = self.in_window(*x, *y);
                self.click_at(at_x, at_y, *button == Button::Right, *double).await?;
                Ok(format!("Clicked at {x}, {y}."))
            }
            Action::RunCommand { command } => {
                self.do_act(AgentAct::Command(command.clone())).await?;
                Ok(format!("Auri ran its command {command}. What a command says is spoken to the user; it is not returned here."))
            }
        }
    }

    async fn settle(&mut self) {
        sleep(SETTLE).await;
    }

    async fn commands(&mut self, query: &str) -> String {
        let query = query.to_string();
        let found = self.ask_core(|reply| AgentAsk::Commands { query, reply }).await.unwrap_or_default();
        if found.is_empty() {
            return "No command of Auri matches these words. Try fewer or other words.".into();
        }
        let mut out = String::new();
        for (id, name, description) in found {
            let line = format!("{id}: {name}. {description}\n");
            if out.len() + line.len() > MOST_COMMANDS_TEXT {
                break;
            }
            out.push_str(&line);
        }
        out
    }

    fn step(&mut self, note: &str) {
        let note = note.trim();
        if note.is_empty() {
            return;
        }
        // A step of a task whose conversation the user left is told nowhere.
        if !self.chat.push_in(self.of, AgentEntryKind::Step, note) {
            return;
        }
        if self.means.speak_steps && self.core.try_send(AgentAsk::Say { text: note.to_string(), interrupt: false }).is_err() {
            tracing::debug!("the state owner had no room for a step of the agent");
        }
    }

    fn remark(&mut self, text: &str) {
        if !text.trim().is_empty() {
            self.chat.push_in(self.of, AgentEntryKind::Agent, text.trim());
        }
    }

    async fn ask(&mut self, question: &str, choices: &[String]) -> Option<String> {
        let asked = AgentQuestion { id: 0, approval: false, text: question.trim().to_string(), secret: false, choices: choices.to_vec() };
        let answer = self.question(asked).await?;
        match (answer.choice.and_then(|at| choices.get(at)), answer.text) {
            (Some(choice), _) => Some(choice.clone()),
            (None, Some(text)) if !text.trim().is_empty() => Some(text.trim().to_string()),
            _ => None,
        }
    }

    async fn approve(&mut self, _reason: Reason, step: &Pending) -> Verdict {
        let asked = AgentQuestion { id: 0, approval: true, text: self.approval_text(step), secret: step.secret, choices: Vec::new() };
        match self.question(asked).await.and_then(|answer| answer.choice) {
            Some(0) => Verdict::Allow,
            Some(1) => Verdict::AllowTask,
            _ => Verdict::Deny,
        }
    }
}

#[cfg(test)]
#[path = "agent_host_tests.rs"]
mod tests;
