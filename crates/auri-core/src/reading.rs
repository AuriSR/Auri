//! Reading a document on and on, from where the reading is to its end.
//!
//! The lines of a piece are joined as NVDA's say all joins them (see
//! [`without_pauses`]) and handed to the speech queue a little ahead of
//! what is being spoken.
//! The reading position follows the line being said, as its mark is
//! reached, so that stopping leaves it there. Any key stops the reading. As the reading
//! moves through the document, what a link or a heading is comes before
//! its text, and the containers left and entered before the line.

use super::*;
use auri_text::layout::line_of;
use auri_text::Range;
use doc::{At, Came, Containers};
use table::SaidCell;
use without_pauses::{Heard, Ready, Saying};

/// Utterances handed to speech ahead of the one being spoken.
const AHEAD: usize = 3;
/// Lines prepared before the state owner looks at its other work again.
const BATCH: usize = 8;
/// Upper bound on what one reading covers.
const MAX_LINES: u32 = 20_000;

/// A line of the reading, and what the reading is once speech reaches it.
#[derive(Clone)]
struct Place {
    /// Where the line starts.
    at: At,
    /// The object there.
    node: NodeId,
    /// The containers around it.
    around: Containers,
    /// The cell said last once it is said: a move in a table from there
    /// says what changed since that cell.
    cell: Option<SaidCell>,
}

/// A continuous reading of a document in progress.
pub(super) struct Reading {
    /// Its speech: lines that wait for the end of a sentence, and those handed to speech.
    saying: Saying<Place>,
    /// Where the next line to queue starts.
    next: Option<At>,
    /// The piece of the line queued last: a new piece is said with what it
    /// is, and with the containers left and entered on the way to it.
    piece: Option<NodeId>,
    /// The containers around the line queued last.
    around: Containers,
    /// The cell said last as of the line queued last. Until a line is
    /// spoken, the table keys know the cell said before it.
    cell: Option<SaidCell>,
    lines: u32,
    /// The speech queue's cancel count when the reading started.
    epoch: u64,
    feed_pending: bool,
}

impl<P: Provider> Core<P> {
    /// Read from where the reading is (or from the top) to the end.
    /// `interrupt`: what is being said makes way.
    pub(super) async fn start_reading(&mut self, from_top: bool, interrupt: bool, time: Option<Instant>) {
        self.stop_reading();
        let Some(document) = self.browse.document.clone() else {
            return self.say_result(&self.msg(Message::NotInDocument), time);
        };
        let start = if from_top {
            self.browse.at = None;
            self.edge_of_document(&document, false).await
        } else {
            self.resolve(&document).await.map(|(at, _)| Some(at))
        };
        let start = match start {
            Ok(Some(start)) => start,
            Ok(None) if time.is_some() => return self.say_result(&self.msg(Message::Blank), time),
            Ok(None) => return,
            Err(e) => return time.map_or((), |time| self.say_document_error(e, time)),
        };
        // There is something to read: the say all profile is in force for all
        // that is worked out of it, as NVDA enters the trigger when its reader
        // is made, before anything of the first line.
        self.say_all_begins();
        // From the top, or from the document itself, nothing of it was said yet.
        let around = if from_top || self.browse.cursor.as_ref() == Some(&document) || !self.cfg.settings.context {
            Containers::outside()
        } else {
            self.containers_here(&document, Some(&start)).await
        };
        self.browse.at = Some(start.clone());
        // The reading position is about to move on: what was selected is let go of.
        self.browse.selection = None;
        if interrupt {
            self.speech.cancel_all();
        }
        let epoch = self.speech.cancel_epoch();
        let cell = self.cell_said();
        self.browse.reading =
            Some(Reading { saying: Saying::default(), next: Some(start), piece: None, around, cell, lines: 0, epoch, feed_pending: false });
        self.feed_reading().await;
        if self.browse.reading.as_ref().is_some_and(|r| r.saying.is_idle() && !r.feed_pending) {
            self.browse.reading = None;
            self.say_all_over();
            if time.is_some() {
                self.say_result(&self.msg(Message::Blank), time);
            }
        }
    }

    /// Whether Auri reads on by itself now, with the desktop to be kept
    /// awake meanwhile, is told when it changed. A say all that ended by
    /// itself, its last line spoken, leaves the say all profile here.
    pub(super) fn tell_reading_on(&mut self) {
        self.say_all_over();
        let reads = self.browse.reading.is_some() || self.say_all.is_some() || self.browse.table.reading.is_some() || self.braille_is_read();
        let on = self.cfg.keep_display_on && reads;
        if on != self.reading_was_on {
            self.reading_was_on = on;
            if let Some(tell) = &self.reading_on {
                tell(on);
            }
        }
    }

    /// End a continuous reading: nothing more is queued, and what was queued is taken back.
    pub(super) fn stop_reading(&mut self) {
        // So does a reading of a row or a column of a table.
        self.stop_table_reading();
        if let Some(reading) = self.browse.reading.take() {
            self.speech.cancel(reading.saying.ids());
        }
        self.say_all_over();
    }

    pub(super) fn reading_wants_feed(&self) -> bool {
        self.browse.reading.as_ref().is_some_and(|r| r.feed_pending)
    }

    pub(super) async fn continue_reading(&mut self) {
        if self.browse.reading.is_none() {
            return;
        }
        self.feed_reading().await;
        if self.browse.reading.as_ref().is_some_and(|r| r.saying.is_idle() && !r.feed_pending) {
            self.browse.reading = None;
        }
    }

    /// What waits of the reading is spoken: there are no more lines, or no more for now.
    fn flush_reading(&mut self) {
        if let Some(ready) = self.browse.reading.as_mut().and_then(|r| r.saying.flush()) {
            self.hand_reading(ready);
        }
    }

    /// Lines of the reading handed to speech; where they cannot be, the
    /// reading ends: reading on would leave them out without anyone knowing.
    fn hand_reading(&mut self, ready: Ready<Place>) {
        let node = ready.lines.first().map(|line| line.what.node.clone());
        match self.say_lines(ready, node, None, None, Priority::Normal) {
            Some((id, ready)) => {
                if let Some(reading) = self.browse.reading.as_mut() {
                    reading.saying.handed(id, ready);
                }
            }
            None => self.stop_reading(),
        }
    }

    async fn feed_reading(&mut self) {
        let Some(document) = self.browse.document.clone() else { return self.stop_reading() };
        if let Some(reading) = self.browse.reading.as_mut() {
            reading.feed_pending = false;
        }
        for _ in 0..BATCH {
            let Some(reading) = self.browse.reading.as_mut() else { return };
            // The user silenced speech (a key press does that without asking us).
            if self.speech.cancel_epoch() != reading.epoch {
                return self.stop_reading();
            }
            if reading.saying.ahead() > AHEAD {
                return;
            }
            if reading.lines >= MAX_LINES || reading.next.is_none() {
                reading.next = None;
                return self.flush_reading();
            }
            let Some(at) = reading.next.take() else { return };
            reading.lines += 1;
            // Another piece than that of the line queued last. A blank line
            // is not queued: the line after it, in the same piece, still
            // comes to the piece.
            let entering = reading.piece.as_ref() != Some(&at.piece.node);
            let before = reading.around.clone();
            let mut cell = reading.cell.clone();
            let index = line_of(&at.piece.lines, at.offset);
            let line = at.piece.lines[index];
            // The first line from where the reading is; the others whole.
            let range = Range { start: at.offset.clamp(line.start, line.end), end: line.end };
            let nothing = at.piece.len() > 0 && at.piece.is_blank(range);
            let mut presentation = self.presentation_of(&at.piece.clone(), range, entering, Came::Moving).await;
            // In another piece, the containers left and entered come first.
            let around = if entering && self.cfg.settings.context {
                let known = self.browse.containers.clone().unwrap_or_default();
                self.containers_of(&document, &at.piece.subject, &[&before, &known]).await
            } else {
                before.clone()
            };
            if !nothing {
                let itself = doc::holds_pieces(at.piece.subject.role()).then(|| at.piece.node.clone());
                let own = at.piece.text(Range { start: 0, end: at.piece.len() });
                // A cell entered says what changed since the cell of the
                // line queued before, not since the one being spoken.
                let spoken = self.replace_cell_said(cell);
                let said = self.containers_said(&before, &around, doc::Way::Line, itself.as_ref(), &own).await;
                cell = self.replace_cell_said(spoken);
                presentation.fragments.splice(0..0, said);
            }
            let following = match at.piece.lines.get(index + 1) {
                Some(below) => Some(At { piece: at.piece.clone(), offset: below.start }),
                None => match self.neighbour(&document, &at.piece.node, true).await {
                    Ok(next) => next.map(|piece| At { piece, offset: 0 }),
                    // The reading does not end without a word about why.
                    Err(AxError::Unresponsive) => {
                        self.stop_reading();
                        return self.notice_unresponsive(&at.piece.node).await;
                    }
                    // What was being read is no longer there, or the way on
                    // was not found: said, not taken for the end.
                    Err(e) => {
                        self.stop_reading();
                        return self.say_document_error(e, Instant::now());
                    }
                },
            };
            let Some(reading) = self.browse.reading.as_ref() else { return };
            if self.speech.cancel_epoch() != reading.epoch {
                return self.stop_reading();
            }
            if !nothing {
                let node = at.piece.object_at(at.offset);
                let (spoken, cues) = self.line_spoken(presentation);
                // Another piece: the one before ended, and with it what waits, as NVDA's say all ends an utterance
                // where a block ends. Sentences run on across the lines of one piece.
                if entering {
                    self.flush_reading();
                }
                let Some(reading) = self.browse.reading.as_mut() else { return };
                reading.piece = Some(at.piece.node.clone());
                let place = Place { at, node, around: around.clone(), cell: cell.clone() };
                reading.around = around;
                reading.cell = cell;
                let ready = reading.saying.add(spoken, place, cues);
                reading.next = following;
                if let Some(ready) = ready {
                    self.hand_reading(ready);
                }
            } else if let Some(reading) = self.browse.reading.as_mut() {
                reading.next = following;
            }
            if self.browse.reading.is_none() {
                return;
            }
        }
        if let Some(reading) = self.browse.reading.as_mut() {
            reading.feed_pending = reading.next.is_some();
        }
        if self.browse.reading.as_ref().is_some_and(|r| r.next.is_none()) {
            self.flush_reading();
        }
    }

    /// Follow the speech of a continuous reading.
    pub(super) async fn on_reading_speech(&mut self, ev: &SpeechEvent) {
        let Some(reading) = self.browse.reading.as_mut() else { return };
        match reading.saying.heard(ev) {
            Heard::Reached(place, cues) => {
                self.play_line_cues(cues, Some(&place.node));
                // The reading position follows the line being read, and so
                // do the containers around it and the cell said last.
                self.place(place.at).await;
                self.browse.containers = Some(place.around);
                self.replace_cell_said(place.cell);
            }
            Heard::Spoken => self.continue_reading().await,
            // Interrupted by the user or by something more urgent: the rest goes too.
            Heard::Stopped => self.stop_reading(),
            Heard::Nothing => {}
        }
    }
}
