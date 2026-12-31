//! What the display shows, as NVDA's braille buffer keeps it: regions of
//! text one after another (the focus's ancestors, the focus, its line of
//! text), translated, and a window of the display's size over their cells
//! that the display keys move.
//!
//! The window breaks at a space rather than in a word (NVDA's text wrap at
//! word boundaries), or shows in the last cell of a row that a word is cut
//! there. A region may be held at the left of the display
//! (`hard_left`): moving the window back fills the display only as far as
//! its start, so the user is shown first what changed. When the last
//! region hides the others (a line of a text that is not its first), only
//! it is shown.

use crate::syllables::{breaks, Language};
use crate::translate::{Cells, Emphasis, Manner, Translator};
use std::ops::Range;

/// Dots 7 and 8, under the selected cells.
pub const SELECTION_SHAPE: u8 = 0xC0;

/// Nothing is in the cell, also when it is part of a selection: words end there.
fn blank(cell: u8) -> bool {
    cell & !SELECTION_SHAPE == 0
}
/// Dots 7 and 8, in the last cell of a row whose word goes on in the next.
pub const CONTINUATION_SHAPE: u8 = 0xC0;

/// A piece of what is shown: its text, with where the cursor and the
/// selection are in it (in characters), and what it is to the one who
/// made it (`tag`), which a routing key over it is given back with.
#[derive(Clone, Debug)]
pub struct Region<T> {
    pub text: String,
    pub cursor: Option<usize>,
    pub selection: Option<Range<usize>>,
    /// The selection grows and shrinks at its end, which is brought into the window; else its start is.
    pub selection_moves_at_end: bool,
    /// Held at the left of the display when the window comes to it.
    pub hard_left: bool,
    /// Only this region is shown (it must be the last).
    pub hides_previous: bool,
    /// The language its words are divided in; none: that of the table.
    pub language: Option<Language>,
    /// The parts of it in another language, or in one whose words are not divided.
    pub foreign: Vec<(Range<usize>, Option<Language>)>,
    /// What stands out in it, in the table's signs.
    pub emphasis: Vec<(Range<usize>, Emphasis)>,
    pub tag: T,
    cells: Cells,
}

impl<T> Region<T> {
    pub fn new(text: impl Into<String>, tag: T) -> Region<T> {
        Region {
            text: text.into(),
            cursor: None,
            selection: None,
            selection_moves_at_end: false,
            hard_left: false,
            hides_previous: false,
            language: None,
            foreign: Vec::new(),
            emphasis: Vec::new(),
            tag,
            cells: Cells::default(),
        }
    }

    /// Its cells, once in a buffer.
    pub fn cells(&self) -> &[u8] {
        &self.cells.dots
    }

    /// The character a cell of this region was translated from.
    pub fn char_at_cell(&self, cell: usize) -> usize {
        self.cells.to_char.get(cell).copied().unwrap_or(self.text.chars().count())
    }

    /// The cell a character of this region begins at.
    pub fn cell_of_char(&self, char: usize) -> usize {
        self.cells.to_cell.get(char).copied().unwrap_or(self.cells.dots.len())
    }

    /// The cells before `limit` (among this region's) that a syllable of the word at cell `from` starts at, the last of them.
    fn syllable_before(&self, from: usize, limit: usize) -> Option<usize> {
        let start = self.char_at_cell(from);
        let language = match self.foreign.iter().find(|(range, _)| range.contains(&start)) {
            Some((_, language)) => *language,
            None => self.language,
        }?;
        let word: String = self.text.chars().skip(start).take_while(|c| !c.is_whitespace()).collect();
        // One that begins inside a contraction has no cell of its own.
        let cell = |place: usize| self.cells.to_cell.get(place).copied().filter(|cell| self.char_at_cell(*cell) == place);
        breaks(&word, language).into_iter().rev().filter_map(|at| cell(start + at)).find(|cell| (from + 1..limit).contains(cell))
    }

    fn translate(&mut self, translator: &Translator, options: &Options) {
        self.language = self.language.or(translator.language());
        let manner = Manner { cursor: self.cursor, expand_at_cursor: options.expand_at_cursor, emphasis: &self.emphasis, normalize: options.normalize };
        self.cells = translator.translate_as(&self.text, &manner);
        if let (Some(selection), true) = (&self.selection, options.show_selection) {
            let chars = self.text.chars().count();
            let start = self.cells.to_cell.get(selection.start).copied().unwrap_or(self.cells.dots.len());
            let end = if selection.end >= chars { self.cells.dots.len() } else { self.cells.to_cell[selection.end] };
            for dots in self.cells.dots.iter_mut().take(end).skip(start) {
                *dots |= SELECTION_SHAPE;
            }
        }
    }
}

/// What a row of the window does where a word does not fit (NVDA's text wrap).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wrap {
    /// It uses every cell.
    Off,
    /// It uses every cell but the last, which shows that the word goes on.
    Mark,
    /// It ends at a space rather than in a word; one longer than the row is cut, and shown to go on.
    #[default]
    Word,
    /// It ends at a space, or after a syllable of a word that does not fit, which is shown to go on.
    Syllable,
}

/// A row of the window: its first cell among the buffer's, the one after its
/// last, and whether the cell after it shows that a word is cut there.
type Row = (usize, usize, bool);

/// How the buffer translates and moves its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// The word at the cursor in computer braille (NVDA's expand at cursor).
    pub expand_at_cursor: bool,
    pub show_selection: bool,
    /// Characters that are another way of writing a letter are shown as that letter (NVDA's Unicode normalization).
    pub normalize: bool,
    pub wrap: Wrap,
    /// Fill the display moving back only as far as a region held at the
    /// left (NVDA's focus context presentation "fill display for context
    /// changes"); else as far back as there is.
    pub hold_changed_context: bool,
    /// A region brought to the start of the window has the display filled
    /// back before it; else what is before it is shown only by scrolling
    /// back (NVDA's "only when scrolling back").
    pub fill_on_focus: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { expand_at_cursor: true, show_selection: true, normalize: false, wrap: Wrap::Word, hold_changed_context: true, fill_on_focus: true }
    }
}

/// The regions and the window over their cells.
#[derive(Debug)]
pub struct Buffer<T> {
    regions: Vec<Region<T>>,
    /// The first region shown: the last one alone when it hides the others.
    first_shown: usize,
    /// Where each shown region's cells start.
    starts: Vec<usize>,
    cells: Vec<u8>,
    cursor: Option<usize>,
    start: usize,
    size: usize,
    /// The cells of a row of the display: its size, unless it has several rows.
    columns: usize,
    options: Options,
}

/// What a routing key is over.
#[derive(Debug, PartialEq, Eq)]
pub struct Routed<'a, T> {
    /// The region, by its place among all the buffer's regions.
    pub region: usize,
    pub tag: &'a T,
    /// The character of its text the key is over.
    pub char: usize,
}

impl<T> Buffer<T> {
    pub fn new(size: usize, options: Options) -> Buffer<T> {
        Buffer { regions: Vec::new(), first_shown: 0, starts: Vec::new(), cells: Vec::new(), cursor: None, start: 0, size, columns: size, options }
    }

    /// The display has rows of `columns` cells: the window is those rows,
    /// each filled on from where the one before ended, as NVDA fills them.
    pub fn with_columns(mut self, columns: usize) -> Buffer<T> {
        self.columns = columns.clamp(1, self.size.max(1));
        self
    }

    pub fn regions(&self) -> &[Region<T>] {
        &self.regions
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn options(&self) -> Options {
        self.options
    }

    /// The display has another size, in one row; the window keeps its start.
    pub fn resize(&mut self, size: usize) {
        self.size = size;
        self.columns = size;
    }

    /// Other options, with the regions translated anew.
    pub fn set_options(&mut self, options: Options, translator: &Translator) {
        self.options = options;
        let regions = std::mem::take(&mut self.regions);
        self.set(regions, translator);
    }

    /// Show `regions`, translated; the window stays where it was, as far as there are cells.
    pub fn set(&mut self, mut regions: Vec<Region<T>>, translator: &Translator) {
        for region in &mut regions {
            region.translate(translator, &self.options);
        }
        self.regions = regions;
        self.join();
    }

    /// Change the region at `index` and translate it; the others stay.
    pub fn replace(&mut self, index: usize, mut region: Region<T>, translator: &Translator) {
        region.translate(translator, &self.options);
        if let Some(r) = self.regions.get_mut(index) {
            *r = region;
            self.join();
        }
    }

    pub fn clear(&mut self) {
        self.regions.clear();
        self.join();
        self.start = 0;
    }

    fn join(&mut self) {
        self.first_shown = match self.regions.last() {
            Some(last) if last.hides_previous => self.regions.len() - 1,
            _ => 0,
        };
        self.cells.clear();
        self.starts.clear();
        self.cursor = None;
        for region in &self.regions[self.first_shown..] {
            let start = self.cells.len();
            if let Some(cursor) = region.cells.cursor {
                self.cursor = Some(start + cursor);
            }
            self.starts.push(start);
            self.cells.extend_from_slice(&region.cells.dots);
        }
        self.start = self.start.min(self.cells.len().saturating_sub(1));
    }

    /// Where the cells of the region at `index` start, when it is shown.
    fn region_start(&self, index: usize) -> Option<usize> {
        index.checked_sub(self.first_shown).and_then(|i| self.starts.get(i)).copied()
    }

    /// The region a cell of the buffer is in, and the cell's place in it.
    fn region_at(&self, cell: usize) -> Option<(usize, usize)> {
        let i = self.starts.partition_point(|s| *s <= cell).checked_sub(1)?;
        Some((self.first_shown + i, cell - self.starts[i]))
    }

    /// The row of the window that starts at `start`: a row of the display on,
    /// back to just after a space or a syllable when that would break a
    /// word, or to one cell less, which shows that it does.
    fn row(&self, start: usize) -> Row {
        let end = start + self.columns;
        if end >= self.cells.len() {
            return (start, self.cells.len(), false);
        }
        let cuts = end > start && !blank(self.cells[end]) && !blank(self.cells[end - 1]);
        match self.options.wrap {
            Wrap::Word | Wrap::Syllable if !blank(self.cells[end]) => {
                let space = self.cells[start..end].iter().rposition(|c| blank(*c)).map(|space| start + space + 1);
                let word = space.unwrap_or(start);
                match (self.syllable_before(word, end), space) {
                    (Some(syllable), _) => (start, syllable, true),
                    (None, Some(space)) => (start, space, false),
                    // A word longer than the row.
                    (None, None) if cuts && self.columns > 1 => (start, end - 1, true),
                    (None, None) => (start, end, false),
                }
            }
            Wrap::Mark if cuts && self.columns > 1 => (start, end - 1, true),
            _ => (start, end, false),
        }
    }

    /// The last cell before `limit` that a syllable of the word at `word` starts at, where words are divided so.
    fn syllable_before(&self, word: usize, limit: usize) -> Option<usize> {
        if self.options.wrap != Wrap::Syllable || word >= limit {
            return None;
        }
        let (index, at) = self.region_at(word)?;
        let start = word - at;
        self.regions[index].syllable_before(at, limit - start).map(|cell| start + cell)
    }

    /// The rows of the window.
    fn rows(&self) -> Vec<Row> {
        self.rows_from(self.start)
    }

    /// The rows of a window that starts at `start`.
    fn rows_from(&self, mut start: usize) -> Vec<Row> {
        let mut rows = Vec::new();
        for _ in 0..(self.size / self.columns.max(1)).max(1) {
            let row = self.row(start);
            let (_, end, _) = row;
            rows.push(row);
            if end >= self.cells.len() || end == start {
                break;
            }
            start = end;
        }
        rows
    }

    /// The end of the window: that of its last row.
    pub fn end(&self) -> usize {
        self.rows().last().map_or(self.start, |(_, end, _)| *end)
    }

    pub fn start(&self) -> usize {
        self.start
    }

    /// Move the window so it ends at `end`, its start as far back as the
    /// display allows: not before a region held at the left, and not in a word.
    fn set_end(&mut self, end: usize) {
        let mut restrict = 0;
        for (i, start) in self.starts.iter().enumerate().rev() {
            if *start < end {
                if self.regions[self.first_shown + i].hard_left {
                    restrict = *start;
                    break;
                } else if !self.options.hold_changed_context {
                    break;
                }
            }
        }
        let start = end.saturating_sub(self.size);
        if start <= restrict {
            self.start = restrict;
            return;
        }
        // A row that ends before its last cell, or shows there that a word goes on, holds less of the
        // text: from as far on as it takes for the window to end where it is to end.
        let reaches = |from: &usize| self.rows_from(*from).last().is_some_and(|(_, last, _)| *last >= end);
        let begins = |at: &usize| {
            let word = self.cells[..*at].iter().rposition(|c| blank(*c)).map_or(0, |space| space + 1);
            !blank(self.cells[*at]) && (word == *at || self.syllable_before(word, at + 1) == Some(*at))
        };
        let words = matches!(self.options.wrap, Wrap::Word | Wrap::Syllable);
        self.start = (start..end)
            .filter(|_| words)
            .filter(begins)
            .find(reaches)
            .or_else(|| (start..end).find(reaches))
            .unwrap_or(start);
    }

    /// The next window, when there is more; false at the end.
    pub fn forward(&mut self) -> bool {
        let end = self.end();
        if end < self.cells.len() {
            self.start = end;
            return true;
        }
        false
    }

    /// The window before, when there is one; false at the start.
    pub fn back(&mut self) -> bool {
        let start = self.start;
        if start > 0 {
            self.set_end(start);
        }
        self.start != start
    }

    /// Bring cell `cell` of the region at `index` into the window, a window at a time.
    pub fn scroll_to(&mut self, index: usize, cell: usize) {
        let Some(start) = self.region_start(index) else { return };
        let pos = start + cell;
        while pos >= self.end() {
            if !self.forward() {
                break;
            }
        }
        while pos < self.start {
            if !self.back() {
                break;
            }
        }
    }

    /// Bring the region's cursor into the window, or else the end its selection moves at.
    pub fn scroll_to_cursor(&mut self, index: usize) {
        let Some(region) = self.regions.get(index) else { return };
        let cell = region.cells.cursor.or_else(|| {
            let selection = region.selection.as_ref()?;
            Some(match region.selection_moves_at_end {
                true => region.cell_of_char(selection.end.saturating_sub(1).max(selection.start)),
                false => region.cell_of_char(selection.start),
            })
        });
        if let Some(cell) = cell {
            self.scroll_to(index, cell);
        }
    }

    /// Put the region at `index` at the start of the window, then fill the
    /// display back from its end where the region is not held at the left.
    pub fn focus(&mut self, index: usize) {
        let Some(start) = self.region_start(index) else { return };
        self.start = start;
        if self.regions[index].hard_left || !self.options.fill_on_focus {
            return;
        }
        let end = self.end();
        if end - start < self.size {
            self.set_end(end);
        }
    }

    /// The cells of the window, as many as the display has (row after
    /// row), and where the cursor is among them.
    pub fn window(&self) -> (Vec<u8>, Option<usize>) {
        let rows = self.rows();
        let mut cells = Vec::with_capacity(self.size);
        let mut cursor = None;
        for (row, (start, end, cuts)) in rows.iter().enumerate() {
            let at = row * self.columns;
            cells.extend_from_slice(&self.cells[(*start).min(*end)..*end]);
            if *cuts {
                cells.push(CONTINUATION_SHAPE);
            }
            if let Some(c) = self.cursor.filter(|c| (*start..*end).contains(c)) {
                cursor = Some(at + c - start);
            }
            // After the last cell: on the cell after it, when the row has room.
            if self.cursor == Some(*end) && *end == self.cells.len() && end - start < self.columns {
                cursor = Some(at + end - start);
            }
            cells.resize(at + self.columns, 0);
        }
        cells.resize(self.size, 0);
        (cells, cursor)
    }

    /// The text of the window: of each region shown, the characters its cells there were translated from.
    pub fn window_text(&self) -> String {
        let end = self.end();
        let mut text = String::new();
        let mut cell = self.start;
        while cell < end {
            let Some((index, at)) = self.region_at(cell) else { break };
            let region = &self.regions[index];
            let region_start = self.region_start(index).unwrap_or(0);
            let region_end = (region_start + region.cells.dots.len()).min(end);
            // To the character of the cell after the window, or the end of the region's text.
            let from = region.char_at_cell(at);
            let to = if region_end - region_start < region.cells.dots.len() {
                region.char_at_cell(region_end - region_start)
            } else {
                region.text.chars().count()
            };
            text.extend(region.text.chars().skip(from).take(to.saturating_sub(from)));
            cell = region_end;
        }
        text
    }

    /// What the routing key over cell `cell` of the window is over: past the
    /// text of its row, the row's last character, as NVDA routes there
    /// (`windowPosToBufferPos`); nothing past the window's end.
    pub fn route(&self, cell: usize) -> Option<Routed<'_, T>> {
        let (row, column) = (cell / self.columns.max(1), cell % self.columns.max(1));
        let rows = self.rows();
        let (start, end, _) = *rows.get(row)?;
        let pos = (start + column).min(end.saturating_sub(1));
        if pos >= rows.last().map_or(0, |r| r.1) {
            return None;
        }
        let (region, at) = self.region_at(pos)?;
        let r = &self.regions[region];
        Some(Routed { region, tag: &r.tag, char: r.char_at_cell(at) })
    }
}

#[cfg(test)]
#[path = "buffer_tests.rs"]
mod tests;
