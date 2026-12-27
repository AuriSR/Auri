//! The keys of a braille display run the commands they are bound to (by
//! default those NVDA's BRLTTY driver binds), and NVDA's braille commands
//! are done here: panning, which goes on to the next line at the end of
//! one; the line keys; the routing keys, which move the cursor to the cell
//! (a second press where it is activates in a document) or activate the
//! object. Moving by them says nothing (NVDA's "speak when navigating by
//! line or paragraph" is off). In input help a key says what it is and what
//! it does; while the window of input gestures waits for a key, it is that key.

use super::super::*;
use super::{Line, Tag};
use auri_braille::Key;
use auri_control::BrailleMessages;
use doc::{At, Unit};

/// The command a display's key ran last, when, and how many times running.
#[derive(Default)]
pub(super) struct Presses {
    last: Option<(String, Instant, u8)>,
}

impl Presses {
    /// How many times `id` is run: once more than the last time when it came again within
    /// `timeout`, else once (NVDA's repeat count of a script, its gesture any).
    pub(super) fn press(&mut self, id: &str, at: Instant, timeout: Duration) -> u8 {
        let repeat = match &self.last {
            Some((last, when, n)) if last == id && at.saturating_duration_since(*when) <= timeout => n.saturating_add(1),
            _ => 1,
        };
        self.last = Some((id.to_string(), at, repeat));
        repeat
    }

    /// Another command ran (from the keyboard): the next press is a first one.
    pub(super) fn forget(&mut self) {
        self.last = None;
    }
}

impl<P: Provider> Core<P> {
    /// Another command ran: the display's key pressed next is pressed once.
    pub(in crate::core) fn forget_display_presses(&mut self) {
        self.braille.presses.forget();
    }

    /// A key of the display: false when its command stops Auri.
    pub(super) async fn braille_key(&mut self, key: Key) -> bool {
        let at = Instant::now();
        let Some(name) = key.name() else {
            if self.helping {
                self.braille_keyboard_help(key, at);
            } else if self.braille_key_to_remote(key) {
                // Controlling another computer, its keys go there whatever sleeps here, as NVDA hands every gesture
                // to Remote Access before its sleep mode.
            } else if !self.focus_asleep() {
                // In sleep mode the application has its keys, and braille input types nothing, as NVDA's.
                self.braille_typed(key).await;
            }
            return true;
        };
        if self.display_keys.take(name) {
            return true;
        }
        let command = self.display_keys.command(name);
        // Panning goes on in input help, as NVDA's (`bypassInputHelp`): a long message can be read.
        let pans = matches!(command.as_deref(), Some("braille.scroll-back" | "braille.scroll-forward"));
        if self.helping && !pans {
            let gesture = auri_braille::key_names::gesture(name);
            self.input_help_key(&gesture, command.as_deref(), at);
            return true;
        }
        if self.braille_key_to_remote(key) {
            return true;
        }
        let Some(command) = command else { return true };
        match (command.as_str(), key) {
            ("braille.route-to", Key::Route(cell)) => {
                self.braille.presses.press(&command, at, self.cfg.multiple_press_timeout);
                self.braille_route(usize::from(cell)).await
            }
            (id, _) if self.braille_moved(id).await => {
                self.braille.presses.press(id, at, self.cfg.multiple_press_timeout);
            }
            (id, _) => return self.braille_command(id, at).await,
        }
        true
    }

    /// NVDA's commands that move the display: false for another command.
    pub(in crate::core) async fn braille_moved(&mut self, id: &str) -> bool {
        match id {
            "braille.scroll-forward" => self.braille_pan(true).await,
            "braille.scroll-back" => self.braille_pan(false).await,
            "braille.next-line" => self.braille_line(true, false).await,
            "braille.previous-line" => self.braille_line(false, false).await,
            // Without a routing key there is no cell to route to.
            "braille.route-to" => {}
            _ => return false,
        }
        true
    }

    /// A command of a display's key (any command may be given one): false when it stops Auri.
    /// Pressed again soon, it is pressed twice, as a key of the keyboard is.
    pub(super) async fn braille_command(&mut self, id: &str, at: Instant) -> bool {
        let repeat = self.braille.presses.press(id, at, self.cfg.multiple_press_timeout);
        self.braille_key_pressed();
        let before = self.braille_command_starts();
        let go_on = self.run_command(id, repeat, at).await;
        self.braille_command_done(id, before);
        go_on
    }

    /// The window forward or back; at an end, the next line or the end of the one before.
    async fn braille_pan(&mut self, forward: bool) {
        if let Some(flash) = self.braille.flash.as_mut() {
            let _ = if forward { flash.buffer.forward() } else { flash.buffer.back() };
            // A message being read stays its time again.
            if let BrailleMessages::Timeout(seconds) = self.cfg.braille.messages {
                flash.until = Some(Tick::now() + Duration::from_secs(u64::from(seconds)));
            }
            return self.braille_show();
        }
        let moved = if forward { self.braille.main.forward() } else { self.braille.main.back() };
        if moved {
            return self.braille_show();
        }
        self.braille_line(forward, !forward).await;
    }

    /// The cursor of the line shown to the line after or before: at its start, or (`to_end`) at its end.
    async fn braille_line(&mut self, forward: bool, to_end: bool) {
        if self.braille.flash.is_some() {
            return;
        }
        let Some(line) = self.braille.line.clone() else { return };
        match line {
            Line::Focus { node, start, end, .. } => {
                let target = if forward {
                    let Ok(state) = self.provider.text_state(&node).await else { return };
                    // The last line: the caret goes to its end.
                    end.min(state.length)
                } else if start == 0 {
                    return;
                } else if to_end {
                    start - 1
                } else {
                    match self.provider.text_unit(&node, start - 1, auri_ax::TextUnit::Line).await {
                        Ok(line) => line.start,
                        Err(_) => return,
                    }
                };
                let _ = self.provider.set_caret(&node, target).await;
            }
            Line::Document { at, review, .. } => {
                let Some(document) = self.browse.document.clone() else { return };
                let Ok(Some(mut to)) = self.travel(&document, &at, Unit::Line, forward).await else { return };
                if to_end {
                    let line = auri_text::layout::line_of(&to.piece.lines, to.offset);
                    if let Some(range) = to.piece.lines.get(line) {
                        to.offset = range.end.saturating_sub(1).max(range.start);
                    }
                }
                if review {
                    self.review_document_put(to);
                } else {
                    self.place(to).await;
                }
            }
            Line::Picture { .. } => {
                let _ = self.review_line_step(forward, to_end);
            }
            Line::Result { .. } => self.result_line_step(forward, to_end),
            Line::Formula => {}
        }
    }

    pub(super) async fn braille_route(&mut self, cell: usize) {
        if self.braille.flash.take().is_some() {
            return self.braille_show();
        }
        let Some(routed) = self.braille.main.route(cell) else { return };
        let (tag, char) = (routed.tag.clone(), routed.char);
        match tag {
            Tag::Object(node) => {
                let _ = self.provider.activate(&node).await;
            }
            Tag::Line => self.braille_route_line(char).await,
            Tag::Context | Tag::Message => {}
        }
    }

    /// The cursor of the line shown to its character `char`.
    async fn braille_route_line(&mut self, char: usize) {
        let Some(line) = self.braille.line.clone() else { return };
        match line {
            Line::Focus { node, start, pending, .. } => {
                let cursor = self.braille.main.regions().last().and_then(|r| r.cursor);
                // Where the caret is already: NVDA activates the selection, which in a field is nothing.
                if cursor != Some(char) {
                    // The cells typed on the display are no text: one of them is where the caret is, and the text after them is as far back.
                    let char = match pending {
                        Some((at, count)) if char >= at + count => char - count,
                        Some((at, _)) if char >= at => at,
                        _ => char,
                    };
                    let _ = self.provider.set_caret(&node, start + char as i32).await;
                }
            }
            Line::Document { at, review, offsets } => {
                // A role shown before an object stands for the object.
                let offset = offsets.iter().skip(char).find_map(|o| *o).or_else(|| offsets.iter().rev().find_map(|o| *o));
                let Some(offset) = offset else { return };
                let to = At { piece: at.piece.clone(), offset };
                if review {
                    self.review_document_put(to);
                } else if offset == at.offset {
                    // Where the reading is: what is there is activated.
                    self.activate(Instant::now()).await;
                } else {
                    self.place(to).await;
                }
            }
            Line::Picture { line, places } => {
                let place = places.iter().skip(char).find_map(|p| *p).or_else(|| places.iter().rev().find_map(|p| *p));
                if let Some((piece, offset)) = place {
                    self.review_put(line, piece, offset);
                }
            }
            Line::Result { start } => self.result_route(start + char).await,
            Line::Formula => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Presses;
    use std::time::{Duration, Instant};

    #[test]
    fn a_command_again_within_the_time_is_run_once_more_and_another_or_later_once() {
        let (mut presses, at, timeout) = (Presses::default(), Instant::now(), Duration::from_millis(500));
        assert_eq!(presses.press("review.current-line", at, timeout), 1);
        assert_eq!(presses.press("review.current-line", at + Duration::from_millis(400), timeout), 2);
        assert_eq!(presses.press("review.current-line", at + Duration::from_millis(800), timeout), 3);
        assert_eq!(presses.press("review.current-line", at + Duration::from_millis(1400), timeout), 1);
        assert_eq!(presses.press("read.time", at + Duration::from_millis(1500), timeout), 1);
    }
}
