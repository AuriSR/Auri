//! What the mock tells of office documents: how text is formatted, where a
//! document's caret is, what is selected in a spreadsheet and which cell of
//! it is current, the objects in a paragraph's text, comments, the error a
//! spelling checker shows, a window's input line, what holds the caret of
//! a root pane, and the toggle buttons watched for formatting keys.
//! Nothing is formatted, placed or selected unless a test says so.

use super::*;
use auri_ax::{Comment, DocumentPlace, Embedded, Floating, InputLine, MarkKind, SheetSelection, SpellingError, Target, TextFormat, TextMark};

#[derive(Default)]
pub(crate) struct Office {
    /// How the text of an object is formatted: (start, end, format).
    formats: HashMap<NodeId, Vec<(i32, i32, TextFormat)>>,
    places: HashMap<NodeId, DocumentPlace>,
    selections: HashMap<NodeId, SheetSelection>,
    embedded: HashMap<NodeId, Vec<Embedded>>,
    comments: HashMap<NodeId, Comment>,
    spelling: HashMap<NodeId, SpellingError>,
    input_lines: HashMap<NodeId, InputLine>,
    /// What holds the caret, for a root pane; the current cell, for a sheet.
    caret_holders: HashMap<NodeId, NodeId>,
    cursors: HashMap<NodeId, NodeId>,
    inner_texts: HashMap<NodeId, String>,
    /// The paragraphs of a text document, in its order.
    flow: Vec<NodeId>,
    /// What is in the text of its paragraphs.
    marks: HashMap<NodeId, Vec<TextMark>>,
    /// The pictures beside its text, and which paragraph is on the screen:
    /// a picture is told of only at that one.
    floating: Vec<Floating>,
    shown: Option<NodeId>,
    /// The application whose toggle buttons are watched.
    pub(crate) toggles: Option<Arc<str>>,
    /// The keys told of in an edited page.
    pub(crate) keys_told: usize,
}

impl Inner {
    /// Gone and unresponsive are what any question finds first.
    fn check(&self, node: &NodeId) -> AxResult<()> {
        if self.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        if self.nodes.get(node).is_none_or(|n| n.gone) {
            return Err(AxError::Gone);
        }
        Ok(())
    }
}

impl MockProvider {
    /// The text of `node` from `start` to `end` is formatted as `format`.
    pub fn set_text_format(&self, node: &NodeId, start: i32, end: i32, format: TextFormat) {
        self.lock().office.formats.entry(node.clone()).or_default().push((start, end, format));
    }

    /// Where the caret of the office document `document` is.
    pub fn set_document_place(&self, document: &NodeId, place: DocumentPlace) {
        self.lock().office.places.insert(document.clone(), place);
    }

    /// What is selected in the table of a spreadsheet.
    pub fn set_sheet_selection(&self, table: &NodeId, selection: SheetSelection) {
        self.lock().office.selections.insert(table.clone(), selection);
    }

    /// What stands for the objects in the text of `node`, in order.
    pub fn set_embedded(&self, node: &NodeId, objects: Vec<Embedded>) {
        self.lock().office.embedded.insert(node.clone(), objects);
    }

    /// The comment on the text of `node` (anywhere in it).
    pub fn set_comment(&self, node: &NodeId, comment: Comment) {
        self.lock().office.comments.insert(node.clone(), comment);
    }

    /// The error the spelling checker's window `dialog` shows now; `None`: it shows none.
    pub fn set_spelling_error(&self, dialog: &NodeId, error: Option<SpellingError>) {
        let mut g = self.lock();
        match error {
            Some(error) => g.office.spelling.insert(dialog.clone(), error),
            None => g.office.spelling.remove(dialog),
        };
    }

    /// What the window `window` shows of a spreadsheet's current cell.
    pub fn set_input_line(&self, window: &NodeId, line: InputLine) {
        self.lock().office.input_lines.insert(window.clone(), line);
    }

    /// What holds the caret inside the root pane `root`.
    pub fn set_caret_holder(&self, root: &NodeId, holder: &NodeId) {
        self.lock().office.caret_holders.insert(root.clone(), holder.clone());
    }

    /// How many keys the provider was told of ([`Provider::key_pressed`]).
    pub fn keys_told(&self) -> usize {
        self.lock().office.keys_told
    }

    /// The current cell of the sheet `table`, as its window names it.
    pub fn set_sheet_cursor(&self, table: &NodeId, cell: &NodeId) {
        self.lock().office.cursors.insert(table.clone(), cell.clone());
    }

    /// The text inside `node`, as a shape shows it.
    pub fn set_inner_text(&self, node: &NodeId, text: &str) {
        self.lock().office.inner_texts.insert(node.clone(), text.to_string());
    }

    /// The paragraphs of a text document, in its order.
    pub fn set_flow(&self, paragraphs: Vec<NodeId>) {
        self.lock().office.flow = paragraphs;
    }

    /// `kind` from `start` to `end` in the text of the paragraph `node`.
    pub fn add_mark(&self, node: &NodeId, start: i32, end: i32, kind: MarkKind) {
        self.lock().office.marks.entry(node.clone()).or_default().push(TextMark { start, end, kind });
    }

    /// Nothing is marked in the paragraph `node` any more.
    pub fn clear_marks(&self, node: &NodeId) {
        self.lock().office.marks.remove(node);
    }

    /// A picture beside the text, at `paragraph`.
    pub fn add_floating(&self, paragraph: &NodeId, name: &str) {
        self.lock().office.floating.push(Floating { paragraph: paragraph.clone(), name: name.to_string() });
    }

    /// The paragraph on the screen, when the provider was asked to show one.
    pub fn paragraph_shown(&self) -> Option<NodeId> {
        self.lock().office.shown.clone()
    }

    pub(crate) fn flow_from(&self, paragraph: &NodeId, forward: bool, most: usize) -> AxResult<Vec<NodeId>> {
        let g = self.lock();
        g.check(paragraph)?;
        let at = g.office.flow.iter().position(|p| p == paragraph).ok_or(AxError::NotSupported)?;
        Ok(match forward {
            true => g.office.flow[at + 1..].iter().take(most).cloned().collect(),
            false => g.office.flow[..at].iter().rev().take(most).cloned().collect(),
        })
    }

    pub(crate) fn marks_of(&self, paragraph: &NodeId, target: Target) -> AxResult<Vec<TextMark>> {
        let wanted = |kind: &MarkKind| match (target, kind) {
            (Target::Heading(None), MarkKind::Heading(_)) => true,
            (Target::Heading(Some(wanted)), MarkKind::Heading(level)) => u32::from(wanted) == *level,
            (Target::Link, MarkKind::Link(_)) | (Target::BlockQuote, MarkKind::Quote) => true,
            (Target::List | Target::ListItem, MarkKind::Item(_)) => true,
            (Target::Table | Target::AnyTable, MarkKind::Table(_)) => true,
            (Target::Graphic | Target::EmbeddedObject, MarkKind::Object) => true,
            (Target::Annotation, MarkKind::Comment | MarkKind::Inserted | MarkKind::Deleted | MarkKind::Reformatted) => true,
            (Target::Error, MarkKind::Misspelled) => true,
            _ => false,
        };
        if matches!(target, Target::Button | Target::FormField | Target::Landmark | Target::Separator) {
            return Err(AxError::NotSupported);
        }
        let g = self.lock();
        g.check(paragraph)?;
        let marks = g.office.marks.get(paragraph).into_iter().flatten();
        Ok(marks.filter(|m| wanted(&m.kind)).cloned().collect())
    }

    pub(crate) fn floating_shown(&self) -> Vec<Floating> {
        let g = self.lock();
        g.office.floating.iter().filter(|f| g.office.shown.as_ref() == Some(&f.paragraph)).cloned().collect()
    }

    pub(crate) fn show(&self, paragraph: &NodeId) -> AxResult<bool> {
        let mut g = self.lock();
        g.check(paragraph)?;
        let moved = g.office.shown.as_ref() != Some(paragraph);
        g.office.shown = Some(paragraph.clone());
        Ok(moved)
    }

    /// The application whose toggle buttons are watched now, if any.
    pub fn toggles_watched(&self) -> Option<Arc<str>> {
        self.lock().office.toggles.clone()
    }

    pub(crate) fn format_of(&self, node: &NodeId, offset: i32) -> AxResult<TextFormat> {
        let g = self.lock();
        g.check(node)?;
        let runs = g.office.formats.get(node).ok_or(AxError::NotSupported)?;
        let (start, end, format) = runs.iter().rev().find(|(s, e, _)| *s <= offset && offset < *e).ok_or(AxError::NotSupported)?;
        Ok(TextFormat { start: *start, end: *end, ..format.clone() })
    }

    pub(crate) fn place_of(&self, document: &NodeId) -> AxResult<DocumentPlace> {
        let g = self.lock();
        g.check(document)?;
        g.office.places.get(document).cloned().ok_or(AxError::NotSupported)
    }

    pub(crate) fn selection_of(&self, table: &NodeId) -> AxResult<SheetSelection> {
        let g = self.lock();
        g.check(table)?;
        g.office.selections.get(table).cloned().ok_or(AxError::NotSupported)
    }

    pub(crate) fn embedded_in(&self, node: &NodeId) -> AxResult<Vec<Embedded>> {
        let g = self.lock();
        g.check(node)?;
        Ok(g.office.embedded.get(node).cloned().unwrap_or_default())
    }

    /// One of the things a test said of an office object: `None` when it said nothing.
    pub(crate) fn office_fact<T: Clone>(&self, node: &NodeId, of: impl Fn(&Office) -> &HashMap<NodeId, T>) -> AxResult<Option<T>> {
        let g = self.lock();
        g.check(node)?;
        Ok(of(&g.office).get(node).cloned())
    }
}

impl Office {
    pub(crate) fn comments(&self) -> &HashMap<NodeId, Comment> {
        &self.comments
    }
    pub(crate) fn spelling(&self) -> &HashMap<NodeId, SpellingError> {
        &self.spelling
    }
    pub(crate) fn input_lines(&self) -> &HashMap<NodeId, InputLine> {
        &self.input_lines
    }
    pub(crate) fn caret_holders(&self) -> &HashMap<NodeId, NodeId> {
        &self.caret_holders
    }
    pub(crate) fn cursors(&self) -> &HashMap<NodeId, NodeId> {
        &self.cursors
    }
    pub(crate) fn inner_texts(&self) -> &HashMap<NodeId, String> {
        &self.inner_texts
    }
}
