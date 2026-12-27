//! NVDA's start marker of its review cursor: NVDA+F9 marks where the Auri
//! Cursor is as the start of text to select or copy, NVDA+Shift+F9 brings
//! the Auri Cursor back there, NVDA+F10 takes the text from the mark to the
//! Auri Cursor (both characters included) and, pressed twice, copies it.
//!
//! In browse mode the text is selected, as NVDA selects it there. In what
//! the Auri Cursor shows of a window it cannot be: Auri says so, as NVDA
//! does where it cannot select, and the second press copies it.

use super::*;

/// Where the start marker is.
#[derive(Clone)]
pub(super) enum CopyMark {
    /// In the picture of object or screen review: of which window, of which
    /// object, and in text the character, which is found again in a picture
    /// made anew; else the place.
    Picture { root: NodeId, node: NodeId, offset: Option<i32>, at: Position },
    /// In the document of browse mode.
    Document { document: NodeId, at: doc::At },
}

/// Where the mark is in this picture; `None` when it is in another one, or no longer in it.
fn resolve(model: &Model, mark: &CopyMark) -> Option<Position> {
    let CopyMark::Picture { root, node, offset, at } = mark else { return None };
    if &model.root != root {
        return None;
    }
    // In text the same character, or nothing: what is on its row now (a text scrolled) is another.
    if let Some(offset) = offset {
        return model.showing(node, *offset);
    }
    (model.holds(*at) && model.piece(*at).is_some_and(|p| &p.node == node)).then_some(*at)
}

impl<P: Provider> Core<P> {
    /// The character of the text of `node` the Auri Cursor is on. Only after `review_ready` said yes.
    pub(in crate::core) fn review_offset_in(&self, node: &NodeId) -> Option<i32> {
        let (model, place) = self.reviewing()?;
        model.piece(place).filter(|piece| piece.node == *node)?;
        model.text_offset(place)
    }

    /// The character of the text of `node` the start marker is on.
    pub(in crate::core) fn review_mark_in(&self, node: &NodeId) -> Option<i32> {
        match self.review.copy_mark.as_ref()? {
            CopyMark::Picture { node: of, offset, .. } if of == node => *offset,
            _ => None,
        }
    }

    /// The start marker is taken away: a command used it.
    pub(in crate::core) fn review_unmark(&mut self) {
        (self.review.copy_mark, self.review.copy_range) = (None, None);
    }

    /// NVDA+F9, NVDA+Shift+F9 and NVDA+F10.
    pub(super) async fn review_mark_command(&mut self, id: &str, repeat: u8, at: Instant) {
        if self.settle_review_mode() == Mode::Document {
            return self.document_mark_command(id, repeat, at).await;
        }
        if !self.review_ready(at).await {
            return;
        }
        let Some((model, place)) = self.reviewing() else { return };
        let mark = self.review.copy_mark.as_ref().and_then(|m| resolve(model, m));
        match id {
            "review.mark-start" => {
                let Some(node) = model.piece(place).map(|p| p.node.clone()) else { return };
                let marked = CopyMark::Picture { root: model.root.clone(), node, offset: model.text_offset(place), at: place };
                (self.review.copy_mark, self.review.copy_range) = (Some(marked), None);
                self.say_result(&self.msg(Message::StartMarked), Some(at));
            }
            "review.move-to-mark" => match mark {
                Some(to) => {
                    self.review.at = to;
                    self.review_character(1, at);
                }
                None => self.say_result(&self.msg(Message::NoStartMarker), Some(at)),
            },
            _ => {
                let Some(from) = mark else { return self.say_result(&self.msg(Message::NoStartMarker), Some(at)) };
                if repeat >= 2 {
                    return self.copy_marked(at);
                }
                let text = model.text_between(from, place);
                if self.review.copy_range.is_some() {
                    return self.say_result(&self.msg(Message::PressTwiceToCopy), Some(at));
                }
                if text.is_empty() {
                    (self.review.copy_mark, self.review.copy_range) = (None, None);
                    return self.say_result(&self.msg(Message::NoTextToCopy), Some(at));
                }
                self.review.copy_range = Some(text);
                self.say_result(&self.msg(Message::CannotSelectText), Some(at));
            }
        }
    }

    /// The same in document review: the text is selected in the document.
    async fn document_mark_command(&mut self, id: &str, repeat: u8, at: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        let place = match self.document_review_place(&document).await {
            Ok(place) => place,
            Err(e) => return self.say_document_error(e, at),
        };
        let mark = match &self.review.copy_mark {
            Some(CopyMark::Document { document: of, at: marked }) if *of == document => Some(marked.clone()),
            _ => None,
        };
        match id {
            "review.mark-start" => {
                (self.review.copy_mark, self.review.copy_range) = (Some(CopyMark::Document { document, at: place }), None);
                self.say_result(&self.msg(Message::StartMarked), Some(at));
            }
            "review.move-to-mark" => match mark {
                Some(marked) => {
                    self.review.document.at = Some((document, marked));
                    Box::pin(self.document_review_command("review.current-character", 1, at)).await;
                }
                None => self.say_result(&self.msg(Message::NoStartMarker), Some(at)),
            },
            _ => {
                let Some(marked) = mark else { return self.say_result(&self.msg(Message::NoStartMarker), Some(at)) };
                if repeat >= 2 {
                    return self.copy_marked(at);
                }
                if self.review.copy_range.is_some() {
                    return self.say_result(&self.msg(Message::PressTwiceToCopy), Some(at));
                }
                let text = self.select_places(&document, &marked, &place).await;
                if text.is_empty() {
                    (self.review.copy_mark, self.review.copy_range) = (None, None);
                    return self.say_result(&self.msg(Message::NoTextToCopy), Some(at));
                }
                self.review.copy_range = Some(text);
                self.read_document_selection(at).await;
            }
        }
    }

    /// The second press of NVDA+F10: what the first took goes to the clipboard, and the mark is let go.
    fn copy_marked(&mut self, at: Instant) {
        let Some(text) = self.review.copy_range.take() else { return self.say_result(&self.msg(Message::NoStartMarker), Some(at)) };
        self.review.copy_mark = None;
        let text: String = text.chars().take(copy::MAX_CLIPBOARD).collect();
        // NVDA's copyToClip with its notice: what was copied, or that it could not be.
        let message = if self.clipboard.as_ref().is_some_and(|set| set(&text)) { Message::CopiedText { text: &text } } else { Message::UnableToCopy };
        let said = self.msg(message);
        self.say_result(&said, Some(at));
    }
}
