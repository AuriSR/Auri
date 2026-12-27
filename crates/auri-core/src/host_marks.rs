//! Marks in what a program asks to be spoken and waits for (NVDA's
//! speakSsml, whose client NVDA calls back for each mark as it is reached,
//! `onSsmlMarkReached`): each stretch between two marks is an utterance of
//! its own, queued right behind the one before it, and a mark is told once
//! the stretch before it has been spoken; then that all of it has been, or
//! that it was stopped.

use super::*;
use std::collections::VecDeque;

/// What is told of a program's speech with marks: a mark reached, then its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkNews {
    Reached(String),
    /// All of it was spoken, or it was stopped (`cancelled`).
    Done {
        cancelled: bool,
    },
}

/// Where what is told of a program's speech with marks goes.
#[derive(Clone)]
pub struct Reached(tokio::sync::mpsc::UnboundedSender<MarkNews>);

impl Reached {
    pub fn channel() -> (Self, tokio::sync::mpsc::UnboundedReceiver<MarkNews>) {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        (Self(tx), rx)
    }

    /// Tell what became of the speech (the state owner does, as it is spoken).
    pub fn tell(&self, news: MarkNews) {
        let _ = self.0.send(news);
    }
}

impl PartialEq for Reached {
    fn eq(&self, other: &Self) -> bool {
        self.0.same_channel(&other.0)
    }
}

impl Eq for Reached {}

impl std::fmt::Debug for Reached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reached")
    }
}

/// Stretches given to speech at once ahead of the one being spoken: enough to follow one another without a pause,
/// few enough to leave the speech queue room. The later ones of speech the program asked for ahead of what waits
/// follow it at once, ahead of what waits too, and can be given as they come.
const AHEAD: usize = 4;

/// Those given at once of speech queued in order (NVDA queues all of it in one go): what is queued after it began
/// must not come in between its stretches, so all of it is given, as far as the speech queue (64) leaves room.
const AHEAD_IN_ORDER: usize = 48;

/// A program's speech with marks still being spoken.
pub(super) struct Marked {
    /// The stretches not given to speech yet, with the mark after each.
    left: VecDeque<(String, Option<String>)>,
    /// Those given: the utterance (`None`: spoken, or nothing to say) and the mark after it.
    waiting: VecDeque<(Option<u64>, Option<String>)>,
    /// What the next stretch said is given at: the program's priority until one has been said.
    priority: Priority,
    symbol_level: Option<auri_pronounce::SymbolLevel>,
    reached: Reached,
}

impl Marked {
    /// The marks up to the first stretch not yet spoken, told.
    fn tell_reached(&mut self) {
        while self.waiting.front().is_some_and(|(id, _)| id.is_none()) {
            if let Some((_, Some(mark))) = self.waiting.pop_front() {
                self.reached.tell(MarkNews::Reached(mark));
            }
        }
    }
}

impl<P: Provider> Core<P> {
    /// Speak a program's stretches of text with the marks after them, at its priority and symbol level.
    pub(super) fn speak_marked(
        &mut self,
        parts: Vec<(String, Option<String>)>,
        priority: Priority,
        symbol_level: Option<auri_pronounce::SymbolLevel>,
        reached: Reached,
    ) {
        let mut marked = Marked { left: parts.into(), waiting: VecDeque::new(), priority, symbol_level, reached };
        if self.go_on(&mut marked) {
            self.marked.push(marked);
        }
    }

    /// Stretches given to speech up to [`AHEAD`] waiting, and the marks reached told; when nothing is left, the end.
    /// Whether some are still waited for.
    fn go_on(&mut self, m: &mut Marked) -> bool {
        let ahead = if m.priority == Priority::Normal { AHEAD_IN_ORDER } else { AHEAD };
        loop {
            while m.waiting.iter().filter(|(id, _)| id.is_some()).count() < ahead {
                let Some((text, mark)) = m.left.pop_front() else { break };
                let id = if text.trim().is_empty() {
                    None
                } else {
                    self.symbol_level = m.symbol_level;
                    let id = self.say(Presentation::message(text), None, None, None, m.priority, false);
                    self.symbol_level = None;
                    // The first said as the program asked; the others right behind it.
                    if id.is_some() && m.priority != Priority::Normal {
                        m.priority = Priority::Next;
                    }
                    id
                };
                m.waiting.push_back((id, mark));
            }
            m.tell_reached();
            if !m.waiting.is_empty() {
                return true;
            }
            if m.left.is_empty() {
                m.reached.tell(MarkNews::Done { cancelled: false });
                return false;
            }
        }
    }

    /// An utterance finished: the marks after it are told, and more of its speech given; not spoken (stopped, or
    /// the synthesizer failed), the end is told as stopped and the rest of it is not said.
    pub(super) fn marks_on(&mut self, ev: &SpeechEvent) {
        let SpeechEvent::Finished { id, fate, .. } = *ev else { return };
        let Some(which) = self.marked.iter().position(|m| m.waiting.iter().any(|(i, _)| *i == Some(id))) else { return };
        let mut m = self.marked.swap_remove(which);
        if fate != Fate::Spoken {
            let stopped: Vec<u64> = m.waiting.iter().filter_map(|(i, _)| *i).filter(|i| *i != id).collect();
            m.reached.tell(MarkNews::Done { cancelled: true });
            if !stopped.is_empty() {
                self.speech.cancel(stopped);
            }
            return;
        }
        if let Some(done) = m.waiting.iter_mut().find(|(i, _)| *i == Some(id)) {
            done.0 = None;
        }
        if self.go_on(&mut m) {
            self.marked.push(m);
        }
    }
}
