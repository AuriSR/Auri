//! Typing into a cell of a spreadsheet of LibreOffice. The cell is edited in
//! a line of its own ("Cell B2" with a paragraph), and the window's input
//! line shows the same text. While LibreOffice completes what is typed from
//! the cells above, or shows a hint about a formula, it reports the focus of
//! the input line dozens of times, and tells what a key typed in ways of its
//! own: a character typed over the completion that is selected comes as a
//! part of the completion taken out and put back, or as the caret moving on.
//! What the keys typed is told here from how far the caret came.

use super::*;

/// How long after characters were said from the line the report of their
/// insertion is taken for the same characters.
const REPORTED_WITHIN: Duration = Duration::from_millis(50);

#[derive(Default)]
pub(super) struct CellTyping {
    /// The spreadsheet whose cell was said last.
    pub(super) sheet: Option<NodeId>,
    /// What took the focus first when a key was typed on a cell, while the
    /// focus was reported elsewhere before it could be read.
    passed: Option<NodeId>,
    /// The sheet and the cell it named while a focus report was waiting,
    /// which may turn out to be of the input line only.
    named: Option<(NodeId, NodeId)>,
    /// The text before here was said, or stood there before the keys.
    said_to: i32,
    /// An insertion before `said_to` reported until then was said.
    said_until: Option<Instant>,
    /// What was taken away last while the user typed, and where.
    taken: Option<(i32, String)>,
}

/// A paragraph in a tool bar: the input line of a spreadsheet's window.
pub(super) fn is_input_line(subject: &Snapshot, ancestors: &[Snapshot]) -> bool {
    subject.libreoffice && subject.role() == Role::Paragraph && ancestors.iter().any(|a| a.role() == Role::ToolBar)
}

impl<P: Provider> Core<P> {
    /// The spreadsheet the user is in.
    pub(super) fn in_spreadsheet(&self) -> Option<&NodeId> {
        self.office.typing.sheet.as_ref().filter(|sheet| self.tracker.chain.contains(sheet))
    }

    /// The focus was reported of `node`, which leads to `subject`. True when
    /// it is a line a cell is edited in, or the input line that shows the
    /// same, and nothing is to be said of it.
    ///
    /// While a cell is typed into, LibreOffice moves the focus back and forth
    /// between the two. What is typed goes on being followed where it is typed.
    pub(in crate::core) async fn cell_line_reported(&mut self, node: &NodeId, subject: &Snapshot, ancestors: &[Snapshot], arrival: Instant) -> bool {
        if !subject.libreoffice {
            return false;
        }
        let typing = matches!(self.cause(arrival), Some(KeyCause::Typing | KeyCause::Backspace | KeyCause::Delete));
        let input_line = is_input_line(subject, ancestors);
        if input_line && !typing && self.input_line_is_beside(subject.id()).await {
            self.input_line_only_shows(node.clone(), arrival).await;
            return true;
        }
        if !typing {
            return false;
        }
        if self.editing_a_cell() {
            let followed = input_line || self.text.as_ref().is_some_and(|t| t.node == *subject.id());
            if followed {
                self.skip("focus moved while a cell is typed into (LibreOffice)", Some(node.clone()));
            }
            return followed;
        }
        // The line the cell is edited in had the focus before, too shortly to be read.
        match self.office.typing.passed.take_if(|_| input_line) {
            Some(line) => {
                Box::pin(self.on_focus(line, arrival, true)).await;
                true
            }
            None => false,
        }
    }

    /// What the user is on, or its sheet, says that it has the focus while
    /// the input line `line` is reported to have it: LibreOffice reports
    /// that, too, when only what the line shows was changed (a change that
    /// was undone, a cell that was found from the Find bar).
    async fn input_line_is_beside(&self, line: &NodeId) -> bool {
        let Some(presented) = self.tracker.presented.as_ref().filter(|p| p.libreoffice && p.id() != line) else { return false };
        let holder = presented.parent.as_ref().filter(|_| focus::is_cell(presented)).unwrap_or(presented.id());
        self.provider.snapshot(holder).await.is_ok_and(|s| s.states.contains(auri_ax::State::Focused))
    }

    /// The focus of `node` is passed over for a newer one: remembered when a
    /// key typed on a cell gave it, as it is the line the cell is edited in.
    pub(in crate::core) fn cell_line_passed(&mut self, node: &NodeId, arrival: Instant) {
        let first = self.office.typing.passed.is_none() && !self.editing_a_cell();
        if first && matches!(self.cause(arrival), Some(KeyCause::Typing)) && self.in_spreadsheet().is_some_and(|sheet| sheet.app == node.app) {
            self.office.typing.passed = Some(node.clone());
        }
    }

    /// Something is presented: nothing was passed over any more.
    pub(super) fn cell_line_settled(&mut self) {
        (self.office.typing.passed, self.office.typing.named) = (None, None);
    }

    /// The sheet the user is in named `item`, and the focus is about to move.
    pub(in crate::core) fn cell_named_meanwhile(&mut self, sheet: NodeId, item: NodeId) {
        self.office.typing.named = self.in_spreadsheet().is_some().then_some((sheet, item));
    }

    /// The focus was reported of the input line, and did not move: the cell
    /// the sheet named before is where the user is.
    async fn input_line_only_shows(&mut self, line: NodeId, arrival: Instant) {
        self.skip("focus report of the input line, which only shows the cell (LibreOffice)", Some(line));
        if let Some((sheet, item)) = self.office.typing.named.take() {
            self.present_item(sheet, item, arrival, true).await;
        }
    }

    /// The line a cell is edited in took the focus: what is said of its
    /// text from now on begins at the caret.
    pub(super) fn cell_line_at(&mut self, caret: i32) {
        let sheet = self.office.typing.sheet.take();
        self.office.typing = CellTyping { sheet, said_to: caret, ..CellTyping::default() };
    }

    /// The characters typed before the line a cell is edited in could be
    /// followed: as many before its caret as keys were typed.
    pub(super) fn typed_before_followed(&mut self, text: Option<&FocusText>) -> String {
        let now = Instant::now();
        let Some((line, caret)) = text.and_then(|t| Some((t.line.as_ref()?, t.state.caret))) else { return String::new() };
        self.cell_line_at(caret);
        self.office.typing.said_until = Some(now);
        let before = usize::try_from(caret - line.start).unwrap_or(0);
        let unheard = self.unheard();
        let count = (self.typed_keys.waiting(now) + unheard).max(1).min(before);
        self.typed_keys.typed(count, unheard, now);
        auri_text::slice(&line.text, before - count, before).to_string()
    }

    /// Text was taken away in the line a cell is edited in.
    pub(in crate::core) fn cell_text_taken(&mut self, start: i32, told: Option<&auri_ax::ChangedText>) {
        self.office.typing.taken = told.filter(|_| self.editing_a_cell()).map(|told| (start, told.text().to_string()));
    }

    /// Text came into the line a cell is edited in while the user typed.
    /// True when it is not what the keys typed: it was said, or it is a
    /// completion, of which the caret says how much was typed.
    pub(in crate::core) fn completed_in_cell(&mut self, start: i32, length: i32, told: Option<&auri_ax::ChangedText>, arrival: Instant) -> bool {
        let taken = self.office.typing.taken.take();
        if !self.editing_a_cell() || !matches!(self.cause(arrival), Some(KeyCause::Typing)) {
            return false;
        }
        let end = start.saturating_add(length);
        let keys = self.typed_keys.waiting(arrival) + self.unheard();
        let typing = &mut self.office.typing;
        let said = end <= typing.said_to && typing.said_until.is_some_and(|until| arrival <= until);
        let put_back = taken.is_some_and(|(at, text)| at == start && told.is_some_and(|told| told.text() == text));
        if said || put_back || (length > 1 && length as usize > keys) {
            return true;
        }
        typing.said_to = end;
        false
    }

    /// The caret came to `offset` in the line a cell is edited in: the
    /// characters it passed are said when so many keys were typed and
    /// nothing else told of them.
    pub(in crate::core) async fn caret_in_cell(&mut self, node: &NodeId, offset: i32, arrival: Instant) {
        if !self.editing_a_cell() {
            return;
        }
        if !matches!(self.cause(arrival), Some(KeyCause::Typing)) {
            self.office.typing.said_to = offset;
            return;
        }
        let more_to_come = self.queue.any_pending(|k| {
            matches!(k, EventKind::CaretMoved { node: n, .. } | EventKind::TextInserted { node: n, .. } | EventKind::TextDeleted { node: n, .. } if n == node)
        });
        if more_to_come {
            return;
        }
        let from = self.office.typing.said_to;
        let unheard = self.unheard();
        let keys = self.typed_keys.waiting(arrival) + unheard;
        let count = usize::try_from(offset - from).unwrap_or(0);
        // Further than the keys typed: on its way to where it stays.
        if count > keys && keys > 0 {
            return;
        }
        self.office.typing.said_to = offset;
        if count == 0 || keys == 0 || self.is_protected() {
            return;
        }
        let Ok(text) = self.provider.text_range(node, from, offset).await else { return };
        self.typed_keys.typed(count, unheard, arrival);
        self.office.typing.said_until = Some(Instant::now() + REPORTED_WITHIN);
        self.echo_typed(node, from, &text, 0, true, arrival).await;
    }
}
