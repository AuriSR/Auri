//! The reading sent to an element (by its single key, the list of elements,
//! Tab where focus cannot go) or to a line (past a container, past a block
//! of links, to text that was found), and what is said there.
//!
//! As NVDA reports quick navigation (`OutputReason.QUICKNAV`, and `FOCUS`
//! for the end of a container), the containers entered on the way are said
//! first, with their names, and those left are not; then the element, its
//! text first: "main landmark, Modes, heading level 2". The line Find
//! comes to is reported as moving the caret is (`OutputReason.CARET` in its
//! `doFindText`): the containers left and entered, then the line with what
//! its piece is first.

use super::*;

/// Longest text of one element that is said, in characters.
const MAX_ELEMENT: usize = 2000;

impl<P: Provider> Core<P> {
    /// Move the reading to `node` and say it, after the containers entered
    /// on the way. The focus stays where it is.
    pub(in crate::core) async fn arrive(&mut self, node: NodeId, at: Instant) {
        let subject = match self.provider.snapshot(&node).await {
            Ok(s) => s,
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => return self.unread(Some(node)),
        };
        // A formula, or a heading with one in it, is said from its line: its
        // own name is the loose letters of the formula.
        let mut around_it = None;
        if let (Role::Math | Role::Heading, Some(document)) = (subject.role(), self.browse.document.clone()) {
            if let Ok(Some((to, inside))) = self.place_of(&document, &node).await {
                if !to.piece.formulas.is_empty() {
                    let from = self.place_of_reading();
                    return self.read_line_at(from.as_ref(), to, Came::Found, at).await;
                }
                around_it = inside.then_some(to.piece);
            }
        }
        let with_objects = self.with_what_is_in_it(&node, &subject, around_it.as_ref()).await;
        // From where the reading is, before it moves.
        let from = self.place_of_reading();
        let around = self.containers_reached(from.as_ref(), &subject, &subject.name.clone()).await;
        self.browse.cursor = Some(node.clone());
        self.browse.at = None;
        self.browse.last_piece = None;
        let mut presentation = match with_objects {
            Some(said) => said,
            None => {
                let mut said = self.element(subject).await;
                // What the page says of it, in the page's language, as reading by line says it.
                if self.cfg.speech.auto_language && !said.fragments.is_empty() {
                    if let Ok(Some(language)) = self.provider.language(&node).await {
                        said.fragments.insert(0, Fragment::Language(Some(language)));
                        said.fragments.push(Fragment::Language(None));
                    }
                }
                said
            }
        };
        // The link a heading lies in, after what the heading is: the innermost first (NVDA).
        if let Some(link) = around_it.filter(|piece| piece.node != node && doc::is_said_in_line(piece.subject.role())) {
            presentation.fragments.extend(self.what_it_is_first(&link.subject));
        }
        presentation.fragments.splice(0..0, around);
        if self.browse.selection.take().is_some() {
            presentation.fragments.push(Fragment::Message(self.msg(Message::SelectionRemoved)));
        }
        self.say(presentation, Some(node.clone()), Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
        self.reading_moved();
        let _ = self.provider.scroll_into_view(&node).await;
    }

    /// What is said of `node`, read as text or a heading, when links or
    /// controls stand in it: its text with each of them in its place, and
    /// what it is after that. `None` when there are none, or when it is
    /// said by what it is. `piece`: the piece it is or lies in, when that
    /// was read already.
    async fn with_what_is_in_it(&mut self, node: &NodeId, subject: &Snapshot, piece: Option<&Arc<doc::Loaded>>) -> Option<Presentation> {
        let role = subject.role();
        if doc::is_protected(subject) || !(role == Role::Heading || doc::is_plain(role)) || role == Role::Math {
            return None;
        }
        let whole = match piece.filter(|piece| piece.node == *node) {
            Some(piece) => piece.clone(),
            None => self.load_as(node, subject.clone()).await.ok()?,
        };
        if whole.opaque || !whole.inline.iter().any(|i| doc::is_said_in_line(i.role)) {
            return None;
        }
        let range = Range { start: 0, end: whole.len() };
        Some(self.presentation_of(&whole, range, true, Came::Found).await)
    }

    /// The place kept of where the reading is, while it is still there
    /// (another command may have moved it): `None` says the object the
    /// reading is on.
    pub(in crate::core) fn place_of_reading(&self) -> Option<At> {
        self.browse.at.clone().filter(|at| self.browse.cursor.as_ref().is_none_or(|c| *c == at.piece.object_at(at.offset)))
    }

    /// What is said for one element of a document: its text, and for what is
    /// more than text (a heading, a link, a control) its role and states.
    /// What is read as running text is said by its text alone, as the
    /// reading moving through it says it: a header of a table too, which
    /// is a cell (its place was said as it was entered).
    async fn element(&mut self, mut subject: Snapshot) -> Presentation {
        let plain = doc::is_plain(subject.role());
        // Nothing is read from what is protected: it is said by what it is.
        if doc::is_protected(&subject) {
            return present(&subject, Reason::Query, &Context::default(), &self.cfg.settings);
        }
        // What holds other pieces is said by what it is, not by reading all of it.
        if doc::holds_pieces(subject.role()) {
            let items = subject.child_count;
            let mut presentation = present(&subject, Reason::Query, &Context::default(), &self.cfg.settings);
            let chosen = match doc::is_chosen_from(&subject) {
                true => self.provider.piece_text(subject.id()).await.map(|piece| piece.text).unwrap_or_default(),
                false => String::new(),
            };
            if !chosen.trim().is_empty() && chosen.trim() != subject.name.trim() {
                presentation.fragments.push(Fragment::Message(chosen.trim().to_string()));
            } else if subject.role() == Role::List && items > 0 {
                presentation.fragments.push(Fragment::Message(self.msg(Message::WithItems { count: items })));
            }
            if subject.role() == Role::Table {
                // Its first cell says both its row and its column.
                self.table_entered();
                if let Some((rows, columns)) = self.said_table_size(subject.id()).await {
                    presentation.fragments.push(Fragment::Message(self.msg(Message::TableSize { rows, columns })));
                }
            }
            return presentation;
        }
        // What a combo box shows is its value, never its name.
        if plain || (subject.name.trim().is_empty() && subject.role() != Role::ComboBox) {
            let text: String = self.provider.reading_text(subject.id()).await.unwrap_or_default().trim().chars().take(MAX_ELEMENT).collect();
            // A field that shows nothing but mask characters is said by what it is.
            let text = if doc::may_be_said(&subject, &text) { text } else { String::new() };
            if plain {
                let text = if text.is_empty() { self.msg(Message::Blank) } else { text };
                return Presentation { fragments: vec![Fragment::Message(text)] };
            }
            subject.name = text;
        }
        present(&subject, Reason::Query, &Context::default(), &self.cfg.settings)
    }

    /// Put the reading at `to`, coming from `from` (`None`: from the object
    /// the reading is on), and say the line there from `to` on. `came` is
    /// `Came::Found` where the reading was sent there (past a container,
    /// past a block of links): the containers entered on the way, and the
    /// text first. It is `Came::Moving` where Find came to the line, which
    /// NVDA reports as moving the caret: the containers left and entered,
    /// and what the piece is first.
    pub(in crate::core) async fn read_line_at(&mut self, from: Option<&At>, to: At, came: Came, at: Instant) {
        let line = to.piece.lines[line_of(&to.piece.lines, to.offset)];
        let range = Range { start: to.offset.clamp(line.start, line.end), end: line.end };
        let around = match came {
            Came::Found => {
                let own = to.piece.text(Range { start: 0, end: to.piece.len() });
                self.containers_reached(from, &to.piece.subject, &own).await
            }
            Came::Moving => self.containers_moved(from, &to, Unit::Line).await,
        };
        let mut presentation = self.presentation_of(&to.piece.clone(), range, true, came).await;
        presentation.fragments.splice(0..0, around);
        if self.browse.selection.take().is_some() {
            presentation.fragments.push(Fragment::Message(self.msg(Message::SelectionRemoved)));
        }
        let node = to.piece.object_at(to.offset);
        self.say(presentation, Some(node), Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
        self.place(to).await;
    }
}
