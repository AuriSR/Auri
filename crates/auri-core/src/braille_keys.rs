//! The keys of a braille display run the commands they are bound to (by
//! default those NVDA's BRLTTY driver binds), and NVDA's braille commands
//! are done here: panning, which goes on to the next line at the end of
//! one; the line keys; the routing keys, which move the cursor to the cell
//! (a second press where it is activates in a document) or activate the
//! object. Moving by them says nothing unless the settings want it said. A
//! key stops speech, as one of the keyboard does. In input help a key says what it is and what
//! it does; while the window of input gestures waits for a key, it is that key.

use super::super::*;
use super::{Line, Tag};
use auri_braille::Key;
use auri_control::{BrailleMessages, BrailleTether, RoutingMovesCaret};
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
                self.braille_key_silences(false);
                self.braille_keeps_awake();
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
        self.braille_key_silences(pans);
        self.braille_keeps_awake();
        if let Some(cell) = key.cell() {
            if self.braille_key_at_cell(&command, usize::from(cell), at).await {
                self.braille.presses.press(&command, at, self.cfg.multiple_press_timeout);
                return true;
            }
        }
        if self.braille_moved(&command).await {
            self.braille.presses.press(&command, at, self.cfg.multiple_press_timeout);
            return true;
        }
        self.braille_command(&command, at).await
    }

    /// A key over a cell of the display; false where its command is about none.
    pub(super) async fn braille_key_at_cell(&mut self, id: &str, cell: usize, at: Instant) -> bool {
        if id == "braille.route-to" {
            self.braille_route(cell).await;
            return true;
        }
        self.braille_cell_command(id, cell, at).await
    }

    /// A key of the display stops what is being said, and read on and on, as
    /// a key of the keyboard does; one that pans (`pans`) where the user wants it to.
    pub(super) fn braille_key_silences(&mut self, pans: bool) {
        if pans && !self.cfg.braille.interrupt_speech {
            return;
        }
        self.speech.cancel_all();
        self.stop_say_all();
        self.stop_reading();
    }

    /// NVDA's commands that move the display: false for another command.
    pub(in crate::core) async fn braille_moved(&mut self, id: &str) -> bool {
        match id {
            "braille.scroll-forward" | "braille.scroll-back" => {
                self.braille_pan(id == "braille.scroll-forward").await;
                self.braille_scroll_anew();
            }
            "braille.next-line" | "braille.previous-line" => {
                self.braille_scroll_ends();
                self.braille_line(id == "braille.next-line", false).await;
            }
            // Without a routing key there is no cell to route to, or to say something of.
            "braille.route-to" | "braille.report-formatting" | "braille.select-from" | "braille.select-to" => {}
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

    /// The window forward or back; at an end, the next line or the end of
    /// the one before. False where there is nothing more.
    pub(super) async fn braille_pan(&mut self, forward: bool) -> bool {
        if let Some(flash) = self.braille.flash.as_mut() {
            let moved = if forward { flash.buffer.forward() } else { flash.buffer.back() };
            // A message being read stays its time again.
            if let BrailleMessages::Timeout(seconds) = self.cfg.braille.messages {
                flash.until = Some(Tick::now() + Duration::from_secs(u64::from(seconds)));
            }
            self.braille_show();
            return moved;
        }
        let moved = if forward { self.braille.main.forward() } else { self.braille.main.back() };
        if moved {
            self.braille_show();
            return true;
        }
        self.braille_line(forward, !forward).await
    }

    /// To another line, which is shown from where the cursor goes, also when it looks like the one before.
    async fn braille_line(&mut self, forward: bool, to_end: bool) -> bool {
        let moved = self.braille_line_step(forward, to_end).await;
        if moved {
            self.braille.shown_for = None;
        }
        moved
    }

    /// The cursor of the line shown to the line after or before (the
    /// paragraph, where the display shows those): at its start, or (`to_end`)
    /// at its end. False where there is none.
    async fn braille_line_step(&mut self, forward: bool, to_end: bool) -> bool {
        if self.braille.flash.is_some() {
            return false;
        }
        let Some(line) = self.braille.line.clone() else { return false };
        let by_paragraph = self.cfg.braille.by_paragraph;
        match line {
            Line::Focus { node, start, end, .. } => {
                let unit = if by_paragraph { auri_ax::TextUnit::Paragraph } else { auri_ax::TextUnit::Line };
                let (target, moved) = if forward {
                    let Ok(state) = self.provider.text_state(&node).await else { return false };
                    // The last line: the caret goes to its end.
                    (end.min(state.length), end < state.length)
                } else if start == 0 {
                    return false;
                } else if to_end {
                    (start - 1, true)
                } else {
                    match self.provider.text_unit(&node, start - 1, unit).await {
                        Ok(line) => (line.start, true),
                        Err(_) => return false,
                    }
                };
                let put = self.provider.set_caret(&node, target).await.is_ok();
                if put && moved && self.cfg.braille.speak_on_navigating {
                    let line = self.provider.text_unit(&node, target, unit).await.ok();
                    self.braille_line_said(line.map(|line| text::line_text(&line).to_string()));
                }
                put && moved
            }
            Line::Document { at, review, .. } => {
                let Some(document) = self.browse.document.clone() else { return false };
                let unit = if by_paragraph { Unit::Paragraph } else { Unit::Line };
                let Ok(Some(mut to)) = self.travel(&document, &at, unit, forward).await else { return false };
                // The last line of the document is no other one.
                if to.piece.node == at.piece.node && self.document_range(&to) == self.document_range(&at) {
                    return false;
                }
                if to_end {
                    let range = self.document_range(&to);
                    to.offset = range.end.saturating_sub(1).max(range.start);
                }
                match (review, self.cfg.braille.speak_on_navigating) {
                    (true, said) => {
                        let line = said.then(|| to.piece.text(self.document_range(&to)));
                        self.review_document_put(to);
                        if said {
                            self.braille_line_said(line);
                        }
                    }
                    (false, true) => self.arrive_by_quick_nav(&at, to, unit, Instant::now()).await,
                    (false, false) => self.place(to).await,
                }
                true
            }
            Line::Picture { .. } => {
                let moved = self.review_line_step(forward, to_end);
                if moved && self.cfg.braille.speak_on_navigating {
                    let line = match self.review_shown() {
                        Some(review::Shown::Picture { chars, .. }) => Some(chars.into_iter().collect()),
                        _ => None,
                    };
                    self.braille_line_said(line);
                }
                moved
            }
            Line::Result { .. } => {
                let before = self.result_braille_line();
                self.result_line_step(forward, to_end);
                let now = self.result_braille_line();
                let moved = before.map(|(.., start)| start) != now.as_ref().map(|(.., start)| *start);
                if moved && self.cfg.braille.speak_on_navigating {
                    self.braille_line_said(now.map(|(line, ..)| line));
                }
                moved
            }
            Line::Formula => false,
        }
    }

    /// The line the display went to, said where the user wants it said; what could not be read is not.
    fn braille_line_said(&mut self, line: Option<String>) {
        let Some(line) = line else { return self.unread(None) };
        let line = if line.trim().is_empty() { self.msg(Message::Blank) } else { line.trim().to_string() };
        self.say_presented_result(Presentation::message(line), None);
    }

    /// The character a routing key went to, said where the user wants it said.
    fn braille_routed_to(&mut self, character: Option<char>) {
        let Some(c) = character.filter(|c| self.cfg.braille.speak_on_routing && !matches!(*c, '\n' | '\r' | auri_ax::OBJECT_CHAR)) else { return };
        let said = self.char_moved_onto(c);
        self.say_presented_result(Presentation::message(said), None);
    }

    /// A routing key that moves the Auri Cursor takes the caret along.
    fn routing_takes_the_caret(&self) -> bool {
        match self.cfg.braille.routing_moves_caret {
            RoutingMovesCaret::Never => false,
            RoutingMovesCaret::Automatically => self.cfg.braille.tether == BrailleTether::Auto,
            RoutingMovesCaret::Always => true,
        }
    }

    pub(super) async fn braille_route(&mut self, cell: usize) {
        // The key that sends a message away does nothing else.
        if self.braille_dismiss() {
            return self.braille_show();
        }
        self.braille_scroll_ends();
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
            Line::Focus { node, start, end, places, shown, pending } => {
                // Among the cells typed that are no text yet, the next one typed goes there.
                if let Some((at, count)) = pending.filter(|(at, count)| (*at..at + count).contains(&char)) {
                    // Within the marks around them.
                    let cells = count.saturating_sub(3);
                    self.braille_input().put_cursor(char.saturating_sub(at + 1).min(cells));
                    return;
                }
                let cursor = self.braille.main.regions().last().and_then(|r| r.cursor);
                // Where the caret is already: NVDA activates the selection, which in a field is nothing.
                if cursor != Some(char) {
                    // The text after the cells typed on the display is as far back, and the mark before it is none.
                    let after = pending.filter(|(at, _)| char >= *at).map_or(0, |(_, count)| count);
                    let Some(place) = places.get(char - after).or(places.last()) else { return };
                    // A mark around the text stands for the character after it, which is the one said.
                    let character = shown.chars().nth(*place);
                    let place = start + *place as i32;
                    if self.provider.set_caret(&node, place).await.is_ok() {
                        self.braille_routed_to(character.filter(|_| place < end));
                    }
                }
            }
            Line::Document { at, review, chars } => {
                // What an object is, shown before it, stands for the object.
                let Some(shown) = chars.get(char).or(chars.last()) else { return };
                let offset = shown.offset;
                let to = At { piece: at.piece.clone(), offset };
                let character = at.piece.chars.get(offset).copied();
                // Where the reading is: what is there is activated. A selection has no such place (NVDA).
                let here = self.braille.main.regions().last().is_some_and(|r| r.cursor.is_some()) && offset == at.offset;
                if review {
                    self.review_document_put(to.clone());
                    if self.routing_takes_the_caret() {
                        self.place(to).await;
                    }
                } else if here {
                    return self.activate(Instant::now()).await;
                } else {
                    self.place(to).await;
                }
                self.braille_routed_to(character);
            }
            Line::Picture { line, places } => {
                let place = places.iter().skip(char).find_map(|p| *p).or_else(|| places.iter().rev().find_map(|p| *p));
                if let Some((piece, offset)) = place {
                    self.review_put(line, piece, offset);
                    if self.routing_takes_the_caret() {
                        self.caret_to_review().await;
                    }
                    let at = match self.review_shown() {
                        Some(review::Shown::Picture { chars, cursor, .. }) => cursor.and_then(|at| chars.get(at).copied()),
                        _ => None,
                    };
                    self.braille_routed_to(at);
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
