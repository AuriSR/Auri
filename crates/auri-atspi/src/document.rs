//! Documents: finding elements of a kind, the order of objects, the next
//! piece to read, and the text of a piece.
//!
//! Browsers answer a query for all objects of some roles under a document in
//! one call (the collection interface; measured at 2 to 40 ms for a page of
//! 15,000 objects). Everything else here walks from one object to its
//! neighbours, a bounded number of steps.

use super::*;
use auri_ax::Target;

#[path = "addresses.rs"]
mod addresses;
#[path = "blocks.rs"]
mod blocks;
pub(super) use blocks::Standings;
#[path = "chosen.rs"]
pub(super) mod chosen;
#[path = "details.rs"]
mod details;
#[path = "elements.rs"]
mod elements;
#[path = "page_part.rs"]
mod page_part;
#[path = "picture_names.rs"]
mod picture_names;
#[path = "pieces.rs"]
mod pieces;
#[path = "inline_names.rs"]
mod inline_names;
#[path = "mathml.rs"]
mod mathml;
#[cfg(test)]
#[path = "blocks_tests.rs"]
mod blocks_tests;
#[cfg(test)]
#[path = "chosen_tests.rs"]
mod chosen_tests;
#[cfg(test)]
#[path = "read_bounds_tests.rs"]
pub(super) mod read_bounds_tests;
#[path = "read_budget.rs"]
mod read_budget;
#[path = "runs.rs"]
mod runs;
#[path = "selection.rs"]
mod selection;
pub(super) use runs::run_of;
pub(super) use selection::Shown;
#[path = "tables.rs"]
mod tables;
#[path = "walk.rs"]
mod walk;
pub(super) use page_part::{page_part, page_words};
use read_budget::Budget;

const IFACE_COLLECTION: &str = "org.a11y.atspi.Collection";
const IFACE_ACTION: &str = "org.a11y.atspi.Action";
pub(super) const IFACE_COMPONENT: &str = "org.a11y.atspi.Component";
pub(super) const IFACE_TABLE: &str = "org.a11y.atspi.Table";
pub(super) const IFACE_TABLE_CELL: &str = "org.a11y.atspi.TableCell";

/// Elements of one kind handed on at most.
const MAX_FOUND: usize = 5000;
/// Objects looked at when searching for the next piece to read.
const MAX_STEP_CANDIDATES: usize = 400;
/// Children looked at for a block where what they are is not all known.
const MAX_LOOKED_AT: usize = 64;
/// Characters of text read from one object.
const MAX_TEXT: i32 = 2000;
/// Characters of the text an object is read by where no more of it can be
/// come to by itself (a cell the table keys go to): more than is said at
/// once, so that the reader knows when there is more.
const MAX_READING_TEXT: usize = 6000;
/// How deep the text of objects inside objects is followed.
const MAX_TEXT_DEPTH: usize = 4;
/// The character a text holds in place of an object inside it.
use auri_ax::OBJECT_CHAR;

/// The platform's role numbers used below.
pub(super) mod raw {
    pub const CHECK_MENU_ITEM: u32 = 8;
    pub const DIALOG: u32 = 16;
    pub const INTERNAL_FRAME: u32 = 28;
    pub const PAGE_TAB: u32 = 37;
    pub const RADIO_MENU_ITEM: u32 = 45;
    pub const APPLICATION: u32 = 75;
    pub const EMBEDDED: u32 = 78;
    pub const AUDIO: u32 = 106;
    pub const VIDEO: u32 = 107;
    pub const ARTICLE: u32 = 109;
    pub const MATH: u32 = 113;
    pub const CONTENT_DELETION: u32 = 125;
    pub const CONTENT_INSERTION: u32 = 126;
    pub const MARK: u32 = 127;
    /// Past the four words of roles the platform's own library asks with.
    pub const SWITCH: u32 = 130;
    pub const CHECK_BOX: u32 = 7;
    pub const COLUMN_HEADER: u32 = 10;
    pub const ROW_HEADER: u32 = 47;
    pub const TABLE_COLUMN_HEADER: u32 = 57;
    pub const TABLE_ROW_HEADER: u32 = 58;
    pub const TREE_TABLE: u32 = 66;
    pub const TREE: u32 = 65;
    pub const TREE_ITEM: u32 = 91;
    pub const COMBO_BOX: u32 = 11;
    pub const ICON: u32 = 26;
    pub const IMAGE: u32 = 27;
    pub const LABEL: u32 = 29;
    pub const CALENDAR: u32 = 5;
    pub const FILLER: u32 = 20;
    pub const LAYERED_PANE: u32 = 30;
    pub const LIST: u32 = 31;
    pub const LIST_ITEM: u32 = 32;
    pub const MENU: u32 = 33;
    pub const MENU_ITEM: u32 = 35;
    pub const PANEL: u32 = 39;
    pub const PASSWORD_TEXT: u32 = 40;
    pub const PROGRESS_BAR: u32 = 42;
    /// A meter (`meter`) and a toolkit's level bar: said by its own word, with its value.
    pub const LEVEL_BAR: u32 = 103;
    pub const PUSH_BUTTON: u32 = 43;
    pub const RADIO_BUTTON: u32 = 44;
    pub const SEPARATOR: u32 = 50;
    pub const SLIDER: u32 = 51;
    pub const SPIN_BUTTON: u32 = 52;
    pub const SCROLL_PANE: u32 = 49;
    pub const TEXT: u32 = 61;
    pub const TABLE: u32 = 55;
    pub const TABLE_CELL: u32 = 56;
    pub const TOGGLE_BUTTON: u32 = 62;
    pub const PARAGRAPH: u32 = 73;
    pub const ENTRY: u32 = 79;
    pub const DOCUMENT_FRAME: u32 = 82;
    pub const HEADING: u32 = 83;
    pub const SECTION: u32 = 85;
    pub const FORM: u32 = 87;
    pub const LINK: u32 = 88;
    pub const TABLE_ROW: u32 = 90;
    pub const DOCUMENT_WEB: u32 = 95;
    pub const LIST_BOX: u32 = 98;
    pub const GROUPING: u32 = 99;
    pub const BLOCK_QUOTE: u32 = 105;
    pub const CAPTION: u32 = 81;
    pub const LANDMARK: u32 = 110;
    pub const STATIC: u32 = 116;
}

/// What an object is to someone reading the document through.
enum Piece {
    /// Read as one piece.
    Stop,
    /// Holds pieces: look inside. With the objects inside it, which were
    /// asked for to tell.
    Inside(Vec<NodeId>),
    /// Nothing to read.
    Nothing,
}

/// What is operated or shown as a whole: it is read as a whole wherever it
/// stands, and never by the text inside it.
fn read_as_a_whole(role: u32) -> bool {
    use raw::*;
    matches!(
        role,
        PUSH_BUTTON
            | TOGGLE_BUTTON
            | CHECK_BOX
            | RADIO_BUTTON
            | COMBO_BOX
            | ENTRY
            | PASSWORD_TEXT
            | SPIN_BUTTON
            | SLIDER
            | IMAGE
            | SEPARATOR
            | HEADING
            | LINK
            | MENU_ITEM
            | CHECK_MENU_ITEM
            | RADIO_MENU_ITEM
            | PAGE_TAB
            | SWITCH
            | PROGRESS_BAR
            | LEVEL_BAR
            | LIST_BOX
            | MATH
    )
}

impl AtspiProvider {
    /// Where `node` is in `document`: for each level down, its place among
    /// the children of the one above, as `2 * index + 1`. A run of a block
    /// (see `runs`) comes between those: `2 * index` of the child it starts
    /// at, so that it sorts before what it holds and after the block before it.
    pub(super) async fn path_in(&self, node: &NodeId, document: &NodeId) -> AxResult<Vec<i32>> {
        let mut path = Vec::new();
        let mut cur = node.clone();
        while &cur != document {
            let (parent, index) = tokio::join!(self.parent_of(&cur), async {
                match run_of(&cur) {
                    Some(_) => self.run_place(&cur).await.map(|next| i32::try_from(next).unwrap_or(i32::MAX / 2) * 2),
                    None => self.index_in_parent(&cur).await.map(|i| i.saturating_mul(2).saturating_add(1)),
                }
            });
            path.push(index?);
            cur = parent?.ok_or(AxError::Gone)?;
            if path.len() > 64 {
                return Err(AxError::Gone);
            }
        }
        path.reverse();
        Ok(path)
    }

    /// The text of the object itself, placeholders for objects inside it included.
    async fn own_text(&self, n: &NodeId) -> Option<String> {
        let (text, _) = self.whole_text(n, MAX_READING_TEXT).await?;
        Some(text)
    }

    async fn piece(&self, n: &NodeId) -> AxResult<Piece> {
        self.piece_as(n, self.raw_role(n).await, None).await
    }

    /// The same for an object whose role was asked for already (`role`).
    /// `holds`: one of the objects right inside it, when the asker came up
    /// through it: where that one is a block, the others need not be asked
    /// to know that `n` is no line.
    async fn piece_as(&self, n: &NodeId, role: AxResult<u32>, holds: Option<&NodeId>) -> AxResult<Piece> {
        use raw::*;
        // A run of a block is a piece: it was made of what reads. One
        // without a word, of objects that all say nothing, is passed over.
        if run_of(n).is_some() {
            return Ok(if self.run_reads(n).await { Piece::Stop } else { Piece::Nothing });
        }
        // The role first: text is never asked of what is read as a whole — a
        // password field among them.
        let role = role?;
        if read_as_a_whole(role) {
            return Ok(Piece::Stop);
        }
        let (text, children) = tokio::join!(self.whole_text(n, runs::RUN_TEXT), self.children(n));
        let children = children.unwrap_or_default();
        let (text, cut) = text.map_or((None, false), |(text, cut)| (Some(text), cut));
        let has_words = text.as_ref().is_some_and(|t| t.chars().any(|c| c != OBJECT_CHAR && !c.is_whitespace()));
        if has_words {
            // Text with blocks inside it is not one piece: its blocks are.
            // Nor is text that holds more than one piece reads: its runs are.
            let placeholders = text.as_ref().map_or(0, |t| t.chars().filter(|c| *c == OBJECT_CHAR).count());
            let holds_pieces = match self.standing(placeholders, &children).await {
                Some(standing) => standing.blocks.contains(&true) || standing.is_too_long(),
                None if placeholders == 0 => false,
                // What stands where cannot be told: by the first objects in
                // it, of which one that may be no more than text is none.
                None => {
                    let first = &children[..children.len().min(MAX_LOOKED_AT)];
                    let blocks = join_all(first.iter().map(|c| async move {
                        matches!(self.raw_role(c).await, Ok(role) if role != STATIC && self.is_own_block(c, role).await)
                    }));
                    blocks.await.contains(&true)
                }
            };
            // Its own text is read too, where it stands among them (see `runs`).
            return Ok(if holds_pieces { Piece::Inside(self.reading_children(n).await.unwrap_or(children)) } else { Piece::Stop });
        }
        // Line breaks and nothing else: blank lines, as in NVDA's buffer. Not
        // the object Chromium gives a break by itself, where the text around
        // it is read object by object: it only ends the line before it.
        if role != STATIC && text.as_ref().is_some_and(|t| t.contains('\n') && !t.contains(OBJECT_CHAR)) {
            return Ok(Piece::Stop);
        }
        if !children.is_empty() {
            // Pictures nobody described, in a box the page has words for: those are read.
            if self.stands_for_its_pictures(n, role).await {
                return Ok(Piece::Stop);
            }
            // Came up through a block inside it: it holds blocks, and is no line.
            if let Some(inside) = holds {
                if matches!(self.raw_role(inside).await, Ok(role) if self.is_own_block(inside, role).await) {
                    return Ok(Piece::Inside(children));
                }
            }
            // No words of its own. What stands in a line right inside it
            // (a row of links, a field with its button) is read as a line,
            // where it stands among the blocks inside it (see `runs`).
            let Some(text) = text else { return Ok(Piece::Inside(children)) };
            return Ok(match self.layout_from(&text, cut, children.clone()).await {
                Some(layout) => Piece::Inside(layout.reading(n)),
                None => Piece::Inside(children),
            });
        }
        let named = self.name(n).await.is_ok_and(|name| !name.trim().is_empty());
        Ok(if named { Piece::Stop } else { Piece::Nothing })
    }

    pub(super) async fn next_piece(&self, document: &NodeId, from: &NodeId, forward: bool) -> AxResult<Option<NodeId>> {
        self.walk_pieces(document, from, forward, true).await
    }

    /// The text of `n` to read it by, with the text of the objects inside
    /// it in place.
    pub(super) async fn text_to_read(&self, n: &NodeId) -> AxResult<String> {
        self.text_within(n, 0, false, &Budget::of(n, usize::MAX)).await
    }

    /// The same for the words `n` has for something else (a label, the
    /// header of a cell), which are said with that: not as much of it.
    /// `depth` levels down already.
    pub(super) async fn text_of(&self, n: &NodeId, depth: usize) -> AxResult<String> {
        let text = self.text_within(n, depth, false, &Budget::of(n, usize::MAX)).await?;
        Ok(match text.char_indices().nth(MAX_TEXT as usize) {
            Some((end, _)) => text[..end].to_string(),
            None => text,
        })
    }

    /// `in_combo_box`: `n` is inside a combo box.
    fn text_within<'a>(
        &'a self,
        n: &'a NodeId,
        depth: usize,
        in_combo_box: bool,
        budget: &'a Budget,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = AxResult<String>> + Send + 'a>> {
        Box::pin(async move {
            // Answers from the copy of a page never wait: the deadline
            // around the read is given its chance to end it all the same.
            tokio::task::consume_budget().await;
            // Never the content of a password field, wherever it sits: and
            // what does not say what it is may be one.
            let role = match self.raw_role(n).await {
                Ok(raw::PASSWORD_TEXT) | Err(_) => return self.name(n).await.map(|s| s.trim().to_string()),
                Ok(role) => role,
            };
            // Not all that can be chosen, but what is.
            if in_combo_box && chosen::is_chosen_from(role) {
                return Ok(String::new());
            }
            if role == raw::LIST_BOX {
                return Ok(self.list_box_words(n).await);
            }
            let Some(text) = self.own_text(n).await else {
                // Firefox gives a combo box no text.
                if role == raw::COMBO_BOX {
                    return Ok(self.combo_box_words(n).await);
                }
                return self.called(n).await.map(|s| s.trim().to_string());
            };
            let placeholders = text.chars().filter(|c| *c == OBJECT_CHAR).count();
            if placeholders == 0 && !text.trim().is_empty() && !auri_ax::only_icons(&text) {
                return Ok(text);
            }
            let in_combo_box = in_combo_box || role == raw::COMBO_BOX;
            let inside: Vec<Option<String>> = if depth >= MAX_TEXT_DEPTH {
                vec![None; placeholders]
            } else {
                let objects = join_all((0..placeholders.min(64)).map(|i| self.embedded(n, i as i32))).await;
                // Never an object read already (one that names itself), nor
                // more objects than one read follows.
                let objects = budget.followed(objects);
                // All of them at once: one after the other, a paragraph of many
                // links would take a deadline each.
                let mut texts = join_all(objects.iter().map(|object| async move {
                    match object {
                        Some(o) => self.text_within(o, depth + 1, in_combo_box, budget).await.ok(),
                        None => None,
                    }
                }))
                .await;
                texts.resize(placeholders, None);
                texts
            };
            let mut out = String::new();
            let mut length = 0usize;
            let mut next = inside.into_iter();
            for c in text.chars() {
                if c == OBJECT_CHAR {
                    if let Some(Some(t)) = next.next() {
                        out.push_str(t.trim());
                        length += t.trim().chars().count();
                    }
                } else {
                    out.push(c);
                    length += 1;
                }
                if length >= MAX_READING_TEXT {
                    break;
                }
            }
            if role == raw::COMBO_BOX && out.trim().is_empty() {
                return Ok(self.combo_box_words(n).await);
            }
            // A button that is a picture of a font of icons is what it is
            // called in words, and so is what holds nothing that reads.
            if auri_ax::only_icons(&out) || (out.trim().is_empty() && picture_names::called_when_blank(role)) {
                if let Some(called) = self.called(n).await.ok().filter(|c| !c.trim().is_empty()) {
                    out = called;
                }
            }
            Ok(out.split_whitespace().collect::<Vec<_>>().join(" "))
        })
    }

    pub(super) async fn take_focus(&self, n: &NodeId) -> AxResult<bool> {
        self.caller.call(&n.app, &n.path, IFACE_COMPONENT, "GrabFocus", &()).await
    }

    /// The first action of the object: what a click on it does.
    pub(super) async fn do_action(&self, n: &NodeId) -> AxResult<bool> {
        match self.caller.call::<_, bool>(&n.app, &n.path, IFACE_ACTION, "DoAction", &(0i32,)).await {
            Ok(done) => Ok(done),
            Err(AxError::NotSupported) => Ok(false),
            Err(e) => Err(e),
        }
    }

    pub(super) async fn scroll_to(&self, n: &NodeId) -> AxResult<()> {
        // 6: anywhere that makes it visible.
        let _: bool = self.caller.call(&n.app, &n.path, IFACE_COMPONENT, "ScrollTo", &(6u32,)).await?;
        Ok(())
    }
}
