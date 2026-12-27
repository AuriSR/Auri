//! What a cell of a table holds, as the table keys say it: its text, with
//! the links and controls in it where they stand. The table keys move the
//! caret for NVDA: what a link is comes before its text ("link, Home"), as
//! the reading moving by line says it.

use super::*;
use auri_text::Range;

/// Characters of one cell that are said.
const MAX_CELL_TEXT: usize = 5000;

/// What a cell holds.
pub(super) struct Content {
    /// Its text: a header that only repeats it is not said.
    text: String,
    /// As it is said: nothing for an empty cell.
    said: Vec<Fragment>,
}

impl<P: Provider> Core<P> {
    /// What `cell` holds, whatever it is made of: a line of text, or blocks
    /// with links and controls in them. As much of it as is said at once,
    /// and that there is more.
    async fn table_cell_content(&self, cell: &NodeId) -> Content {
        // A cell of LibreOffice is named by its address, and what it holds is in its paragraphs.
        if self.in_office_table() {
            let (text, more) = self.whole_cell(cell).await;
            let cut = more.then(|| self.msg(Message::TextCutOff));
            let said = Some(text.clone()).filter(|t| !t.is_empty()).into_iter().chain(cut).map(Fragment::Message).collect();
            return Content { text, said };
        }
        // What a cell is is not said, so it is not asked.
        let subject = Snapshot { node: Some(cell.clone()), role: Some(Role::Cell), ..Default::default() };
        let Ok(piece) = self.load_as(cell, subject).await else {
            return self.content_of_text(self.provider.reading_text(cell).await.unwrap_or_default());
        };
        let end = word_end(&piece.chars, MAX_CELL_TEXT);
        let range = Range { start: 0, end };
        let mut said = if piece.is_blank(range) { Vec::new() } else { self.in_line(&piece, range, doc::Came::Moving) };
        if end < piece.len() || piece.truncated {
            said.push(Fragment::Message(self.msg(Message::TextCutOff)));
        }
        Content { text: piece.text(Range { start: 0, end: piece.len() }), said }
    }

    /// The same of a cell only the text of which could be had.
    fn content_of_text(&self, text: String) -> Content {
        let (content, cut) = cut_at_a_word(text.trim().to_string(), MAX_CELL_TEXT);
        let more = cut.then(|| self.msg(Message::TextCutOff));
        let said = Some(content).filter(|content| !content.is_empty()).into_iter().chain(more).map(Fragment::Message).collect();
        Content { text, said }
    }

    /// What `cell` holds as it is said by itself, without its place.
    pub(super) async fn table_cell_said(&self, cell: &NodeId) -> Vec<Fragment> {
        let said = self.table_cell_content(cell).await.said;
        if said.is_empty() {
            return vec![Fragment::Message(self.msg(Message::Blank))];
        }
        said
    }

    /// The cell that `found` is, with its place in its table, and what it
    /// holds. Neither answer needs the other, so both are asked for at
    /// once. `None` when it is no cell.
    pub(super) async fn cell_and_content(&self, found: &NodeId) -> Option<(Cell, Content)> {
        let (cell, holds) = tokio::join!(self.provider.cell_of(found, self.cfg.browse.layout_tables), self.table_cell_content(found));
        let cell = cell.ok().flatten()?;
        // The cell may be something around what was found: the cell is what is read.
        let holds = if cell.node == *found { holds } else { self.table_cell_content(&cell.node).await };
        Some((cell, holds))
    }

    /// What is said of `cell` coming to it from the cell said before
    /// (`said`): what changed of its place, then what it holds.
    pub(super) fn cell_words(&self, cell: &Cell, holds: Content, said: Option<&SaidCell>) -> Vec<Fragment> {
        let mut parts: Vec<Fragment> = self.cell_place(cell, &holds.text, said).into_iter().map(Fragment::Message).collect();
        parts.extend(holds.said);
        if parts.is_empty() {
            parts.push(Fragment::Message(self.msg(Message::Blank)));
        }
        parts
    }
}

/// Where the last word ends that lies within the first `most` of `chars`.
fn word_end(chars: &[char], most: usize) -> usize {
    match chars.get(most) {
        None => chars.len(),
        Some(c) if c.is_whitespace() => most,
        Some(_) => chars[..most].iter().rposition(|c| c.is_whitespace()).unwrap_or(most),
    }
}
