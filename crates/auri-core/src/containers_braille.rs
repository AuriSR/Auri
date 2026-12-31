//! What a display shows of the containers around a line of a document: a
//! container where it starts ("lst3", "lmk navi", a cell's place) and
//! where it ends ("lst end"), as NVDA's `getControlFieldBraille` has them.
//! Unlike in speech this does not depend on where the reading came from:
//! the line looks the same however it is reached.

use super::*;
use auri_ax::Role;

/// The containers that start and end with a piece, outermost first and innermost first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::core) struct Fields {
    pub(in crate::core) starts: Vec<String>,
    pub(in crate::core) ends: Vec<String>,
}

impl Kind {
    /// What it is on a display, called `name`; `None` for what is not shown.
    pub(super) fn shown(self, name: &str, lexicon: &Lexicon) -> Option<String> {
        use auri_rules::braille_context;
        let part = |part: PagePart| Some(braille_context(name, Role::Landmark, Some(part), lexicon));
        let role = |role: Role| Some(braille_context("", role, None, lexicon));
        match self {
            // An item is told by its bullet, and a cell by its place.
            Kind::ListItem | Kind::LayoutTable | Kind::Cell { .. } => None,
            Kind::List(count) if count > 0 => Some(format!("{}{count}", braille_context("", Role::List, None, lexicon))),
            Kind::List(_) => role(Role::List),
            Kind::Table => role(Role::Table),
            Kind::Landmark(Some(kind)) => part(kind),
            Kind::Landmark(None) => Some(braille_context(name, Role::Landmark, None, lexicon)),
            Kind::Region => part(PagePart::Region),
            Kind::Form => role(Role::Form),
            Kind::BlockQuote => Some(braille_context("", Role::Section, Some(PagePart::BlockQuote), lexicon)),
            Kind::Article => part(PagePart::Article),
            Kind::Figure => part(PagePart::Figure),
            Kind::Caption => Some(braille_context("", Role::Section, Some(PagePart::Caption), lexicon)),
            Kind::Frame => role(Role::Window),
            Kind::Grouping => Some(braille_context(name, Role::Grouping, None, lexicon)),
            Kind::ToolBar => Some(braille_context(name, Role::ToolBar, None, lexicon)),
            Kind::MenuBar => role(Role::MenuBar),
            Kind::Menu => role(Role::Menu),
            Kind::Edit => role(Role::Entry),
        }
    }

    /// What it is where it ends; a landmark and a cell are never left by a
    /// word of their own, and how many items a list had is known by then.
    fn shown_left(self, lexicon: &Lexicon) -> Option<String> {
        match self {
            Kind::Landmark(_) => None,
            Kind::List(_) => Kind::List(0).shown("", lexicon),
            kind => kind.shown("", lexicon),
        }
    }
}

impl<P: Provider> Core<P> {
    /// What a display shows around the piece of `at`. The pieces beside it
    /// are asked for only when there is a container to tell of.
    pub(in crate::core) async fn containers_shown(&self, document: &NodeId, at: &At) -> Fields {
        let mut fields = Fields::default();
        if !self.cfg.settings.context {
            return fields;
        }
        let piece = &at.piece;
        let known = self.browse.containers.clone().unwrap_or_default();
        let around = match known.are_of(&piece.node, None) {
            true => known,
            false => self.containers_of(document, &piece.subject, &[&known]).await,
        };
        let told = |o: &Around| matches!(o.kind, Some(kind) if !matches!(kind, Kind::ListItem | Kind::LayoutTable));
        if !around.objects.iter().any(told) {
            return fields;
        }
        // What is read before and after the piece, by the way down to it: a
        // container starts with the piece when the one before is outside it.
        // The way down to nothing, at the edges of the document, is empty.
        let beside = |forward: bool| async move {
            match self.provider.step(document, &piece.node, forward).await? {
                Some(other) => self.provider.position(&other, document).await,
                None => Ok(Vec::new()),
            }
        };
        let (path, before, after) = tokio::join!(self.provider.position(&piece.node, document), beside(false), beside(true));
        let Ok(path) = path else { return fields };
        // What cannot be had is taken for inside: nothing is shown that was not seen.
        let inside = |other: &AxResult<Vec<i32>>, depth: usize| other.as_ref().map_or(true, |other| other.get(..depth) == path.get(..depth));
        // The first of the objects may be the piece itself.
        let own = usize::from(around.objects.first().is_some_and(|o| o.node == piece.node));
        for (at, object) in around.objects.iter().enumerate() {
            let Some(depth) = (path.len() + own).checked_sub(at + 1).filter(|depth| *depth > 0) else { break };
            let (first, last) = (!inside(&before, depth), !inside(&after, depth));
            if !first && !last {
                break;
            }
            let Some(kind) = object.kind else { continue };
            let shown = match kind {
                Kind::Cell { in_data_table: true } if first => self.cell_shown(&object.node, piece.subject.name.trim()).await,
                _ => object.role_text.clone().or_else(|| kind.shown(&object.name, &self.lexicon)),
            };
            if let Some(shown) = shown.as_ref().filter(|_| first) {
                fields.starts.insert(0, shown.clone());
            }
            if let Some(left) = kind.shown_left(&self.lexicon).filter(|_| last) {
                let left = object.role_text.clone().unwrap_or(left);
                fields.ends.push(auri_rules::braille_end(&left, &self.lexicon));
            }
        }
        fields
    }

    /// The place of a cell of a table of data, with what heads its column: "r2 Rent c3".
    async fn cell_shown(&self, node: &NodeId, own: &str) -> Option<String> {
        let formatting = &self.cfg.formatting;
        if !formatting.cell_coordinates && !formatting.table_headers.columns() {
            return None;
        }
        let cell = self.provider.cell_of(node, true).await.ok().flatten().filter(|cell| cell.node == *node)?;
        let (row, column) = (cell.shown_row.unwrap_or(cell.row.saturating_add(1)), cell.shown_column.unwrap_or(cell.column.saturating_add(1)));
        let mut words = Vec::new();
        if formatting.cell_coordinates {
            words.push(auri_rules::braille_row(row, row.saturating_add(cell.row_span.max(1) - 1), &self.lexicon));
        }
        if formatting.table_headers.columns() {
            words.extend(cell.column_headers.iter().map(|h| h.trim().to_string()).filter(|h| !h.is_empty() && h != own));
        }
        if formatting.cell_coordinates {
            words.push(auri_rules::braille_column(column, column.saturating_add(cell.column_span.max(1) - 1), &self.lexicon));
        }
        (!words.is_empty()).then(|| words.join(" "))
    }
}
