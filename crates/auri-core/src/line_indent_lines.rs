//! When the indentation of a line is said (NVDA's `getTextInfoSpeech` with
//! the unit LINE): only where a line is read as a line, and only when it is
//! not the indentation said last of the same thing. NVDA keeps that on the
//! object the line is read in, and a new object starts with none. Here it
//! is kept for the text that has focus (anew each time the focus comes to
//! it, as NVDA's objects are new; in LibreOffice the line a cell is edited
//! in and a paragraph of a presentation too), for a text document of
//! LibreOffice (each of its paragraphs is an object of its own; NVDA reads
//! the document as one),
//! for the document of browse mode (NVDA's tree interceptor, which lasts as
//! long as the document), and for what the Auri Cursor reviews when that is
//! not the text the caret is in.
//!
//! The tone is played just before its line is said; the words come after
//! what is said of the line's place and formatting, and before its text.
//! Here are the rule and the lines of the caret: moved by a line key, read
//! by the command, in a terminal, and the new line Enter made.

use super::*;
use crate::MoveUnit;
use auri_ax::{OfficeKind, TextSpan, TextUnit};
use auri_rules::Fragment;
use auri_text::indent::{indentation, is_blank_line, is_indentation};
use text::line_text;

/// What the indentation said last of its lines is kept for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::core) enum Owner {
    /// The text that has focus, a terminal too.
    Text(NodeId),
    /// A text document of LibreOffice (Writer).
    Office(NodeId),
    /// The document of browse mode, read by its reading or by document review.
    Browse(NodeId),
    /// What the Auri Cursor reviews, when it is not the text the caret is in.
    Review(NodeId),
}

impl Owner {
    fn node(&self) -> &NodeId {
        match self {
            Owner::Text(node) | Owner::Office(node) | Owner::Browse(node) | Owner::Review(node) => node,
        }
    }
}

/// The indentation said last, for each kind of owner: of which one, and
/// what it was, as it is written (a space and a no-break space differ).
#[derive(Default)]
pub(in crate::core) struct IndentState {
    pub(super) text: Option<(NodeId, String)>,
    office: Option<(NodeId, String)>,
    browse: Option<(NodeId, String)>,
    review: Option<(NodeId, String)>,
    /// The text document of LibreOffice whose paragraph was come to last:
    /// the caret's lines are its own while the caret is in it.
    writer: Option<NodeId>,
    /// The tone of the indentation a focus says, and of which object:
    /// played when that focus is said, just before it.
    pub(super) focus_tone: Option<(NodeId, Cue)>,
    /// The line browse mode comes to next is no line read: the page
    /// scrolled there (NVDA reports that with no unit).
    pub(in crate::core) scrolled: bool,
}

impl IndentState {
    fn slot(&mut self, owner: &Owner) -> &mut Option<(NodeId, String)> {
        match owner {
            Owner::Text(_) => &mut self.text,
            Owner::Office(_) => &mut self.office,
            Owner::Browse(_) => &mut self.browse,
            Owner::Review(_) => &mut self.review,
        }
    }
}

/// The caret keys that move by line, to NVDA: Up and Down, the page keys,
/// Control+Home and Control+End.
fn by_line(unit: MoveUnit) -> bool {
    matches!(unit, MoveUnit::Line | MoveUnit::Page | MoveUnit::DocumentEdge)
}

/// What says an indentation: each of its items with a short pause after it
/// (NVDA hands each to the synthesizer as a chunk of its own), so that no
/// comma stands between it and what follows.
pub(in crate::core) fn indent_fragments(words: Vec<String>) -> impl Iterator<Item = Fragment> {
    words.into_iter().flat_map(|word| [Fragment::Message(word), Fragment::Pause])
}

/// What is said of a line: `before` (its page and formatting), its
/// indentation set apart by pauses, then `after`. Without indentation, the
/// pieces joined by commas, as they always were.
pub(in crate::core) fn indented(before: Vec<String>, words: Vec<String>, after: Vec<String>) -> Presentation {
    if words.is_empty() {
        return Presentation::message([before, after].concat().join(", "));
    }
    let mut fragments: Vec<Fragment> = before.into_iter().map(Fragment::Message).collect();
    fragments.extend(indent_fragments(words));
    fragments.extend(after.into_iter().map(Fragment::Message));
    Presentation { fragments }
}

impl<P: Provider> Core<P> {
    /// What tells the indentation of `line` (its text as it is written),
    /// read now as a line of `owner`: nothing when it is the one said last
    /// there (none, at first). With blank lines ignored, a blank one says
    /// nothing and keeps what was said last. Whatever the speech mode lets
    /// be heard, its indentation is what was said last from now on.
    pub(in crate::core) fn line_indent(&mut self, owner: &Owner, line: &str) -> IndentSpeech {
        let f = &self.cfg.formatting;
        if f.line_indentation == LineIndentation::Off || (f.ignore_blank_lines && is_blank_line(line)) {
            return IndentSpeech::default();
        }
        let now = indentation(line);
        let slot = self.indent.slot(owner);
        let last = slot.as_ref().filter(|(of, _)| of == owner.node()).map_or("", |(_, said)| said.as_str());
        if last == now {
            return IndentSpeech::default();
        }
        *slot = Some((owner.node().clone(), now.to_string()));
        self.indentation_speech(&now)
    }

    /// Play the tone of an indentation, just before its line is said. One
    /// that cannot be heard says nothing: NVDA's tone has no words.
    pub(in crate::core) fn indent_tone(&mut self, tone: Option<Cue>, node: Option<&NodeId>, arrival: Option<Instant>) {
        if let Some(cue) = tone {
            let mut tone = Presentation { fragments: vec![Fragment::Cue(cue)] };
            self.play_cues(&mut tone, node, arrival);
        }
    }

    /// Whose lines the caret's are: the text that has focus, or the text
    /// document of LibreOffice it is a paragraph of.
    pub(in crate::core) fn caret_owner(&self) -> Option<Owner> {
        let t = self.text.as_ref()?;
        Some(match &t.document {
            Some(document) if self.indent.writer.as_ref() == Some(document) => Owner::Office(document.clone()),
            _ => Owner::Text(t.node.clone()),
        })
    }

    /// Whose lines those of `text` are, the focus come to it in `document`
    /// of LibreOffice: a text document's (Writer) are all the document's,
    /// as NVDA reads it as one. Any other's (the line a cell of a
    /// spreadsheet is edited in, a paragraph of a shape of a presentation)
    /// are the text's own, anew, as NVDA's object for it is new.
    pub(in crate::core) fn office_owner(&mut self, text: &NodeId, document: &Snapshot) -> Owner {
        match (document.office_kind, document.node.clone()) {
            (Some(OfficeKind::Text), Some(node)) => {
                self.indent.writer = Some(node.clone());
                Owner::Office(node)
            }
            _ => {
                self.indent.text = None;
                Owner::Text(text.clone())
            }
        }
    }

    /// The indentation of a line the caret is on, read as a line.
    pub(in crate::core) fn caret_indent(&mut self, line: &str) -> IndentSpeech {
        match self.caret_owner() {
            Some(owner) => self.line_indent(&owner, line),
            None => IndentSpeech::default(),
        }
    }

    /// Say what the caret came to, `message`, after `said` (its page and
    /// formatting in an office document). Moved by line, the indentation of
    /// `line` comes between them.
    pub(in crate::core) fn say_caret_line(&mut self, said: Vec<String>, line: &TextSpan, unit: MoveUnit, message: String, arrival: Option<Instant>) {
        let IndentSpeech { tone, words } = if by_line(unit) { self.caret_indent(line_text(line)) } else { IndentSpeech::default() };
        let node = self.text.as_ref().map(|t| t.node.clone());
        self.indent_tone(tone, node.as_ref(), arrival);
        self.say_line_text(indented(said, words, vec![message]), arrival);
    }

    /// Say a line of the text that has focus, as `say_text` says text.
    pub(in crate::core) fn say_line_text(&mut self, line: Presentation, arrival: Option<Instant>) {
        let node = self.text.as_ref().map(|t| t.node.clone());
        self.say(line, node, arrival, Some(TEXT_GROUP), Priority::Normal, false);
    }

    /// The result of the command that reads the caret's line, `message`:
    /// at its first press, the indentation of `line` first.
    pub(in crate::core) fn say_line_result(&mut self, line: &str, message: String, first: bool, at: Instant) {
        let IndentSpeech { tone, words } = if first { self.caret_indent(line) } else { IndentSpeech::default() };
        self.indent_tone(tone, None, Some(at));
        self.say_presented_result(indented(Vec::new(), words, vec![message]), Some(at));
    }

    /// A terminal's caret came to a line, said as `said`: by a key that
    /// moves by line (`by_line`), the indentation of `line` first.
    pub(in crate::core) fn say_terminal_line(&mut self, node: &NodeId, line: &str, said: String, by_line: bool) {
        let IndentSpeech { tone, words } = if by_line { self.caret_indent(line) } else { IndentSpeech::default() };
        self.indent_tone(tone, Some(node), None);
        let keep = self.last_said.take();
        self.say(indented(Vec::new(), words, vec![said]), Some(node.clone()), None, Some(TEXT_GROUP), Priority::Normal, false);
        self.last_said = keep;
    }

    /// Enter made a new line, and the editor indented it (`inserted` ends
    /// in that indentation): NVDA's `caret_newLine` reads the new line up
    /// to the caret, which says its indentation where it changed, and no
    /// "blank". False where nothing was indented, or indentation is not
    /// reported: what was inserted is said as anything else is.
    pub(in crate::core) fn new_line_indent(&mut self, inserted: &str, arrival: Instant) -> bool {
        let new_line = inserted.rsplit('\n').next().unwrap_or_default();
        let off = self.cfg.formatting.line_indentation == LineIndentation::Off;
        if off || new_line.is_empty() || !new_line.chars().all(is_indentation) {
            return false;
        }
        let IndentSpeech { tone, words } = self.caret_indent(new_line);
        let node = self.text.as_ref().map(|t| t.node.clone());
        self.indent_tone(tone, node.as_ref(), Some(arrival));
        if !words.is_empty() {
            self.say_line_text(Presentation { fragments: indent_fragments(words).collect() }, Some(arrival));
        }
        true
    }

    /// NVDA+F: the indentation of the caret's line in words, whatever the
    /// setting, and nothing for none. What was said last is left as it is.
    pub(in crate::core) async fn caret_indentation_words(&self) -> Vec<String> {
        let Some(t) = self.text.as_ref().filter(|t| !t.marked && !t.masked) else { return Vec::new() };
        let (node, caret) = (t.node.clone(), t.caret);
        let line = match t.line.clone().filter(|l| l.start <= caret && caret < l.end) {
            Some(line) => line,
            None => match self.provider.text_unit(&node, caret, TextUnit::Line).await {
                Ok(line) => line,
                Err(_) => return Vec::new(),
            },
        };
        self.indentation_words(&indentation(line_text(&line)))
    }
}
