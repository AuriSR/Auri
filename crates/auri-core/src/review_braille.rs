//! The Auri Cursor on a braille display: the line it is on, and moving it
//! by the display's keys without a word, as NVDA's review region does.

use super::*;

/// What the Auri Cursor is on, as a display shows it.
pub(in crate::core) enum Shown {
    /// A line of the picture: its characters, the place of each in the
    /// picture (none for the space between two pieces), and the character
    /// the cursor is on.
    Picture { line: usize, chars: Vec<char>, places: Vec<Option<(usize, usize)>>, cursor: Option<usize> },
    /// A place in the document of browse mode (document review).
    Document(doc::At),
}

/// Where the Auri Cursor is, to tell whether a command moved it.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::core) struct Place {
    mode: Mode,
    at: Position,
    /// The piece of document review (by its address) and the offset in it.
    document: Option<(usize, usize)>,
}

impl<P: Provider> Core<P> {
    pub(in crate::core) fn review_place(&self) -> Place {
        let document = self.review.document.at.as_ref().map(|(_, at)| (std::sync::Arc::as_ptr(&at.piece) as usize, at.offset));
        Place { mode: self.review.mode, at: self.review.at, document }
    }

    /// What the Auri Cursor is on; nothing before it has looked.
    pub(in crate::core) fn review_shown(&self) -> Option<Shown> {
        if self.review.mode == Mode::Document {
            let at = self.review.document.at.as_ref().map(|(_, at)| at.clone()).or_else(|| self.browse.at.clone())?;
            return Some(Shown::Document(at));
        }
        let model = self.review.model.as_ref()?;
        let at = self.review.at;
        let (chars, places) = model.line_map(at.line);
        let piece = model.lines.get(at.line)?.pieces.get(at.piece)?;
        let in_piece = piece.words().get(at.word).map_or(0, |(start, _)| *start) + at.character;
        let cursor = places.iter().position(|p| *p == Some((at.piece, in_piece)));
        Some(Shown::Picture { line: at.line, chars, places, cursor })
    }

    /// The object the Auri Cursor reviews, in object review.
    pub(in crate::core) fn review_object_shown(&self) -> Option<NodeId> {
        self.review.model.as_ref().filter(|_| self.review.mode == Mode::Object)?;
        self.navigator_seen()
    }

    /// The text of an object that character `char` of piece `piece` of line `line` of the picture is of, and where in it.
    pub(in crate::core) fn review_text_at(&self, line: usize, piece: usize, char: usize) -> Option<(NodeId, i32)> {
        let piece = self.review.model.as_ref()?.lines.get(line)?.pieces.get(piece)?;
        match piece.kind {
            super::model::Kind::Text { start, .. } => Some((piece.node.clone(), start + i32::try_from(char).ok()?)),
            _ => None,
        }
    }

    /// Put the Auri Cursor on character `char` of piece `piece` of line `line` of the picture.
    pub(in crate::core) fn review_put(&mut self, line: usize, piece: usize, char: usize) {
        let Some(words) = self.review.model.as_ref().and_then(|m| m.lines.get(line)?.pieces.get(piece).map(|p| p.words())) else { return };
        let (word, start) = words.iter().enumerate().rev().find(|(_, (start, _))| *start <= char).map_or((0, 0), |(i, (start, _))| (i, *start));
        self.review.at = Position { line, piece, word, character: char.saturating_sub(start) };
    }

    /// The Auri Cursor to the line after or before, at its start or (back, `to_end`) its end. False at an edge.
    pub(in crate::core) fn review_line_step(&mut self, forward: bool, to_end: bool) -> bool {
        let Some(model) = self.review.model.as_ref() else { return false };
        let to = if forward { model.next_line(self.review.at) } else { model.previous_line(self.review.at) };
        match to {
            Some(to) => {
                self.review.at = if to_end { model.line_end(to) } else { to };
                true
            }
            None => false,
        }
    }

    /// The Auri Cursor of document review to `at`.
    pub(in crate::core) fn review_document_put(&mut self, at: doc::At) {
        if let Some(document) = self.review.document.at.as_ref().map(|(d, _)| d.clone()).or_else(|| self.browse.document.clone()) {
            self.review.document.at = Some((document, at));
        }
    }
}
