//! The line of text a display shows, as NVDA's text regions show it: the
//! line the caret of the focus is on, with the cursor and the selection;
//! the line of a document the reading of browse mode is on, each link and
//! control in it after its role ("lnk Home", in `braille_document.rs`); the
//! line of the Auri Cursor. Each keeps where its characters come from, for
//! the routing keys. The line is a paragraph where the user reads by those.

use super::super::*;
use super::document::Written;
use super::formats::Look;
use super::Tag;
use auri_braille::Region;
use auri_control::FocusContext;
use auri_rules::{render_braille, Fragment, StateWord};
use doc::At;

/// Around the cells typed on the display that are no text yet (NVDA's marks of untranslated braille).
const TYPED_STARTS: &str = "⣏";
const TYPED_ENDS: &str = " ⣹";

/// Where the line shown comes from.
#[derive(Clone)]
pub(in crate::core) enum Line {
    /// The text of the focus: the characters from offset `start` to `end`,
    /// with where from `start` each character shown is, or what it stands
    /// for (`places`), and `pending` cells typed on the display shown at a
    /// character (where they are, and how many with the marks around them),
    /// which are no text of the focus and have no place.
    Focus { node: NodeId, start: i32, end: i32, places: Vec<usize>, shown: String, pending: Option<(usize, usize)> },
    /// A line of a piece of a document, and where in the piece each of its
    /// characters is: the reading of browse mode, or the Auri Cursor in
    /// document review (`review`).
    Document { at: At, review: bool, chars: Vec<super::document::Shown> },
    /// A line of the picture of the Auri Cursor, the place of each character.
    Picture { line: usize, places: Vec<Option<(usize, usize)>> },
    /// The line of a recognition result being read, which starts at `start` in it.
    Result { start: usize },
    /// The formula the user is in.
    Formula,
}

/// The regions shown, the line among them, and the object they are of.
pub(super) type Shown = (Vec<Region<Tag>>, Option<Line>, Option<NodeId>);

/// The same region, as far as the display is concerned.
pub(super) fn same(a: &Region<Tag>, b: &Region<Tag>) -> bool {
    a.text == b.text
        && a.cursor == b.cursor
        && a.selection == b.selection
        && a.hard_left == b.hard_left
        && a.hides_previous == b.hides_previous
        && a.tag == b.tag
}

impl<P: Provider> Core<P> {
    /// The line the caret of the focus is on; none for a protected field, whose text is never read.
    pub(super) async fn focus_line_region(&mut self, id: &NodeId) -> Option<(Region<Tag>, Line)> {
        let t = self.text.as_ref().filter(|t| &t.node == id)?;
        if t.marked || t.masked {
            return None;
        }
        let (caret, selection, single) = (t.caret, t.selection.filter(|(a, b)| a != b), t.single_line);
        // The end of a selection is after its last character: the line of that one is shown.
        let at_end = selection.is_some_and(|(a, b)| caret == a.max(b));
        let place = if at_end { caret - 1 } else { caret };
        // At the end of the text too: no question to the application on every change shown.
        let cached = t.line_with(place).cloned();
        let by_paragraph = self.cfg.braille.by_paragraph && !single;
        let line = match cached {
            _ if by_paragraph => self.paragraph_at(id, place).await,
            Some(line) => Some(line),
            None => self.line_at(place).await,
        };
        let line = line.unwrap_or(auri_ax::TextSpan { start: place, end: place, ..auri_ax::TextSpan::default() });
        let shown = text::line_text(&line).to_string();
        let looks = self.braille_line_looks(id, line.start, &shown).await;
        let mut written = Written::default();
        for c in self.cfg.braille.paragraph_marker.chars().filter(|_| by_paragraph) {
            written.push(c, 0, true);
        }
        let mut before = Look::default();
        for (offset, c) in shown.chars().enumerate() {
            let look = looks.at(offset);
            if look != before {
                written.label(&self.look_mark(before, look), offset);
                before = look;
            }
            written.character(c, offset);
        }
        let emphasis = self.emphasis_of(&written.chars, &looks);
        let index = |offset: i32| written.place((offset - line.start).max(0) as usize);
        let mut text = written.text.clone();
        // The cells typed on the display that are no text yet, at the cursor (NVDA's untranslated braille).
        let pending = self.braille_untranslated().filter(|_| selection.is_none());
        let mut shown_pending = None;
        if let Some((cells, _)) = &pending {
            let at = text.char_indices().nth(index(caret)).map_or(text.len(), |(i, _)| i);
            let marked = format!("{TYPED_STARTS}{cells}{TYPED_ENDS}");
            text.insert_str(at, &marked);
            shown_pending = Some((index(caret), marked.chars().count()));
        }
        // A cell after the line, as NVDA adds: for the cursor at its end, and the routing key that puts it there.
        let mut region = Region::new(format!("{text} "), Tag::Line);
        match selection {
            // A selection shows no cursor (NVDA): only the part of it in this line.
            Some((a, b)) => {
                let (from, to) = (index(a.min(b)), index(a.max(b)));
                if from < to {
                    region.selection = Some(from..to);
                    region.selection_moves_at_end = at_end;
                }
            }
            None => region.cursor = Some(index(caret) + pending.map_or(0, |(_, cursor)| cursor + 1)),
        }
        // A text of several lines is at the left of the display; a line after its first is shown alone.
        region.hard_left = !single;
        region.hides_previous = line.start > 0;
        // What stands out after the cells typed is as far on as they are many.
        let after = |at: usize| shown_pending.filter(|(from, _)| at >= *from).map_or(at, |(_, count)| at + count);
        region.emphasis = emphasis.into_iter().map(|(range, e)| (after(range.start)..after(range.end), e)).collect();
        // The cell after the line is where its text ends.
        let places = written.chars.iter().map(|c| c.offset).chain([shown.chars().count()]).collect();
        Some((region, Line::Focus { node: id.clone(), start: line.start, end: line.end, places, shown, pending: shown_pending }))
    }

    /// The paragraph at `offset` of the text of the focus, asked for once until its text changes.
    async fn paragraph_at(&mut self, id: &NodeId, offset: i32) -> Option<auri_ax::TextSpan> {
        // At the end of a text the paragraph does not reach past the offset it was asked for.
        let known = self.braille.paragraph.as_ref().filter(|(node, asked, p)| node == id && (*asked == offset || (p.start..p.end).contains(&offset)));
        if let Some((.., paragraph)) = known {
            return Some(paragraph.clone());
        }
        let paragraph = self.provider.text_unit(id, offset, auri_ax::TextUnit::Paragraph).await.ok()?;
        self.braille.paragraph = Some((id.clone(), offset, paragraph.clone()));
        Some(paragraph)
    }

    /// What the containers around the line of a document are, when another
    /// piece of it is shown than before.
    pub(super) async fn braille_find_fields(&mut self, review: bool) {
        let at = match review {
            true => match self.review_shown() {
                Some(review::Shown::Document(at)) => Some(at),
                _ => None,
            },
            false => self.browse.at.clone().filter(|_| self.in_browse_mode()),
        };
        let (Some(at), Some(document)) = (at, self.browse.document.clone()) else {
            self.braille.fields = None;
            self.braille_find_piece_looks(None).await;
            return;
        };
        if !self.braille.fields.as_ref().is_some_and(|(piece, _)| Arc::ptr_eq(piece, &at.piece)) {
            self.braille.fields = Some((at.piece.clone(), self.containers_shown(&document, &at).await));
        }
        self.braille_find_piece_looks(Some(&at.piece)).await;
    }

    /// The object of object review, read when it is another than before.
    pub(super) async fn braille_find_object(&mut self, review: bool) {
        let object = self.review_object_shown().filter(|_| review);
        if self.braille.object.as_ref().map(|(asked, _)| asked) == object.as_ref() {
            return;
        }
        // One that cannot be read is not asked for again until something else is shown.
        self.braille.object = match object {
            None => None,
            Some(node) => {
                let presented = self.tracker.presented.as_ref().filter(|s| s.node.as_ref() == Some(&node)).cloned();
                let read = if presented.is_some() { presented } else { self.provider.snapshot(&node).await.ok() };
                Some((node, read))
            }
        };
    }

    /// What the object of object review is, before its text: a name
    /// that is the text itself is not shown twice.
    fn review_object_region(&self, line: &str) -> Option<Region<Tag>> {
        let object = self.braille.object.as_ref().and_then(|(_, read)| read.as_ref()).filter(|o| !doc::is_plain(o.role()))?;
        let mut said = present(object, Reason::Query, &Context::default(), &self.cfg.settings);
        let known = |text: &str| line.contains(text.trim());
        said.fragments.retain(|f| !matches!(f, Fragment::Name(t) | Fragment::Value(t) if known(t)) && !matches!(f, Fragment::Unlabeled));
        let shown = render_braille(&said, &self.lexicon);
        (!shown.trim().is_empty()).then(|| Region::new(format!("{shown} "), Tag::Object(object.id().clone())))
    }

    /// The line of the Auri Cursor, when it is tethered to it and has one.
    pub(super) fn braille_review_regions(&self) -> Option<Shown> {
        match self.review_shown()? {
            review::Shown::Document(at) => {
                let (region, line) = self.document_line_region(at, true);
                Some((vec![region], Some(line), None))
            }
            review::Shown::Picture { line, chars, places, cursor } => {
                let mut region = Region::new(chars.iter().collect::<String>(), Tag::Line);
                region.cursor = cursor;
                region.hides_previous = line > 0;
                let object = self.review_object_region(&region.text);
                let shown_for = object.as_ref().and_then(|_| self.review_object_shown());
                Some((object.into_iter().chain([region]).collect(), Some(Line::Picture { line, places }), shown_for))
            }
        }
    }

    /// The regions of the focus: its containers, itself, and its line of text.
    pub(super) async fn braille_focus_regions(&mut self) -> Shown {
        // A recognition result being read: its line, the caret in it.
        if let Some((text, cursor, start)) = self.result_braille_line() {
            let mut region = Region::new(text, Tag::Line);
            region.cursor = Some(cursor);
            return (vec![region], Some(Line::Result { start }), None);
        }
        // The formula the user is in, from the part they are on.
        if let Some((cells, cursor)) = self.formula_braille() {
            let mut region = Region::new(cells, Tag::Line);
            region.cursor = Some(cursor);
            return (vec![region], Some(Line::Formula), None);
        }
        if self.in_browse_mode() {
            if let Some(at) = self.browse.at.clone() {
                let (region, line) = self.document_line_region(at, false);
                return (vec![region], Some(line), None);
            }
        }
        let Some(subject) = self.tracker.presented.clone() else { return (Vec::new(), None, None) };
        let id = subject.id().clone();
        let text = self.focus_line_region(&id).await;
        let mut presentation = present(&subject, Reason::Focus, &Context::default(), &self.cfg.settings);
        if text.is_some() {
            // What a field holds is its line, shown after it.
            presentation.fragments.retain(|f| !matches!(f, Fragment::Value(_)));
        }
        presentation.fragments.extend(self.braille_told_apart(&subject));
        let mut shown = render_braille(&presentation, &self.lexicon);
        if text.is_some() && !shown.is_empty() {
            shown.push(' ');
        }
        let mut regions: Vec<Region<Tag>> = self
            .braille
            .context
            .iter()
            .map(|(name, held)| {
                let mut r = Region::new(format!("{name} "), Tag::Context);
                r.hard_left = *held;
                r
            })
            .collect();
        let mut object = Region::new(shown, Tag::Object(id.clone()));
        // The same containers as before: the focus itself is at the left.
        object.hard_left = self.cfg.braille.focus_context == FocusContext::Changed && !regions.iter().any(|r| r.hard_left);
        regions.push(object);
        let line = text.map(|(region, line)| {
            regions.push(region);
            line
        });
        (regions, line, Some(id))
    }

    /// What is said of the focus beside what it is, by the parts of Auri
    /// that know it: what an empty field shows in place of text, the place
    /// of a cell of a spreadsheet and what is in it, and the words of a
    /// dialog that has the focus itself.
    fn braille_told_apart(&self, subject: &Snapshot) -> Vec<Fragment> {
        let mut told = Vec::new();
        let empty = self.text.as_ref().is_some_and(|t| subject.node.as_ref() == Some(&t.node) && t.line.as_ref().is_none_or(|l| l.start == 0 && l.end == 0));
        if let Some(shown) = subject.placeholder.as_ref().filter(|_| empty && subject.protection != Protection::Protected) {
            told.push(Fragment::Message(shown.clone()));
        }
        if let Some(place) = subject.coordinates.as_ref().filter(|_| matches!(subject.role(), Role::Cell | Role::ColumnHeader | Role::RowHeader)) {
            let formatting = &self.cfg.formatting;
            told.extend(subject.formula.as_ref().map(|_| Fragment::State(StateWord::HasFormula)));
            told.extend(subject.note.as_ref().filter(|_| formatting.comments).map(|_| Fragment::State(StateWord::HasComment)));
            told.extend(formatting.cell_coordinates.then(|| Fragment::Message(place.clone())));
        }
        let dialog = self.braille.dialog.as_ref().filter(|(node, _)| subject.node.as_ref() == Some(node));
        told.extend(dialog.map(|(_, text)| Fragment::Message(text.clone())));
        told
    }
}
