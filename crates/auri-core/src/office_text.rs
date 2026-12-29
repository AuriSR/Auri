//! Text documents of LibreOffice: every paragraph is an object of its own,
//! and moving from one to the next moves the focus. What is said then is
//! what the key that moved says, as Orca says it in Writer (a line for Up
//! and Down, a character for Left and Right, a word, the whole paragraph
//! for Control+Up and Down, nothing for Enter), with what NVDA says of
//! where the caret came to: a heading and its level, a table entered with
//! its size and left, the place in a table (headers, row and column), the
//! page, and the formatting that changed.

use super::*;
use crate::MoveUnit;
use auri_ax::{Cell, DocumentPlace, TextFormat};
use auri_rules::Fragment;
use futures_util::future::join_all;

/// Characters of a paragraph said whole.
const MAX_PARAGRAPH_CHARS: i32 = 5000;

/// Paragraphs of a cell that are read where the cell is said whole.
const MAX_CELL_PARAGRAPHS: usize = 64;

/// What was read of a paragraph that focus came to.
pub(in crate::core) struct HopReading {
    pub(super) node: NodeId,
    document: NodeId,
    /// It came from a paragraph of the same document, by the user's key.
    hop: bool,
    cause: Option<KeyCause>,
    /// The whole paragraph, for the keys that move by paragraph; or what
    /// is selected of it, for the keys that select into it.
    paragraph: Option<String>,
    /// The cell it is in, and the size of its table when that is entered.
    cell: Option<Cell>,
    table_size: Option<(i32, i32)>,
    /// The name of that table, and whether it is the one the caret was in,
    /// going on at another page.
    table_name: String,
    goes_on: bool,
    format: Option<TextFormat>,
    place: Option<DocumentPlace>,
    /// The line at the caret as it is said, where objects stand in it.
    line: Option<String>,
    /// All of the cell it is in, for the keys that move by cell, and
    /// whether it holds more than that.
    whole_cell: Option<(String, bool)>,
}

/// How long after the caret left a paragraph without a focus to follow
/// it is looked for in the document.
const CARET_LOOKED_FOR_AFTER: Duration = Duration::from_millis(300);

/// How long after Auri put the caret in a paragraph the focus that comes
/// there is taken for that move.
const MOVED_BY_AURI_FOLLOWED_WITHIN: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(super) struct TextState {
    /// The table of a text the caret is in, its document and its name.
    table: Option<NodeId>,
    table_name: Option<(NodeId, String)>,
    /// The cell said last there.
    said: Option<table::SaidCell>,
    /// The caret left this paragraph of this document: when to look for it.
    lost: Option<(NodeId, NodeId, Tick)>,
    /// The level of the heading the paragraph come to last is (`None`: no heading).
    level: Option<u32>,
    /// Auri put the caret in this paragraph itself, and until when its
    /// focus is taken for that.
    moved: Option<(NodeId, Tick)>,
    /// It did so for a table key.
    by_table_key: bool,
}

impl TextState {
    /// Whether the cell the caret was put in is said whole when the focus is there.
    pub(super) fn said_by_cell(&mut self, whole: bool) {
        self.by_table_key = whole;
    }
}

impl<P: Provider> Core<P> {
    /// The keys that move by cell, while the caret is in a table of a text
    /// document of LibreOffice.
    pub(in crate::core) fn office_table_layer(&self) -> u32 {
        let in_table = self.office.text.table.is_some()
            && self.tracker.presented.as_ref().is_some_and(|p| p.libreoffice && matches!(p.role(), Role::Paragraph | Role::Heading));
        if in_table {
            browse::layers::OFFICE_TABLE
        } else {
            0
        }
    }

    /// The text of a line of a paragraph of LibreOffice as it is said: each
    /// object in it (the character U+FFFC stands for it) said by what it
    /// is, a comment as "comment" (NVDA's word, with "report comments" on),
    /// a picture by its name. `start`: where the line starts in the paragraph.
    pub(in crate::core) async fn office_line(&self, node: &NodeId, start: i32, text: &str) -> String {
        if !text.contains(auri_ax::OBJECT_CHAR) {
            return text.to_string();
        }
        let before = async {
            if start <= 0 {
                return 0;
            }
            let earlier = self.provider.text_range(node, 0, start).await.unwrap_or_default();
            earlier.chars().filter(|c| *c == auri_ax::OBJECT_CHAR).count()
        };
        let (before, objects) = tokio::join!(before, self.provider.objects_in_text(node));
        let objects = objects.unwrap_or_default();
        let mut next = objects.iter().skip(before);
        let mut out = String::with_capacity(text.len());
        // What an object is said by stands apart from the words around it,
        // and not from the punctuation after it ("a note comment.").
        let mut apart = false;
        for c in text.chars() {
            if c != auri_ax::OBJECT_CHAR {
                if std::mem::take(&mut apart) && c.is_alphanumeric() {
                    out.push(' ');
                }
                out.push(c);
                continue;
            }
            let said = match next.next() {
                Some(auri_ax::Embedded::Comment) if self.cfg.formatting.comments => self.office_msg(OfficeMessage::Comment),
                Some(auri_ax::Embedded::Object { name, .. }) => name.clone(),
                _ => String::new(),
            };
            if !said.trim().is_empty() {
                if !out.is_empty() && !out.ends_with(char::is_whitespace) {
                    out.push(' ');
                }
                out.push_str(said.trim());
                apart = true;
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The paragraph followed says its caret is nowhere: LibreOffice moved
    /// it to another paragraph. The focus usually follows; when it does not
    /// (Control+End into the last cell of a table), the caret is looked for.
    pub(in crate::core) fn office_caret_left(&mut self, node: &NodeId) {
        let Some(t) = self.text.as_ref().filter(|t| t.node == *node) else { return };
        if let Some(document) = t.document.clone() {
            self.office.text.lost = Some((node.clone(), document, Tick::now() + CARET_LOOKED_FOR_AFTER));
        }
    }

    pub(in crate::core) fn lost_caret_deadline(&self) -> Option<Tick> {
        self.office.text.lost.as_ref().map(|l| l.2)
    }

    pub(in crate::core) async fn lost_caret_timer(&mut self) {
        let Some((paragraph, document, _)) = self.office.text.lost.take_if(|l| l.2 <= Tick::now()) else { return };
        // The focus went somewhere since: nothing to look for.
        if self.tracker.focus.as_ref() != Some(&paragraph) || self.queue.has_pending_focus() {
            return;
        }
        match self.provider.caret_holder(&document).await {
            Ok(Some(holder)) if holder != paragraph => self.on_focus(holder, Instant::now(), false).await,
            _ => {}
        }
    }

    /// Put the caret at the start of `cell` of a table of a text document,
    /// as Orca moves to a cell: LibreOffice then moves the focus there, and
    /// that is said as any paragraph come to (its place in the table first).
    pub(in crate::core) async fn caret_to_cell(&mut self, cell: &NodeId) -> bool {
        let Some(paragraph) = self.paragraph_in(cell, false).await else { return false };
        self.caret_moved_by_auri(&paragraph);
        self.office.text.by_table_key = true;
        self.provider.set_caret(&paragraph, 0).await.is_ok()
    }

    /// All `cell` holds, as it is said: each paragraph of it, the empty ones
    /// passed over, with the objects in them (see [`Self::office_line`]) and
    /// what a table or a list inside it holds. And whether it holds more
    /// than is said at once.
    pub(in crate::core) async fn whole_cell(&self, cell: &NodeId) -> (String, bool) {
        let count = self.provider.child_count(cell).await.unwrap_or(0);
        let paragraphs = join_all((0..count.min(MAX_CELL_PARAGRAPHS)).map(|index| async move {
            let paragraph = self.provider.child_at(cell, index).await.ok().flatten()?;
            let (text, more) = match self.provider.text_state(&paragraph).await {
                Ok(state) => {
                    let text = self.provider.text_range(&paragraph, 0, state.length.min(MAX_PARAGRAPH_CHARS)).await.ok()?;
                    (self.office_line(&paragraph, 0, &text).await, state.length > MAX_PARAGRAPH_CHARS)
                }
                Err(_) => (self.provider.inner_text(&paragraph).await.ok()?, false),
            };
            Some((text.split_whitespace().collect::<Vec<_>>().join(" "), more))
        }))
        .await;
        let mut out = String::new();
        let mut more = false;
        for (text, longer) in paragraphs.into_iter().flatten().filter(|(text, _)| !text.is_empty()) {
            // Nothing from beyond what was left out.
            if more {
                break;
            }
            more = longer;
            // A paragraph that ends without a mark still ends there.
            if let Some(last) = out.chars().last() {
                out.push_str(if last.is_alphanumeric() { ", " } else { " " });
            }
            out.push_str(&text);
        }
        let (out, cut) = table::cut_at_a_word(out, MAX_PARAGRAPH_CHARS as usize);
        (out, cut || more || count > MAX_CELL_PARAGRAPHS)
    }

    /// Auri puts the caret in `paragraph` itself (a cell come to by the
    /// table keys, the focus brought to the Auri Cursor): coming there is
    /// not reading a line. NVDA says such a line without the unit line, so
    /// without its indentation, and what the line keys said stays.
    pub(in crate::core) fn caret_moved_by_auri(&mut self, paragraph: &NodeId) {
        self.office.text.moved = Some((paragraph.clone(), Tick::now() + MOVED_BY_AURI_FOLLOWED_WITHIN));
        self.office.text.by_table_key = false;
    }

    pub(in crate::core) async fn read_hop(
        &self,
        subject: &Snapshot,
        ancestors: &[Snapshot],
        document: &Snapshot,
        text: Option<&FocusText>,
        arrival: Instant,
    ) -> Option<HopReading> {
        let document = document.node.clone()?;
        let previous = self.tracker.presented.as_ref();
        let hop =
            previous.is_some_and(|p| p.libreoffice && matches!(p.role(), Role::Paragraph | Role::Heading)) && self.tracker.chain.contains(&document);
        let cause = self.cause(arrival);
        let caret = text.map_or(0, |t| t.state.caret.max(0));
        let by_paragraph = hop && matches!(cause, Some(KeyCause::Move { unit: MoveUnit::Paragraph, select: false }));
        let selecting = hop && matches!(cause, Some(KeyCause::Move { select: true, .. }));
        let paragraph = async {
            let (start, end) = match text.map(|t| t.state) {
                Some(state) if by_paragraph => (0, state.length),
                Some(auri_ax::TextState { selection: Some((start, end)), .. }) if selecting => (start, end),
                _ => return None,
            };
            self.provider.text_range(subject.id(), start, end.min(start + MAX_PARAGRAPH_CHARS)).await.ok()
        };
        let in_cell = ancestors.iter().any(|a| a.role() == Role::Cell);
        let cell = async {
            if in_cell {
                self.provider.cell_of(subject.id(), false).await.ok().flatten()
            } else {
                None
            }
        };
        let format = async {
            if self.formatting_wanted() {
                self.provider.text_format(subject.id(), caret).await.ok()
            } else {
                None
            }
        };
        let place = async {
            let f = &self.cfg.formatting;
            if f.pages || f.line_numbers {
                self.provider.document_place(&document).await.ok()
            } else {
                None
            }
        };
        let line = async {
            let line = text.and_then(|t| t.line.as_ref())?;
            line.text.contains(auri_ax::OBJECT_CHAR).then_some(())?;
            Some(self.office_line(subject.id(), line.start, line.text.trim_end_matches(['\n', '\r'])).await)
        };
        let (paragraph, cell, format, place, line) = tokio::join!(paragraph, cell, format, place, line);
        // Tab, Shift+Tab and the table keys go from cell to cell: all of the
        // cell is said, as NVDA and Orca say it. A line key goes on by lines.
        let by_table_key =
            self.office.text.by_table_key && self.office.text.moved.as_ref().is_some_and(|(to, until)| to == subject.id() && Tick::now() <= *until);
        let by_tab = |c: &&Cell| cause == Some(KeyCause::Focus) && self.office.text.said.as_ref() != Some(&table::said_cell(c));
        let whole_cell = match cell.as_ref().filter(|c| by_table_key || by_tab(c)) {
            Some(c) => Some(self.whole_cell(&c.node).await).filter(|(text, _)| !text.is_empty()),
            None => None,
        };
        let entered = cell.as_ref().filter(|c| self.office.text.table.as_ref() != Some(&c.table));
        let (table_size, table_name) = match entered {
            Some(c) => {
                let (size, named) = tokio::join!(self.said_table_size(&c.table), self.provider.snapshot(&c.table));
                (size, named.map(|s| s.name).unwrap_or_default())
            }
            None => (None, String::new()),
        };
        let before = self.office.text.table_name.as_ref().filter(|(within, _)| self.office.text.table.is_some() && *within == document);
        let goes_on = before.is_some_and(|(_, name)| table::one_table(name, &table_name));
        let node = subject.id().clone();
        Some(HopReading { node, document, hop, cause, paragraph, cell, table_size, table_name, goes_on, format, place, line, whole_cell })
    }

    /// Say a paragraph come to as `r` found it. Returns how its line is added.
    pub(in crate::core) fn present_hop(
        &mut self,
        subject: &Snapshot,
        ancestors: &[Snapshot],
        mut r: HopReading,
        text: Option<&FocusText>,
        presentation: &mut Presentation,
    ) -> Spoken {
        // What browse mode sent the caret to is said by what it was looked for.
        let found = self.arrived_in_office(subject.id());
        if found.is_some() {
            // The last key was one of Auri's, or was typed into a window of Auri's.
            r.cause = None;
        }
        let found = found.filter(Self::said_as_found);
        let mut out: Vec<Fragment> = Vec::new();
        if let Some(cell) = r.cell.as_ref().filter(|c| self.office.text.table.as_ref() != Some(&c.table)) {
            let text = &mut self.office.text;
            text.table_name = Some((r.document.clone(), std::mem::take(&mut r.table_name)));
            // The table goes on at another page: what is said is what changed in it, and nothing was entered.
            if let Some(said) = text.said.as_mut().filter(|_| r.goes_on) {
                said.0 = cell.table.clone();
                text.table = Some(cell.table.clone());
            }
        }
        // What was entered, as for any object, but a table by its size.
        for f in presentation.fragments.drain(..) {
            match f {
                Fragment::Context { role: Role::Table, .. } if r.goes_on => {}
                Fragment::Context { role: Role::Table, .. } if r.table_size.is_some() => {
                    out.push(Fragment::Role(Role::Table));
                    if let Some((rows, columns)) = r.table_size {
                        out.push(Fragment::Message(self.msg(Message::TableSize { rows, columns })));
                    }
                }
                f @ (Fragment::Context { .. } | Fragment::Statement(_)) => out.push(f),
                _ => {}
            }
        }
        let line_text = text.and_then(|t| t.line.as_ref()).map(|l| l.text.trim_end_matches(['\n', '\r']).to_string()).unwrap_or_default();
        // A header that only repeats what the cell holds is not said.
        let own = r.whole_cell.as_ref().map_or(line_text.trim(), |(text, _)| text);
        // The table left, and the place in the one the caret is in.
        match &r.cell {
            Some(cell) => {
                let said = self.office.text.said.replace(table::said_cell(cell));
                let said = said.filter(|s| self.office.text.table.as_ref() == Some(&s.0));
                out.extend(self.cell_place(cell, own, said.as_ref()).into_iter().map(Fragment::Message));
                self.office.text.table = Some(cell.table.clone());
            }
            None => {
                // One in another document was not left: the user came here from another window.
                let same_document = self.office.text.table_name.as_ref().is_some_and(|(document, _)| *document == r.document);
                if self.office.text.table.take().is_some() && same_document {
                    out.push(Fragment::Message(self.msg(Message::OutOf { kind: "table" })));
                }
                self.office.text.said = None;
            }
        }
        // A heading is said as NVDA says it in a text: when a line or a
        // paragraph is come to, and when its level is another than the last
        // one's; not when a character or a word leads into another of the same.
        let level = (subject.role() == Role::Heading).then(|| subject.level.unwrap_or(0));
        let small_step = matches!(r.cause, Some(KeyCause::Move { unit: MoveUnit::Character | MoveUnit::Word | MoveUnit::LineEdge, .. }));
        let last_level = std::mem::replace(&mut self.office.text.level, level);
        let same_level = r.hop && level == last_level;
        if level.is_some() && !(small_step && same_level) && found.is_none() {
            out.push(Fragment::Role(Role::Heading));
            if let Some(level) = subject.level {
                out.push(Fragment::Level(level));
            }
        }
        if let Some(place) = r.place {
            out.extend(self.place_came(&r.document, place).into_iter().map(Fragment::Message));
        }
        if let Some(format) = r.format {
            let came = match found {
                Some(_) => self.formatting_of_found(&r.document, format),
                None => self.formatting_came(&r.document, format),
            };
            out.extend(came.into_iter().map(Fragment::Message));
        }
        presentation.fragments = out;
        if let Some(found) = found {
            self.office.text.moved = None;
            presentation.fragments.extend(self.found_words(&found));
            return Spoken::Silently;
        }
        // Come to by a line key, or from elsewhere: its indentation before
        // the line. Not where Auri put the caret, with no key since.
        let moved = self.office.text.moved.take().is_some_and(|(to, until)| to == *subject.id() && Tick::now() <= until);
        let by_auri = moved && r.cause.is_none();
        let by_line = !r.hop
            || (!by_auri
                && matches!(
                    r.cause,
                    None | Some(KeyCause::Focus | KeyCause::Move { unit: MoveUnit::Line | MoveUnit::Page | MoveUnit::DocumentEdge, select: false })
                ));
        if let Some(document) = office_document(subject, ancestors) {
            self.hop_indent(subject.id(), document, text, by_line, presentation);
        }
        if let Some((text, cut)) = r.whole_cell {
            presentation.fragments.push(Fragment::Name(text));
            if cut {
                presentation.fragments.push(Fragment::Message(self.msg(Message::TextCutOff)));
            }
            return Spoken::Silently;
        }
        // The line, as for any object, with the objects in it said by what
        // they are; an empty one is "blank", as NVDA and Orca say it.
        let blank = self.msg(Message::Blank);
        let line = |presentation: &mut Presentation| match &r.line {
            Some(line) => {
                presentation.fragments.push(Fragment::Name(line.clone()));
                Spoken::Silently
            }
            None if text.is_some() && line_text.trim().is_empty() => {
                presentation.fragments.push(Fragment::Name(blank));
                Spoken::Silently
            }
            None => Spoken::Normal,
        };
        if !r.hop {
            return line(presentation);
        }
        let caret = text.map_or(0, |t| t.state.caret.max(0));
        let index = text.and_then(|t| t.line.as_ref()).map_or(0, |l| (caret - l.start).max(0) as usize);
        let unit = match r.cause {
            Some(KeyCause::Move { unit: MoveUnit::Paragraph, select: false }) => r.paragraph.map(|p| p.trim().to_string()),
            Some(KeyCause::Move { unit: MoveUnit::Character | MoveUnit::LineEdge, select: false }) => {
                Some(match auri_text::char_at(&line_text, index) {
                    Some(c) if !matches!(c, '\n' | '\r') => self.char_moved_onto(c),
                    _ => self.msg(Message::Blank),
                })
            }
            Some(KeyCause::Move { unit: MoveUnit::Word, select: false }) => {
                let word: String = line_text.chars().skip(index).take_while(|c| !c.is_whitespace()).collect();
                Some(self.word_said(&word))
            }
            // A line, a page, the document's start or end, Tab to a
            // paragraph: the line, as for any object.
            Some(KeyCause::Move { select: false, .. } | KeyCause::Focus) | None => return line(presentation),
            // Selected into the paragraph: what of it was.
            Some(KeyCause::Move { select: true, .. }) => {
                if let Some(selected) = r.paragraph.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                    presentation.fragments.push(Fragment::Message(self.msg(Message::Selected { text: &self.word_said(selected) })));
                }
                None
            }
            // Enter made the paragraph, typing and deleting are said by their echo.
            Some(_) => None,
        };
        if let Some(unit) = unit {
            let spoken = if unit.is_empty() { self.msg(Message::Blank) } else { unit };
            presentation.fragments.push(Fragment::Name(spoken));
        }
        Spoken::Silently
    }
}
