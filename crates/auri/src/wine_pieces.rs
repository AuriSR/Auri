//! Browse mode in a document of a Windows program's, answered from its copy
//! (`wine_document.rs`): the pieces it is read by, as the bus's pages are cut
//! into them (`pieces.rs` and `document.rs` of the bus's provider) — what is
//! operated or shown as a whole, a block of text, a line of objects with no
//! words of their own — the text of a piece with the objects inside it in
//! place, the elements of a kind, and its tables.

use crate::wine_access::WineAccess;
use crate::wine_document::{Item, Page};
use auri_ax::{AxError, AxResult, Cell, Inline, NodeId, PagePart, PieceText, Role, Snapshot, State, Target, OBJECT_CHAR};
use std::collections::HashMap;

/// A cell's row, column, and the rows and columns it covers.
type Span = (i32, i32, i32, i32);

/// How deep the text of objects inside a piece is followed.
const MOST_DEPTH: usize = 4;
/// Elements of one kind handed on at most.
const MOST_FOUND: usize = 5000;

/// What is operated or shown as a whole, and read so wherever it stands.
const WHOLE: [Role; 16] = [
    Role::Button,
    Role::ToggleButton,
    Role::CheckBox,
    Role::RadioButton,
    Role::ComboBox,
    Role::Entry,
    Role::PasswordEntry,
    Role::SpinButton,
    Role::Slider,
    Role::Image,
    Role::Separator,
    Role::Heading,
    Role::Link,
    Role::MenuItem,
    Role::ProgressBar,
    Role::LevelBar,
];

/// Controls that keep a place in the text of a piece when they have neither text nor name.
const PLACED_WHEN_EMPTY: [Role; 11] = [
    Role::CheckBox,
    Role::RadioButton,
    Role::Entry,
    Role::PasswordEntry,
    Role::ComboBox,
    Role::Slider,
    Role::SpinButton,
    Role::ToggleButton,
    Role::Button,
    Role::ProgressBar,
    Role::LevelBar,
];

pub(crate) fn is_block(role: Role) -> bool {
    matches!(
        role,
        Role::Paragraph
            | Role::Heading
            | Role::Section
            | Role::List
            | Role::ListItem
            | Role::Table
            | Role::Cell
            | Role::ColumnHeader
            | Role::RowHeader
            | Role::Form
            | Role::Landmark
            | Role::Panel
            | Role::Grouping
            | Role::Document
            | Role::Dialog
            | Role::Application
    )
}

fn read_whole(item: &Item) -> bool {
    WHOLE.contains(&item.role) || (item.role == Role::List && item.states.contains(State::Focusable))
}

enum Kind {
    Stop,
    Inside,
    Nothing,
}

fn kind(page: &Page, at: usize) -> Kind {
    let item = &page.items[at];
    if at > 0 && read_whole(item) {
        return Kind::Stop;
    }
    let words = item.text.iter().any(|c| *c != OBJECT_CHAR && !c.is_whitespace());
    let blocks = item.children.iter().any(|&c| is_block(page.items[c].role));
    if words {
        return if blocks { Kind::Inside } else { Kind::Stop };
    }
    if !item.children.is_empty() {
        // What stands in a line right inside it, with no words of its own (a row of links): one piece.
        let line = at > 0 && !blocks && !item.text.is_empty() && !matches!(item.role, Role::List | Role::Table | Role::Tree);
        return if line { Kind::Stop } else { Kind::Inside };
    }
    if at > 0 && (!item.name.trim().is_empty() || PLACED_WHEN_EMPTY.contains(&item.role)) {
        Kind::Stop
    } else {
        Kind::Nothing
    }
}

/// A page's address, as its document's value has it: one of the web or a file, or a topic of a help file (`its:`,
/// `ms-its:`, `mk:@MSITStore:`, which have no `//`); not `about:blank`.
pub fn page_address(value: &str) -> Option<String> {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    let help = ["its:", "ms-its:", "mk:@msitstore:"].iter().any(|scheme| lower.starts_with(scheme));
    (value.contains("://") || lower.starts_with("file:") || help).then(|| value.to_string())
}

/// The copy with where each object's inside ends and the pieces it is read by.
pub fn laid_out(mut page: Page) -> Page {
    let n = page.items.len();
    let mut end = vec![0; n];
    for at in (0..n).rev() {
        end[at] = page.items[at].children.iter().map(|&c| end[c]).max().unwrap_or(at + 1).max(at + 1);
    }
    page.end = end;
    let (mut stops, mut piece) = (Vec::new(), vec![None; n]);
    let mut next = if n > 0 { vec![0] } else { Vec::new() };
    while let Some(at) = next.pop() {
        match kind(&page, at) {
            Kind::Stop => {
                stops.push(at);
                piece[at..page.end[at]].iter_mut().for_each(|p| *p = Some(at));
            }
            Kind::Inside => next.extend(page.items[at].children.iter().rev()),
            Kind::Nothing => {}
        }
    }
    page.stops = stops;
    page.piece = piece;
    page
}

/// What the text of a piece is put together from: characters, one space for a run of white space but line breaks.
fn push(out: &mut Vec<char>, c: char) {
    if c == '\n' {
        while out.last() == Some(&' ') {
            out.pop();
        }
        out.push('\n');
    } else if c.is_whitespace() {
        if out.last().is_some_and(|l| !l.is_whitespace()) {
            out.push(' ');
        }
    } else {
        out.push(c);
    }
}

fn push_all(out: &mut Vec<char>, text: &str) {
    text.trim().chars().for_each(|c| push(out, c));
}

fn compose(page: &Page, at: usize, depth: usize, out: &mut Vec<char>, inline: &mut Vec<Inline>) {
    let item = &page.items[at];
    let own: &[char] = if item.role == Role::PasswordEntry { &[] } else { &item.text };
    let words = own.iter().any(|c| *c != OBJECT_CHAR && !c.is_whitespace());
    let named_so = item.attributes.get("explicit-name").is_some_and(|v| v == "true") && matches!(item.role, Role::Link | Role::Button);
    let before = out.len();
    if item.role == Role::List && read_whole(item) {
        // One to choose from is read as the item chosen in it, or its first (NVDA's `getSelectedItem`).
        let chosen = item.children.iter().find(|&&k| page.items[k].states.contains(State::Selected)).or(item.children.first());
        let of = |i: &Item| Some(i.name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| i.text.iter().filter(|c| **c != OBJECT_CHAR).collect());
        push_all(out, &chosen.map_or_else(|| item.name.clone(), |&k| of(&page.items[k])));
    } else if matches!(item.role, Role::Entry | Role::ComboBox | Role::PasswordEntry) {
        let shown = if words { own.iter().collect() } else { item.value.clone() };
        push_all(out, if item.role == Role::PasswordEntry { "" } else { &shown });
    } else if named_so || own.is_empty() || (read_whole(item) && !words && item.children.is_empty()) {
        push_all(out, if item.name.trim().is_empty() { &item.value } else { &item.name });
    } else {
        // Its objects by where they stand, the first at each place.
        let placed: HashMap<u32, usize> = item.children.iter().rev().filter_map(|&k| page.items[k].offset.map(|o| (o, k))).collect();
        let mut unit = 0u32;
        for &c in own {
            let inside = (c == OBJECT_CHAR).then(|| placed.get(&unit).copied()).flatten();
            unit += c.len_utf16() as u32;
            let Some(k) = inside.filter(|_| depth < MOST_DEPTH) else {
                if c != OBJECT_CHAR {
                    push(out, c);
                }
                continue;
            };
            let start = out.len();
            compose(page, k, depth + 1, out, inline);
            let o = &page.items[k];
            if out.len() == start && PLACED_WHEN_EMPTY.contains(&o.role) {
                out.push(OBJECT_CHAR);
            }
            inline.push(Inline {
                start,
                end: out.len(),
                node: o.id.clone(),
                role: o.role,
                states: o.states,
                current: o.current,
                details: None,
                description: auri_ax::written_to_be_heard(&o.attributes, &o.description).then(|| o.description.clone()),
                math: None,
                level: o.level,
            });
        }
    }
    // A control with nothing to show keeps its place.
    if depth == 0 && out.len() == before && PLACED_WHEN_EMPTY.contains(&item.role) {
        out.push(OBJECT_CHAR);
    }
}

/// The text of the piece `at`, with the objects inside it.
pub fn piece_text(page: &Page, at: usize) -> PieceText {
    let (mut out, mut inline) = (Vec::new(), Vec::new());
    compose(page, at, 0, &mut out, &mut inline);
    while out.last().is_some_and(|c| c.is_whitespace()) {
        out.pop();
    }
    let length = out.len();
    inline.iter_mut().for_each(|i| (i.start, i.end) = (i.start.min(length), i.end.min(length)));
    inline.sort_by_key(|i| (i.start, std::cmp::Reverse(i.end)));
    PieceText { text: out.into_iter().collect(), inline, truncated: false, languages: Vec::new() }
}

/// Whether the object is a landmark to the reader (a region only when it is named).
fn is_landmark(item: &Item) -> bool {
    match item.page_part {
        Some(PagePart::Region) => !item.name.trim().is_empty(),
        Some(PagePart::Banner | PagePart::Complementary | PagePart::ContentInfo | PagePart::Main | PagePart::Navigation | PagePart::Search) => true,
        Some(PagePart::Form) => true,
        _ => false,
    }
}

fn wanted(page: &Page, at: usize, target: Target) -> bool {
    let item = &page.items[at];
    let layout = item.page_part == Some(PagePart::LayoutTable);
    match target {
        Target::Heading(Some(level)) => item.role == Role::Heading && item.level == Some(u32::from(level)),
        Target::VisitedLink => item.role == Role::Link && item.states.contains(State::Visited),
        Target::UnvisitedLink => item.role == Role::Link && !item.states.contains(State::Visited),
        Target::Edit if item.role == Role::ComboBox => item.states.contains(State::Editable),
        Target::Table => item.role == Role::Table && !layout,
        Target::Landmark => is_landmark(item),
        Target::BlockQuote => item.page_part == Some(PagePart::BlockQuote),
        Target::Article => item.page_part == Some(PagePart::Article),
        Target::Figure => item.page_part == Some(PagePart::Figure),
        Target::Frame => at > 0 && item.role == Role::Document,
        Target::Annotation => matches!(item.role, Role::Insertion | Role::Deletion),
        Target::Error => item.states.contains(State::InvalidEntry),
        Target::Focusable => item.states.contains(State::Focusable) && item.role != Role::Document,
        Target::Grouping => item.role == Role::Grouping && !item.name.trim().is_empty(),
        Target::Math => item.attributes.get("tag").is_some_and(|t| t.eq_ignore_ascii_case("math")),
        _ => target.roles().contains(&item.role),
    }
}

/// The elements of a kind in the copy, in order.
pub fn find_all(page: &Page, target: Target) -> AxResult<Vec<NodeId>> {
    // Nothing tells what a click does or what a reference is.
    if matches!(target, Target::Clickable | Target::Reference) {
        return Err(AxError::NotSupported);
    }
    Ok((0..page.items.len()).filter(|&at| wanted(page, at, target)).take(MOST_FOUND).map(|at| page.items[at].id.clone()).collect())
}

/// The cell an object is or is in, of a table that counts (`layout_tables`: one that lays the page out too).
pub fn cell_of(page: &Page, at: usize, layout_tables: bool) -> Option<Cell> {
    let mut cur = Some(at);
    while let Some(c) = cur {
        let item = &page.items[c];
        if let (Some((row, column, row_span, column_span)), Some(table)) = (item.cell, table_of(page, c)) {
            let t = &page.items[table];
            if layout_tables || t.page_part != Some(PagePart::LayoutTable) {
                let headers = |role: Role, same: &dyn Fn(&Span) -> bool| -> Vec<String> {
                    (table..page.end[table])
                        .filter(|&h| h != c && page.items[h].role == role && table_of(page, h) == Some(table))
                        .filter(|&h| page.items[h].cell.as_ref().is_some_and(same))
                        .map(|h| piece_text(page, h).text)
                        .filter(|t| !t.is_empty())
                        .collect()
                };
                let number = |key: &str| item.attributes.get(key).and_then(|v| v.parse().ok());
                return Some(Cell {
                    node: item.id.clone(),
                    table: t.id.clone(),
                    row,
                    column,
                    row_span,
                    column_span,
                    row_headers: headers(Role::RowHeader, &|h| h.0 <= row && row < h.0 + h.2),
                    column_headers: headers(Role::ColumnHeader, &|h| h.1 <= column && column < h.1 + h.3),
                    shown_row: number("rowindex"),
                    shown_column: number("colindex"),
                    sort: item.attributes.get("sort").and_then(|v| auri_ax::Sort::from_attribute(v)),
                });
            }
        }
        cur = item.parent;
    }
    None
}

/// The table a cell is in: the nearest table above it.
fn table_of(page: &Page, at: usize) -> Option<usize> {
    let mut cur = page.items[at].parent;
    while let Some(c) = cur {
        if page.items[c].role == Role::Table {
            return Some(c);
        }
        cur = page.items[c].parent;
    }
    None
}

/// What an object of the copy is, for one the host has no name of its own for.
pub fn snapshot_of(page: &Page, at: usize) -> Snapshot {
    let item = &page.items[at];
    Snapshot {
        node: Some(item.id.clone()),
        role: Some(item.role),
        name: item.name.clone(),
        description: item.description.clone(),
        description_for_hearing: auri_ax::written_to_be_heard(&item.attributes, &item.description),
        states: item.states,
        level: item.level,
        position: item.position,
        child_count: i32::try_from(item.children.len()).unwrap_or(i32::MAX),
        parent: item.parent.map(|p| page.items[p].id.clone()),
        page_part: item.page_part,
        current: item.current,
        // A drop-down list's choice, a field's or a slider's value, as the program's own objects give it.
        value: (item.role != Role::PasswordEntry && !item.value.trim().is_empty()).then(|| auri_ax::Value {
            current: 0.0,
            minimum: 0.0,
            maximum: 0.0,
            text: Some(item.value.clone()),
        }),
        placeholder: item.attributes.get("placeholder").filter(|p| !p.trim().is_empty()).cloned(),
        role_description: item.attributes.get("roledescription").filter(|d| !d.trim().is_empty()).cloned(),
        protection: crate::wine_objects::protection(item.role),
        ..Snapshot::default()
    }
}

impl WineAccess {
    /// Where `node` is in the copy of `document`: made anew once when it is not there.
    async fn locate(&self, document: &NodeId, node: &NodeId) -> AxResult<(std::sync::Arc<Page>, usize)> {
        let page = self.page(document).await?;
        if let Some(&at) = page.index.get(node) {
            return Ok((page, at));
        }
        self.pages.drop_copy(document);
        let page = self.page(document).await?;
        let at = *page.index.get(node).ok_or(AxError::Gone)?;
        Ok((page, at))
    }

    /// The copy holding `node`, kept from a question about its document.
    fn holding(&self, node: &NodeId) -> AxResult<(std::sync::Arc<Page>, usize)> {
        self.kept_item(node).ok_or(AxError::NotSupported)
    }

    pub async fn find_all(&self, document: &NodeId, target: Target) -> AxResult<Vec<NodeId>> {
        find_all(&*self.page(document).await?, target)
    }

    pub async fn position(&self, node: &NodeId, document: &NodeId) -> AxResult<Vec<i32>> {
        let (page, mut at) = self.locate(document, node).await?;
        let mut path = Vec::new();
        while let Some(parent) = page.items[at].parent {
            let index = page.items[parent].children.iter().position(|&c| c == at).unwrap_or(0);
            path.push(i32::try_from(index).unwrap_or(i32::MAX / 2) * 2 + 1);
            at = parent;
        }
        path.reverse();
        Ok(path)
    }

    pub async fn at_position(&self, document: &NodeId, position: &[i32]) -> AxResult<NodeId> {
        let page = self.page(document).await?;
        let mut at = 0;
        for step in position {
            match usize::try_from((step - 1) / 2).ok().and_then(|i| page.items[at].children.get(i)) {
                Some(&child) => at = child,
                None => break,
            }
        }
        page.items.get(at).map(|i| i.id.clone()).ok_or(AxError::Gone)
    }

    pub async fn document_url(&self, document: &NodeId) -> AxResult<Option<String>> {
        let page = self.page(document).await?;
        Ok(page.items.first().and_then(|d| page_address(&d.value)))
    }

    pub async fn link_target(&self, node: &NodeId) -> AxResult<Option<String>> {
        Ok(self.kept_item(node).and_then(|(page, at)| page.items[at].target.clone()))
    }

    pub async fn step(&self, document: &NodeId, from: &NodeId, forward: bool) -> AxResult<Option<NodeId>> {
        let (page, at) = self.locate(document, from).await?;
        let at = page.piece[at].unwrap_or(at);
        let found = match (at == 0, forward) {
            (true, false) => page.stops.last(),
            (_, true) => page.stops.iter().find(|&&s| s > at),
            (_, false) => page.stops.iter().rev().find(|&&s| s < at),
        };
        Ok(found.map(|&s| page.items[s].id.clone()))
    }

    pub async fn step_past(&self, document: &NodeId, node: &NodeId) -> AxResult<Option<NodeId>> {
        let (page, at) = self.locate(document, node).await?;
        let past = page.end[page.piece[at].unwrap_or(at)];
        Ok(page.stops.iter().find(|&&s| s >= past).map(|&s| page.items[s].id.clone()))
    }

    pub async fn piece_of(&self, document: &NodeId, node: &NodeId) -> AxResult<(NodeId, bool)> {
        let (page, at) = self.locate(document, node).await?;
        if let Some(piece) = page.piece[at] {
            return Ok((page.items[piece].id.clone(), true));
        }
        // Something that holds pieces: the first of them.
        Ok(match page.stops.iter().find(|&&s| s > at && s < page.end[at]) {
            Some(&first) => (page.items[first].id.clone(), false),
            None => (node.clone(), true),
        })
    }

    pub async fn piece_text(&self, node: &NodeId) -> AxResult<PieceText> {
        let (page, at) = self.holding(node)?;
        Ok(piece_text(&page, at))
    }

    pub async fn reading_text(&self, node: &NodeId) -> AxResult<String> {
        Ok(self.piece_text(node).await?.text)
    }

    pub async fn cell_of(&self, node: &NodeId, layout_tables: bool) -> AxResult<Option<Cell>> {
        Ok(self.kept_item(node).and_then(|(page, at)| cell_of(&page, at, layout_tables)))
    }

    pub async fn cell_at(&self, table: &NodeId, row: i32, column: i32) -> AxResult<Option<NodeId>> {
        let (page, at) = self.holding(table)?;
        let covers = |c: &(i32, i32, i32, i32)| c.0 <= row && row < c.0 + c.2 && c.1 <= column && column < c.1 + c.3;
        Ok((at..page.end[at])
            .find(|&c| table_of(&page, c) == Some(at) && page.items[c].cell.as_ref().is_some_and(covers))
            .map(|c| page.items[c].id.clone()))
    }

    pub async fn table_size(&self, table: &NodeId) -> AxResult<(i32, i32)> {
        let (page, at) = self.holding(table)?;
        let cells = (at..page.end[at]).filter(|&c| table_of(&page, c) == Some(at)).filter_map(|c| page.items[c].cell);
        Ok(cells.fold((0, 0), |(rows, columns), (r, c, rs, cs)| (rows.max(r + rs), columns.max(c + cs))))
    }

    /// An object of a copy the host has no name of its own for (its window 0), read from the copy.
    pub fn kept_snapshot(&self, node: &NodeId) -> Option<Snapshot> {
        let (page, at) = self.kept_item(node)?;
        Some(snapshot_of(&page, at))
    }
}

#[cfg(test)]
#[path = "wine_pieces_tests.rs"]
mod tests;
