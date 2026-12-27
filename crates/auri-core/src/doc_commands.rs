//! The commands that move the reading in a document and read where it is:
//! by a unit, to its top or its bottom, the line read again.

use super::*;

impl<P: Provider> Core<P> {
    /// A movement key of browse mode.
    pub(in crate::core) async fn move_reading(&mut self, unit: Unit, forward: bool, time: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(time)) };
        let (from, inside) = match self.resolve(&document).await {
            Ok(found) => found,
            Err(e) => return self.say_document_error(e, time),
        };
        // From something that holds pieces, forward is into its first one.
        let target =
            if !inside && forward && unit != Unit::Page { Ok(Some(from.clone())) } else { self.travel(&document, &from, unit, forward).await };
        match target {
            // At an end of the document, what is there is said again.
            Ok(to) => self.arrive_at(Some(&from.clone()), to.unwrap_or(from), unit, Came::Moving, time).await,
            Err(AxError::Unresponsive) => {
                self.browse.at = Some(from);
                self.say_document_error(AxError::Unresponsive, time)
            }
            // What the reading was on is no longer there (the page drew
            // that part anew): the reading goes to where it can be found
            // again, or to the top, and says where that is.
            Err(_) => match self.resolve(&document).await {
                Ok((found, _)) => self.arrive_at(Some(&found.clone()), found, Unit::Line, Came::Moving, time).await,
                Err(e) => self.say_document_error(e, time),
            },
        }
    }

    /// Alt+Down and Alt+Up: the next and the previous sentence.
    pub(in crate::core) async fn by_sentence(&mut self, forward: bool, time: Instant) {
        self.move_reading(Unit::Sentence, forward, time).await
    }

    /// Home and End: the first and the last character of the line.
    pub(in crate::core) async fn move_in_line(&mut self, to_end: bool, time: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(time)) };
        let from = match self.resolve(&document).await {
            Ok((from, _)) => from,
            Err(e) => return self.say_document_error(e, time),
        };
        let piece = from.piece.clone();
        let line = piece.lines[line_of(&piece.lines, from.offset)];
        let mut offset = line.start;
        if to_end && !line.is_empty() {
            offset = line.end - 1;
            // The break that ends the line is not a character of it.
            if piece.chars[offset] == '\n' && offset > line.start {
                offset -= 1;
            }
        }
        self.arrive_at(Some(&from), At { piece, offset }, Unit::Character, Came::Moving, time).await;
    }

    /// The first and the last piece of the document.
    pub(in crate::core) async fn edge_of_document(&self, document: &NodeId, bottom: bool) -> AxResult<Option<At>> {
        if bottom {
            return Ok(self.neighbour(document, document, false).await?.map(|piece| {
                let offset = piece.lines.last().map_or(0, |l| l.start);
                At { piece, offset }
            }));
        }
        let (first, _) = self.provider.piece_of(document, document).await?;
        if &first == document {
            return Ok(None);
        }
        let piece = match self.load(&first).await {
            Ok(piece) => Some(piece),
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            // Gone while it was looked at: the first one after it that can be read.
            Err(_) => self.neighbour(document, &first, true).await?,
        };
        Ok(piece.map(|piece| At { piece, offset: 0 }))
    }

    /// Control+Home and Control+End: the first and the last line of the document.
    pub(in crate::core) async fn move_to_edge(&mut self, bottom: bool, time: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(time)) };
        match self.edge_of_document(&document, bottom).await {
            Ok(Some(to)) => {
                // From where the reading was, for the containers left and entered.
                let from = self.browse.at.take();
                self.arrive_at(from.as_ref(), to, Unit::Line, Came::Moving, time).await
            }
            Ok(None) => self.say_result(&self.msg(Message::Blank), Some(time)),
            Err(e) => self.say_document_error(e, time),
        }
    }

    /// The command "read line", in a document: the line the reading is on.
    /// Twice: spelled.
    pub(in crate::core) async fn read_document_line(&mut self, repeat: u8, time: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(time)) };
        // Asked for: what is there now, not what was there when it was read.
        self.browse.stale = true;
        let at = match self.resolve(&document).await {
            Ok((at, _)) => at,
            Err(e) => return self.say_document_error(e, time),
        };
        let line = at.piece.lines[line_of(&at.piece.lines, at.offset)];
        let text = at.piece.text(line);
        if repeat >= 2 && !text.trim().is_empty() {
            let spelled = self.spelled(text.trim());
            self.browse.at = Some(at);
            return self.say_result(&spelled, Some(time));
        }
        // As it is presented, so that what the page says keeps its language.
        let mut presentation = self.presentation_of(&at.piece.clone(), line, true, Came::Moving).await;
        self.document_line_indent(&at, &mut presentation, Some(time));
        self.browse.at = Some(at);
        self.say_presented_result(presentation, Some(time));
    }
}
