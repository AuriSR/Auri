//! What the Auri Cursor does besides moving and reading: reading on from
//! where it is, bringing the focus, the pointer, and looking for text.

use super::*;
use auri_ax::PointerAction;
use model::Position;

/// Lines of a window that are read in one go.
const MAX_SAY_ALL_LINES: usize = 200;

impl<P: Provider> Core<P> {
    /// NVDA's review say all: from the line the Auri Cursor is on to the
    /// end of what it reviews, the Auri Cursor going along with the speech.
    /// Any key stops the reading; the Auri Cursor stays where it was then.
    pub(in crate::core) fn review_say_all(&mut self, at: Instant) {
        let Some((model, place)) = self.reviewing() else { return };
        let lines: Vec<(Position, String)> = (place.line..model.lines.len())
            .map(|line| (Position { line, ..Default::default() }, model.lines[line].text()))
            .filter(|(_, text)| !text.trim().is_empty())
            .take(MAX_SAY_ALL_LINES)
            .collect();
        if lines.is_empty() {
            return self.review_say(self.msg(Message::Blank), at);
        }
        self.say_all_begins();
        let notice = self.review.notice.take();
        let mut saying = without_pauses::Saying::default();
        let mut ready = Vec::new();
        for (index, (place, line)) in lines.into_iter().enumerate() {
            let line = line.trim().to_string();
            let line = match (index, &notice) {
                (0, Some(notice)) => format!("{}. {line}", notice.trim_end_matches('.')),
                _ => line,
            };
            let (spoken, cues) = self.line_spoken(Presentation::message(line));
            ready.extend(saying.add(spoken, place, cues));
        }
        ready.extend(saying.flush());
        for (index, lines) in ready.into_iter().enumerate() {
            // The first takes the place of what was being said; the others are queued behind it.
            let said = match index {
                0 => self.say_lines(lines, None, Some(at), Some(COMMAND_GROUP), Priority::Interrupt),
                _ => self.say_lines(lines, None, None, None, Priority::Normal),
            };
            match said {
                Some((id, lines)) => saying.handed(id, lines),
                None => break,
            }
        }
        self.review.saying = saying;
        // Nothing of it could be handed to speech.
        self.say_all_over();
    }

    /// Bring the focus, and the caret where there is one, to where the review is.
    pub(in crate::core) async fn focus_to_review(&mut self, at: Instant) {
        let Some((model, place)) = self.reviewing() else { return };
        let Some(node) = model.piece(place).map(|p| p.node.clone()) else { return };
        let offset = model.text_offset(place);
        let stays = self.tracker.focus.as_ref() == Some(&node);
        if !stays {
            self.caret_moved_by_auri(&node);
        }
        let focused = match stays {
            true => true,
            false => match self.provider.grab_focus(&node).await {
                Ok(done) => done,
                Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
                Err(_) => false,
            },
        };
        let caret_moved = match offset.filter(|_| focused) {
            Some(offset) => self.provider.set_caret(&node, offset).await.is_ok(),
            None => false,
        };
        match (stays, focused, caret_moved) {
            // The caret is where the review is now: its word says so.
            (true, _, true) => self.review_word(1, at),
            // Focus is on its way there, and is announced when it arrives.
            (false, true, _) => {}
            _ => self.review_say(self.msg(Message::LocationUnchanged), at),
        }
    }

    /// The caret to where the Auri Cursor is, without a word, where the text there has one.
    pub(in crate::core) async fn caret_to_review(&mut self) {
        let Some((model, place)) = self.reviewing() else { return };
        let Some((node, offset)) = model.piece(place).map(|p| p.node.clone()).zip(model.text_offset(place)) else { return };
        let _ = self.provider.set_caret(&node, offset).await;
    }

    /// Put the pointer where the review is, and click there when asked to.
    /// A click on something that is not text is first asked of the object
    /// itself: what it does when pressed, the menu it opens. Only then, and
    /// in text, the pointer is moved and the click made with it.
    pub(in crate::core) async fn review_pointer(&mut self, action: PointerAction, at: Instant) {
        let Some((model, place)) = self.reviewing() else { return };
        let Some(piece) = model.piece(place).cloned() else { return };
        let in_text = model.text_offset(place);
        let estimate = model.character_rect(place);
        let parent = model.parents.get(&piece.node).cloned();
        let done = self.msg(match action {
            PointerAction::LeftClick => Message::LeftClick,
            PointerAction::RightClick => Message::RightClick,
            PointerAction::Move => Message::PointerUnavailable,
        });
        if in_text.is_none() {
            let asked = match action {
                PointerAction::LeftClick => self.provider.activate(&piece.node).await,
                PointerAction::RightClick => self.provider.context_menu(&piece.node).await,
                PointerAction::Move => Ok(false),
            };
            match asked {
                Ok(true) => return self.review_say(done, at),
                Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
                _ => {}
            }
        }
        // The middle of the character where the text says where its characters are; of the piece otherwise.
        let target = match in_text.filter(|_| piece.exact) {
            Some(offset) => self.provider.character_extents(&piece.node, offset).await.ok().filter(auri_ax::Rect::has_area).or(estimate),
            None => None,
        }
        .unwrap_or(piece.rect);
        let (x, y) = (target.x + target.width / 2, target.y + target.height / 2);
        let pointed = if self.may_point() { self.point(&piece.node, x, y, action).await } else { Ok(false) };
        match pointed {
            // Orca says nothing when the pointer was put somewhere; a click is confirmed, as NVDA does.
            Ok(true) if action == PointerAction::Move => {}
            Ok(true) => self.review_say(done, at),
            Err(AxError::Unresponsive) => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            _ => {
                // No pointer here (one toolkit has no place on the screen): a
                // click on a label is the click on what the label is in.
                if action == PointerAction::LeftClick {
                    for target in [Some(piece.node.clone()), parent].into_iter().flatten() {
                        if self.provider.activate(&target).await.unwrap_or(false) {
                            return self.review_say(done, at);
                        }
                    }
                }
                let why = if self.may_point() { Message::PointerUnavailable } else { Message::NotInWayland };
                self.review_say(self.msg(why), at)
            }
        }
    }

    /// Ask for the text to look for in the window.
    pub(in crate::core) fn open_review_find(&mut self, forward: bool, at: Instant) {
        self.browse.modal = Some(modal::Modal::Find(String::new(), forward, true));
        self.apply_layers();
        self.say_result(&self.msg(Message::FindPrompt), Some(at));
    }

    /// Move the review to the next (or previous) place the text looked for
    /// last occurs in the window, and read the line it is on.
    pub(in crate::core) fn review_find(&mut self, forward: bool, at: Instant) {
        let (Some(text), Some((model, place))) = (self.browse.searched.clone(), self.reviewing()) else { return };
        let needle = modal::folded(&text);
        let in_line = |line: usize, from: usize, before: Option<usize>| {
            let (chars, places) = model.line_map(line);
            let found = modal::occurrence(&chars, &needle, from, before)?;
            let (piece, offset) = places[found..].iter().flatten().next().copied()?;
            Some(model.place_of(line, piece, offset))
        };
        // Where the character the review is on is in its line as it is read:
        // looking again goes past a place found inside a word.
        let (_, places) = model.line_map(place.line);
        let here = model.piece(place).and_then(|p| p.words().get(place.word).copied()).map_or(0, |(start, _)| start + place.character);
        let column = places.iter().position(|p| *p == Some((place.piece, here))).unwrap_or(0);
        let found = if forward {
            in_line(place.line, column + 1, None).or_else(|| (place.line + 1..model.lines.len()).find_map(|line| in_line(line, 0, None)))
        } else {
            in_line(place.line, 0, Some(column + needle.len().saturating_sub(1)))
                .or_else(|| (0..place.line).rev().find_map(|line| in_line(line, 0, Some(usize::MAX))))
        };
        match found {
            Some(to) => {
                self.review.at = to;
                self.review_line(0, at);
            }
            None => self.review_say(self.msg(Message::NotFound { text: &text }), at),
        }
    }

    /// The find prompt of review was closed without looking for anything:
    /// the word the review is on says where the user is. The key that
    /// closed it is not something else the user did.
    pub(in crate::core) fn review_find_closed(&mut self, at: Instant) {
        self.review_own_key(at);
        match self.review.model.is_some() {
            true => self.review_word(1, at),
            false => self.say_result(&self.msg(Message::ReviewNotIn), Some(at)),
        }
    }
}
