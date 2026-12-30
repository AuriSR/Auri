//! The containers around the reading — lists, tables and their cells,
//! landmarks, block quotes, frames and the like — and what is said when the
//! reading leaves and enters them.
//!
//! Taken from the established Windows screen reader: what it counts as a
//! container (`ControlField.getPresentationCategory`) and what it says of
//! one (`getControlFieldSpeech`). Moving through the document, the
//! containers left are said first, innermost first ("out of list"), then
//! those entered, outermost first ("list with 3 items"), then what the
//! reading came to. Landmarks are not said when they are left by line,
//! only by character and by word; the item of a list is said where it is
//! entered by character or by word. A table that only lays the page out is
//! no container unless the setting says so, and its cells are no cells.
//! Sent somewhere (quick navigation, the end of a container, the list of
//! elements), only the containers entered are said, with their names, as it
//! says them for quick navigation and focus.
//!
//! What is around a piece is found by climbing from it towards the
//! document, one object at a time. The climb ends at the first object that
//! is known to be around the place the reading came from: moving between
//! pieces side by side asks the application nothing, moving into a list
//! asks for the list.

use super::*;
use auri_ax::{PagePart, State};
use auri_rules::Fragment;

#[path = "containers_braille.rs"]
pub(in crate::core) mod braille;
#[path = "containers_entered.rs"]
mod entered;

/// Objects above a piece that are climbed at most.
const MAX_DEPTH: usize = 48;

/// What a container is, as far as what is said of it goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::core) enum Kind {
    /// A list that is read (not one to choose from), with its number of items.
    List(i32),
    /// An item of a list: said only where it is entered by character or word.
    ListItem,
    Table,
    /// A table that only lays the page out, and is not included: nothing is
    /// said of it, and the cells inside it are no cells.
    LayoutTable,
    /// A cell of a table of data, or a header of one: where it is entered,
    /// what changed of its place is said. Never said where it is left.
    /// `in_data_table`: the table above it was climbed, and is one of data
    /// (or a layout table that is included), so its cell need not be asked
    /// whether it lays the page out.
    Cell {
        in_data_table: bool,
    },
    /// A landmark, of the kind the page gives it, when it gives one.
    Landmark(Option<PagePart>),
    Region,
    Form,
    BlockQuote,
    Article,
    Figure,
    Caption,
    Frame,
    Grouping,
    ToolBar,
    MenuBar,
    Menu,
    /// Text to edit, of more than one line.
    Edit,
}

impl Kind {
    /// The kind as messages know it. A layout table and a cell are never
    /// said by these words.
    fn key(self) -> &'static str {
        use Kind::*;
        match self {
            List(_) => "list",
            ListItem => "list-item",
            Table | LayoutTable => "table",
            Cell { .. } => "cell",
            Landmark(part) => auri_rules::landmark_kind(part),
            Region => "region",
            Form => "form",
            BlockQuote => "block-quote",
            Article => "article",
            Figure => "figure",
            Caption => "caption",
            Frame => "frame",
            Grouping => "grouping",
            ToolBar => "tool-bar",
            MenuBar => "menu-bar",
            Menu => "menu",
            Edit => "edit",
        }
    }
}

/// How the reading came to the place whose containers are said.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::core) enum Way {
    /// Moved by line, sentence, paragraph or page, or read on: a landmark
    /// that is left is not said.
    Line,
    /// Moved by character or word: a landmark left and an item of a list
    /// entered are said too.
    Closely,
    /// Sent to an element or a line by a key: only what is entered is said,
    /// a container with its name.
    Sent,
}

/// One object around a place, and what is said of it.
#[derive(Clone, Debug)]
pub(in crate::core) struct Around {
    node: NodeId,
    /// What it is as a container; `None` for what is not said (a section
    /// that only groups what is in it).
    kind: Option<Kind>,
    /// The name of a container, said where the reading is sent into it.
    name: String,
    /// Whether it does something when it is clicked is not told by its
    /// role, and is asked where it is entered.
    may_click: bool,
    /// What the page calls it in place of its kind (`aria-roledescription`):
    /// said where it is entered and left, as NVDA says "out of slide".
    role_text: Option<String>,
    /// How many children it has: whether a piece is the last thing in it.
    children: i32,
}

impl Around {
    /// The kind as messages say it: what the page calls it, or its kind.
    fn said_kind(&self, kind: Kind) -> &str {
        self.role_text.as_deref().unwrap_or(kind.key())
    }
}

/// The objects around a place in a document, up to the document.
#[derive(Clone, Default, Debug)]
pub(in crate::core) struct Containers {
    /// What the climb started from: a piece, or the object the reading was on.
    from: Option<NodeId>,
    /// Innermost first.
    objects: Vec<Around>,
    /// The climb came to the document: what is not here is not around the place.
    complete: bool,
}

impl Containers {
    /// Outside of everything: where nothing of the document was said yet.
    pub(in crate::core) fn outside() -> Containers {
        Containers { from: None, objects: Vec::new(), complete: true }
    }

    fn holds(&self, node: &NodeId) -> bool {
        self.objects.iter().any(|o| o.node == *node)
    }

    /// The objects around the place, innermost first.
    pub(in crate::core) fn nodes(&self) -> Vec<NodeId> {
        self.objects.iter().map(|o| o.node.clone()).collect()
    }

    /// True when these are the containers of `piece` (or of the object the reading is on in it).
    fn are_of(&self, piece: &NodeId, cursor: Option<&NodeId>) -> bool {
        self.from.as_ref().is_some_and(|f| f == piece || Some(f) == cursor)
    }
}

impl<P: Provider> Core<P> {
    /// What `subject` is as a container, when anything is said of it.
    fn container_kind(&self, subject: &Snapshot) -> Option<Kind> {
        let states = subject.states;
        let named = !subject.name.trim().is_empty();
        let part = subject.page_part;
        match part {
            Some(PagePart::BlockQuote) => return Some(Kind::BlockQuote),
            Some(PagePart::Article) => return Some(Kind::Article),
            Some(PagePart::Figure) => return Some(Kind::Figure),
            Some(PagePart::Caption) => return Some(Kind::Caption),
            // A region without a name is no more than what is in it.
            Some(PagePart::Region) => return named.then_some(Kind::Region),
            _ => {}
        }
        let role = subject.role();
        // A field of one line (a combo box, a spin button) is said where it
        // stands; what is edited as a whole holds lines.
        let one_line = (is_said_in_line(role) || role == Role::Heading) && !(role == Role::Entry && states.contains(State::MultiLine));
        if states.contains(State::Editable) && states.contains(State::Focusable) && !one_line {
            return Some(Kind::Edit);
        }
        Some(match role {
            // A list to choose from (it takes focus) is said where it stands, as a control.
            Role::List if !states.contains(State::Focusable) => Kind::List(subject.child_count),
            Role::ListItem => Kind::ListItem,
            Role::Table if part == Some(PagePart::LayoutTable) && !self.cfg.browse.layout_tables => Kind::LayoutTable,
            Role::Table => Kind::Table,
            Role::Cell | Role::ColumnHeader | Role::RowHeader => Kind::Cell { in_data_table: false },
            Role::Landmark => Kind::Landmark(part.filter(|p| p.is_landmark())),
            Role::Form if part == Some(PagePart::Form) => Kind::Form,
            // Inside a document, a window is a document embedded in it.
            Role::Window => Kind::Frame,
            Role::Grouping if named => Kind::Grouping,
            Role::ToolBar => Kind::ToolBar,
            Role::MenuBar => Kind::MenuBar,
            Role::Menu => Kind::Menu,
            _ => return None,
        })
    }

    /// `subject` as an object around a place.
    fn around(&self, subject: &Snapshot) -> Around {
        let kind = self.container_kind(subject);
        let name = if kind.is_some() { subject.name.trim().to_string() } else { String::new() };
        let role_text = subject.role_description.clone().filter(|_| !matches!(kind, Some(Kind::Cell { .. }) | Some(Kind::LayoutTable) | None));
        Around { node: subject.id().clone(), kind, name, may_click: entered::may_click(subject.role()), role_text, children: subject.child_count }
    }

    /// The containers around `subject` (a piece, or what the reading is on),
    /// up to `document`. The climb ends at the first object one of `known`
    /// holds: what is above that is taken from it.
    pub(in crate::core) async fn containers_of(&self, document: &NodeId, subject: &Snapshot, known: &[&Containers]) -> Containers {
        let mut objects = Vec::new();
        // A piece that is read as text, or that holds pieces, may be a container itself.
        let role = subject.role();
        if is_plain(role) || holds_pieces(role) {
            objects.push(self.around(subject));
        }
        let mut next = subject.parent.clone();
        let mut complete = false;
        for _ in 0..MAX_DEPTH {
            let Some(node) = next.take() else { break };
            if node == *document {
                complete = true;
                break;
            }
            let found = known.iter().find_map(|k| k.objects.iter().position(|o| o.node == node).map(|at| (k, at)));
            if let Some((above, at)) = found {
                objects.extend(above.objects[at..].iter().cloned());
                complete = above.complete;
                break;
            }
            let Ok(object) = self.provider.snapshot(&node).await else { break };
            objects.push(self.around(&object));
            next = object.parent;
        }
        // A cell is one of the nearest table above it: of a table that only
        // lays the page out, or of none at all, it is no cell (NVDA looks
        // for that table among the ancestors).
        for at in 0..objects.len() {
            if !matches!(objects[at].kind, Some(Kind::Cell { .. })) {
                continue;
            }
            let table = objects[at + 1..].iter().find_map(|o| match o.kind {
                Some(Kind::Table) => Some(true),
                Some(Kind::LayoutTable) => Some(false),
                _ => None,
            });
            objects[at].kind = match table {
                Some(false) => None,
                None if complete => None,
                Some(true) => Some(Kind::Cell { in_data_table: true }),
                None => Some(Kind::Cell { in_data_table: false }),
            };
        }
        Containers { from: subject.node.clone(), objects, complete }
    }

    /// The reading is in the piece of `at`: on the piece itself, or on a
    /// link or a control inside it (or nowhere yet).
    fn reading_in(&self, at: &At) -> bool {
        self.browse.cursor.as_ref().is_none_or(|c| *c == at.piece.node || at.piece.inline.iter().any(|i| i.node == *c))
    }

    /// The containers around where the reading is, at `from` (`None`: on
    /// the object the reading is on): those found last when they are of
    /// this place; nothing when the reading is on the document itself
    /// (nothing of it was said yet); otherwise found now.
    pub(in crate::core) async fn containers_here(&self, document: &NodeId, from: Option<&At>) -> Containers {
        let cursor = self.browse.cursor.as_ref();
        let known = self.browse.containers.clone().unwrap_or_default();
        if cursor == Some(document) {
            return Containers::outside();
        }
        match (from, cursor) {
            (Some(at), _) if known.are_of(&at.piece.node, cursor) => known,
            (Some(at), _) => self.containers_of(document, &at.piece.subject, &[&known]).await,
            (None, Some(object)) if known.from.as_ref() == Some(object) => known,
            (None, Some(object)) => match self.provider.snapshot(object).await {
                Ok(subject) => self.containers_of(document, &subject, &[&known]).await,
                Err(_) => Containers::outside(),
            },
            (None, None) => Containers::outside(),
        }
    }

    /// The reading moves from `from` to `to`: what is said for the
    /// containers left and entered on the way, before what is said of `to`.
    /// `unit`: how it moves. The containers of `to` are kept for the next move.
    pub(in crate::core) async fn containers_moved(&mut self, from: Option<&At>, to: &At, unit: Unit) -> Vec<Fragment> {
        let Some(document) = self.browse.document.clone().filter(|_| self.cfg.settings.context) else { return Vec::new() };
        // Inside one piece nothing is left or entered: nothing is asked
        // until the reading goes to another one. The reading on what holds
        // that piece (the document, a table or a list it was sent to) is
        // not inside it yet: going into the piece enters what is between.
        if from.is_some_and(|at| at.piece.node == to.piece.node && self.reading_in(at)) {
            return Vec::new();
        }
        let before = self.containers_here(&document, from).await;
        let after = if before.are_of(&to.piece.node, None) {
            before.clone()
        } else {
            let known = self.browse.containers.clone().unwrap_or_default();
            self.containers_of(&document, &to.piece.subject, &[&before, &known]).await
        };
        // What holds pieces says what it is by itself where it is come to.
        let itself = holds_pieces(to.piece.subject.role()).then(|| to.piece.node.clone());
        let way = if matches!(unit, Unit::Character | Unit::Word) { Way::Closely } else { Way::Line };
        let own = to.piece.text(auri_text::Range { start: 0, end: to.piece.len() });
        let said = self.containers_said(&before, &after, way, itself.as_ref(), &own).await;
        self.browse.containers = Some(after);
        said
    }

    /// The reading is sent from `from` (`None`: from the object it is on) to
    /// `subject`, an element or the piece of a line: what is said for the
    /// containers entered on the way, as NVDA says them for quick navigation
    /// and focus. Those left are not said; those entered with their names.
    /// Called before the reading is moved; the containers of `subject` are
    /// kept for the next move.
    pub(in crate::core) async fn containers_reached(&mut self, from: Option<&At>, subject: &Snapshot, own: &str) -> Vec<Fragment> {
        let Some(document) = self.browse.document.clone().filter(|_| self.cfg.settings.context) else { return Vec::new() };
        let Some(node) = subject.node.clone() else { return Vec::new() };
        let before = self.containers_here(&document, from).await;
        let after = if before.are_of(&node, None) {
            before.clone()
        } else {
            let known = self.browse.containers.clone().unwrap_or_default();
            self.containers_of(&document, subject, &[&before, &known]).await
        };
        let itself = holds_pieces(subject.role()).then_some(node);
        let said = self.containers_said(&before, &after, Way::Sent, itself.as_ref(), own).await;
        self.browse.containers = Some(after);
        said
    }

    /// What is said for the containers of `before` that `after` is not in,
    /// innermost first, and then for those of `after` that are new,
    /// outermost first. `way`: how the reading came there. `itself`: a
    /// container that says what it is by itself. `own`: the text of what
    /// the reading came to, which a cell's header that only repeats it does
    /// not say again.
    pub(in crate::core) async fn containers_said(
        &mut self,
        before: &Containers,
        after: &Containers,
        way: Way,
        itself: Option<&NodeId>,
        own: &str,
    ) -> Vec<Fragment> {
        let mut out = Vec::new();
        // Where the climb did not come to the document, what was left is not
        // known; sent somewhere, what is left is not said.
        if after.complete && way != Way::Sent {
            for left in &before.objects {
                let Some(kind) = left.kind.filter(|_| !after.holds(&left.node)) else { continue };
                let said = match kind {
                    Kind::ListItem | Kind::Cell { .. } | Kind::LayoutTable => false,
                    // A landmark the page names a role of its own is left as NVDA leaves it.
                    Kind::Landmark(_) => way == Way::Closely || left.role_text.is_some(),
                    _ => true,
                };
                if said {
                    out.push(Fragment::Message(self.msg(Message::OutOf { kind: left.said_kind(kind) })));
                }
            }
        }
        let new: Vec<&Around> = after.objects.iter().rev().filter(|o| !before.holds(&o.node) && Some(&o.node) != itself).collect();
        let clicks = self.clicks_among(&new).await;
        for (object, clicks) in new.into_iter().zip(clicks) {
            let mut words = match object.kind {
                Some(Kind::ListItem) if way != Way::Closely => Vec::new(),
                Some(kind) => self.entered(object, kind, way, own, clicks).await,
                None => Vec::new(),
            };
            // The outermost element entered that does something when it is
            // clicked says so; by itself where nothing else is said of it.
            if clicks && words.is_empty() {
                words.push(self.msg(Message::Clickable));
            }
            out.extend(words.into_iter().map(Fragment::Message));
        }
        out
    }
}
