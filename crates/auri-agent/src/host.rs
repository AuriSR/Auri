//! What the model's tools are done with: the screen reader. Auri reads the
//! window in front and acts in it; tests stand in for it with a window of
//! their own.
//!
//! The host keeps the objects of the window it read last: the model names
//! them by their place in that list, and a step is done to the object that
//! stood there when the model saw it, wherever it is now.

use crate::message::Image;
use crate::model::Model;
use crate::policy::Reason;
use crate::screen::Screen;
use crate::tools::Action;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Notify;

/// Why nothing can be read or done now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// A lock screen is up, or Auri runs where add-ons and the like are told nothing.
    Locked,
    /// The application in front is in sleep mode: Auri reads nothing of it.
    Asleep,
    /// One of Auri's own windows stays in front: the agent does not work in those.
    Own,
}

/// A line of text recognized on the screen, and the point of its middle in the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub x: i32,
    pub y: i32,
}

/// A picture of the window, and its size in pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shot {
    pub image: Image,
    pub width: u32,
    pub height: u32,
}

/// A step that waits for the user's word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    /// What the model said the step does. The model's words: they may be wrong.
    pub note: String,
    /// What is done, as Auri knows it.
    pub action: Action,
    /// The name of the object it is done to, as the window has it.
    pub target: Option<String>,
    /// It writes into a password field: what is written is not shown.
    pub secret: bool,
}

/// What has the focus, where typing goes and what Enter presses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Focused {
    /// Its name, as the window has it.
    pub name: String,
    /// A password field.
    pub secret: bool,
}

/// The user's word about a step that waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    /// Allow, and ask no more during this task (but for passwords).
    AllowTask,
    Deny,
}

/// The screen reader, for the model's tools.
pub trait Host: Send {
    /// Read the window in front, and keep its objects for the steps that name them.
    fn screen(&mut self) -> impl Future<Output = Result<Screen, Blocked>> + Send;
    /// The text of the object at `object` in the list read last, from its
    /// character `from` on: what is read at once, and a character more when the text goes on.
    fn text_of(&mut self, object: usize, from: usize) -> impl Future<Output = Result<String, String>> + Send;
    /// The text recognized in the window in front.
    fn recognize(&mut self) -> impl Future<Output = Result<Vec<Line>, String>> + Send;
    /// A picture of the window in front.
    fn screenshot(&mut self) -> impl Future<Output = Result<Shot, String>> + Send;
    /// What has the focus now, asked anew: a step may have moved it since
    /// the window was read. `None` when that is not known.
    fn focused(&mut self) -> impl Future<Output = Option<Focused>> + Send {
        async { None }
    }
    /// Do a step; what came of it, in English for the model: `Err` when it
    /// could not be done. `secret`: the user allowed this step to write
    /// into a password field; without it nothing is typed into one.
    fn act(&mut self, action: &Action, secret: bool) -> impl Future<Output = Result<String, String>> + Send;
    /// Wait until the window is quiet after a step.
    fn settle(&mut self) -> impl Future<Output = ()> + Send;
    /// The commands of Auri that match `query`, in English for the model.
    fn commands(&mut self, query: &str) -> impl Future<Output = String> + Send;
    /// A step is about to be done: the user is told, in the model's words.
    fn step(&mut self, note: &str);
    /// What the model said while it works, for the chat.
    fn remark(&mut self, text: &str);
    /// Ask the user; `None` when the question was closed without an answer.
    fn ask(&mut self, question: &str, choices: &[String]) -> impl Future<Output = Option<String>> + Send;
    /// Ask the user whether a step may be done.
    fn approve(&mut self, reason: Reason, step: &Pending) -> impl Future<Output = Verdict> + Send;
}

/// The user's word that a task is to stop, heard wherever the task waits.
#[derive(Clone, Default)]
pub struct Cancel(Arc<CancelInner>);

#[derive(Default)]
struct CancelInner {
    asked: AtomicBool,
    told: Notify,
}

impl Cancel {
    pub fn new() -> Cancel {
        Cancel::default()
    }

    pub fn cancel(&self) {
        self.0.asked.store(true, Ordering::SeqCst);
        self.0.told.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.asked.load(Ordering::SeqCst)
    }

    /// Ends when the task is to stop.
    pub async fn cancelled(&self) {
        loop {
            // Listening before looking: a word said in between is not missed.
            let told = self.0.told.notified();
            if self.is_cancelled() {
                return;
            }
            told.await;
        }
    }

    /// `work`, or `None` when the task is to stop before it is done.
    pub async fn race<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        tokio::select! {
            biased;
            () = self.cancelled() => None,
            done = work => Some(done),
        }
    }
}

/// What a task runs with: the model, and the host its tools are done with.
pub struct With<'a, H: Host, M: Model> {
    pub host: &'a mut H,
    pub model: &'a M,
    pub cancel: &'a Cancel,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_task_that_waits_hears_that_it_is_to_stop() {
        let cancel = Cancel::new();
        assert_eq!(cancel.race(async { 4 }).await, Some(4));
        let stopper = cancel.clone();
        let waiting = tokio::spawn(async move { cancel.race(std::future::pending::<()>()).await });
        tokio::task::yield_now().await;
        stopper.cancel();
        assert_eq!(waiting.await.unwrap(), None);
        // Said before the wait began, it is heard all the same.
        assert!(stopper.is_cancelled());
        assert_eq!(stopper.race(std::future::pending::<()>()).await, None);
    }
}
