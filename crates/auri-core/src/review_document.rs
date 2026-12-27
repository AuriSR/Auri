//! Document review of the Auri Cursor: NVDA's review cursor in the
//! document of browse mode. It moves through the lines, words and
//! characters browse mode reads, without moving the reading, and follows
//! the reading when that moves. What it says is what browse mode says of
//! the same line, word or character. Its say all is browse mode's, from
//! the Auri Cursor: that one moves the reading (NVDA's does not).

use super::*;
use auri_ax::AxResult;
use auri_rules::Fragment;
use auri_text::layout::{line_of, word_around};
use auri_text::Range;
use doc::{At, Came, Unit, PIECE_FRESH};


/// Where document review is.
#[derive(Default)]
pub(super) struct DocumentReview {
    /// The document and the place in it; `None`: where the reading is.
    pub(super) at: Option<(NodeId, At)>,
    /// Where the reading of browse mode was when the Auri Cursor last looked.
    pub(super) seen: Option<(NodeId, usize)>,
}

/// The characters of a line that are its own: the break that ends it is not one.
fn own_end(piece: &doc::Loaded, line: Range) -> usize {
    let mut end = line.end;
    while end > line.start && piece.chars.get(end - 1) == Some(&'\n') {
        end -= 1;
    }
    end
}

impl<P: Provider> Core<P> {
    /// Where document review is: where it was left, read again when it is
    /// old, or where the reading of browse mode is.
    pub(super) async fn document_review_place(&mut self, document: &NodeId) -> AxResult<At> {
        if let Some((_, at)) = self.review.document.at.clone().filter(|(of, _)| of == document) {
            if at.piece.read.elapsed() < PIECE_FRESH {
                return Ok(at);
            }
            match self.load(&at.piece.node).await {
                Ok(piece) => {
                    let offset = at.offset.min(piece.len().saturating_sub(1));
                    return Ok(At { piece, offset });
                }
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                // It went away: from where the reading is.
                Err(_) => {}
            }
        }
        let (at, _) = self.resolve(document).await?;
        self.browse.at = Some(at.clone());
        self.review.document.seen = self.reading_key();
        Ok(at)
    }

    /// A command of the Auri Cursor in document review.
    pub(super) async fn document_review_command(&mut self, id: &str, repeat: u8, at: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        // Looking for text is browse mode's: the Auri Cursor follows the reading there.
        let find = match id {
            "review.find" => Some("find.start"),
            "review.find-next" => Some("find.next"),
            "review.find-previous" => Some("find.previous"),
            _ => None,
        };
        if let Some(find) = find {
            self.browse_command(find, at).await;
            return;
        }
        let from = match self.document_review_place(&document).await {
            Ok(from) => from,
            Err(e) => {
                // What was to be told first (the mode) is not kept for something said later.
                self.review.notice = None;
                return self.say_document_error(e, at);
            }
        };
        let line = from.piece.lines[line_of(&from.piece.lines, from.offset)];
        let within = |offset: usize| Some(At { piece: from.piece.clone(), offset });
        let moved = match id {
            "review.home" => self.edge_of_document(&document, false).await,
            "review.end" => self.edge_of_document(&document, true).await,
            "review.previous-line" => self.travel(&document, &from, Unit::Line, false).await,
            "review.next-line" => self.travel(&document, &from, Unit::Line, true).await,
            "review.previous-word" => self.travel(&document, &from, Unit::Word, false).await,
            "review.next-word" => self.travel(&document, &from, Unit::Word, true).await,
            // The characters stay in their line, as NVDA's do.
            "review.previous-character" => Ok((from.offset > line.start).then(|| within(from.offset - 1)).flatten()),
            "review.next-character" => Ok((from.offset + 1 < own_end(&from.piece, line)).then(|| within(from.offset + 1)).flatten()),
            "review.start-of-line" => Ok(within(line.start)),
            "review.end-of-line" => Ok(within(own_end(&from.piece, line).saturating_sub(1).max(line.start))),
            _ => Ok(Some(from.clone())),
        };
        let to = match moved {
            Ok(Some(to)) => to,
            // At an edge NVDA says so, and then what the Auri Cursor is on.
            Ok(None) => {
                let edge = match id {
                    "review.previous-character" => Message::Left,
                    "review.next-character" => Message::Right,
                    "review.home" => Message::Top,
                    _ if id.contains("previous") => Message::Top,
                    _ => Message::Bottom,
                };
                self.review.notice = Some(self.msg(edge));
                from.clone()
            }
            Err(e) => {
                self.review.notice = None;
                return self.say_document_error(e, at);
            }
        };
        self.review.document.at = Some((document, to.clone()));
        match id {
            "review.home" | "review.end" | "review.previous-line" | "review.next-line" => self.document_review_line(&to, 1, at).await,
            "review.current-line" => self.document_review_line(&to, repeat, at).await,
            "review.previous-word" | "review.next-word" => self.document_review_unit(&from, &to, Unit::Word, 1, at),
            "review.current-word" => self.document_review_unit(&to, &to, Unit::Word, repeat, at),
            "review.start-of-line" | "review.end-of-line" | "review.previous-character" | "review.next-character" => {
                self.document_review_unit(&from, &to, Unit::Character, 1, at)
            }
            "review.current-character" => self.document_review_unit(&to, &to, Unit::Character, repeat, at),
            // From the Auri Cursor on, by browse mode's say all: the reading goes along, and the Auri Cursor with it.
            "review.say-all" => {
                self.place(to).await;
                self.review.document.seen = self.reading_key();
                self.start_reading(false, true, Some(at)).await;
            }
            "review.focus-here" => self.document_review_focus(&to, at).await,
            "review.route-pointer" => self.document_review_pointer(&to, auri_ax::PointerAction::Move, at).await,
            "review.left-click" => self.document_review_pointer(&to, auri_ax::PointerAction::LeftClick, at).await,
            "review.right-click" => self.document_review_pointer(&to, auri_ax::PointerAction::RightClick, at).await,
            _ => self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)),
        }
    }

    /// What was to be told first (an edge, the mode), then the presentation.
    fn document_review_say(&mut self, mut presentation: Presentation, contents: String, at: Instant) {
        if let Some(notice) = self.review.notice.take() {
            presentation.fragments.insert(0, Fragment::Message(notice));
        }
        self.review_reads(Contents::Text(contents));
        self.say_presented_result(presentation, Some(at));
    }

    /// The line the Auri Cursor is on, as browse mode says it. Twice:
    /// spelled; three times: spelled with a word for each letter.
    async fn document_review_line(&mut self, to: &At, repeat: u8, at: Instant) {
        let line = to.piece.lines[line_of(&to.piece.lines, to.offset)];
        let text = to.piece.text(line);
        let mut presentation = match repeat {
            0 | 1 => self.presentation_of(&to.piece.clone(), line, true, Came::Moving).await,
            _ if text.trim().is_empty() => Presentation::message(self.msg(Message::Blank)),
            2 => Presentation::message(self.spelled(text.trim())),
            _ => Presentation::message(self.spelled_in_words(text.trim())),
        };
        // Read as a line of the document: its indentation, as browse mode's
        // (NVDA's review shares its tree interceptor). Not where a switch of
        // the mode brought review (`repeat` 0: NVDA says that with no unit).
        if repeat == 1 {
            self.document_line_indent(to, &mut presentation, Some(at));
        }
        self.document_review_say(presentation, text, at);
    }

    /// A word or a character, as browse mode says it when its reading comes
    /// there from `from`. The current word twice: spelled, three times with
    /// a word for each letter; the current character twice: its word, three
    /// times: its value.
    fn document_review_unit(&mut self, from: &At, to: &At, unit: Unit, repeat: u8, at: Instant) {
        let piece = &to.piece;
        let (text, presentation) = match unit {
            Unit::Character => {
                let c = piece.chars.get(to.offset).copied().filter(|c| *c != '\n');
                let text = c.map(String::from).unwrap_or_default();
                let presentation = match (c, repeat) {
                    (Some(c), 2) => Presentation::message(self.spelled_in_words(&c.to_string())),
                    (Some(c), 3..) => Presentation::message(self.character_value(c)),
                    _ => self.unit_presentation(from, to, unit),
                };
                (text, presentation)
            }
            _ => {
                let word = piece.text(word_around(&piece.chars, to.offset));
                let presentation = match repeat {
                    2 if !word.trim().is_empty() => Presentation::message(self.spelled(word.trim())),
                    3.. if !word.trim().is_empty() => Presentation::message(self.spelled_in_words(word.trim())),
                    _ => self.unit_presentation(from, to, unit),
                };
                (word, presentation)
            }
        };
        self.document_review_say(presentation, text, at);
    }

    /// NVDA+Shift+Numpad Minus in document review: the focus to what the Auri Cursor is on.
    async fn document_review_focus(&mut self, to: &At, at: Instant) {
        let node = to.piece.object_at(to.offset);
        match self.provider.grab_focus(&node).await {
            // Focus is on its way there, and is announced when it arrives.
            Ok(true) => {}
            Err(AxError::Unresponsive) => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            _ => self.review_say(self.msg(Message::LocationUnchanged), at),
        }
    }

    /// The pointer to what the Auri Cursor is on in the document, and a
    /// click there: asked of the object itself first, as review asks it.
    async fn document_review_pointer(&mut self, to: &At, action: auri_ax::PointerAction, at: Instant) {
        use auri_ax::PointerAction;
        let node = to.piece.object_at(to.offset);
        let asked = match action {
            PointerAction::LeftClick => self.provider.activate(&node).await,
            PointerAction::RightClick => self.provider.context_menu(&node).await,
            PointerAction::Move => Ok(false),
        };
        let done = self.msg(match action {
            PointerAction::LeftClick => Message::LeftClick,
            PointerAction::RightClick => Message::RightClick,
            PointerAction::Move => Message::PointerUnavailable,
        });
        match asked {
            Ok(true) => return self.review_say(done, at),
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            _ => {}
        }
        let rect = self.provider.outline(&node).await.ok().and_then(|o| o.rect).filter(auri_ax::Rect::has_area);
        let pointed = match rect.filter(|_| self.cfg.pointer) {
            Some(r) => self.point(&node, r.x + r.width / 2, r.y + r.height / 2, action).await,
            None => Ok(false),
        };
        match pointed {
            Ok(true) if action == PointerAction::Move => {}
            Ok(true) => self.review_say(done, at),
            Err(AxError::Unresponsive) => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            _ => {
                let why = if self.cfg.pointer { Message::PointerUnavailable } else { Message::NotInWayland };
                self.review_say(self.msg(why), at)
            }
        }
    }
}
