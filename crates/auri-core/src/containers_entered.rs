//! What is said where the reading enters a container: what it is, the size
//! of a table and the items of a list, the name of a container the reading
//! is sent into, the place of a cell, and that the outermost element
//! entered does something when it is clicked.

use super::*;
use futures_util::future::join_all;

/// Whether an object of `role` may do something when it is clicked without
/// its role saying so. Not a link, a button or another control that is
/// plainly clickable (NVDA's `clickableRoles`, whose clickable state it
/// never says), nor what never is (the document, a field to type into, a
/// frame): those are not asked what a click does. Text is asked: in
/// Firefox an inline element with a click handler is text that clicks
/// (Chromium's text inside elements answers another action, which is no click).
pub(super) fn may_click(role: Role) -> bool {
    use Role::*;
    !matches!(
        role,
        Link | Button
            | ToggleButton
            | CheckBox
            | RadioButton
            | Switch
            | MenuItem
            | CheckMenuItem
            | RadioMenuItem
            | Tab
            | Slider
            | Document
            | Entry
            | PasswordEntry
            | ComboBox
            | Window
    )
}

impl<P: Provider> Core<P> {
    /// Which of `entered` (outermost first) says that it is clickable: the
    /// outermost one whose first action is a click (NVDA's `inClickable`,
    /// told from the click action). Those that may be are asked all
    /// at once, one question each; nothing else is.
    pub(super) async fn clicks_among(&self, entered: &[&Around]) -> Vec<bool> {
        let mut said = vec![false; entered.len()];
        // NVDA's Document Formatting setting "Clickable": off, none is said, and none is asked.
        if !self.cfg.formatting.clickable {
            return said;
        }
        let asked: Vec<usize> = (0..entered.len()).filter(|at| entered[*at].may_click).collect();
        if asked.is_empty() {
            return said;
        }
        let answers = join_all(asked.iter().map(|at| self.provider.clicks(&entered[*at].node))).await;
        if let Some(first) = asked.iter().zip(answers).find_map(|(at, clicks)| clicks.unwrap_or(false).then_some(*at)) {
            said[first] = true;
        }
        said
    }

    /// What is said where a container is entered: "list with 3 items",
    /// "table with 2 rows and 3 columns", "main landmark". Sent there, its
    /// name comes before: "Site, navigation landmark". For a cell, what
    /// changed of its place: "row 2, Rent, column 2". `clicks`: it does
    /// something when it is clicked, which is said among its states, after
    /// what it is and before its size (NVDA's order).
    pub(super) async fn entered(&mut self, object: &Around, kind: Kind, way: Way, own: &str, clicks: bool) -> Vec<String> {
        let clickable = clicks.then(|| self.msg(Message::Clickable));
        match kind {
            Kind::Cell { in_data_table } => {
                let mut words = self.cell_entered(&object.node, in_data_table, own).await;
                // Where nothing of its place changed, "clickable" is said by itself.
                if !words.is_empty() {
                    words.extend(clickable);
                }
                return words;
            }
            Kind::LayoutTable => return Vec::new(),
            _ => {}
        }
        let words = self.msg(Message::Container { kind: object.said_kind(kind) });
        let size = match kind {
            Kind::List(count) if count > 0 => Some(self.msg(Message::WithItems { count })),
            Kind::Table => {
                // Its first cell says both its row and its column.
                self.table_entered();
                self.said_table_size(&object.node).await.map(|(rows, columns)| self.msg(Message::TableSize { rows, columns }))
            }
            _ => None,
        };
        let mut said = Vec::new();
        if way == Way::Sent && !object.name.is_empty() {
            said.push(object.name.clone());
        }
        match size {
            // What it is and its size are one phrase, unless a state comes between them.
            Some(size) if clickable.is_none() => said.push(format!("{words} {size}")),
            size => {
                said.push(words);
                said.extend(clickable);
                said.extend(size);
            }
        }
        said
    }

    /// The containers among the objects inside a piece, which stand in its
    /// lines beside other words: each is said where it starts and left where
    /// it ends, as NVDA says a container that starts within a line. A frame,
    /// a table and its cells are never in a line; a list to choose from is
    /// said as a control.
    pub(in crate::core) async fn held_in(&self, inline: &[auri_ax::Inline]) -> Vec<doc::Held> {
        use Role::*;
        if !self.cfg.settings.context {
            return Vec::new();
        }
        let may_hold = |i: &&auri_ax::Inline| matches!(i.role, List | Landmark | Form | Grouping | ToolBar | MenuBar | Menu);
        let read = inline.iter().filter(may_hold).take(MAX_DEPTH).map(|i| async move { Some((i, self.provider.snapshot(&i.node).await.ok()?)) });
        let mut held = Vec::new();
        for (inside, subject) in join_all(read).await.into_iter().flatten() {
            let Some(kind) = self.container_kind(&subject) else { continue };
            let words = self.msg(Message::Container { kind: kind.key() });
            let entered = match kind {
                Kind::List(count) if count > 0 => format!("{words} {}", self.msg(Message::WithItems { count })),
                _ => words,
            };
            let left = (!matches!(kind, Kind::Landmark(_))).then(|| self.msg(Message::OutOf { kind: kind.key() }));
            let shown = kind.shown(subject.name.trim(), &self.lexicon).unwrap_or_default();
            held.push(doc::Held { range: auri_text::Range { start: inside.start, end: inside.end }, entered, left, shown });
        }
        held
    }

    /// What is said where the reading enters a cell: what changed of its
    /// place since the cell said last, as the table keys say it. One
    /// question; whether its table lays the page out is not asked again
    /// when the climb knows (`in_data_table`). A cell of a table that only
    /// lays the page out (while those are not included) gives the cell
    /// around that table, which says its place where it is entered itself.
    async fn cell_entered(&mut self, node: &NodeId, in_data_table: bool, own: &str) -> Vec<String> {
        match self.provider.cell_of(node, in_data_table || self.cfg.browse.layout_tables).await {
            Ok(Some(cell)) if cell.node == *node => self.cell_come_to(&cell, own),
            _ => Vec::new(),
        }
    }
}
