//! The indentation of the line said where the focus comes to a text, where
//! it comes to a paragraph of LibreOffice, where browse mode moves by line,
//! and where the Auri Cursor reads a line.

use super::lines::{indent_fragments, Owner};
use super::*;
use auri_ax::OfficeKind;
use auri_rules::Fragment;
use auri_text::layout::line_of;
use doc::{At, Unit};
use text::line_text;

impl<P: Provider> Core<P> {
    /// Focus came to `subject` and its text is followed, said with the line
    /// at its caret (NVDA's object speech reads that line as a line): the
    /// indentation goes before the line. The object is new, so it is said
    /// only when the line has some. Not where something is selected (NVDA
    /// says what is), nor where the office part says the line of a paragraph.
    pub(in crate::core) fn adopt_text_indented(
        &mut self,
        subject: &Snapshot,
        ancestors: &[Snapshot],
        text: Option<FocusText>,
        presentation: &mut Presentation,
    ) {
        self.adopt_text(subject, text, presentation);
        let id = subject.id();
        let document = office::office_document(subject, ancestors).filter(|_| subject.libreoffice);
        let paragraphs = document.is_some_and(|d| matches!(d.office_kind, Some(OfficeKind::Text | OfficeKind::Presentation)));
        if paragraphs && matches!(subject.role(), Role::Paragraph | Role::Heading) {
            return;
        }
        let Some(t) = self.text.as_ref().filter(|t| t.node == *id && t.selection.is_none() && !t.steps) else { return };
        let Some(line) = t.line.as_ref().map(|l| line_text(l).to_string()) else { return };
        let owner = match document {
            Some(document) => self.office_owner(id, document),
            None => {
                self.indent.text = None;
                Owner::Text(id.clone())
            }
        };
        let IndentSpeech { tone, words } = self.line_indent(&owner, &line);
        self.indent.focus_tone = tone.map(|cue| (id.clone(), cue));
        // Before the line: a terminal's is all it says, a field's is its content.
        let fragments = &presentation.fragments;
        let at = if subject.role() == Role::Terminal {
            fragments.iter().rposition(|f| matches!(f, Fragment::Message(_)))
        } else {
            fragments
                .iter()
                .rposition(|f| matches!(f, Fragment::Value(_)))
                .or_else(|| fragments.iter().position(|f| matches!(f, Fragment::Shortcut(_))))
        };
        let at = at.unwrap_or(fragments.len());
        presentation.fragments.splice(at..at, indent_fragments(words));
    }

    /// Say the focus, the tone of the indentation of its line first.
    pub(in crate::core) fn say_indented_focus(&mut self, presentation: Presentation, id: &NodeId, arrival: Instant) {
        if let Some((_, cue)) = self.indent.focus_tone.take().filter(|(of, _)| of == id) {
            self.indent_tone(Some(cue), Some(id), Some(arrival));
        }
        self.say(presentation, Some(id.clone()), Some(arrival), Some(FOCUS_GROUP), Priority::Normal, false);
    }

    /// A paragraph of LibreOffice came to by a line key, or from elsewhere
    /// (`by_line`): the indentation of the line at its caret, where it
    /// changed in a text document (in a presentation, where the paragraph
    /// has some), goes after what was said of the place and the formatting
    /// and before the line.
    pub(in crate::core) fn hop_indent(
        &mut self,
        paragraph: &NodeId,
        document: &Snapshot,
        text: Option<&FocusText>,
        by_line: bool,
        presentation: &mut Presentation,
    ) {
        let owner = self.office_owner(paragraph, document);
        let Some(line) = text.filter(|_| by_line).and_then(|t| t.line.as_ref()) else { return };
        let IndentSpeech { tone, words } = self.line_indent(&owner, line_text(line));
        self.indent.focus_tone = tone.map(|cue| (paragraph.clone(), cue));
        presentation.fragments.extend(indent_fragments(words));
    }

    /// Browse mode came to a line by a line key (Up, Down, the page keys,
    /// Control+Home and End): its indentation, where it changed in the
    /// document. Not where the page scrolled the reading there.
    pub(in crate::core) fn arrival_indent(&mut self, to: &At, unit: Unit, presentation: &mut Presentation, time: Instant) {
        let scrolled = std::mem::take(&mut self.indent.scrolled);
        if matches!(unit, Unit::Line | Unit::Page) && !scrolled {
            self.document_line_indent(to, presentation, Some(time));
        }
    }

    /// The indentation of the line `at` is on, read as a line in the
    /// document of browse mode, before its text: after what its piece is,
    /// where that is said first ("heading level 2").
    pub(in crate::core) fn document_line_indent(&mut self, at: &At, presentation: &mut Presentation, time: Option<Instant>) {
        let Some(document) = self.browse.document.clone() else { return };
        let line = at.piece.lines[line_of(&at.piece.lines, at.offset)];
        let IndentSpeech { tone, words } = self.line_indent(&Owner::Browse(document), &at.piece.text(line));
        if !words.is_empty() {
            let lead = self.what_it_is_first(&at.piece.subject);
            let from = if !lead.is_empty() && presentation.fragments.starts_with(&lead) { lead.len() } else { 0 };
            presentation.fragments.splice(from..from, indent_fragments(words));
        }
        self.indent_tone(tone, Some(&at.piece.object_at(at.offset)), time);
    }

    /// The indentation of a line the Auri Cursor reads as a line, in what it
    /// reviews (`root`): the text the caret is in, while the Auri Cursor is
    /// on the focus (`on_focus`), shares the caret's (NVDA's review follows
    /// the caret in the same object); anything else has its own.
    pub(in crate::core) fn review_indent(&mut self, root: &NodeId, on_focus: bool, line: &str) -> IndentSpeech {
        let caret = self.caret_owner().filter(|_| on_focus && self.text.as_ref().is_some_and(|t| t.node == *root));
        let owner = caret.unwrap_or_else(|| Owner::Review(root.clone()));
        self.line_indent(&owner, line)
    }
}
