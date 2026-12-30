//! A task: what the user asked, worked on turn by turn until the model
//! answers without asking for a tool.
//!
//! The model sees the window as a numbered list; a step names an object by
//! its number in the list the model saw. Steps of one turn are done in
//! order against that list, the window is read once after the last, and
//! the new list goes back with the results. The conversation stays one the
//! providers accept whatever ends a task: every call has its answer, and
//! the last turn is the model's.

use crate::compact::compact;
use crate::error::ModelError;
use crate::host::{Blocked, Cancel, Focused, Host, Line, Pending, Verdict, With};
use crate::message::{Call, Effort, Message, Part, Request, Stop, ToolOutput, Usage};
use crate::model::Model;
use crate::policy::{reason, Permission, Reason};
use crate::screen::{fence, tame, Screen};
use crate::tools::{parse, specs, Abilities, Action, Place, Tool};
use std::time::Duration;

/// What a task runs by, from the settings.
#[derive(Clone, Debug)]
pub struct Settings {
    pub model: String,
    /// The instructions (see [`crate::prompt::system`]).
    pub system: String,
    pub effort: Effort,
    pub permission: Permission,
    pub abilities: Abilities,
    /// How many turns with tools a task may take.
    pub most_steps: usize,
    /// How many objects of the window a page of the list holds.
    pub per_page: usize,
    /// How many tokens of conversation are kept before it is cut down.
    pub budget: usize,
    pub max_tokens: u32,
    /// What a local model keeps in mind; 0 elsewhere.
    pub context: u32,
}

/// What was said so far, and what it cost.
#[derive(Clone, Debug, Default)]
pub struct Conversation {
    pub messages: Vec<Message>,
    pub usage: Usage,
}

/// How a task ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The model's answer; empty when it said nothing.
    Answer(String),
    /// The user stopped it.
    Stopped,
    /// Nothing can be read or done now.
    Blocked(Blocked),
    Failed(ModelError),
    /// The model declined; the provider's word for why.
    Refused(String),
    /// The model ran out of what it may write in a turn.
    CutShort,
    /// It took more turns than a task may.
    StepLimit,
    /// It asked for the same steps again and again.
    Stuck,
}

/// The same turn this many times in a row: the model is told. This many more: the task ends.
const REPEATS_TOLD: usize = 3;
const REPEATS_ENDED: usize = 5;
/// As much of an object's text as is read at once, in characters.
const MOST_TEXT_READ: usize = 12_000;
/// How far, in pixels, a click may be from the point a recognized text was told with and still be a click on that text.
const NEAR: i32 = 12;

const LAST_STEP: &str = "[This was the last step this task may take. Call no more tools: tell the user what was done and what is left to do.]";
const REPEATED: &str =
    "[You asked for exactly this before, with the same result. Do not ask for it again: try another way, or tell the user what stops you.]";
const DENIED: &str =
    "The user refused this step. Do not try to do the same thing another way: tell the user what was done so far, or ask what to do instead.";
const RENUMBERED: &str = "Not done: the window was read again in this turn, so the numbers changed. Name the object by its number in the new list.";

/// What is kept while the calls of one turn are done.
#[derive(Default)]
struct Turn {
    /// The window was read again: the numbers the model used are of an older list.
    renumbered: bool,
    /// Something was done since the window was read.
    acted: bool,
    /// The user refused a step: the steps after it are not done.
    refused: bool,
    ended: Option<Outcome>,
}

struct Task<'a, H: Host> {
    host: &'a mut H,
    cancel: &'a Cancel,
    settings: &'a Settings,
    /// The window as the model saw it last.
    screen: Screen,
    /// The user said to ask no more during this task.
    allowed: bool,
    /// The text recognized last, while the window is as it was then: until a step is done.
    recognized: Vec<Line>,
}

type Output = (Vec<Part>, bool);

fn said(text: impl Into<String>) -> Output {
    (vec![Part::text(text)], false)
}

fn failed(text: impl Into<String>) -> Output {
    (vec![Part::text(text)], true)
}

impl<H: Host> Task<'_, H> {
    fn listing(&self, page: Option<usize>) -> String {
        let per_page = self.settings.per_page;
        self.screen.listing(page.unwrap_or_else(|| self.screen.focus_page(per_page)), per_page)
    }

    /// Read the window again; its list, or that it cannot be read.
    async fn read(&mut self, turn: &mut Turn, page: Option<usize>) -> Output {
        match self.host.screen().await {
            Ok(screen) => {
                self.screen = screen;
                turn.acted = false;
                turn.renumbered = true;
                // The window may show something else now: what was recognized is of before.
                self.recognized.clear();
                said(self.listing(page))
            }
            Err(blocked) => {
                turn.ended = Some(Outcome::Blocked(blocked));
                failed("The window cannot be read now.")
            }
        }
    }

    fn stopped(turn: &mut Turn) -> Output {
        turn.ended = Some(Outcome::Stopped);
        failed("Not done: the user stopped the task.")
    }

    /// The object a tool names, if the model can still mean it.
    fn object(&self, turn: &Turn, object: usize) -> Result<(), Output> {
        if turn.renumbered {
            return Err(failed(RENUMBERED));
        }
        if object >= self.screen.elements.len() {
            return Err(failed(format!("There is no object {} in the list.", object + 1)));
        }
        Ok(())
    }

    async fn act(&mut self, turn: &mut Turn, action: Action, step: crate::tools::Step) -> Output {
        if turn.refused {
            return failed("Not done: the user refused an earlier step of this turn.");
        }
        if let Some(object) = action.object() {
            if let Err(wrong) = self.object(turn, object) {
                return wrong;
            }
        }
        // The text a click at a point goes to, when the point is one that recognizing the window gave: the nearest.
        let at_point = match &action {
            Action::Click { place: Place::Point(x, y), .. } => self
                .recognized
                .iter()
                .filter(|line| (line.x - x).abs() <= NEAR && (line.y - y).abs() <= NEAR)
                .min_by_key(|line| (line.x - x).abs() + (line.y - y).abs())
                .map(|line| line.text.clone()),
            _ => None,
        };
        // What typing goes to and what Enter presses is what has the focus now: asked anew, since a step
        // before this one may have moved it. Where that is not known, what had it when the window was read.
        let focused = match &action {
            Action::TypeText { .. } | Action::PressKey { .. } => match self.host.focused().await {
                Some(focused) => Some(focused),
                None => self.screen.focus.and_then(|at| self.screen.elements.get(at)).map(|e| Focused { name: e.name.clone(), secret: e.secret }),
            },
            _ => None,
        };
        let why = reason(self.settings.permission, self.allowed, &action, &step, &self.screen, focused.as_ref(), at_point.as_deref());
        let secret = why == Some(Reason::Password);
        if let Some(why) = why {
            let target =
                action.object().and_then(|at| self.screen.elements.get(at)).map(|e| e.name.clone()).or(at_point).or(focused.map(|f| f.name));
            let pending = Pending { note: step.note.clone(), target: target.filter(|name| !name.trim().is_empty()), secret, action: action.clone() };
            match self.cancel.race(self.host.approve(why, &pending)).await {
                None => return Self::stopped(turn),
                Some(Verdict::Deny) => {
                    turn.refused = true;
                    return failed(DENIED);
                }
                Some(Verdict::AllowTask) => self.allowed = true,
                Some(Verdict::Allow) => {}
            }
        }
        self.host.step(&step.note);
        let done = self.host.act(&action, secret).await;
        turn.acted = true;
        // The window may show something else now: what was recognized is of before.
        self.recognized.clear();
        // The next step of the turn meets a window that has come to rest.
        self.host.settle().await;
        match done {
            Ok(what) => said(what),
            Err(why) => failed(why),
        }
    }

    async fn one(&mut self, turn: &mut Turn, tool: Tool) -> Output {
        match tool {
            // A page of the list the model has: its numbers stay. Without a page, or after a step, the window is read.
            Tool::ReadScreen { page: Some(page) } if !turn.acted && !turn.renumbered => said(self.listing(Some(page))),
            Tool::ReadScreen { page } => self.read(turn, page).await,
            // After a step the list the model has is of before: the window is read first, and its list told with what was found.
            Tool::Find { text, role } if turn.acted => {
                let (mut parts, error) = self.read(turn, None).await;
                if !error {
                    parts.push(Part::text(self.screen.find(&text, role.as_deref())));
                }
                (parts, error)
            }
            Tool::Find { text, role } => said(self.screen.find(&text, role.as_deref())),
            Tool::ReadText { object, from } => match self.object(turn, object) {
                Err(wrong) => wrong,
                Ok(()) => match self.host.text_of(object, from).await {
                    Ok(text) if text.trim().is_empty() => said(if from == 0 { "The object has no text." } else { "The text ends before that." }),
                    Ok(text) => {
                        let mut told = format!("<text>\n{}\n</text>", fence(&text, MOST_TEXT_READ));
                        if text.chars().nth(MOST_TEXT_READ).is_some() {
                            told.push_str(&format!("\nThe text goes on: read_text with `from` {} reads what follows.", from + MOST_TEXT_READ));
                        }
                        said(told)
                    }
                    Err(why) => failed(why),
                },
            },
            // Either may wait for the user, whom the desktop asks whether the screen may be pictured.
            Tool::RecognizeText => match self.cancel.race(self.host.recognize()).await {
                None => Self::stopped(turn),
                Some(Ok(lines)) if lines.is_empty() => said("No text was recognized in the window."),
                Some(Ok(lines)) => {
                    let told = recognized(&lines);
                    self.recognized = lines;
                    said(told)
                }
                Some(Err(why)) => failed(why),
            },
            Tool::Screenshot => match self.cancel.race(self.host.screenshot()).await {
                None => Self::stopped(turn),
                Some(Ok(shot)) => {
                    let about = format!(
                        "A picture of the window, {} by {} pixels. A point of the picture is the same point of the window.",
                        shot.width, shot.height
                    );
                    (vec![Part::text(about), Part::Image(shot.image)], false)
                }
                Some(Err(why)) => failed(why),
            },
            Tool::Wait { seconds } => match self.cancel.race(tokio::time::sleep(Duration::from_secs_f64(seconds))).await {
                None => Self::stopped(turn),
                Some(()) => self.read(turn, None).await,
            },
            Tool::AskUser { question, choices } => match self.cancel.race(self.host.ask(&question, &choices)).await {
                None => Self::stopped(turn),
                Some(None) => said("The user closed the question without answering."),
                Some(Some(answer)) => said(format!("The user answered: {answer}")),
            },
            Tool::Commands { query } => said(self.host.commands(&query).await),
            Tool::Act(action, step) => self.act(turn, action, step).await,
        }
    }

    /// Do the calls of a turn in order: an answer for each, whatever happens.
    async fn calls(&mut self, calls: &[Call]) -> (Vec<ToolOutput>, Option<Outcome>) {
        let mut turn = Turn::default();
        let mut outputs = Vec::with_capacity(calls.len());
        for call in calls {
            let (parts, error) = if turn.ended.is_some() {
                failed("Not done: the task ended.")
            } else if self.cancel.is_cancelled() {
                Self::stopped(&mut turn)
            } else {
                match parse(call, self.settings.abilities) {
                    Ok(tool) => self.one(&mut turn, tool).await,
                    Err(wrong) => failed(wrong),
                }
            };
            outputs.push(ToolOutput { id: call.id.clone(), name: call.name.clone(), parts, error });
        }
        // What the steps came to: the window, read once after the last.
        if turn.ended.is_none() && turn.acted {
            let (parts, _) = self.read(&mut turn, None).await;
            if let Some(last) = outputs.last_mut() {
                last.parts.extend(parts);
            }
        }
        (outputs, turn.ended)
    }
}

/// Text recognized in the window, as the model reads it: each line with the point to click it at.
fn recognized(lines: &[Line]) -> String {
    let mut out = String::from("<screen>\n");
    for line in lines {
        out.push_str(&format!("\"{}\" at x {}, y {}\n", tame(&line.text, 200), line.x, line.y));
    }
    out.push_str("</screen>\nRecognized text, each line with the point of its middle in pixels from the top left corner of the window.");
    out
}

/// End a task that has no answer, leaving a conversation the providers
/// accept: a request that came to nothing is taken back, anything else is
/// closed by a turn that says the task ended there.
fn end(conversation: &mut Conversation, outcome: Outcome) -> Outcome {
    if matches!(conversation.messages.last(), Some(Message::User(_))) {
        conversation.messages.pop();
    } else {
        let why = match &outcome {
            Outcome::Stopped => "the user stopped it",
            Outcome::Blocked(_) => "the window could no longer be read",
            Outcome::Failed(_) => "the model could not be asked",
            Outcome::Refused(_) => "the request was declined",
            Outcome::CutShort => "the answer was cut short",
            Outcome::StepLimit => "it took more steps than a task may",
            Outcome::Stuck => "the same steps were asked for again and again",
            Outcome::Answer(_) => "it was answered",
        };
        conversation.messages.push(Message::Assistant {
            text: format!("[The task ended here without a final answer: {why}.]"),
            calls: Vec::new(),
            native: None,
        });
    }
    outcome
}

fn note(outputs: &mut [ToolOutput], text: &str) {
    if let Some(last) = outputs.last_mut() {
        last.parts.push(Part::text(text));
    }
}

/// Work on what the user said, in `conversation`, until the model answers.
pub async fn run<H: Host, M: Model>(with: With<'_, H, M>, settings: &Settings, conversation: &mut Conversation, request: &str) -> Outcome {
    let With { host, model, cancel } = with;
    let screen = match host.screen().await {
        Ok(screen) => screen,
        Err(blocked) => return Outcome::Blocked(blocked),
    };
    let mut task = Task { host, cancel, settings, screen, allowed: false, recognized: Vec::new() };
    let tools = specs(settings.abilities);
    conversation.messages.push(Message::User(vec![Part::text(request), Part::text(task.listing(None))]));
    let (mut before, mut repeats) = (String::new(), 0);
    for turn in 0..=settings.most_steps {
        compact(&mut conversation.messages, settings.budget);
        let asked = Request {
            model: &settings.model,
            system: &settings.system,
            tools: &tools,
            messages: &conversation.messages,
            effort: settings.effort,
            max_tokens: settings.max_tokens,
            context: settings.context,
        };
        let reply = match cancel.race(model.ask(asked)).await {
            None => return end(conversation, Outcome::Stopped),
            Some(Err(error)) => return end(conversation, Outcome::Failed(error)),
            Some(Ok(reply)) => reply,
        };
        conversation.usage.add(reply.usage);
        match &reply.stop {
            Stop::Refused(why) => return end(conversation, Outcome::Refused(why.clone())),
            // Calls of a turn that was cut may be cut themselves: none is done.
            Stop::Length if !reply.calls.is_empty() || reply.text.trim().is_empty() => return end(conversation, Outcome::CutShort),
            _ => {}
        }
        if reply.calls.is_empty() {
            let answer = reply.text.trim().to_string();
            conversation.messages.push(reply.into_message(model.provider()));
            return Outcome::Answer(answer);
        }
        if turn == settings.most_steps {
            return end(conversation, Outcome::StepLimit);
        }
        let calls = reply.calls.clone();
        if !reply.text.trim().is_empty() {
            task.host.remark(reply.text.trim());
        }
        conversation.messages.push(reply.into_message(model.provider()));
        let (mut outputs, ended) = task.calls(&calls).await;
        // The same calls with the same results as the turn before: the model goes in a circle.
        let now =
            format!("{:?}{:?}", calls.iter().map(|c| (&c.name, &c.input)).collect::<Vec<_>>(), outputs.iter().map(|o| &o.parts).collect::<Vec<_>>());
        // Waiting for a window that takes its time is not one: the steps of a task bound it.
        let waiting = calls.iter().all(|c| c.name == "wait");
        repeats = if now == before && !waiting { repeats + 1 } else { 1 };
        before = now;
        if repeats >= REPEATS_TOLD {
            note(&mut outputs, REPEATED);
        }
        if turn + 1 == settings.most_steps {
            note(&mut outputs, LAST_STEP);
        }
        conversation.messages.push(Message::Results(outputs));
        if let Some(outcome) = ended {
            return end(conversation, outcome);
        }
        if repeats >= REPEATS_ENDED {
            return end(conversation, Outcome::Stuck);
        }
    }
    end(conversation, Outcome::StepLimit)
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "engine_focus_tests.rs"]
mod focus_tests;
