//! What is said when the text under the caret changes: characters typed,
//! text deleted, and the selection growing or shrinking.

use super::text_end::AT_THE_END;
use super::*;

/// The text at `start`, `length` characters long, taken out of a line that
/// was read: only when the line holds all of it, and has one character for
/// every offset it says it covers (an application may count otherwise).
fn part_of_line(line: &TextSpan, start: i32, length: i32) -> Option<String> {
    let end = start.checked_add(length)?;
    if length <= 0 || start < line.start || end > line.end {
        return None;
    }
    let covered = usize::try_from(i64::from(line.end) - i64::from(line.start)).ok()?;
    if line.text.chars().count() != covered {
        return None;
    }
    let from = (start - line.start) as usize;
    Some(slice(&line.text, from, from + length as usize).to_string())
}

impl<P: Provider> Core<P> {
    /// What is selected goes with its text: GTK 4 reports no change of the
    /// selection when something is typed over it. True when all of it went.
    fn selection_follows(&mut self, at: i32, removed: i32, inserted: i32) -> bool {
        let Some(t) = self.text.as_mut() else { return false };
        let Some(old) = range(t.selection).filter(|r| !r.is_empty()) else { return false };
        let left = auri_text::selection_after_edit(Some(old), at.max(0) as usize, removed.max(0) as usize, inserted.max(0) as usize);
        t.selection = left.and_then(|r| Some((i32::try_from(r.start).ok()?, i32::try_from(r.end).ok()?)));
        t.selection.is_none()
    }

    pub(in crate::core) async fn on_text_inserted(&mut self, node: NodeId, start: i32, length: i32, told: Option<auri_ax::ChangedText>, arrival: Instant) {
        if !self.tracked(&node) || length <= 0 || start.checked_add(length).is_none() {
            return;
        }
        if self.terminal.is_some() {
            return self.terminal_reported(&node).await;
        }
        // No place: at the end of the text.
        let start = match start {
            0.. => start,
            AT_THE_END => match self.put_in_at_the_end(&node, length).await {
                Some(start) => start,
                None => return,
            },
            _ => return,
        };
        self.text_counted(length);
        self.selection_follows(start, 0, length);
        self.misspelt.moved_on(start, length);
        if let Some(t) = self.text.as_mut() {
            t.said_word = None;
        }
        let cause = self.cause(arrival);
        // Text braille input typed: as typed, its characters said unless a contracted word was typed at once.
        let braille = self.braille_typed_lately(arrival);
        if self.completed_in_cell(start, length, told.as_ref(), arrival) {
            self.refresh_line(start).await;
            let caret = self.text.as_ref().map_or(0, |t| t.caret);
            return self.caret_in_cell(&node, caret, arrival).await;
        }
        // As many characters as keys were typed, whatever key came after them: typed too.
        let (count, unheard) = (length as usize, self.unheard());
        let mut by_keys = self.typed_keys.typed(count, unheard, arrival);
        // Enter right after them: its line break is one more.
        if !by_keys && count > 1 && matches!(cause, Some(KeyCause::Enter)) {
            by_keys = self.typed_keys.typed(count - 1, unheard, arrival);
        }
        let more_than_typed = !by_keys && count > 1 && matches!(cause, Some(KeyCause::Typing));
        let taken = self.typed_keys.taken_at(start, arrival).filter(|_| more_than_typed);
        let by_shortcut = matches!(cause, Some(KeyCause::Shortcut | KeyCause::Format(_) | KeyCause::Paste));
        let typed = matches!(cause, Some(KeyCause::Typing | KeyCause::Enter)) || braille.is_some() || (by_shortcut && by_keys);
        let pasted = by_shortcut && !typed;
        // Read the line as it is now; for a one-line field this also settles
        // whether its content is hidden.
        self.refresh_line(start).await;
        if self.is_protected() {
            // One character typed into a hidden field: say that, and nothing about it. Where no
            // key reaches Auri, whatever came into it at once was typed.
            if ((typed && length == 1) || self.cfg.keyless) && self.cfg.echo_characters {
                self.say_echo(self.star(), Some(arrival));
            }
            return;
        }
        // What was inserted is in the line that was just read, when that line
        // holds all of it: it is not asked for a second time.
        let in_line = self.text.as_ref().and_then(|t| t.line.as_ref()).and_then(|line| part_of_line(line, start, length));
        // A character already said from the keyboard, its report late: not said again.
        let by_keyboard = self.typed_reported(if typed && (by_keys || count == 1) { count } else { 0 });
        if by_keyboard == count {
            for (index, _) in in_line.iter().flat_map(|t| t.chars().enumerate()).filter(|(_, c)| misspelt::ends_word(*c)) {
                self.word_typed(&node, start + index as i32);
            }
            return;
        }
        if !(typed || pasted) {
            return;
        }
        if length > MAX_SPOKEN_CHANGE {
            self.typed_keys.completed(arrival);
            return self.say_text(self.msg(Message::Inserted { count: length }), Some(arrival));
        }
        let text = match in_line {
            Some(text) => text,
            // An object that no longer holds it (an online editor empties the box it takes keys
            // in at once): what the application said it inserted.
            None => match (self.provider.text_range(&node, start, start.saturating_add(length)).await, told) {
                (Ok(text), _) if !text.is_empty() => text,
                (_, Some(told)) => told.text().to_string(),
                (Ok(text), None) => text,
                (Err(_), None) => return,
            },
        };
        // A word the application corrected as it was typed comes back with what was typed after
        // it. The word itself is nothing that was typed now.
        let corrected = taken.and_then(|taken| self.typed_keys.corrected(taken, &text, arrival));
        let (text, start) = match corrected {
            Some(more) => (text.chars().skip(count - more).collect(), start + (count - more) as i32),
            None => (text, start),
        };
        if text.is_empty() {
            return;
        }
        if typed {
            let told = || text.chars().skip(by_keyboard).collect();
            self.addons_tell(auri_control::addon_wire::event::TYPED, || Some(auri_control::addon_wire::Event::Typed { text: told() }));
        }
        // A new line the editor indented: its indentation (NVDA's new line report).
        if matches!(cause, Some(KeyCause::Enter)) && self.new_line_indent(&text, arrival) {
            return;
        }
        // One character, or as many as there were keys, or a key held down.
        let held = || matches!(cause, Some(KeyCause::Typing)) && typed_keys::held(&text);
        if typed && (count == 1 || (braille.is_none() && ((by_keys && !typed_keys::composed(&text)) || corrected.is_some() || held()))) {
            // The characters of a contracted word braille input typed, a key each, are not
            // said (NVDA suppresses them); the word is, as it ends.
            self.echo_typed(&node, start, &text, by_keyboard, braille != Some(false), arrival).await;
        } else if braille == Some(false) {
            // A contracted word braille input typed: NVDA says the word, not its characters.
            if self.cfg.echo_words && !text.trim().is_empty() {
                self.say_echo(text.trim().to_string(), Some(arrival));
            }
        } else {
            // Pasted text, or more than was typed arriving at once (completion, input methods).
            if more_than_typed {
                self.typed_keys.completed(arrival);
            }
            self.say_text(self.speakable(&text), Some(arrival));
        }
    }

    /// The word that ends right before `offset` on its line.
    pub(in crate::core) async fn word_before(&mut self, offset: i32) -> Option<String> {
        let line = self.line_at(offset.checked_sub(1)?).await?;
        let before = slice(&line.text, 0, (offset - line.start).max(0) as usize);
        let word: String =
            before.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '\'' || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
        (!word.is_empty()).then_some(word)
    }

    pub(in crate::core) async fn on_text_deleted(&mut self, node: NodeId, start: i32, length: i32, told: Option<auri_ax::ChangedText>, arrival: Instant) {
        let Some(end) = start.checked_add(length).filter(|_| start >= 0 && length > 0) else { return };
        if !self.tracked(&node) {
            return;
        }
        self.misspelt.forget();
        if self.terminal.is_some() {
            return self.terminal_reported(&node).await;
        }
        self.text_counted(-length);
        let selection_went = self.selection_follows(start, length, 0);
        if let Some(t) = self.text.as_mut() {
            t.said_word = None;
        }
        let cause = self.cause(arrival);
        if matches!(cause, Some(KeyCause::Typing)) {
            self.typed_keys.took_away(start, length as usize, arrival);
            self.cell_text_taken(start, told.as_ref());
        }
        if self.is_protected() {
            self.say_hidden_removed(cause, length, arrival);
            // The field may have stopped being hidden (emptied, for one).
            self.refresh_line(start).await;
            return;
        }
        // What was removed can only be known from the line as it was before.
        // Take it out of the remembered line here, rather than reading the
        // line again: with several deletions waiting, the application's text
        // is already ahead of the one being handled.
        let mut removed = None;
        // No line of this object was ever read: nothing is known of it yet, not even whether it is hidden.
        let never_read = self.text.as_ref().is_none_or(|t| t.line.is_none());
        if let Some(l) = self.text.as_mut().and_then(|t| t.line.as_mut()).filter(|l| start >= l.start && end <= l.end) {
            let from = (start - l.start) as usize;
            let cut = slice(&l.text, from, from + length as usize).to_string();
            l.text = format!("{}{}", slice(&l.text, 0, from), slice(&l.text, from + length as usize, usize::MAX));
            l.end -= length;
            // Pictures after the cut come nearer; one it cut into is gone.
            l.whole = l
                .whole
                .iter()
                .filter(|(a, b)| *b <= start || *a >= end)
                .map(|&(a, b)| if a >= end { (a - length, b - length) } else { (a, b) })
                .collect();
            removed = Some(cut);
        } else if let Some(t) = self.text.as_mut().filter(|t| t.line.as_ref().is_some_and(|l| start < l.end && end > l.start)) {
            // More than this line went, and nothing of it says what is there now.
            t.line = None;
        }
        // A field of one line that shows its content may come to hide it: its line says so when it is
        // read. It needs no reading first where the application tells with the report what it
        // removed, and that is what stood there: then it hides nothing.
        let one_line = self.text.as_ref().is_none_or(|t| t.single_line);
        let shows = !never_read && (!one_line || (removed.is_some() && told.as_ref().map(auri_ax::ChangedText::text) == removed.as_deref()));
        // Where the remembered line does not hold what was removed (a Backspace at the start of
        // a line takes a character of the line before; a line never read holds nothing), it is
        // what the application said it removed. The line comes first: one toolkit tells spaces
        // in place of the characters.
        if removed.is_none() {
            removed = told.map(|told| told.text().to_string());
        }
        let more_waiting =
            self.queue.any_pending(|k| matches!(k, EventKind::TextDeleted { node: n, .. } | EventKind::TextInserted { node: n, .. } if n == &node));
        // An object nothing is known of is read before a word of it is said: it may be hidden.
        let read = !more_waiting || never_read;
        if read && !shows {
            self.refresh_line(start).await;
            // Reading the line may have found the field hidden now (its
            // content was shown when it gained focus and is masked since):
            // then what was just cut out of the remembered line is not said.
            if self.is_protected() {
                self.say_hidden_removed(cause, length, arrival);
                return;
            }
        }
        if selection_went && !more_waiting && matches!(cause, Some(KeyCause::Shortcut)) {
            // Cut (NVDA's words).
            self.say_text(self.msg(Message::SelectionRemoved), Some(arrival));
        }
        self.say_removed(cause, removed, (start, length, selection_went), arrival).await;
        // Said first: an application may take its time to answer, and the user waits for the character, not for the line.
        if read && shows {
            self.refresh_line(start).await;
        }
    }

    /// Say that Backspace removed `length` characters of a hidden text: how many, never which.
    fn say_hidden_removed(&mut self, cause: Option<KeyCause>, length: i32, arrival: Instant) {
        match cause {
            Some(KeyCause::Backspace) if length == 1 => self.say_echo(self.star(), Some(arrival)),
            Some(KeyCause::Backspace) => self.say_echo(self.msg(Message::Deleted { count: length }), Some(arrival)),
            // Where no key reaches Auri. More than one is the login screen itself emptying its field.
            None if self.cfg.keyless && length == 1 && self.cfg.echo_characters => self.say_echo(self.star(), Some(arrival)),
            _ => {}
        }
    }

    /// Say what a key removed at `start`, `length` characters: what went,
    /// or, for Delete, what came to the caret. `selected`: it was what was selected.
    async fn say_removed(&mut self, cause: Option<KeyCause>, removed: Option<String>, (start, length, selected): (i32, i32, bool), arrival: Instant) {
        match cause {
            Some(KeyCause::Backspace) => match removed {
                Some(text) if length == 1 => self.say_echo(text.chars().next().map(|c| self.char_name(c)).unwrap_or_default(), Some(arrival)),
                Some(text) if length <= MAX_SPOKEN_CHANGE => self.say_text(self.speakable(&text), Some(arrival)),
                // One character nobody can name is not counted aloud: nothing is said of it.
                _ if length == 1 => self.skip("a removed character that cannot be read", self.text.as_ref().map(|t| t.node.clone())),
                _ => self.say_text(self.msg(Message::Deleted { count: length }), Some(arrival)),
            },
            Some(KeyCause::Delete) => {
                if let Some(t) = self.text.as_mut() {
                    t.caret = start;
                }
                // NVDA's Delete reads the character it brought to the caret, Control+Delete the word.
                let unit = if length == 1 || selected { MoveUnit::Character } else { MoveUnit::Word };
                self.speak_at_caret(unit, start, Some(arrival)).await;
            }
            _ => {}
        }
    }

    pub(in crate::core) async fn on_selection_changed(&mut self, node: NodeId, arrival: Instant) {
        if !self.tracked(&node) {
            return;
        }
        if self.queue.any_pending(|k| matches!(k, EventKind::SelectionChanged(n) if n == &node)) {
            return;
        }
        let Ok(state) = self.provider.text_state(&node).await else { return };
        // Of text that went, nothing can be read any more: it is said with the report of that, which comes after this one.
        if state.selection.is_none() && self.queue.any_pending(|k| matches!(k, EventKind::TextDeleted { node: n, .. } if n == &node)) {
            return;
        }
        let Some(t) = self.text.as_mut() else { return };
        let (old, new) = (t.selection, state.selection);
        t.selection = new;
        t.caret = state.caret;
        if old != new {
            let (start, end) = new.unwrap_or((state.caret, state.caret));
            self.addons_tell(auri_control::addon_wire::event::SELECTION, || Some(auri_control::addon_wire::Event::Selection { start, end }));
        }
        if !matches!(self.cause(arrival), Some(KeyCause::Move { select: true, .. } | KeyCause::Shortcut | KeyCause::Format(_) | KeyCause::Paste)) {
            return;
        }
        let changes = selection_change(range(old), range(new));
        if changes.is_empty() {
            return;
        }
        let mut parts = Vec::new();
        for change in changes {
            let (r, selected) = match change {
                SelectionChange::Selected(r) => (r, true),
                SelectionChange::Unselected(r) => (r, false),
            };
            let n = r.len() as i32;
            let text = if self.is_protected() || n > MAX_SPOKEN_CHANGE {
                None
            } else {
                self.provider.text_range(&node, r.start as i32, r.end as i32).await.ok()
            };
            parts.push(match text.as_deref().map(|t| classify(t, false)) {
                Some(Content::Text(t)) if selected => self.msg(Message::Selected { text: &self.word_said(t) }),
                Some(Content::Text(t)) => self.msg(Message::Unselected { text: &self.word_said(t) }),
                Some(Content::Blank) if selected => self.msg(Message::BlankSelected),
                Some(Content::Blank) => self.msg(Message::BlankUnselected),
                Some(Content::Masked(_)) | None if selected => self.msg(Message::CountSelected { count: n }),
                Some(Content::Masked(_)) | None => self.msg(Message::CountUnselected { count: n }),
            });
        }
        self.say_text(parts.join(". "), Some(arrival));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: i32, end: i32, text: &str) -> TextSpan {
        TextSpan { start, end, text: text.into(), whole: Vec::new() }
    }

    #[test]
    fn what_was_typed_is_taken_from_the_line_only_when_the_line_holds_all_of_it() {
        let read = line(10, 16, "çay v\n");
        assert_eq!(part_of_line(&read, 10, 1).as_deref(), Some("ç"));
        assert_eq!(part_of_line(&read, 13, 2).as_deref(), Some(" v"));
        assert_eq!(part_of_line(&read, 15, 1).as_deref(), Some("\n"));
        // Before the line, past its end, or nothing at all: the application is asked.
        assert_eq!(part_of_line(&read, 9, 2), None);
        assert_eq!(part_of_line(&read, 15, 2), None);
        assert_eq!(part_of_line(&read, 12, 0), None);
        assert_eq!(part_of_line(&read, i32::MAX, 1), None);
        // A line that does not have one character for every offset it covers
        // (an application that counts otherwise) says nothing about offsets.
        assert_eq!(part_of_line(&line(10, 16, "çay"), 10, 1), None);
        assert_eq!(part_of_line(&line(16, 10, "çay v\n"), 10, 1), None);
    }
}
