//! Selecting text in a document, and copying it.
//!
//! The selection is Auri's own, as it is in the established Windows screen
//! reader: two places in the document, the one where selecting began and the
//! one that the movement keys with Shift carry along. The application's own
//! selection is not touched, unless `browse.native_selection` is on. What becomes selected or unselected is said,
//! and a count instead when it is long. Copying reads the text between the
//! two places out of the document and puts it on the clipboard, a line break
//! between the pieces it comes from.

use super::*;
use auri_ax::AxResult;
use auri_text::layout::{line_of, next_word, previous_word, sentences};
use auri_text::{classify, Content, Range};
use doc::{At, Loaded, Unit};
use std::cmp::Ordering;

/// Longest selected or unselected text that is read out; beyond it, a count.
const MAX_SPOKEN_SELECTION: usize = 512;
/// How long reading out what was selected may take before a count is said instead.
const SPOKEN_BUDGET: Duration = Duration::from_millis(700);
/// How long reading the document for a copy may take.
const COPY_BUDGET: Duration = Duration::from_secs(4);
/// Characters copied at most.
const MAX_COPIED: usize = 2_000_000;

/// A place where a selection begins or ends: a piece, where that piece is
/// in the document, and a character of its text.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Mark {
    pub(super) piece: NodeId,
    path: Vec<i32>,
    pub(super) offset: usize,
}

impl Mark {
    /// The place in the text of its piece, as the application is told it.
    pub(super) fn place(&self) -> auri_ax::TextPlace {
        auri_ax::TextPlace { piece: self.piece.clone(), offset: self.offset }
    }

    /// In one piece the characters decide: its path may have been read at
    /// two moments, between which the page put something above it.
    fn order(&self, other: &Mark) -> Ordering {
        if self.piece == other.piece {
            return self.offset.cmp(&other.offset);
        }
        self.path.cmp(&other.path).then(self.offset.cmp(&other.offset))
    }
}

/// What is selected: from where selecting began to where the reading is.
pub(super) struct Selection {
    anchor: Mark,
    active: Mark,
}

/// How a key with Shift moves the end of the selection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Extend {
    By(Unit, bool),
    LineStart,
    LineEnd,
    Top,
    Bottom,
    All,
}

impl Extend {
    /// What a selecting command of browse mode does to the selection.
    pub(super) fn of_command(id: &str) -> Option<Extend> {
        match id {
            "select.next-character" => Some(Extend::By(Unit::Character, true)),
            "select.previous-character" => Some(Extend::By(Unit::Character, false)),
            "select.next-word" => Some(Extend::By(Unit::Word, true)),
            "select.previous-word" => Some(Extend::By(Unit::Word, false)),
            "select.next-line" => Some(Extend::By(Unit::Line, true)),
            "select.previous-line" => Some(Extend::By(Unit::Line, false)),
            "select.next-paragraph" => Some(Extend::By(Unit::Paragraph, true)),
            "select.previous-paragraph" => Some(Extend::By(Unit::Paragraph, false)),
            "select.next-page" => Some(Extend::By(Unit::Page, true)),
            "select.previous-page" => Some(Extend::By(Unit::Page, false)),
            "select.line-start" => Some(Extend::LineStart),
            "select.line-end" => Some(Extend::LineEnd),
            "select.top" => Some(Extend::Top),
            "select.bottom" => Some(Extend::Bottom),
            "select.all" => Some(Extend::All),
            _ => None,
        }
    }
}

fn ordered<'a>(a: &'a Mark, b: &'a Mark) -> (&'a Mark, &'a Mark) {
    if a.order(b) == Ordering::Greater {
        (b, a)
    } else {
        (a, b)
    }
}

/// What became selected (true) or unselected (false) when the end of the
/// selection went from `old` to `new`, each as the two places it lies between.
fn changes(anchor: &Mark, old: &Mark, new: &Mark) -> Vec<(Mark, Mark, bool)> {
    if old == new {
        return Vec::new();
    }
    let (was, is) = (old.order(anchor), new.order(anchor));
    let pair = |a: &Mark, b: &Mark, selected: bool| {
        let (low, high) = ordered(a, b);
        (low.clone(), high.clone(), selected)
    };
    // Across the place where selecting began: what was selected no longer
    // is, and what lies on the other side now is.
    if was != Ordering::Equal && is != Ordering::Equal && was != is {
        return vec![pair(old, anchor, false), pair(anchor, new, true)];
    }
    let side = if is == Ordering::Equal { was } else { is };
    let grew = new.order(old) == side;
    vec![pair(old, new, grew)]
}

impl<P: Provider> Core<P> {
    /// The marks of the places `at`, in their order. Where a piece is in the
    /// document is a walk up to the document: it is asked once for each
    /// piece, and for all of them together.
    async fn marks(&self, document: &NodeId, at: &[&At]) -> Vec<AxResult<Mark>> {
        let mut pieces: Vec<&NodeId> = Vec::new();
        for place in at {
            if !pieces.contains(&&place.piece.node) {
                pieces.push(&place.piece.node);
            }
        }
        let paths = futures_util::future::join_all(pieces.iter().map(|piece| self.provider.position(piece, document))).await;
        at.iter()
            .map(|place| {
                let path = pieces.iter().position(|piece| **piece == place.piece.node).map_or(Err(AxError::Gone), |i| paths[i].clone())?;
                Ok(Mark { piece: place.piece.node.clone(), path, offset: place.offset.min(place.piece.len()) })
            })
            .collect()
    }

    /// The edge of a unit next to `from`: where a selection ends when it is
    /// carried one unit further. The end of a piece is the start of the
    /// next one, except at the end of the document.
    async fn boundary(&mut self, document: &NodeId, from: &At, unit: Unit, forward: bool) -> AxResult<Option<At>> {
        if unit == Unit::Page {
            let mut at: Option<At> = None;
            for _ in 0..self.cfg.browse.lines_per_page {
                let from = at.as_ref().unwrap_or(from).clone();
                match Box::pin(self.boundary(document, &from, Unit::Line, forward)).await? {
                    Some(further) => at = Some(further),
                    None => break,
                }
            }
            return Ok(at);
        }
        let piece = &from.piece;
        let length = piece.len();
        let offset = from.offset.min(length);
        let within = |offset: usize| Some(At { piece: piece.clone(), offset });
        if forward {
            let edge = (offset < length).then(|| match unit {
                Unit::Character => offset + 1,
                Unit::Word => next_word(&piece.chars, offset).unwrap_or(length),
                Unit::Line => piece.lines[line_of(&piece.lines, offset)].end,
                Unit::Sentence => sentences(&piece.chars).iter().find(|s| s.end > offset).map_or(length, |s| s.end),
                Unit::Paragraph | Unit::Page => length,
            });
            if let Some(edge) = edge.filter(|e| *e < length) {
                return Ok(within(edge));
            }
            return Ok(match self.neighbour(document, &piece.node, true).await? {
                Some(next) => Some(At { piece: next, offset: 0 }),
                // The end of the document: the end of its last piece.
                None => edge.and_then(within),
            });
        }
        if offset > 0 {
            return Ok(within(match unit {
                Unit::Character => offset - 1,
                Unit::Word => previous_word(&piece.chars, offset).unwrap_or(0),
                Unit::Line => piece.lines[line_of(&piece.lines, offset - 1)].start,
                Unit::Sentence => sentences(&piece.chars).iter().rfind(|s| s.start < offset).map_or(0, |s| s.start),
                Unit::Paragraph | Unit::Page => 0,
            }));
        }
        Ok(self.neighbour(document, &piece.node, false).await?.map(|before| {
            let offset = match unit {
                Unit::Character => before.len().saturating_sub(1),
                Unit::Word => previous_word(&before.chars, before.len()).unwrap_or(0),
                Unit::Line => before.lines.last().map_or(0, |l| l.start),
                Unit::Sentence => sentences(&before.chars).last().map_or(0, |s| s.start),
                Unit::Paragraph | Unit::Page => 0,
            };
            At { piece: before, offset }
        }))
    }

    /// The text between two places, `low` before `high`. False when it
    /// could not be read to the end within the time or the length allowed.
    async fn text_between(
        &self,
        document: &NodeId,
        low: &Mark,
        high: &Mark,
        known: &[&Arc<Loaded>],
        budget: Duration,
        most: usize,
    ) -> (String, bool) {
        let deadline = Tick::now() + budget;
        let at_hand = |node: &NodeId| known.iter().find(|l| &l.node == node).map(|l| (*l).clone());
        let first = match at_hand(&low.piece) {
            Some(piece) => piece,
            None => match self.load(&low.piece).await {
                Ok(piece) => piece,
                Err(_) => return (String::new(), false),
            },
        };
        if low.piece == high.piece {
            return (first.text(Range { start: low.offset.min(high.offset), end: low.offset.max(high.offset) }), true);
        }
        let mut out = first.text(Range { start: low.offset, end: first.len() });
        let mut length = out.chars().count();
        let mut current = low.piece.clone();
        loop {
            if Tick::now() >= deadline || length >= most {
                return (out, false);
            }
            let next = match self.provider.step(document, &current, true).await {
                Ok(Some(next)) => next,
                _ => return (out, false),
            };
            let last = next == high.piece;
            let piece = match at_hand(&next) {
                Some(piece) => Some(piece),
                None => match self.load(&next).await {
                    Ok(piece) => Some(piece),
                    Err(AxError::Unresponsive) => return (out, false),
                    Err(_) => None,
                },
            };
            if let Some(piece) = piece {
                let part = piece.text(Range { start: 0, end: if last { high.offset } else { piece.len() } });
                length += part.chars().count() + 1;
                out.push('\n');
                out.push_str(&part);
            }
            if last {
                return (out, true);
            }
            current = next;
        }
    }

    /// A movement key with Shift, select all: carry the end of the selection along.
    pub(super) async fn extend_selection(&mut self, how: Extend, time: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(time)) };
        let from = match self.resolve(&document).await {
            Ok((from, _)) => from,
            Err(e) => return self.say_document_error(e, time),
        };
        let moved = match self.selection_target(&document, &from, how).await {
            Ok(found) => found,
            Err(e) => {
                self.browse.at = Some(from);
                return self.say_document_error(e, time);
            }
        };
        let (start, to) = moved;
        let old = self.browse.selection.take();
        let marks = async {
            // Looked at in this order: the first that cannot be had decides what is said.
            let places: Vec<&At> = std::iter::once(&from).chain(start.as_ref()).chain(std::iter::once(&to)).collect();
            let mut marks = self.marks(&document, &places).await.into_iter();
            let mut next = || marks.next().unwrap_or(Err(AxError::Gone));
            let here = next()?;
            let begun = if start.is_some() { Some(next()?) } else { None };
            // A selection whose end is not where the reading is was left
            // behind by something that moved the reading: selecting starts anew.
            let old = old.as_ref().filter(|o| o.active == here);
            let anchor = match (begun, old) {
                (Some(begun), _) => begun,
                (None, Some(old)) => old.anchor.clone(),
                (None, None) => here.clone(),
            };
            let active = next()?;
            Ok::<_, AxError>((here, anchor, active))
        };
        let (here, anchor, active) = match marks.await {
            Ok(marks) => marks,
            Err(e) => {
                self.browse.at = Some(from);
                self.browse.selection = old;
                return self.say_document_error(e, time);
            }
        };
        // Selecting everything starts over: all of it is what became selected.
        // So does selecting from a place the old selection does not end at.
        let was = if start.is_some() { anchor.clone() } else { here };
        let mut parts = Vec::new();
        for (low, high, selected) in changes(&anchor, &was, &active) {
            let (text, complete) =
                self.text_between(&document, &low, &high, &[&from.piece, &to.piece], SPOKEN_BUDGET, MAX_SPOKEN_SELECTION + 1).await;
            let count = text.chars().count();
            let content = (complete && count <= MAX_SPOKEN_SELECTION).then(|| classify(&text, false));
            parts.push(match content {
                Some(Content::Text(t)) if selected => self.msg(Message::Selected { text: &self.word_said(&t.split_whitespace().collect::<Vec<_>>().join(" ")) }),
                Some(Content::Text(t)) => self.msg(Message::Unselected { text: &self.word_said(&t.split_whitespace().collect::<Vec<_>>().join(" ")) }),
                Some(Content::Blank) if selected => self.msg(Message::BlankSelected),
                Some(Content::Blank) => self.msg(Message::BlankUnselected),
                // Too long to read out: its length. Not read to its end in
                // time: that it is more than what was read.
                _ if selected && complete => self.msg(Message::CountSelected { count: count as i32 }),
                _ if complete => self.msg(Message::CountUnselected { count: count as i32 }),
                _ if selected => self.msg(Message::MoreSelected { count: count as i32 }),
                _ => self.msg(Message::MoreUnselected { count: count as i32 }),
            });
        }
        if anchor != active {
            self.browse.selection = Some(Selection { anchor, active });
        }
        let node = to.piece.object_at(to.offset);
        self.place(to).await;
        if !parts.is_empty() {
            self.say(Presentation::message(parts.join(". ")), Some(node), Some(time), Some(COMMAND_GROUP), Priority::Interrupt, false);
        }
    }

    /// Where the selection is to begin anew (for "select all" only), and where its end goes.
    async fn selection_target(&mut self, document: &NodeId, from: &At, how: Extend) -> AxResult<(Option<At>, At)> {
        let stay = || from.clone();
        let bottom = |piece: Arc<Loaded>| {
            let offset = piece.len();
            At { piece, offset }
        };
        Ok(match how {
            Extend::By(unit, forward) => (None, self.boundary(document, from, unit, forward).await?.unwrap_or_else(stay)),
            Extend::LineEnd => (None, self.boundary(document, from, Unit::Line, true).await?.unwrap_or_else(stay)),
            Extend::LineStart => {
                let line = from.piece.lines[line_of(&from.piece.lines, from.offset)];
                if from.offset > line.start {
                    (None, At { piece: from.piece.clone(), offset: line.start })
                } else if self.browse.selection.is_some() {
                    // The end of the selection stands at the end of the line
                    // before, which is the start of this one.
                    (None, self.boundary(document, from, Unit::Line, false).await?.unwrap_or_else(stay))
                } else {
                    (None, stay())
                }
            }
            Extend::Top => (None, self.edge_of_document(document, false).await?.unwrap_or_else(stay)),
            Extend::Bottom => (None, self.edge_of_document(document, true).await?.map_or_else(stay, |at| bottom(at.piece))),
            Extend::All => {
                // The two ends do not wait for one another; the top decides first what is said.
                let (top, end) = tokio::join!(self.edge_of_document(document, false), self.edge_of_document(document, true));
                let top = top?.unwrap_or_else(stay);
                let end = end?.map_or_else(stay, |at| bottom(at.piece));
                (Some(top), end)
            }
        })
    }

    /// Native selection mode: what is selected is shown as the page's own
    /// selection, after every command while browse mode is on, as NVDA's
    /// buffer sets the browser's selection whenever its own changes; nothing
    /// selected takes the page's selection away. Only a change is shown.
    pub(super) async fn show_native_selection(&mut self) {
        if !self.cfg.browse.native_selection || !self.in_browse_mode() {
            return;
        }
        let Some(document) = self.browse.document.clone() else { return };
        let now = self.selected();
        if now == self.browse.shown {
            return;
        }
        self.browse.shown_at = Some(Tick::now());
        let shown = match &now {
            Some((low, high)) => {
                let (a, b) = (low.place(), high.place());
                self.provider.show_selection(&document, Some((&a, &b))).await
            }
            None => self.provider.show_selection(&document, None).await,
        };
        if let Err(e) = shown {
            tracing::debug!(error = %e, "the selection was not shown in the page");
        }
        self.browse.shown = now;
    }

    /// The two ends of the selection, the earlier first.
    pub(super) fn selected(&self) -> Option<(Mark, Mark)> {
        let selection = self.browse.selection.as_ref()?;
        let (low, high) = ordered(&selection.anchor, &selection.active);
        Some((low.clone(), high.clone()))
    }

    /// The same, and whether the later end is the one that moves.
    pub(super) fn selected_ends(&self) -> Option<(Mark, Mark, bool)> {
        let selection = self.browse.selection.as_ref()?;
        let at_end = selection.active.order(&selection.anchor) == Ordering::Greater;
        self.selected().map(|(low, high)| (low, high, at_end))
    }

    /// Copy what is selected in the document to the clipboard. In native
    /// selection mode the key goes on to the browser, which copies its own
    /// selection, as NVDA's `script_copyToClipboard` sends the key on.
    pub(super) async fn copy_selection(&mut self, time: Instant) {
        if self.cfg.browse.native_selection && self.pass.is_some() && self.browse.shown.is_some() {
            return self.pass_key(time);
        }
        let (Some(document), Some((low, high))) = (self.browse.document.clone(), self.selected()) else {
            return self.say_result(&self.msg(Message::NoSelection), Some(time));
        };
        let (text, complete) = self.text_between(&document, &low, &high, &[], COPY_BUDGET, MAX_COPIED).await;
        if text.is_empty() {
            return self.say_result(&self.msg(Message::NoSelection), Some(time));
        }
        let copied = self.clipboard.as_ref().is_some_and(|set| set(&text));
        let message = match (copied, complete) {
            (false, _) => Message::ClipboardUnavailable,
            (true, true) => Message::Copied,
            (true, false) => Message::CopiedFirst { count: text.chars().count() },
        };
        self.say_result(&self.msg(message), Some(time));
    }

    /// Select from one place of the document to another, both characters
    /// included, in either order: NVDA's select then copy of its review
    /// cursor in browse mode. The text selected; empty when it could not be read.
    pub(super) async fn select_places(&mut self, document: &NodeId, a: &At, b: &At) -> String {
        // The character at each place belongs to the selection: past it is where one ending there ends.
        let past = |p: &At| At { piece: p.piece.clone(), offset: (p.offset + 1).min(p.piece.len()) };
        let (a_past, b_past) = (past(a), past(b));
        let mut marks = self.marks(document, &[a, b, &a_past, &b_past]).await.into_iter();
        let (Some(Ok(a)), Some(Ok(b)), Some(Ok(a_past)), Some(Ok(b_past))) = (marks.next(), marks.next(), marks.next(), marks.next()) else {
            return String::new();
        };
        let (low, high) = if a.order(&b) == Ordering::Greater { (b, a_past) } else { (a, b_past) };
        let (text, _) = self.text_between(document, &low, &high, &[], COPY_BUDGET, MAX_COPIED).await;
        if !text.is_empty() {
            self.browse.selection = Some(Selection { anchor: low, active: high });
        }
        text
    }

    /// The command "read selection", in a document.
    pub(super) async fn read_document_selection(&mut self, time: Instant) {
        let (Some(document), Some((low, high))) = (self.browse.document.clone(), self.selected()) else {
            return self.say_result(&self.msg(Message::NoSelection), Some(time));
        };
        let most = 4 * MAX_SPOKEN_SELECTION;
        let (text, complete) = self.text_between(&document, &low, &high, &[], SPOKEN_BUDGET, most + 1).await;
        let count = text.chars().count();
        let message = match (complete && count <= most).then(|| classify(&text, false)) {
            Some(Content::Text(t)) => self.msg(Message::SelectionIs { text: &t.split_whitespace().collect::<Vec<_>>().join(" ") }),
            Some(Content::Blank) => self.msg(Message::SelectionIsBlank),
            _ if complete => self.msg(Message::CountSelected { count: count as i32 }),
            _ => self.msg(Message::MoreSelected { count: count as i32 }),
        };
        self.say_result(&message, Some(time));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(path: &[i32], offset: usize) -> Mark {
        Mark { piece: NodeId::new(":1.1", format!("/{path:?}"), 0), path: path.to_vec(), offset }
    }

    #[test]
    fn what_a_moved_end_selects_and_unselects() {
        let (a, b, c, d) = (mark(&[1], 2), mark(&[1], 5), mark(&[2], 0), mark(&[0], 7));
        // Growing away from where selecting began, and shrinking back towards it.
        assert_eq!(changes(&a, &a, &b), [(a.clone(), b.clone(), true)]);
        assert_eq!(changes(&a, &b, &c), [(b.clone(), c.clone(), true)]);
        assert_eq!(changes(&a, &c, &b), [(b.clone(), c.clone(), false)]);
        assert_eq!(changes(&a, &b, &a), [(a.clone(), b.clone(), false)]);
        // Backwards from the start.
        assert_eq!(changes(&a, &a, &d), [(d.clone(), a.clone(), true)]);
        // Across the start: one part goes, another comes.
        assert_eq!(changes(&a, &b, &d), [(a.clone(), b.clone(), false), (d.clone(), a.clone(), true)]);
        assert!(changes(&a, &b, &b).is_empty());
    }
}
