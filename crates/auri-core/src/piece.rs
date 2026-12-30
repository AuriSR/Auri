//! A piece of a document as it was read: its text laid out in lines, the
//! links and controls in it, and what may be said of it.

use super::*;
use auri_rules::Fragment;

/// One piece of a document, read and laid out in lines.
pub(in crate::core) struct Loaded {
    pub(in crate::core) node: NodeId,
    pub(in crate::core) subject: Snapshot,
    pub(in crate::core) chars: Vec<char>,
    pub(in crate::core) inline: Vec<Inline>,
    /// The controls in its text that are called something and hold
    /// something (a slider, a combo box, a field), each as it was read by
    /// itself: its text in the line tells neither.
    pub(in crate::core) controls: Vec<(NodeId, Snapshot)>,
    pub(in crate::core) lines: Vec<Range>,
    /// Said by what it is, never by its text: a protected field.
    pub(in crate::core) opaque: bool,
    /// There is more text than was read.
    pub(in crate::core) truncated: bool,
    /// The language its text is in, when the page says it and the language
    /// is to be spoken in (automatic language switching).
    pub(in crate::core) language: Option<Arc<str>>,
    /// The parts of its text that are in another language than that one.
    pub(in crate::core) foreign: Vec<(Range, Arc<str>)>,
    /// The containers that stand in its lines (a list the page shows beside
    /// other words), each where it starts and ends and in words.
    pub(in crate::core) held: Vec<Held>,
    /// The formulas in it, each where it stands (one placeholder) and in words.
    pub(in crate::core) formulas: Vec<(usize, MathWords)>,
    /// When it was read.
    pub(in crate::core) read: Tick,
}

/// A container inside a piece, where it stands in a line.
pub(in crate::core) struct Held {
    pub(in crate::core) range: Range,
    /// What is said where it starts: "list with 3 items".
    pub(in crate::core) entered: String,
    /// What is said where it ends: "out of list".
    pub(in crate::core) left: Option<String>,
    /// What a display shows where it starts: "lst3".
    pub(in crate::core) shown: String,
}

/// Words of a line as they are said together, and the parts of them that
/// are in another language than the piece, in bytes.
#[derive(Clone, Default, PartialEq, Eq)]
pub(in crate::core) struct Words {
    pub(in crate::core) text: String,
    foreign: Vec<(std::ops::Range<usize>, String)>,
}

impl Words {
    pub(in crate::core) fn into_fragment(self) -> Fragment {
        match self.foreign.is_empty() {
            true => Fragment::Message(self.text),
            false => Fragment::Phrases(self.text, self.foreign),
        }
    }

    /// Without its first `count` bytes.
    fn without(mut self, count: usize) -> Words {
        self.text.drain(..count);
        self.foreign.retain(|(r, _)| r.end > count);
        self.foreign.iter_mut().for_each(|(r, _)| *r = r.start.saturating_sub(count)..r.end - count);
        self
    }
}

/// A place in a document: a piece and a character of its text. The end of
/// the text is a place too (where a selection may end).
#[derive(Clone)]
pub(in crate::core) struct At {
    pub(in crate::core) piece: Arc<Loaded>,
    pub(in crate::core) offset: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::core) enum Unit {
    Character,
    Word,
    Line,
    Sentence,
    Paragraph,
    Page,
}

/// How the reading came to where it is said. Moved through the document by
/// its keys (by character, line, sentence, paragraph, page; reading on), a
/// link, a heading or a control is said by what it is before its text, and
/// the containers left and entered come first. Sent to an element (by its
/// key, past a container, to text after links), its text comes first. That
/// is the established Windows screen reader's order: the content first only
/// for focus and quick navigation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::core) enum Came {
    Moving,
    Found,
}

/// What is read as running text: its role is not said with it. A header
/// of a table is a cell: where it is entered its place is said, never that
/// it is a header (NVDA's table cell has no role in what it says).
pub(in crate::core) fn is_plain(role: Role) -> bool {
    use Role::*;
    matches!(role, Paragraph | Text | Label | Section | ListItem | Cell | ColumnHeader | RowHeader | Filler | Panel | Grouping | Math | Unknown(_))
}

/// What holds other pieces: said by what it is, not by reading all of it.
pub(in crate::core) fn holds_pieces(role: Role) -> bool {
    use Role::*;
    matches!(role, List | Table | Landmark | Form | Document | Tree | TabList | ToolBar | Menu)
}

/// What is said by its role where it stands in a line of text.
pub(in crate::core) fn is_said_in_line(role: Role) -> bool {
    use Role::*;
    matches!(
        role,
        Link | Button
            | ToggleButton
            | CheckBox
            | RadioButton
            | Switch
            | Slider
            | SpinButton
            | ComboBox
            | Entry
            | PasswordEntry
            | Image
            | MenuItem
            | Tab
            | ProgressBar
            | LevelBar
            // One to choose from (see `is_told_in_line`): any other holds lines of its own.
            | List
            | Insertion
            | Deletion
            | Mark
            | Math
    )
}

/// The same for an object inside a piece: a heading that the page shows in a
/// line with other words is said there. (One by itself is a piece, and what
/// it holds is said where it stands.)
pub(in crate::core) fn is_object_in_line(role: Role) -> bool {
    is_said_in_line(role) || role == Role::Heading
}

/// A list that takes focus, to choose from.
pub(in crate::core) fn is_chosen_from(subject: &Snapshot) -> bool {
    subject.role() == Role::List && subject.states.contains(auri_ax::State::Focusable)
}

/// Whether an object in a line is told to the reader: a list only when it
/// takes focus, to choose from; its text is the item chosen in it.
pub(super) fn is_told_in_line(inline: &Inline) -> bool {
    inline.role != Role::List || inline.states.contains(auri_ax::State::Focusable)
}

/// Text the page marks (inserted, deleted, highlighted): said in a line by
/// what it is, where it starts.
pub(super) fn is_marked_text(role: Role) -> bool {
    matches!(role, Role::Insertion | Role::Deletion | Role::Mark)
}

/// A control that is called one thing and holds another: where it stands
/// in a line of text it is read by itself too, to be said as it is said
/// when it stands alone.
pub(super) fn holds_a_value(role: Role) -> bool {
    use Role::*;
    matches!(role, Slider | SpinButton | ComboBox | ProgressBar | LevelBar | Entry | List)
}

/// A field whose text is what was typed into it, not what it is called.
pub(in crate::core) fn holds_typed_text(subject: &Snapshot) -> bool {
    matches!(subject.role(), Role::Entry | Role::SpinButton) || subject.states.contains(auri_ax::State::Editable)
}

/// Nothing may be read from the object: it is protected, or it does not
/// say what it is (and so may be).
pub(in crate::core) fn is_protected(subject: &Snapshot) -> bool {
    subject.is_unreadable() || subject.protection == Protection::Protected || subject.role() == Role::PasswordEntry
}

/// `text` is what `subject` shows and may be said: not the mask characters
/// of a field that is a password field in everything but name.
pub(in crate::core) fn may_be_said(subject: &Snapshot, text: &str) -> bool {
    !(holds_typed_text(subject) && matches!(classify(text, false), Content::Masked(_)))
}

impl Loaded {
    pub(in crate::core) fn len(&self) -> usize {
        self.chars.len()
    }

    /// The text of `range`, whatever the range: one that lies outside the
    /// text or ends before it starts has none. The place holders of
    /// controls without text are not text; a formula is its words.
    pub(in crate::core) fn text(&self, range: Range) -> String {
        let end = range.end.min(self.len());
        let start = range.start.min(end);
        let mut out = String::new();
        for at in start..end {
            match (self.chars[at], self.formula_words_at(at)) {
                (_, Some(words)) => {
                    // Its words are no part of the word it stands against.
                    if out.ends_with(char::is_alphanumeric) {
                        out.push(' ');
                    }
                    out.push_str(&words.speech);
                    if at + 1 < end && self.chars[at + 1].is_alphanumeric() {
                        out.push(' ');
                    }
                }
                (auri_ax::OBJECT_CHAR, None) => {}
                (c, None) => out.push(c),
            }
        }
        out
    }

    /// The text of `range` as it is said, with one space for any white
    /// space. After a link or a control the text often goes on with a mark
    /// that belongs to the sentence around it, which is not said by itself
    /// (`after_object`).
    pub(in crate::core) fn words(&self, range: Range, after_object: bool) -> Words {
        let mut out = Words::default();
        let (mut at, mut space) = (range.start, false);
        let inside = self.foreign.iter().filter(|(r, _)| r.start < range.end && r.end > range.start);
        let mut parts: Vec<(Range, Option<&Arc<str>>)> = Vec::new();
        for (foreign, language) in inside {
            let start = foreign.start.max(at);
            parts.push((Range { start: at, end: start }, None));
            at = foreign.end.min(range.end);
            parts.push((Range { start, end: at }, Some(language)));
        }
        parts.push((Range { start: at, end: range.end }, None));
        for (part, language) in parts {
            let text = self.text(part);
            let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
            space |= text.starts_with(char::is_whitespace);
            if words.is_empty() {
                continue;
            }
            if space && !out.text.is_empty() {
                out.text.push(' ');
            }
            space = text.ends_with(char::is_whitespace);
            let start = out.text.len();
            out.text.push_str(&words);
            out.foreign.extend(language.map(|l| (start..out.text.len(), l.to_string())));
        }
        match after_object {
            true => {
                let count = out.text.len() - out.text.trim_start_matches([',', '.', ';', ':', '!', '?', ')', ' ']).len();
                out.without(count)
            }
            false => out,
        }
    }

    /// The language what stands from `start` to `end` is in, when all of it is in one of its own.
    pub(in crate::core) fn foreign_in(&self, start: usize, end: usize) -> Option<&Arc<str>> {
        self.foreign.iter().find(|(r, _)| r.start <= start && end <= r.end).map(|(_, language)| language)
    }

    /// The formula that stands at `offset`, in words.
    pub(in crate::core) fn formula_words_at(&self, offset: usize) -> Option<&MathWords> {
        self.formulas.iter().find(|(at, _)| *at == offset).map(|(_, words)| words)
    }

    /// The MathML of the formula at `offset`, and the language around it.
    pub(in crate::core) fn formula_at(&self, offset: usize) -> Option<(Arc<str>, Option<Arc<str>>)> {
        let mathml = self.inline.iter().find(|i| i.start == offset && i.math.is_some())?.math.clone()?;
        Some((mathml, self.language.clone()))
    }

    /// Nothing to say in `range`: no text, and no link or control, nor is
    /// the piece a control with no text at all (an empty field that is a line
    /// of its own; a blank line inside a field with text is blank).
    pub(in crate::core) fn is_blank(&self, range: Range) -> bool {
        let empty_control = || is_said_in_line(self.subject.role()) && self.text(Range { start: 0, end: self.len() }).trim().is_empty();
        self.text(range).trim().is_empty()
            && !empty_control()
            && !self.inline.iter().any(|i| is_object_in_line(i.role) && i.start < range.end && i.end > range.start)
    }

    /// The innermost object of the kind that is said in a line, at `offset`.
    pub(in crate::core) fn inline_at(&self, offset: usize) -> Option<&Inline> {
        self.inline.iter().rfind(|i| is_object_in_line(i.role) && i.start <= offset && offset < i.end)
    }

    /// The object the reading is on at `offset`: a link or control inside
    /// the piece, or the piece itself.
    pub(in crate::core) fn object_at(&self, offset: usize) -> NodeId {
        self.inline_at(offset).map_or_else(|| self.node.clone(), |i| i.node.clone())
    }

    /// Where the object `node` starts in the text, when it is inside this piece.
    pub(in crate::core) fn start_of(&self, node: &NodeId) -> Option<usize> {
        self.inline.iter().find(|i| &i.node == node).map(|i| i.start)
    }
}
