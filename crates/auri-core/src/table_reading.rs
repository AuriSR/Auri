//! Reading a row from the cell the reading is in to its last cell, or a
//! column down to its last cell, the reading moving along: NVDA's say all
//! of a row and of a column (`script_sayAllRow`, `script_sayAllColumn`).
//!
//! The cell the reading is in is read first, by its content; each cell after
//! it with what changed of its place, as moving there says it. Cells are
//! handed to speech a few ahead of the one being spoken, and the reading is
//! on each cell while it is spoken: stopping speech leaves the reading on the
//! cell that was being read, and the table keys go on from there.

use super::*;
use std::collections::VecDeque;

/// Cells queued ahead of the one being spoken.
const AHEAD: usize = 3;

/// A row or a column being read, the reading moving along.
pub(in crate::core) struct TableReading {
    /// Along a row (else down a column).
    row: bool,
    /// The row (or column) that is read, and the place in it to look at next.
    line: i32,
    next: i32,
    /// The places of the row (or column) end here.
    end: i32,
    /// The cell queued last: what is said of the next is what changed from it.
    last: Cell,
    /// Utterances queued, and the cell each is.
    queued: VecDeque<(u64, Cell)>,
    /// Cells queued so far.
    cells: i32,
    /// The speech queue's cancel count when the reading started.
    epoch: u64,
}

impl<P: Provider> Core<P> {
    /// Read the row (`row`) or the column of the cell the reading is in,
    /// from that cell on, moving the reading along.
    pub(super) async fn read_along(&mut self, row: bool, at: Instant) -> bool {
        let Ok(here) = self.current_cell(at).await else { return true };
        // The say all profile is in force for what the cell is read as, too.
        self.say_all_begins();
        let (rows, columns) = self.provider.table_size(&here.table).await.unwrap_or((0, 0));
        let fragments = self.table_cell_said(&here.node).await;
        self.speech.cancel_all();
        let epoch = self.speech.cancel_epoch();
        let Some(id) = self.say(Presentation { fragments }, Some(here.node.clone()), Some(at), None, Priority::Normal, false) else {
            return true;
        };
        let (line, next, end) = if row { (here.row, here.column + here.column_span, columns) } else { (here.column, here.row + here.row_span, rows) };
        // The cell the reading is in is what was said last now.
        self.enter_cell(&here, Some((!row, line)));
        let mut queued = VecDeque::new();
        queued.push_back((id, here.clone()));
        self.browse.table.reading = Some(TableReading { row, line, next, end, last: here, queued, cells: 1, epoch });
        self.feed_table_reading().await;
        true
    }

    /// End a reading of a row or a column: what was queued is taken back.
    pub(in crate::core) fn stop_table_reading(&mut self) {
        if let Some(reading) = self.browse.table.reading.take() {
            self.speech.cancel(reading.queued.iter().map(|(id, _)| *id).collect());
        }
        self.say_all_over();
    }

    /// Queue cells until enough are waiting, or the row (or column) ends.
    async fn feed_table_reading(&mut self) {
        loop {
            let Some(reading) = self.browse.table.reading.as_ref() else { return };
            // The user silenced speech (a key press does that without asking us).
            if self.speech.cancel_epoch() != reading.epoch {
                return self.stop_table_reading();
            }
            if reading.queued.len() > AHEAD {
                return;
            }
            if reading.cells >= MAX_CELLS_READ {
                return self.table_reading_ends();
            }
            let (row, line, table, last) = (reading.row, reading.line, reading.last.table.clone(), reading.last.node.clone());
            // The next cell along: past places that hold none, a few at most, as NVDA passes them.
            let mut place = reading.next;
            let mut found = None;
            for _ in 0..MISSING_CELL_TRIES {
                if place >= reading.end {
                    break;
                }
                let (r, c) = if row { (line, place) } else { (place, line) };
                match self.provider.cell_at(&table, r, c).await {
                    Ok(Some(cell)) if cell != last => {
                        found = Some(cell);
                        break;
                    }
                    Err(AxError::Unresponsive) => break,
                    _ => place += 1,
                }
            }
            // A column of a text of LibreOffice goes on where its table does, at the next page.
            let mut rows_there = None;
            if found.is_none() && !row && place >= reading.end && self.in_office_table() {
                if let Some((cell, rows)) = self.goes_on_after(Some(&last), line).await {
                    (found, rows_there) = (Some(cell.node), Some(rows));
                }
            }
            let target = match found {
                Some(cell) => self.cell_and_content(&cell).await,
                None => None,
            };
            let Some((cell, holds)) = target else { return self.table_reading_ends() };
            let Some(reading) = self.browse.table.reading.as_mut() else { return };
            let mut said = said_cell(&reading.last);
            if let Some(rows) = rows_there {
                reading.end = rows;
                said.0 = cell.table.clone();
            }
            let fragments = self.cell_words(&cell, holds, Some(&said));
            let keep = self.last_said.take();
            let id = self.say(Presentation { fragments }, Some(cell.node.clone()), None, None, Priority::Normal, false);
            self.last_said = keep;
            let Some(reading) = self.browse.table.reading.as_mut() else { return };
            let Some(id) = id else { return self.stop_table_reading() };
            reading.next = if row { cell.column + cell.column_span } else { cell.row + cell.row_span };
            reading.cells += 1;
            reading.last = cell.clone();
            reading.queued.push_back((id, cell));
        }
    }

    /// Nothing more is queued: what is queued is read out, and then the reading ends.
    fn table_reading_ends(&mut self) {
        if let Some(reading) = self.browse.table.reading.as_mut() {
            reading.end = reading.next;
            if reading.queued.is_empty() {
                self.browse.table.reading = None;
            }
        }
    }

    /// Follow the speech of a reading of a row or a column: the reading is on
    /// the cell being spoken; one that was not spoken to its end ends it.
    pub(in crate::core) async fn on_table_reading_speech(&mut self, ev: &SpeechEvent) {
        let Some(reading) = self.browse.table.reading.as_mut() else { return };
        match *ev {
            SpeechEvent::Began { id, .. } => {
                let Some((_, cell)) = reading.queued.iter().find(|(queued, _)| *queued == id).cloned() else { return };
                // Moving on from there keeps to the row (or column) that is read.
                let kept = (!reading.row, reading.line);
                let moved = self.browse.cursor.as_ref() != Some(&cell.node);
                self.enter_cell(&cell, Some(kept));
                if moved {
                    let _ = self.provider.scroll_into_view(&cell.node).await;
                }
            }
            SpeechEvent::Finished { id, fate, .. } => {
                let Some(position) = reading.queued.iter().position(|(queued, _)| *queued == id) else { return };
                if fate != Fate::Spoken {
                    // Interrupted by the user or by something more urgent: the rest goes too.
                    return self.stop_table_reading();
                }
                reading.queued.drain(..=position);
                if reading.queued.is_empty() && reading.next >= reading.end {
                    self.browse.table.reading = None;
                    return;
                }
                self.feed_table_reading().await;
            }
            SpeechEvent::Sent { .. } | SpeechEvent::Mark { .. } => {}
        }
    }
}
