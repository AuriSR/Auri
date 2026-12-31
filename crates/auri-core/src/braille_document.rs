//! A line of a document on a display, as NVDA's text regions show it: the
//! containers that start with it ("lst3"), each link and control in it after
//! what it is and how it is ("lnk Home", "⣏⣿⣹ chk Sounds"), and the
//! containers that end with it. A link or a heading that goes on from the
//! line before is shown as one again. Each character keeps the place in the
//! piece it stands for, for the routing keys.

use super::super::*;
use super::formats::Looks;
use super::lines::Line;
use super::Tag;
use auri_braille::{Language, Region};
use auri_rules::{braille_end, render_braille, Fragment};
use auri_text::Range;
use doc::containers::braille::Fields;
use doc::doc_speak::object_in_line;
use doc::{At, Loaded};

/// A character of the line shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core) struct Shown {
    /// The character of the piece it is, or stands for.
    pub(in crate::core) offset: usize,
    /// It is no text of the document: what an object is, or a space after it.
    pub(in crate::core) label: bool,
}

/// The line as it is put together.
#[derive(Default)]
pub(super) struct Written {
    pub(super) text: String,
    pub(super) chars: Vec<Shown>,
    /// What was written last is a label.
    after_label: bool,
}

impl Written {
    pub(super) fn push(&mut self, c: char, offset: usize, label: bool) {
        self.text.push(c);
        self.chars.push(Shown { offset, label });
    }

    /// A space, unless there is one or nothing is before it.
    fn space(&mut self, offset: usize) {
        if !self.text.is_empty() && !self.text.ends_with(' ') {
            self.push(' ', offset, true);
        }
    }

    /// What an object is, apart from what is around it.
    pub(super) fn label(&mut self, label: &str, offset: usize) {
        if label.trim().is_empty() {
            return;
        }
        self.space(offset);
        for c in label.trim().chars() {
            self.push(c, offset, true);
        }
        self.after_label = true;
    }

    pub(super) fn character(&mut self, c: char, offset: usize) {
        // A space of the text sets it apart from the label as well.
        if std::mem::take(&mut self.after_label) && !c.is_whitespace() {
            self.space(offset);
        }
        self.push(c, offset, false);
    }

    /// Where the text from `offset` on is among what is written: after all of it where there is none.
    pub(super) fn place(&self, offset: usize) -> usize {
        let text = self.chars.iter().position(|c| !c.label && c.offset >= offset);
        match text {
            Some(text) if self.chars[text].offset == offset => text,
            // An object without text is where it is told what it is.
            text => self.chars.iter().position(|c| c.offset == offset).or(text).unwrap_or(self.chars.len()),
        }
    }
}

/// The line (or, `whole`, the paragraph) of the piece that `offset` is in, and whether it is its first and its last.
fn shown_range(piece: &Loaded, offset: usize, whole: bool) -> (Range, bool, bool) {
    if whole || piece.lines.is_empty() {
        return (Range { start: 0, end: piece.len() }, true, true);
    }
    let index = auri_text::layout::line_of(&piece.lines, offset);
    let range = piece.lines.get(index).copied().unwrap_or(Range { start: 0, end: piece.len() });
    (range, index == 0, index + 1 >= piece.lines.len())
}

/// The languages the characters shown of a piece are in, by which their
/// words are divided: first those of its parts, then its own.
fn languages(piece: &Loaded, chars: &[Shown]) -> Vec<(std::ops::Range<usize>, Option<Language>)> {
    let mut out = Vec::new();
    for (range, tag) in &piece.foreign {
        let shown = |c: &Shown| !c.label && (range.start..range.end).contains(&c.offset);
        if let (Some(from), Some(last)) = (chars.iter().position(shown), chars.iter().rposition(shown)) {
            out.push((from..last + 1, Language::of(tag)));
        }
    }
    out.extend(piece.language.as_ref().map(|tag| (0..chars.len(), Language::of(tag))));
    out
}

impl<P: Provider> Core<P> {
    /// The place and the edges of what is shown of the piece of `at`.
    pub(super) fn document_range(&self, at: &At) -> Range {
        shown_range(&at.piece, at.offset, self.cfg.braille.by_paragraph).0
    }

    /// What an object is and how it is, as a display shows it before its
    /// text: what it holds is left out when the line shows it.
    fn object_shown(&self, object: &Snapshot, shown: &str, called: bool) -> String {
        let mut said = self.what_it_is_first(object);
        said.retain(|f| !matches!(f, Fragment::Value(value) if value.trim() == shown.trim()));
        // One whose text is not its name, where nothing of the line tells the name.
        if called {
            said.insert(0, Fragment::Name(object.name.trim().to_string()));
        }
        render_braille(&Presentation { fragments: said }, &self.lexicon)
    }

    /// What is selected of the line in `range` of the piece: from where to where, and whether its end moves.
    fn document_selection(&self, at: &At, range: Range) -> Option<(usize, usize, bool)> {
        let (low, high, at_end) = self.selected_ends()?;
        let node = &at.piece.node;
        // The reading is at the end that moves: the other one, elsewhere, is before or after all of this piece.
        let (starts_here, ends_here) = (low.piece == *node, high.piece == *node);
        if !starts_here && !ends_here {
            return None;
        }
        let from = if starts_here { low.offset } else { 0 };
        let to = if ends_here { high.offset } else { at.piece.len() };
        let (from, to) = (from.max(range.start), to.min(range.end));
        (from < to).then_some((from, to, at_end))
    }

    /// The line of a document `at` is on, the cursor where it is; `review`:
    /// it is that of the Auri Cursor, which selects nothing.
    pub(super) fn document_line_region(&self, at: At, review: bool) -> (Region<Tag>, Line) {
        let piece = at.piece.clone();
        let none = Fields::default();
        let fields = self.braille.fields.as_ref().filter(|(of, _)| Arc::ptr_eq(of, &piece)).map_or(&none, |(_, fields)| fields);
        // The end of a selection is after its last character: the line of that one is shown.
        let selected_before = !review && self.selected_ends().is_some_and(|(_, high, at_end)| at_end && high.piece == piece.node);
        let place = if selected_before { at.offset.saturating_sub(1) } else { at.offset };
        let (range, first, last) = shown_range(&piece, place, self.cfg.braille.by_paragraph);
        let end = range.end.min(piece.len());
        let mut line = Written::default();
        if first {
            if self.cfg.braille.by_paragraph {
                for c in self.cfg.braille.paragraph_marker.chars() {
                    line.push(c, range.start, true);
                }
                line.after_label = !self.cfg.braille.paragraph_marker.is_empty();
            }
            for start in &fields.starts {
                line.label(start, range.start);
            }
        }
        self.piece_itself(&piece, range, first, &mut line);
        // Where something starts or ends: at the other characters nothing is looked for.
        let mut edges = vec![false; end.saturating_sub(range.start)];
        let starts_and_ends = piece.held.iter().flat_map(|h| [h.range.start, h.range.end.saturating_sub(1)]).chain(piece.inline.iter().map(|i| i.start));
        for at in starts_and_ends.chain([range.start]) {
            if let Some(edge) = at.checked_sub(range.start).and_then(|at| edges.get_mut(at)) {
                *edge = true;
            }
        }
        let all = std::cell::OnceCell::new();
        let plain = Looks::default();
        let looks = self.braille.piece_looks.as_ref().filter(|(of, _)| Arc::ptr_eq(of, &piece)).map_or(&plain, |(_, looks)| looks);
        let mut before = plain.at(0);
        for offset in range.start..end {
            let edge = edges[offset - range.start];
            for held in piece.held.iter().filter(|h| edge && h.range.start == offset) {
                line.label(&held.shown, offset);
            }
            let starts = |i: &&auri_ax::Inline| edge && (i.start == offset || (offset == range.start && (i.start..i.end).contains(&offset)));
            for inline in piece.inline.iter().filter(starts).filter(|i| doc::is_object_in_line(i.role) && i.role != Role::Math) {
                let shown = piece.text(Range { start: inline.start, end: inline.end });
                let (object, _) = object_in_line(&piece, inline, shown.trim().to_string());
                let name = object.name.trim();
                let all: &String = all.get_or_init(|| piece.text(Range { start: 0, end: piece.len() }));
                let called = !name.is_empty() && name != shown.trim() && !all.contains(name);
                line.label(&self.object_shown(&object, &shown, called), offset);
            }
            let look = looks.at(offset);
            if look != before {
                line.label(&self.look_mark(before, look), offset);
                before = look;
            }
            // A formula is shown in braille of mathematics, without a role
            // (NVDA); each of its cells is where it stands.
            if let Some(words) = piece.formula_words_at(offset) {
                words.braille.chars().for_each(|c| line.character(c, offset));
                continue;
            }
            match piece.chars[offset] {
                auri_ax::OBJECT_CHAR | '\r' => {}
                // Between the lines of a paragraph.
                '\n' => {
                    if offset + 1 < end {
                        line.space(offset);
                    }
                }
                c => line.character(if c.is_whitespace() { ' ' } else { c }, offset),
            }
            for held in piece.held.iter().filter(|h| edge && h.range.end == offset + 1 && h.left.is_some() && !h.shown.is_empty()) {
                line.label(&braille_end(&held.shown, &self.lexicon), offset);
            }
        }
        if last {
            for left in &fields.ends {
                line.label(left, end.saturating_sub(1).max(range.start));
            }
        }
        let selection = (!review).then(|| self.document_selection(&at, range)).flatten();
        let emphasis = self.emphasis_of(&line.chars, looks);
        let (mut region, line) = self.document_region(at, review, line, selection);
        region.emphasis = emphasis;
        if let Line::Document { chars, .. } = &line {
            region.foreign = languages(&piece, chars);
        }
        (region, line)
    }

    /// What a piece is by itself, before its first line: a heading (before each of them), a control, or what holds others.
    fn piece_itself(&self, piece: &Loaded, range: Range, first: bool, line: &mut Written) {
        let subject = &piece.subject;
        let role = subject.role();
        if doc::is_plain(role) || role == Role::Document || !(first || role == Role::Heading || role == Role::Link) {
            return;
        }
        let shown = piece.text(range);
        if piece.opaque || shown.trim().is_empty() {
            let said = present(subject, Reason::Query, &Context::default(), &self.cfg.settings);
            return line.label(&render_braille(&said, &self.lexicon), range.start);
        }
        let name = subject.name.trim();
        let called = doc::holds_typed_text(subject) && !name.is_empty() && !piece.text(Range { start: 0, end: piece.len() }).contains(name);
        line.label(&self.object_shown(subject, &shown, called), range.start);
    }

    /// The region of the line written, with its cursor or what is selected in it.
    fn document_region(&self, at: At, review: bool, mut line: Written, selection: Option<(usize, usize, bool)>) -> (Region<Tag>, Line) {
        let cursor = line.place(at.offset);
        let selected = selection.map(|(from, to, _)| line.place(from)..line.place(to));
        // The cell after the line, as in a field; its routing key is its last character's.
        let after = line.chars.last().map_or(at.offset, |c| c.offset);
        line.push(' ', after, true);
        let mut region = Region::new(std::mem::take(&mut line.text), Tag::Line);
        match selected.filter(|s| s.start < s.end) {
            // A selection shows no cursor (NVDA).
            Some(selected) => {
                region.selection = Some(selected);
                region.selection_moves_at_end = selection.is_some_and(|(.., at_end)| at_end);
            }
            None => region.cursor = Some(cursor),
        }
        (region, Line::Document { at, review, chars: line.chars })
    }
}
