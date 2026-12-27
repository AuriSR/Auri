//! Reading text on command: the line the caret is on, the selection, and
//! continuous reading from the caret to the end.

use super::*;

impl<P: Provider> Core<P> {
    /// The command: read the line the caret is on. Twice: spell it.
    pub(in crate::core) async fn read_line(&mut self, repeat: u8, at: Instant) {
        // A terminal that is looked at by the clock: the line as last seen.
        if let Some(line) = self.terminal_line() {
            let message =
                if repeat >= 2 && !line.trim().is_empty() { self.spelled(line.trim()) } else { self.speakable(&line) };
            return self.say_line_result(&line, message, repeat <= 1, at);
        }
        let Some(node) = self.text.as_ref().map(|t| t.node.clone()) else { return self.say_result(&self.msg(Message::NoTextHere), Some(at)) };
        let state = match self.provider.text_state(&node).await {
            Ok(s) => s,
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => return self.unread(Some(node)),
        };
        if let Some(t) = self.text.as_mut() {
            t.caret = state.caret;
            t.line = None;
        }
        let line = match self.line_or_why(state.caret).await {
            Ok(line) => line,
            Err(NoLine::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) if self.is_protected() => {
                let message = self.hidden_summary(&node).await;
                return self.say_result(&message, Some(at));
            }
            // The empty line past the last line break (see `speak_at_caret`).
            Err(_) => return self.say_line_result("", self.msg(Message::Blank), repeat <= 1, at),
        };
        let text = line_text(&line);
        let message = if repeat >= 2 && !text.trim().is_empty() { self.spelled(text) } else { self.speakable(text) };
        self.say_line_result(text, message, repeat <= 1, at);
    }

    /// The command: read what is selected.
    pub(in crate::core) async fn read_selection(&mut self, at: Instant) {
        let Some(node) = self.text.as_ref().map(|t| t.node.clone()) else { return self.say_result(&self.msg(Message::NoSelection), Some(at)) };
        let state = match self.provider.text_state(&node).await {
            Ok(s) => s,
            Err(_) => return self.unread(Some(node)),
        };
        let Some((start, end)) = state.selection else { return self.say_result(&self.msg(Message::NoSelection), Some(at)) };
        let n = end - start;
        let text = if self.is_protected() || n > 4 * MAX_SPOKEN_CHANGE { None } else { self.provider.text_range(&node, start, end).await.ok() };
        let message = match text.as_deref().map(|t| classify(t, false)) {
            Some(Content::Text(t)) => self.msg(Message::SelectionIs { text: t.trim() }),
            Some(Content::Blank) => self.msg(Message::SelectionIsBlank),
            Some(Content::Masked(_)) | None => self.msg(Message::CountSelected { count: n }),
        };
        self.say_result(&message, Some(at));
    }

    /// The command: read from the caret to the end, moving the caret along.
    pub(in crate::core) async fn start_say_all(&mut self, at: Instant) {
        self.stop_say_all();
        let Some(node) = self.text.as_ref().map(|t| t.node.clone()) else { return self.say_result(&self.msg(Message::NoTextHere), Some(at)) };
        if self.is_protected() {
            let message = self.hidden_summary(&node).await;
            return self.say_result(&message, Some(at));
        }
        let state = match self.provider.text_state(&node).await {
            Ok(s) => s,
            Err(_) => return self.unread(Some(node)),
        };
        if state.caret >= state.length {
            return self.say_result(&self.msg(Message::Blank), Some(at));
        }
        // Whatever is being said makes way; the reading itself is ordinary speech.
        self.speech.cancel_all();
        self.say_all_begins();
        let epoch = self.speech.cancel_epoch();
        self.say_all = Some(SayAll {
            node,
            next: state.caret.max(0),
            length: state.length,
            lines: 0,
            saying: without_pauses::Saying::default(),
            epoch,
            feed_pending: false,
            stuck: 0,
        });
        self.feed_say_all().await;
        if self.say_all.as_ref().is_some_and(|s| s.saying.is_idle() && !s.feed_pending) {
            self.say_all = None;
            self.say_all_over();
            self.say_result(&self.msg(Message::Blank), Some(at));
        }
    }

    /// End a continuous reading: nothing more is queued, and what was queued is taken back.
    pub(in crate::core) fn stop_say_all(&mut self) {
        if let Some(s) = self.say_all.take() {
            self.speech.cancel(s.saying.ids());
        }
        self.say_all_over();
    }

    /// True when the reading wants to queue more lines.
    pub(in crate::core) fn say_all_wants_feed(&self) -> bool {
        self.say_all.as_ref().is_some_and(|s| s.feed_pending) || self.reading_wants_feed()
    }

    pub(in crate::core) async fn continue_say_all(&mut self) {
        self.feed_say_all().await;
        if self.say_all.as_ref().is_some_and(|s| s.saying.is_idle() && !s.feed_pending) {
            self.say_all = None;
        }
    }

    /// Lines of the reading handed to speech; where they cannot be, the reading ends.
    fn hand_say_all(&mut self, ready: without_pauses::Ready<i32>) {
        let node = self.say_all.as_ref().map(|s| s.node.clone());
        match self.say_lines(ready, node, None, None, Priority::Normal) {
            Some((id, ready)) => {
                if let Some(s) = self.say_all.as_mut() {
                    s.saying.handed(id, ready);
                }
            }
            None => self.stop_say_all(),
        }
    }

    /// Queue lines until enough are waiting. Bounded per call: a long run of
    /// empty lines is worked through in pieces, between which the state owner
    /// attends to everything else.
    async fn feed_say_all(&mut self) {
        if let Some(s) = self.say_all.as_mut() {
            s.feed_pending = false;
        }
        for _ in 0..SAY_ALL_BATCH {
            let Some(s) = self.say_all.as_ref() else { return };
            // The user silenced speech (a key press does that without asking us).
            if self.speech.cancel_epoch() != s.epoch {
                return self.stop_say_all();
            }
            if s.saying.ahead() > SAY_ALL_AHEAD {
                return;
            }
            // No more lines: what waits is spoken.
            if s.next >= s.length || s.lines >= SAY_ALL_MAX_LINES {
                if let Some(ready) = self.say_all.as_mut().and_then(|s| s.saying.flush()) {
                    self.hand_say_all(ready);
                }
                return;
            }
            let (node, from) = (s.node.clone(), s.next);
            let result = self.provider.text_unit(&node, from, TextUnit::Line).await;
            let Some(s) = self.say_all.as_mut() else { return };
            if self.speech.cancel_epoch() != s.epoch {
                return self.stop_say_all();
            }
            let span = match result {
                Ok(span) if span.end > from => span,
                // Some toolkits do not count the line break as part of the line:
                // asked at the break, they answer with the line before it. Step
                // over it — but an application that never makes progress ends the reading.
                Ok(_) if s.stuck < 2 => {
                    s.stuck += 1;
                    s.next = from.saturating_add(1);
                    continue;
                }
                _ => {
                    s.next = s.length;
                    if let Some(ready) = s.saying.flush() {
                        self.hand_say_all(ready);
                    }
                    return;
                }
            };
            s.stuck = 0;
            s.next = span.end;
            s.lines += 1;
            let rest = slice(&span.text, (from - span.start).max(0) as usize, usize::MAX);
            if let Content::Text(t) = classify(rest, false) {
                let (spoken, cues) = self.line_spoken(Presentation::message(t.trim()));
                if let Some(ready) = self.say_all.as_mut().and_then(|s| s.saying.add(spoken, from, cues)) {
                    self.hand_say_all(ready);
                }
            }
        }
        if let Some(s) = self.say_all.as_mut() {
            s.feed_pending = true;
        }
    }

    /// Follow the speech of a continuous reading.
    pub(in crate::core) async fn on_say_all_speech(&mut self, ev: &SpeechEvent) {
        let Some(s) = self.say_all.as_mut() else { return };
        match s.saying.heard(ev) {
            without_pauses::Heard::Reached(offset, cues) => {
                let node = s.node.clone();
                self.play_line_cues(cues, Some(&node));
                // Best effort: the caret follows the line being read.
                let _ = self.provider.set_caret(&node, offset).await;
            }
            without_pauses::Heard::Spoken => self.continue_say_all().await,
            // Interrupted by the user or by something more urgent: the rest goes too.
            without_pauses::Heard::Stopped => self.stop_say_all(),
            without_pauses::Heard::Nothing => {}
        }
    }
}
