//! Reading a recognition result beyond its keys: say all, a few lines at a
//! time as each is spoken (the caret goes with it, as NVDA's say all moves
//! it); its line on the braille display, moved and routed there; and the
//! click on the word at the caret.

use super::*;

/// How many utterances of say all are handed to speech at most, the one being spoken with them.
const AHEAD: usize = 4;

impl<P: Provider> Core<P> {
    /// Say all from the caret's line: `at` when a key asked for it, and the
    /// first line takes the place of what was being said.
    pub(super) fn start_result_say_all(&mut self, at: Option<Instant>) {
        self.stop_result_say_all();
        let Some(shown) = &self.recognition.shown else { return };
        self.recognition.next_line = Some(shown.text.line_of(shown.caret));
        self.feed_result_say_all(at);
    }

    /// Queue lines, joined (see [`without_pauses`]), until [`AHEAD`] utterances are waiting, or the result ends.
    fn feed_result_say_all(&mut self, mut at: Option<Instant>) {
        while self.recognition.saying.ahead() < AHEAD {
            let text = self.recognition.next_line.and_then(|line| {
                self.recognition.shown.as_ref().filter(|s| line < s.text.line_count()).map(|s| (line, s.text.line_text(line)))
            });
            let Some((line, text)) = text else {
                // The result ends: what waits is spoken.
                self.recognition.next_line = None;
                if let Some(ready) = self.recognition.saying.flush() {
                    self.hand_result_lines(ready, &mut at);
                }
                return;
            };
            self.recognition.next_line = Some(line + 1);
            let (spoken, cues) = self.line_spoken(Presentation::message(text));
            if let Some(ready) = self.recognition.saying.add(spoken, line, cues) {
                if !self.hand_result_lines(ready, &mut at) {
                    return;
                }
            }
        }
    }

    /// Lines of say all handed to speech: the first that `at` asked for takes the place of what was being said.
    /// Where they cannot be, say all ends.
    fn hand_result_lines(&mut self, ready: without_pauses::Ready<usize>, at: &mut Option<Instant>) -> bool {
        let said = match at.take() {
            Some(at) => self.say_lines(ready, None, Some(at), Some(COMMAND_GROUP), Priority::Interrupt),
            None => self.say_lines(ready, None, None, None, Priority::Normal),
        };
        match said {
            Some((id, ready)) => {
                self.recognition.saying.handed(id, ready);
                true
            }
            None => {
                self.recognition.next_line = None;
                false
            }
        }
    }

    /// Say all of the result ends, and what it queued is not said.
    pub(super) fn stop_result_say_all(&mut self) {
        self.recognition.next_line = None;
        let queued: Vec<u64> = std::mem::take(&mut self.recognition.saying).ids();
        if !queued.is_empty() {
            self.speech.cancel(queued);
        }
    }

    /// What the result queued besides say all (the new lines of a refresh)
    /// is not said: the result was left.
    pub(super) fn silence_result(&mut self) {
        self.stop_result_say_all();
        let live: Vec<u64> = std::mem::take(&mut self.recognition.live);
        if !live.is_empty() {
            self.speech.cancel(live);
        }
    }

    /// A line of the result being said began or ended.
    pub(super) fn on_result_speech(&mut self, ev: &SpeechEvent) {
        if let SpeechEvent::Finished { id, .. } = *ev {
            self.recognition.live.retain(|said| *said != id);
        }
        match self.recognition.saying.heard(ev) {
            without_pauses::Heard::Reached(line, cues) => {
                self.play_line_cues(cues, None);
                if let Some(shown) = self.recognition.shown.as_mut() {
                    if let Some((start, _)) = shown.text.line_bounds(line) {
                        shown.caret = start;
                    }
                }
            }
            without_pauses::Heard::Spoken => self.feed_result_say_all(None),
            // Interrupted: the rest is not said, and the caret stays on the line it was on.
            without_pauses::Heard::Stopped => self.stop_result_say_all(),
            without_pauses::Heard::Nothing => {}
        }
    }

    /// The line the caret of the result is on, for the braille display:
    /// its text, the caret in it, and where it starts in the result.
    pub(super) fn result_braille_line(&self) -> Option<(String, usize, usize)> {
        let shown = self.recognition.shown.as_ref()?;
        let line = shown.text.line_of(shown.caret);
        let (start, _) = shown.text.line_bounds(line)?;
        Some((shown.text.line_text(line), shown.caret - start, start))
    }

    /// The braille display moves to the line after or before: the caret to
    /// its start, or (`to_end`) to its end. Nothing is said, as for the
    /// other lines a display moves through.
    pub(super) fn result_line_step(&mut self, forward: bool, to_end: bool) {
        let Some(shown) = self.recognition.shown.as_mut() else { return };
        let line = shown.text.line_of(shown.caret);
        let to = if forward { line + 1 } else { line.wrapping_sub(1) };
        if let Some((start, end)) = shown.text.line_bounds(to) {
            shown.caret = if to_end { end.saturating_sub(1).max(start) } else { start };
        }
    }

    /// A routing key over the result's line: the caret to that character;
    /// where the caret is already, the word there is clicked.
    pub(super) async fn result_route(&mut self, offset: usize) {
        let Some(shown) = self.recognition.shown.as_mut() else { return };
        let line = shown.text.line_of(shown.caret);
        let Some((start, end)) = shown.text.line_bounds(line) else { return };
        let offset = offset.clamp(start, end);
        if offset == shown.caret {
            return self.activate_result_word().await;
        }
        shown.caret = offset;
    }

    /// NVDA's activation of a result: a click in the middle of the word at
    /// the caret. Through the window of the object recognized; where the
    /// toolkit tells no place on the screen (GTK 4), on the screen itself, as
    /// also when all of the screen was recognized and not the object.
    pub(super) async fn activate_result_word(&mut self) {
        let Some(shown) = &self.recognition.shown else { return };
        // Between words there is nothing to activate, as in NVDA.
        let Some(rect) = shown.text.word_rect(shown.caret) else { return };
        let (node, area, of_the_object, (dx, dy)) = (shown.node.clone(), shown.found_in, shown.found_in == shown.area, shown.offset);
        let (x, y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
        if of_the_object && matches!(self.point(&node, x - dx, y - dy, auri_ax::PointerAction::LeftClick).await, Ok(true)) {
            return;
        }
        let clicked = match self.recognition.recognizer.clone() {
            Some(recognizer) => {
                self.pointer_own(false);
                recognizer.click(area, x, y).await
            }
            None => false,
        };
        if !clicked {
            self.skip("the word of the recognition result could not be clicked", Some(node));
        }
    }
}
