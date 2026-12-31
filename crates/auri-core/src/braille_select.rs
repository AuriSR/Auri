//! What the keys of a display do with the text under one of its cells,
//! apart from going there: they say how it is formatted (NVDA's
//! `braille_reportFormatting`), and select from one cell to another. NVDA
//! selects between two routing keys pressed together; BRLTTY tells of one
//! key at a time and has two of its own for it, one for each end.

use super::super::*;
use super::{Line, Tag};
use auri_ax::TextPlace;
use auri_i18n::OfficeMessage;
use doc::At;

/// The text a cell shows.
#[derive(Clone)]
pub(super) enum Spot {
    /// A character of the text of an object.
    Text { node: NodeId, offset: i32 },
    /// A place in the document of browse mode.
    Document(At),
}

impl<P: Provider> Core<P> {
    /// The commands of a key over `cell`; false for another command.
    pub(super) async fn braille_cell_command(&mut self, id: &str, cell: usize, at: Instant) -> bool {
        match id {
            "braille.report-formatting" => self.braille_formatting_at(cell, at).await,
            "braille.select-from" => {
                self.braille.selects_from = self.braille_spot(cell);
                let marked = self.braille.selects_from.is_some();
                self.say_result(&self.msg(if marked { Message::StartMarked } else { Message::CannotSelectFromBraille }), Some(at));
            }
            "braille.select-to" => self.braille_select_to(cell, at).await,
            _ => return false,
        }
        true
    }

    /// The text under a cell of the line shown; none over a message, or what is no text.
    fn braille_spot(&self, cell: usize) -> Option<Spot> {
        if self.braille.flash.is_some() {
            return None;
        }
        let routed = self.braille.main.route(cell).filter(|routed| *routed.tag == Tag::Line)?;
        match self.braille.line.as_ref()? {
            Line::Focus { node, start, places, pending, .. } => {
                let char = match pending {
                    // Cells typed on the display that are no text yet.
                    Some((from, count)) if (*from..from + count).contains(&routed.char) => return None,
                    Some((from, count)) if routed.char >= *from => routed.char - count,
                    _ => routed.char,
                };
                let offset = places.get(char).or(places.last())?;
                Some(Spot::Text { node: node.clone(), offset: start + i32::try_from(*offset).ok()? })
            }
            Line::Document { at, chars, .. } => {
                let shown = chars.get(routed.char).or(chars.last())?;
                Some(Spot::Document(At { piece: at.piece.clone(), offset: shown.offset }))
            }
            Line::Picture { line, places } => {
                let (piece, offset) = places.iter().skip(routed.char).find_map(|p| *p).or_else(|| places.iter().rev().find_map(|p| *p))?;
                let (node, offset) = self.review_text_at(*line, piece, offset)?;
                Some(Spot::Text { node, offset })
            }
            Line::Result { .. } | Line::Formula => None,
        }
    }

    /// How the text under a cell is formatted, all of it, as Report formatting says it.
    async fn braille_formatting_at(&mut self, cell: usize, at: Instant) {
        let format = match self.braille_spot(cell) {
            Some(Spot::Text { node, offset }) => self.provider.text_format(&node, offset).await.ok(),
            Some(Spot::Document(place)) => self.document_format(&place).await,
            None => None,
        };
        let words = format.map(|f| self.format_words(None, &f, true)).unwrap_or_default();
        if words.is_empty() {
            return self.say_result(&self.office_msg(OfficeMessage::NoFormatting), Some(at));
        }
        self.say_formatting(line_indent::indented(Vec::new(), Vec::new(), words), at);
    }

    /// How the text of a document is formatted at a place.
    pub(in crate::core) async fn document_format(&self, place: &At) -> Option<auri_ax::TextFormat> {
        if place.piece.opaque {
            return None;
        }
        self.provider.place_format(&TextPlace { piece: place.piece.node.clone(), offset: place.offset }).await.ok()
    }

    /// The text from the start that was marked to this cell, its character included, is selected.
    async fn braille_select_to(&mut self, cell: usize, at: Instant) {
        let Some(from) = self.braille.selects_from.clone() else { return self.say_result(&self.msg(Message::NoStartMarker), Some(at)) };
        match (from, self.braille_spot(cell)) {
            (Spot::Text { node, offset: a }, Some(Spot::Text { node: same, offset: b })) if node == same => {
                let end = match self.provider.text_state(&node).await {
                    Ok(state) => (a.max(b) + 1).min(state.length),
                    Err(_) => return self.unread(Some(node)),
                };
                match self.provider.select_text(&node, a.min(b), end).await {
                    // The application tells of its new selection, and that is said.
                    Ok(()) => {}
                    Err(AxError::NotSupported) => return self.say_result(&self.msg(Message::SelectionNotSupported), Some(at)),
                    Err(_) => return self.unread(Some(node)),
                }
            }
            (Spot::Document(a), Some(Spot::Document(b))) => {
                let Some(document) = self.browse.document.clone() else { return };
                if self.select_places(&document, &a, &b).await.is_empty() {
                    return self.say_result(&self.msg(Message::CannotSelectFromBraille), Some(at));
                }
                self.read_document_selection(at).await;
            }
            _ => return self.say_result(&self.msg(Message::CannotSelectFromBraille), Some(at)),
        }
        self.braille.selects_from = None;
    }
}
