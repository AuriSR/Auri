//! The provider trait answered from the tree the mock holds in memory.

use super::*;
use crate::office::Office;

impl Provider for MockProvider {
    async fn text_state(&self, node: &NodeId) -> AxResult<TextState> {
        self.with_text(node, false, |t| TextState { caret: t.caret, length: t.content.chars().count() as i32, selection: t.selection })
    }

    /// Lines and paragraphs are both the text between line breaks; a line includes its line break.
    async fn text_unit(&self, node: &NodeId, offset: i32, unit: TextUnit) -> AxResult<TextSpan> {
        let (without_break, delay) = {
            let g = self.lock();
            (g.lines_without_break, g.line_delay)
        };
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        // One toolkit answers with the first line wherever it is asked.
        let offset = if self.stuck_on_first_line(node) { 0 } else { offset };
        let span = self.with_text(node, true, |t| {
            let chars: Vec<char> = t.content.chars().collect();
            let at = (offset.max(0) as usize).min(chars.len());
            let start = chars[..at].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
            let mut end = chars[at..].iter().position(|c| *c == '\n').map_or(chars.len(), |i| at + i);
            if unit == TextUnit::Line && end < chars.len() && !without_break {
                end += 1;
            }
            TextSpan { start: start as i32, end: end as i32, text: chars[start..end].iter().collect(), whole: Vec::new() }
        })?;
        self.unless_past_end(unit, span)
    }

    async fn text_range(&self, node: &NodeId, start: i32, end: i32) -> AxResult<String> {
        self.with_text(node, true, |t| {
            let n = t.content.chars().count() as i32;
            let (a, b) = (start.clamp(0, n), if end < 0 { n } else { end.clamp(0, n) });
            t.content.chars().skip(a as usize).take((b - a).max(0) as usize).collect()
        })
    }

    async fn insert_text(&self, node: &NodeId, offset: i32, text: &str) -> AxResult<bool> {
        self.insert_text_of(node, offset, text)
    }

    async fn delete_text(&self, node: &NodeId, start: i32, end: i32) -> AxResult<bool> {
        self.with_text(node, false, |t| {
            let kept: String = t.content.chars().enumerate().filter(|(i, _)| (*i as i32) < start || (*i as i32) >= end).map(|(_, c)| c).collect();
            (t.content, t.caret, t.selection) = (kept, start, None);
        })
        .map(|()| true)
    }

    async fn set_caret(&self, node: &NodeId, offset: i32) -> AxResult<()> {
        self.with_text(node, false, |t| t.caret = offset)
    }

    async fn select_text(&self, node: &NodeId, start: i32, end: i32) -> AxResult<()> {
        self.with_text(node, false, |t| (t.selection, t.caret) = (Some((start, end)), end))
    }

    fn watch_text(&self, node: Option<&NodeId>) {
        let mut tree = self.lock();
        (tree.text_watch, tree.text_expected) = (node.cloned(), None);
    }

    fn expect_text(&self, node: &NodeId) {
        self.lock().text_expected = Some(node.clone());
    }

    fn watch_changes(&self, node: Option<&NodeId>) {
        self.lock().change_watch = node.cloned();
    }

    /// The selection of `node`, or of a container at most three levels inside it.
    async fn selected_child(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        if !g.nodes.contains_key(node) {
            return Err(AxError::Gone);
        }
        let inside = |container: &NodeId| {
            let mut cur = Some(container.clone());
            for _ in 0..=3 {
                match cur {
                    Some(c) if &c == node => return true,
                    Some(c) => cur = g.nodes.get(&c).and_then(|n| n.parent.clone()),
                    None => break,
                }
            }
            false
        };
        Ok(g.order.iter().filter(|id| inside(id)).find_map(|id| g.selected.get(id).cloned()))
    }

    fn watch_window(&self, _window: Option<&NodeId>) {}

    /// What a test put into the snapshot is all there is.
    async fn details(&self, subject: Snapshot) -> Snapshot {
        subject
    }

    /// The selection that `node` itself keeps.
    async fn selected_row(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        if !g.nodes.contains_key(node) {
            return Err(AxError::Gone);
        }
        Ok(g.selected.get(node).cloned())
    }

    async fn withheld(&self, node: &NodeId) -> bool {
        self.is_withheld(&node.app)
    }

    async fn snapshot(&self, node: &NodeId) -> AxResult<Snapshot> {
        let (r, delay) = self.read(node);
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        r
    }

    async fn ancestors(&self, node: &NodeId) -> AxResult<Vec<Snapshot>> {
        let mut out = Vec::new();
        let mut cur = self.lock().nodes.get(node).and_then(|n| n.parent.clone());
        while let Some(p) = cur {
            match self.snapshot(&p).await {
                Ok(s) if !s.is_unreadable() => {
                    cur = self.lock().nodes.get(&p).and_then(|n| n.parent.clone());
                    out.push(s);
                }
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                _ => break,
            }
            if out.len() > 64 {
                break;
            }
        }
        Ok(out)
    }

    async fn focused_within(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&root.app) {
            return Err(AxError::Unresponsive);
        }
        for id in &g.order {
            let Some(n) = g.nodes.get(id) else { continue };
            if n.gone || !n.snapshot.states.contains(State::Focused) {
                continue;
            }
            // is `root` an ancestor of (or equal to) this node?
            let mut cur = Some(id.clone());
            let mut depth = 0;
            while let Some(c) = cur {
                if &c == root {
                    return Ok(Some(id.clone()));
                }
                cur = g.nodes.get(&c).and_then(|n| n.parent.clone());
                depth += 1;
                if depth > 64 {
                    break;
                }
            }
        }
        Ok(None)
    }

    async fn find_role(&self, root: &NodeId, role: Role) -> AxResult<Option<NodeId>> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&root.app) {
            return Err(AxError::Unresponsive);
        }
        let inside = |id: &NodeId| {
            let mut cur = g.nodes.get(id).and_then(|n| n.parent.clone());
            for _ in 0..64 {
                match cur {
                    Some(c) if &c == root => return true,
                    Some(c) => cur = g.nodes.get(&c).and_then(|n| n.parent.clone()),
                    None => return false,
                }
            }
            false
        };
        Ok(g.order.iter().find(|id| g.nodes.get(*id).is_some_and(|n| !n.gone && n.snapshot.role() == role) && inside(id)).cloned())
    }

    async fn find_all(&self, document: &NodeId, target: Target) -> AxResult<Vec<NodeId>> {
        let mut found = self.document_find_all(document, target).await?;
        if target == Target::Link {
            let g = self.lock();
            found.retain(|n| !g.not_followed.contains(n));
        }
        Ok(found)
    }

    async fn find_likely(&self, document: &NodeId, target: Target) -> AxResult<Option<Vec<NodeId>>> {
        match target {
            Target::Link => self.document_find_all(document, target).await.map(Some),
            _ => Ok(None),
        }
    }

    async fn is_of_kind(&self, node: &NodeId, _target: Target) -> AxResult<bool> {
        Ok(!self.lock().not_followed.contains(node))
    }

    async fn position(&self, node: &NodeId, document: &NodeId) -> AxResult<Vec<i32>> {
        self.document_position(node, document).await
    }

    async fn at_position(&self, document: &NodeId, position: &[i32]) -> AxResult<NodeId> {
        self.document_at_position(document, position).await
    }

    async fn document_url(&self, document: &NodeId) -> AxResult<Option<String>> {
        self.document_document_url(document).await
    }

    async fn link_target(&self, node: &NodeId) -> AxResult<Option<String>> {
        self.document_link_target(node).await
    }

    fn refresh_document(&self, document: &NodeId) {
        self.lock().refreshed.push(document.clone());
    }

    async fn step(&self, document: &NodeId, from: &NodeId, forward: bool) -> AxResult<Option<NodeId>> {
        self.document_step(document, from, forward).await
    }

    async fn step_past(&self, document: &NodeId, node: &NodeId) -> AxResult<Option<NodeId>> {
        self.document_step_past(document, node).await
    }

    async fn reading_text(&self, node: &NodeId) -> AxResult<String> {
        self.document_reading_text(node).await
    }

    async fn piece_of(&self, document: &NodeId, node: &NodeId) -> AxResult<(NodeId, bool)> {
        self.document_piece_of(document, node).await
    }

    async fn piece_text(&self, node: &NodeId) -> AxResult<auri_ax::PieceText> {
        self.document_piece_text(node).await
    }

    async fn piece_text_with_languages(&self, node: &NodeId) -> AxResult<auri_ax::PieceText> {
        let piece = self.document_piece_text(node).await?;
        Ok(auri_ax::PieceText { languages: self.lock().web.phrases.get(node).cloned().unwrap_or_default(), ..piece })
    }

    async fn grab_focus(&self, node: &NodeId) -> AxResult<bool> {
        let mut g = self.lock();
        g.focus_grabs.push(node.clone());
        Ok(!g.refuses_focus)
    }

    /// The buttons inside it, as far as they are not gone.
    async fn offered_actions(&self, notification: &NodeId) -> AxResult<Vec<(NodeId, String)>> {
        let inside = self.all_children(notification)?;
        let g = self.lock();
        let button = |node: &NodeId| g.nodes.get(node).map(|n| &n.snapshot).filter(|s| s.role() == auri_ax::Role::Button).map(|s| s.name.clone());
        Ok(inside.iter().filter_map(|node| Some((node.clone(), button(node)?))).collect())
    }

    /// As GNOME Shell: the button takes the focus, and Enter presses it. One that is gone does not.
    async fn press_offered(&self, action: &NodeId) -> AxResult<auri_ax::Pressed> {
        let mut g = self.lock();
        g.focus_grabs.push(action.clone());
        if g.nodes.get(action).is_some_and(|n| !n.gone) && !g.refuses_focus { Ok(auri_ax::Pressed::WithEnter) } else { Err(AxError::Gone) }
    }

    async fn item_list(&self, item: &NodeId) -> AxResult<Option<auri_ax::ItemList>> {
        self.item_list_of(item)
    }

    async fn item_texts(&self, list: &auri_ax::ItemList, places: &[i32]) -> Vec<Option<String>> {
        self.item_texts_of(list, places)
    }

    async fn item_has_keyboard(&self, list: &auri_ax::ItemList, place: Option<i32>) -> AxResult<bool> {
        self.item_has_the_keyboard(list, place)
    }

    async fn go_to_item(&self, list: &auri_ax::ItemList, place: i32) -> AxResult<auri_ax::Went> {
        self.item_gone_to(list, place)
    }

    async fn cell_of(&self, node: &NodeId, layout_tables: bool) -> AxResult<Option<auri_ax::Cell>> {
        let mut g = self.lock();
        if g.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        g.web.cells_asked.push(node.clone());
        // The innermost cell the object is, or is in.
        let mut cur = Some(node.clone());
        for _ in 0..64 {
            let Some(c) = cur else { break };
            // A cell of a table that is no table to the reader: the one around that table counts.
            if let Some(cell) = g.cells.iter().find(|cell| cell.node == c && (layout_tables || !g.web.layout.contains(&cell.table))) {
                // How a header sorts is what its object says.
                let sort = g.nodes.get(&cell.node).and_then(|n| n.snapshot.sort);
                return Ok(Some(auri_ax::Cell { sort, ..cell.clone() }));
            }
            cur = g.nodes.get(&c).and_then(|n| n.parent.clone());
        }
        Ok(None)
    }

    async fn cell_at(&self, table: &NodeId, row: i32, column: i32) -> AxResult<Option<NodeId>> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&table.app) {
            return Err(AxError::Unresponsive);
        }
        let covers = |c: &&auri_ax::Cell| {
            &c.table == table && (c.row..c.row + c.row_span).contains(&row) && (c.column..c.column + c.column_span).contains(&column)
        };
        // An object that is gone is no cell of the table any more.
        Ok(g.cells.iter().filter(|c| g.nodes.get(&c.node).is_some_and(|n| !n.gone)).find(covers).map(|c| c.node.clone()))
    }

    async fn table_size(&self, table: &NodeId) -> AxResult<(i32, i32)> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&table.app) {
            return Err(AxError::Unresponsive);
        }
        let of = g.cells.iter().filter(|c| &c.table == table);
        Ok((of.clone().map(|c| c.row + c.row_span).max().unwrap_or(0), of.map(|c| c.column + c.column_span).max().unwrap_or(0)))
    }

    async fn shown_table_size(&self, table: &NodeId) -> AxResult<(Option<i32>, Option<i32>)> {
        Ok(self.lock().shown_sizes.get(table).copied().unwrap_or((None, None)))
    }

    async fn activate(&self, node: &NodeId) -> AxResult<bool> {
        let mut g = self.lock();
        if g.inert.contains(node) && !g.web.clickable(node) {
            return Ok(false);
        }
        g.activated.push(node.clone());
        Ok(true)
    }

    async fn scroll_into_view(&self, node: &NodeId) -> AxResult<()> {
        self.lock().scrolled.push(node.clone());
        Ok(())
    }

    /// The names of the labels inside the dialog, in the order they were added.
    async fn dialog_text(&self, node: &NodeId) -> AxResult<String> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        let labels: Vec<String> = g
            .order
            .iter()
            .filter(|id| *id != node && g.inside(id, node))
            .filter_map(|id| g.nodes.get(id))
            .filter(|n| !n.gone && matches!(n.snapshot.role(), Role::Label | Role::Text) && !n.snapshot.states.contains(State::Focusable))
            .map(|n| n.snapshot.name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect();
        Ok(labels.join(" "))
    }

    async fn content_text(&self, node: &NodeId) -> AxResult<String> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        Ok(g.content.get(node).cloned().unwrap_or_default())
    }

    async fn active_window(&self) -> AxResult<Option<NodeId>> {
        Ok(self.lock().active_window.clone())
    }

    async fn holds_keyboard(&self, node: &NodeId) -> Option<bool> {
        self.lock().keyboard.get(&node.app).copied()
    }

    async fn application_name(&self, node: &NodeId) -> Option<String> {
        let g = self.lock();
        g.order.iter().filter(|k| k.app == node.app).find_map(|k| {
            let n = g.nodes.get(k)?;
            (n.snapshot.role == Some(Role::Application)).then(|| n.snapshot.name.clone())
        })
    }

    async fn outline(&self, node: &NodeId) -> AxResult<auri_ax::Outline> {
        let (outline, delay) = self.outline_of(node);
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        outline
    }

    async fn process(&self, _node: &NodeId) -> Option<u32> {
        Some(1)
    }

    async fn range_extents(&self, node: &NodeId, start: i32, end: i32) -> AxResult<auri_ax::Rect> {
        self.range_rect(node, start, end)
    }

    async fn character_extents(&self, node: &NodeId, offset: i32) -> AxResult<auri_ax::Rect> {
        self.character_rect(node, offset)
    }

    async fn offset_at_point(&self, node: &NodeId, x: i32, y: i32) -> AxResult<i32> {
        self.offset_at(node, x, y)
    }

    async fn pointer(&self, node: &NodeId, x: i32, y: i32, action: auri_ax::PointerAction) -> AxResult<bool> {
        self.point(node, x, y, action)
    }

    fn has_pointer(&self) -> bool {
        !self.lock().geometry.without_pointer
    }

    async fn desktop_size(&self) -> Option<(i32, i32)> {
        self.lock().geometry.desktop_size
    }

    async fn pointer_button(&self, button: auri_ax::PointerButton) -> AxResult<bool> {
        self.press_pointer(button)
    }

    async fn index_in_parent(&self, node: &NodeId) -> AxResult<usize> {
        self.children_of_parent(node).and_then(|(siblings, _)| siblings.iter().position(|s| s == node).ok_or(AxError::Gone))
    }

    async fn child_at(&self, node: &NodeId, index: usize) -> AxResult<Option<NodeId>> {
        Ok(self.all_children(node)?.get(index).cloned())
    }

    async fn child_count(&self, node: &NodeId) -> AxResult<usize> {
        Ok(self.all_children(node)?.len())
    }

    async fn screen_offset(&self, _node: &NodeId) -> AxResult<Option<(i32, i32)>> {
        Ok(self.screen_offset_of())
    }

    async fn window_at(&self, window: &auri_ax::ScreenWindow) -> AxResult<Option<(NodeId, (i32, i32))>> {
        Ok(self.window_at_of(window))
    }

    async fn pointed(&self, pointer: &auri_ax::PointerInWindow) -> AxResult<Option<auri_ax::Pointed>> {
        Ok(self.pointed_of(pointer))
    }

    async fn object_at(&self, root: &NodeId, x: i32, y: i32) -> AxResult<Option<NodeId>> {
        self.object_at_of(root, x, y)
    }

    async fn context_menu(&self, node: &NodeId) -> AxResult<bool> {
        self.open_menu(node)
    }

    async fn location(&self, node: &NodeId) -> AxResult<Option<auri_ax::Rect>> {
        self.location_of(node)
    }

    async fn piece_styles(&self, node: &NodeId) -> AxResult<Vec<auri_ax::StyleRun>> {
        self.styles_of(node)
    }

    async fn long_description(&self, node: &NodeId) -> AxResult<bool> {
        self.show_long_description(node)
    }

    async fn clicks(&self, node: &NodeId) -> AxResult<bool> {
        self.first_action_clicks(node)
    }

    async fn details_text(&self, node: &NodeId) -> AxResult<Option<String>> {
        self.details_of(node)
    }

    async fn language(&self, node: &NodeId) -> AxResult<Option<String>> {
        self.language_of(node)
    }

    async fn show_selection(&self, document: &NodeId, selected: Option<(&auri_ax::TextPlace, &auri_ax::TextPlace)>) -> AxResult<()> {
        self.selection_shown(document, selected)
    }

    async fn text_format(&self, node: &NodeId, offset: i32) -> AxResult<auri_ax::TextFormat> {
        self.format_of(node, offset)
    }

    async fn document_place(&self, document: &NodeId) -> AxResult<auri_ax::DocumentPlace> {
        self.place_of(document)
    }

    async fn selection_count(&self, node: &NodeId) -> AxResult<i64> {
        Ok(self.selection_of(node).map(|s| s.cells).unwrap_or(0))
    }

    async fn sheet_selection(&self, table: &NodeId) -> AxResult<auri_ax::SheetSelection> {
        self.selection_of(table)
    }

    async fn objects_in_text(&self, node: &NodeId) -> AxResult<Vec<auri_ax::Embedded>> {
        self.embedded_in(node)
    }

    fn key_pressed(&self) {
        self.lock().office.keys_told += 1;
    }

    fn watch_toggles(&self, node: Option<&NodeId>) {
        self.lock().office.toggles = node.map(|n| n.app.clone());
    }

    async fn comment_at(&self, node: &NodeId, _offset: i32) -> AxResult<Option<auri_ax::Comment>> {
        self.office_fact(node, Office::comments)
    }

    async fn paragraphs_from(&self, paragraph: &NodeId, forward: bool, most: usize) -> AxResult<Vec<NodeId>> {
        self.flow_from(paragraph, forward, most)
    }

    async fn text_marks(&self, paragraph: &NodeId, target: Target) -> AxResult<Vec<auri_ax::TextMark>> {
        self.marks_of(paragraph, target)
    }

    async fn floating_pictures(&self, _document: &NodeId) -> AxResult<Vec<auri_ax::Floating>> {
        Ok(self.floating_shown())
    }

    async fn show_paragraph(&self, paragraph: &NodeId) -> AxResult<bool> {
        self.show(paragraph)
    }

    async fn spelling_error(&self, dialog: &NodeId) -> AxResult<Option<auri_ax::SpellingError>> {
        self.office_fact(dialog, Office::spelling)
    }

    async fn input_line(&self, window: &NodeId) -> AxResult<Option<auri_ax::InputLine>> {
        self.office_fact(window, Office::input_lines)
    }

    async fn caret_holder(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        self.office_fact(root, Office::caret_holders)
    }

    async fn sheet_cursor(&self, _window: &NodeId, table: &NodeId) -> AxResult<Option<NodeId>> {
        self.office_fact(table, Office::cursors)
    }

    async fn inner_text(&self, node: &NodeId) -> AxResult<String> {
        match self.office_fact(node, Office::inner_texts)? {
            Some(text) => Ok(text),
            None => self.content_text(node).await,
        }
    }
}
