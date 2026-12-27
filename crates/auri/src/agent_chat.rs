//! What Auri Agent's chat shows: what the user wrote, the steps the agent
//! did, what it answered, and the question that waits for the user's word.
//! Kept in memory only. Auri's windows wait here for something to change.

use auri_protocol::{AgentAnswer, AgentEntry, AgentEntryKind, AgentQuestion, AgentState};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::{oneshot, Notify};

/// How many entries the chat keeps; the oldest go first.
const MOST_ENTRIES: usize = 500;
/// How long an entry (and a question) may be, in bytes as it is sent to a window.
const MOST_ENTRY: usize = 16_000;
/// How many bytes of entries one answer to a window holds, and of choices a
/// question: an answer over the control socket is one line of at most 128 KiB,
/// and a window asks for what did not fit.
const MOST_ANSWER: usize = 32_000;
const MOST_CHOICES: usize = 8_000;
/// What an entry takes in an answer besides its text.
const AROUND_ENTRY: usize = 64;

/// How many bytes a text takes as it is sent: some characters are sent as more than they are.
fn sent(text: &str) -> usize {
    text.chars().map(sent_as).sum()
}

fn sent_as(c: char) -> usize {
    match c {
        '"' | '\\' | '\n' | '\r' | '\t' => 2,
        c if (c as u32) < 0x20 => 6,
        c => c.len_utf8(),
    }
}

/// As much of `text` as is sent in `most` bytes.
fn fitting(text: &str, most: usize) -> String {
    let mut size = 0;
    text.chars()
        .take_while(|c| {
            size += sent_as(*c);
            size <= most
        })
        .collect()
}

#[derive(Default)]
struct Inner {
    /// Counts every change: a window that has this number has it all.
    revision: u64,
    conversation: u64,
    entries: Vec<AgentEntry>,
    last: u64,
    working: bool,
    question: Option<(AgentQuestion, oneshot::Sender<AgentAnswer>)>,
    questions: u64,
    /// The agent's last answer, for the command that says it again.
    answer: Option<String>,
}

/// What the chat shows of a conversation, put aside while it shows another's.
#[derive(Default)]
pub(crate) struct Aside {
    entries: Vec<AgentEntry>,
    answer: Option<String>,
}

impl Aside {
    /// Nothing was said in it.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The chat, shared by the agent's task and those that show it.
#[derive(Default)]
pub(crate) struct Chat {
    inner: Mutex<Inner>,
    changed: Notify,
}

impl Chat {
    fn change<T>(&self, change: impl FnOnce(&mut Inner) -> T) -> T {
        let done = {
            let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            inner.revision += 1;
            change(&mut inner)
        };
        self.changed.notify_waiters();
        done
    }

    /// Something beside the chat changed (the settings, a key): windows look again.
    pub(crate) fn touch(&self) {
        self.change(|_| {});
    }

    pub(crate) fn push(&self, kind: AgentEntryKind, text: &str) {
        let text = fitting(text, MOST_ENTRY);
        self.change(|inner| {
            inner.last += 1;
            inner.entries.push(AgentEntry { number: inner.last, kind, text });
            if inner.entries.len() > MOST_ENTRIES {
                let over = inner.entries.len() - MOST_ENTRIES;
                inner.entries.drain(..over);
            }
        });
    }

    /// The number of the conversation shown.
    pub(crate) fn conversation(&self) -> u64 {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).conversation
    }

    /// An entry of the conversation numbered `of`; false, and nothing
    /// entered, when the chat shows another now.
    pub(crate) fn push_in(&self, of: u64, kind: AgentEntryKind, text: &str) -> bool {
        let shown = self.conversation() == of;
        if shown {
            self.push(kind, text);
        }
        shown
    }

    /// The agent's answer: in the chat, and kept to be said again.
    pub(crate) fn answered(&self, text: &str) {
        self.push(AgentEntryKind::Agent, text);
        self.change(|inner| inner.answer = Some(text.to_string()));
    }

    pub(crate) fn last_answer(&self) -> Option<String> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).answer.clone()
    }

    pub(crate) fn working(&self, working: bool) {
        self.change(|inner| inner.working = working);
    }

    /// A new conversation: nothing of the old one is kept.
    pub(crate) fn reset(&self) {
        self.change(|inner| {
            inner.conversation += 1;
            inner.entries.clear();
            inner.working = false;
            inner.question = None;
            inner.answer = None;
        });
    }

    /// Show another conversation: what was put aside of it, nothing of a
    /// new one. What the chat showed is given back, to be put aside. A
    /// window starts anew with it, as with a new conversation.
    pub(crate) fn swap(&self, other: Aside) -> Aside {
        self.change(|inner| {
            inner.conversation += 1;
            inner.working = false;
            inner.question = None;
            Aside { entries: std::mem::replace(&mut inner.entries, other.entries), answer: std::mem::replace(&mut inner.answer, other.answer) }
        })
    }

    /// A question waits for the user's word; its number. One that waited before is closed unanswered.
    pub(crate) fn ask(&self, mut question: AgentQuestion, reply: oneshot::Sender<AgentAnswer>) -> u64 {
        question.text = fitting(&question.text, MOST_ENTRY);
        let mut room = MOST_CHOICES;
        question.choices.retain(|choice| {
            room = room.saturating_sub(sent(choice) + AROUND_ENTRY);
            room > 0
        });
        self.change(|inner| {
            inner.questions += 1;
            question.id = inner.questions;
            inner.question = Some((question, reply));
            inner.questions
        })
    }

    /// The question `id` waits no more (answered, or its task ended).
    pub(crate) fn asked_no_more(&self, id: u64) {
        self.change(|inner| {
            if inner.question.as_ref().is_some_and(|(question, _)| question.id == id) {
                inner.question = None;
            }
        });
    }

    /// The user's word about the question that waits; whether it was heard.
    /// One about another question (one that waits no more) is not.
    pub(crate) fn answer(&self, answer: AgentAnswer) -> bool {
        self.change(|inner| {
            if !inner.question.as_ref().is_some_and(|(question, _)| question.id == answer.id) {
                return false;
            }
            inner.question.take().is_some_and(|(_, reply)| reply.send(answer).is_ok())
        })
    }

    /// Wait until the chat is another than the one numbered `revision`, at most `wait`.
    pub(crate) async fn changed_since(&self, revision: u64, wait: Duration) {
        let until = tokio::time::Instant::now() + wait;
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            // Listening before looking: a change in between is not missed.
            changed.as_mut().enable();
            if wait.is_zero() || self.inner.lock().unwrap_or_else(PoisonError::into_inner).revision != revision {
                return;
            }
            if tokio::time::timeout_at(until, changed).await.is_err() {
                return;
            }
        }
    }

    /// The chat as it stands: the entries after `since` of the conversation
    /// `conversation` (from the first one when the chat holds another), as
    /// many as one answer holds; none at all without `entries`.
    pub(crate) fn state(&self, since: u64, conversation: u64, entries: bool) -> AgentState {
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let since = if conversation == inner.conversation { since } else { 0 };
        let mut room = MOST_ANSWER;
        let mut given: Vec<AgentEntry> = Vec::new();
        let mut more = false;
        for entry in inner.entries.iter().filter(|entry| entries && entry.number > since) {
            let size = sent(&entry.text) + AROUND_ENTRY;
            if size > room && !given.is_empty() {
                more = true;
                break;
            }
            room = room.saturating_sub(size);
            given.push(entry.clone());
        }
        AgentState {
            revision: inner.revision,
            conversation: inner.conversation,
            last: if more { given.last().map_or(inner.last, |entry| entry.number) } else { inner.last },
            entries: given,
            more,
            working: inner.working,
            question: inner.question.as_ref().map(|(question, _)| question.clone()),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chat_tells_what_is_new_since_what_a_window_has() {
        let chat = Chat::default();
        chat.push(AgentEntryKind::User, "press OK");
        chat.push(AgentEntryKind::Step, "Pressing OK");
        chat.answered("I pressed OK.");
        let all = chat.state(0, 0, true);
        assert_eq!(
            all.entries.iter().map(|e| (e.number, e.kind)).collect::<Vec<_>>(),
            [(1, AgentEntryKind::User), (2, AgentEntryKind::Step), (3, AgentEntryKind::Agent)]
        );
        assert_eq!((all.last, chat.state(2, 0, true).entries.len(), chat.last_answer().as_deref()), (3, 1, Some("I pressed OK.")));
        // A new conversation: nothing of the old one, and a window that still has the old one gets all of the new.
        chat.reset();
        chat.push(AgentEntryKind::User, "hello");
        let new = chat.state(3, 0, true);
        assert_eq!((new.conversation, new.entries.len(), chat.last_answer()), (1, 1, None));
        assert!(new.revision > all.revision);
        // A step of a task of the conversation that is gone is entered nowhere; one of this conversation is.
        assert!(!chat.push_in(0, AgentEntryKind::Step, "Pressing Cancel"));
        assert!(chat.push_in(chat.conversation(), AgentEntryKind::Step, "Reading"));
        assert_eq!(chat.state(0, 0, true).entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["hello", "Reading"]);
    }

    #[test]
    fn only_so_many_entries_are_kept() {
        let chat = Chat::default();
        for n in 0..(MOST_ENTRIES + 5) {
            chat.push(AgentEntryKind::Step, &n.to_string());
        }
        // Told in as many answers as it takes.
        let (mut numbers, mut state) = (Vec::new(), chat.state(0, 0, true));
        loop {
            numbers.extend(state.entries.iter().map(|entry| entry.number));
            if !state.more {
                break;
            }
            state = chat.state(state.last, 0, true);
        }
        assert_eq!((numbers.len(), numbers[0], state.last), (MOST_ENTRIES, 6, (MOST_ENTRIES + 5) as u64));
    }

    #[tokio::test]
    async fn a_question_is_answered_once_and_only_by_its_number() {
        let chat = Chat::default();
        let (reply, answered) = oneshot::channel();
        let id = chat.ask(AgentQuestion { text: "Which file?".into(), ..Default::default() }, reply);
        assert_eq!(chat.state(0, 0, true).question.map(|q| (q.id, q.text)), Some((id, "Which file?".to_string())));
        // An answer to another question is not heard.
        assert!(!chat.answer(AgentAnswer { id: id + 1, choice: Some(0), text: None }));
        assert!(chat.state(0, 0, true).question.is_some());
        assert!(chat.answer(AgentAnswer { id, choice: None, text: Some("report".into()) }));
        assert!(!chat.answer(AgentAnswer { id, choice: Some(0), text: None }), "answered once");
        assert_eq!(answered.await.unwrap().text.as_deref(), Some("report"));
        assert!(chat.state(0, 0, true).question.is_none());
    }

    /// A long conversation is given in answers that fit the control socket's line, and all of it arrives.
    #[test]
    fn a_long_chat_is_told_in_parts_that_each_fit_one_answer() {
        let chat = Chat::default();
        // Answers as long as they get, of characters that take the most room, and steps between them.
        for n in 0..12 {
            chat.push(AgentEntryKind::Step, &format!("Step {n}"));
            chat.answered(&format!("{n}: {}", "\u{1}\"𝄞\n".repeat(30_000)));
        }
        let (reply, _answered) = oneshot::channel();
        chat.ask(AgentQuestion { text: "\u{2}".repeat(40_000), choices: vec!["𝄞".repeat(900); 40], ..Default::default() }, reply);
        let (mut since, mut numbers, mut parts) = (0, Vec::new(), 0);
        loop {
            let state = chat.state(since, 0, true);
            let line = serde_json::to_string(&state).unwrap();
            assert!(line.len() + 512 < auri_protocol::MAX_LINE, "an answer of {} bytes", line.len());
            numbers.extend(state.entries.iter().map(|entry| entry.number));
            (since, parts) = (state.last, parts + 1);
            if !state.more {
                break;
            }
        }
        assert_eq!(numbers, (1..=24).collect::<Vec<u64>>());
        assert!(parts > 6, "{parts} parts");
        // Only the question and the status: nothing of what was said.
        let bare = chat.state(0, 0, false);
        assert_eq!((bare.entries.len(), bare.more, bare.question.is_some(), bare.last), (0, false, true, 24));
    }

    #[tokio::test(start_paused = true)]
    async fn a_window_waits_until_something_changes() {
        let chat = std::sync::Arc::new(Chat::default());
        let revision = chat.state(0, 0, true).revision;
        // Nothing changes: the wait ends by itself.
        chat.changed_since(revision, Duration::from_secs(5)).await;
        let waiting = {
            let chat = chat.clone();
            tokio::spawn(async move { chat.changed_since(revision, Duration::from_secs(600)).await })
        };
        tokio::task::yield_now().await;
        chat.push(AgentEntryKind::Notice, "Stopped");
        waiting.await.unwrap();
        // What a window does not have yet is told at once.
        chat.changed_since(revision, Duration::from_secs(600)).await;
    }
}
