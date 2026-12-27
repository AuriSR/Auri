//! The line of text a display shows, as NVDA's text regions show it: the
//! line the caret of the focus is on, with the cursor and the selection;
//! the line of a document the reading of browse mode is on, each link and
//! control in it after its role ("lnk Home"); the line of the Auri Cursor.
//! Each keeps where its characters come from, for the routing keys.

use super::super::*;
use super::Tag;
use auri_braille::Region;
use auri_control::FocusContext;
use auri_rules::render_braille;
use doc::At;

/// Where the line shown comes from.
#[derive(Clone)]
pub(in crate::core) enum Line {
    /// The text of the focus: the characters from offset `start` to `end`,
    /// with `pending` cells typed on the display shown at a character
    /// (where they are, and how many), which are no text of the focus.
    Focus { node: NodeId, start: i32, end: i32, pending: Option<(usize, usize)> },
    /// A line of a piece of a document, the offset in the piece of each
    /// character (none for a role shown before an object): the reading of
    /// browse mode, or the Auri Cursor in document review (`review`).
    Document { at: At, review: bool, offsets: Vec<Option<usize>> },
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
        let (caret, selection, single) = (t.caret, t.selection, t.single_line);
        // At the end of the text too: no question to the application on every change shown.
        let cached = t.line_with(caret).cloned();
        let line = match cached {
            Some(line) => line,
            None => self.line_at(caret).await.unwrap_or(auri_ax::TextSpan { start: caret, end: caret, ..auri_ax::TextSpan::default() }),
        };
        let mut text = text::line_text(&line).to_string();
        let count = text.chars().count();
        let index = |offset: i32| ((offset - line.start).max(0) as usize).min(count);
        // The cells typed on the display that are no text yet, at the cursor (NVDA's untranslated braille).
        let pending = self.braille_untranslated().filter(|_| selection.is_none_or(|(a, b)| a == b));
        let mut shown_pending = None;
        if let Some((cells, _)) = &pending {
            let at = text.char_indices().nth(index(caret)).map_or(text.len(), |(i, _)| i);
            text.insert_str(at, cells);
            shown_pending = Some((index(caret), cells.chars().count()));
        }
        // A cell after the line, as NVDA adds: for the cursor at its end, and the routing key that puts it there.
        let mut region = Region::new(format!("{text} "), Tag::Line);
        match selection.filter(|(a, b)| a != b) {
            // A selection shows no cursor (NVDA): only the part of it in this line.
            Some((a, b)) => {
                let (from, to) = (index(a.min(b)), index(a.max(b)));
                if from < to {
                    region.selection = Some(from..to);
                }
            }
            None => region.cursor = Some(index(caret) + pending.map_or(0, |(_, cursor)| cursor)),
        }
        // A text of several lines is at the left of the display; a line after its first is shown alone.
        region.hard_left = !single;
        region.hides_previous = line.start > 0;
        Some((region, Line::Focus { node: id.clone(), start: line.start, end: line.end, pending: shown_pending }))
    }

    /// The line of a document `at` is on, the cursor where it is.
    pub(super) fn document_line_region(&self, at: At, review: bool) -> (Region<Tag>, Line) {
        let piece = at.piece.clone();
        let index = auri_text::layout::line_of(&piece.lines, at.offset);
        let range = piece.lines.get(index).copied().unwrap_or(auri_text::Range { start: 0, end: piece.len() });
        let (mut text, mut offsets) = (String::new(), Vec::new());
        let label = |text: &mut String, offsets: &mut Vec<Option<usize>>, label: String| {
            for c in label.chars().chain(std::iter::once(' ')) {
                text.push(c);
                offsets.push(None);
            }
        };
        if index == 0 && piece.subject.role() == Role::Heading {
            label(&mut text, &mut offsets, auri_rules::braille_role(Role::Heading, piece.subject.level, false, &self.lexicon));
        }
        for offset in range.start..range.end.min(piece.len()) {
            for inline in piece.inline.iter().filter(|i| i.start == offset && doc::is_object_in_line(i.role) && i.role != Role::Math) {
                let visited = inline.states.contains(auri_ax::State::Visited);
                label(&mut text, &mut offsets, auri_rules::braille_role(inline.role, inline.level, visited, &self.lexicon));
            }
            // A formula is shown in braille of mathematics, without a role
            // (NVDA); each of its cells is where it stands.
            if let Some(words) = piece.formula_words_at(offset) {
                for c in words.braille.chars() {
                    text.push(c);
                    offsets.push(Some(offset));
                }
                continue;
            }
            match piece.chars[offset] {
                auri_ax::OBJECT_CHAR | '\n' | '\r' => {}
                c => {
                    text.push(if c.is_whitespace() { ' ' } else { c });
                    offsets.push(Some(offset));
                }
            }
        }
        let cursor = offsets.iter().position(|o| o.is_some_and(|o| o >= at.offset)).unwrap_or(offsets.len());
        // The cell after the line, as in a field; its routing key is its last character's.
        text.push(' ');
        offsets.push(None);
        let mut region = Region::new(text, Tag::Line);
        region.cursor = Some(cursor);
        (region, Line::Document { at, review, offsets })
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
                Some((vec![region], Some(Line::Picture { line, places }), None))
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
            presentation.fragments.retain(|f| !matches!(f, auri_rules::Fragment::Value(_)));
        }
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
}
