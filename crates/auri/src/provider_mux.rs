//! What Auri reads, from the two places it is told about: the accessibility
//! bus, and the hosts of Windows programs under Wine (`wine_access.rs`). A
//! node says where it is from; each question goes there. Of a Windows
//! program the controls are read (NVDA's of Windows' own controls), and
//! the documents of browsers' pages from a copy of each (`wine_pieces.rs`);
//! what they do not offer gets what an application that does not offer it
//! gives.

use crate::wine_access::{is_wine, WineAccess};
use auri_atspi::lock::LockScreen;
use auri_atspi::AtspiProvider;
use auri_ax::{
    AxError, AxResult, Cell, Comment, DocumentPlace, Embedded, Floating, InputLine, ItemList, NodeId, Outline, PieceText, PointerAction, PointerButton, Provider, Rect,
    Role, ScreenWindow, SheetSelection, Snapshot, SpellingError, StyleRun, Target, TextFormat, TextMark, TextPlace, TextSpan, TextState, TextUnit, Went,
};
use std::sync::Arc;

pub struct Mux {
    bus: Arc<AtspiProvider>,
    wine: Arc<WineAccess>,
    lock: Arc<LockScreen>,
}

impl Mux {
    pub fn new(bus: Arc<AtspiProvider>, wine: Arc<WineAccess>) -> Mux {
        let lock = bus.lock_screen();
        wine.below(lock.clone());
        Mux { bus, wine, lock }
    }

    /// The lock screen whose being up withholds what is below it.
    pub(crate) fn lock_screen(&self) -> Arc<LockScreen> {
        self.lock.clone()
    }

    /// Put the pointer on a point of the screen, and click there when asked to.
    pub(crate) async fn pointer_on_screen(&self, x: i32, y: i32, action: auri_ax::PointerAction) -> AxResult<bool> {
        self.bus.pointer_on_screen(x, y, action).await
    }

    /// The node a watch is for, on the bus: a Windows program's is none (what was watched stops).
    fn on_bus(node: Option<&NodeId>) -> Option<&NodeId> {
        node.filter(|n| !is_wine(n))
    }
}

/// Ask the bus, or answer for a Windows program's node with `wine`.
macro_rules! route {
    ($node:expr, $bus:expr, $wine:expr) => {
        if is_wine($node) {
            $wine
        } else {
            $bus.await
        }
    };
}

impl Provider for Mux {
    async fn snapshot(&self, node: &NodeId) -> AxResult<Snapshot> {
        if is_wine(node) {
            // An object of a document's copy the host has no name of its own for is read from the copy.
            if crate::wine_access::parts(node).is_some_and(|p| p.2 == 0) {
                if let Some(kept) = self.wine.copied_snapshot(node).await {
                    return Ok(kept);
                }
            }
        }
        route!(node, self.bus.snapshot(node), self.wine.snapshot(node).await)
    }

    async fn ancestors(&self, node: &NodeId) -> AxResult<Vec<Snapshot>> {
        if !is_wine(node) {
            return self.bus.ancestors(node).await;
        }
        let first = self.wine.parent(node).await?;
        self.wine.ancestors(node, first).await
    }

    async fn ancestors_of(&self, subject: &Snapshot) -> AxResult<Vec<Snapshot>> {
        route!(subject.id(), self.bus.ancestors_of(subject), self.wine.ancestors(subject.id(), subject.parent.clone()).await)
    }

    async fn focused_within(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        route!(root, self.bus.focused_within(root), self.wine.focused_within(root).await)
    }

    async fn find_role(&self, root: &NodeId, role: Role) -> AxResult<Option<NodeId>> {
        route!(root, self.bus.find_role(root, role), self.wine.find_role(root, role).await)
    }

    async fn content_text(&self, node: &NodeId) -> AxResult<String> {
        route!(node, self.bus.content_text(node), self.wine.dialog_text(node).await)
    }

    async fn dialog_text(&self, node: &NodeId) -> AxResult<String> {
        route!(node, self.bus.dialog_text(node), self.wine.dialog_text(node).await)
    }

    async fn find_all(&self, document: &NodeId, target: Target) -> AxResult<Vec<NodeId>> {
        route!(document, self.bus.find_all(document, target), self.wine.find_all(document, target).await)
    }

    async fn find_likely(&self, document: &NodeId, target: Target) -> AxResult<Option<Vec<NodeId>>> {
        route!(document, self.bus.find_likely(document, target), Ok(None))
    }

    async fn is_of_kind(&self, node: &NodeId, target: Target) -> AxResult<bool> {
        route!(node, self.bus.is_of_kind(node, target), Ok(true))
    }

    async fn position(&self, node: &NodeId, document: &NodeId) -> AxResult<Vec<i32>> {
        route!(node, self.bus.position(node, document), self.wine.position(node, document).await)
    }

    async fn at_position(&self, document: &NodeId, position: &[i32]) -> AxResult<NodeId> {
        route!(document, self.bus.at_position(document, position), self.wine.at_position(document, position).await)
    }

    async fn document_url(&self, document: &NodeId) -> AxResult<Option<String>> {
        route!(document, self.bus.document_url(document), self.wine.document_url(document).await)
    }

    async fn link_target(&self, node: &NodeId) -> AxResult<Option<String>> {
        route!(node, self.bus.link_target(node), self.wine.link_target(node).await)
    }

    fn refresh_document(&self, document: &NodeId) {
        if is_wine(document) {
            self.wine.pages.drop_copy(document);
        } else {
            self.bus.refresh_document(document);
        }
    }

    async fn step(&self, document: &NodeId, from: &NodeId, forward: bool) -> AxResult<Option<NodeId>> {
        route!(document, self.bus.step(document, from, forward), self.wine.step(document, from, forward).await)
    }

    async fn step_past(&self, document: &NodeId, node: &NodeId) -> AxResult<Option<NodeId>> {
        route!(document, self.bus.step_past(document, node), self.wine.step_past(document, node).await)
    }

    async fn reading_text(&self, node: &NodeId) -> AxResult<String> {
        route!(node, self.bus.reading_text(node), self.wine.reading_text(node).await)
    }

    async fn piece_of(&self, document: &NodeId, node: &NodeId) -> AxResult<(NodeId, bool)> {
        route!(document, self.bus.piece_of(document, node), self.wine.piece_of(document, node).await)
    }

    async fn piece_text(&self, node: &NodeId) -> AxResult<PieceText> {
        route!(node, self.bus.piece_text(node), self.wine.piece_text(node).await)
    }

    async fn piece_text_with_languages(&self, node: &NodeId) -> AxResult<PieceText> {
        route!(node, self.bus.piece_text_with_languages(node), self.wine.piece_text(node).await)
    }

    async fn grab_focus(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.bus.grab_focus(node), self.wine.grab_focus(node).await)
    }

    async fn offered_actions(&self, notification: &NodeId) -> AxResult<Vec<(NodeId, String)>> {
        route!(notification, self.bus.offered_actions(notification), Ok(Vec::new()))
    }

    async fn press_offered(&self, action: &NodeId) -> AxResult<auri_ax::Pressed> {
        route!(action, self.bus.press_offered(action), Err(AxError::NotSupported))
    }

    async fn item_list(&self, item: &NodeId) -> AxResult<Option<ItemList>> {
        route!(item, self.bus.item_list(item), Ok(None))
    }

    async fn item_texts(&self, list: &ItemList, places: &[i32]) -> Vec<Option<String>> {
        self.bus.item_texts(list, places).await
    }

    async fn item_has_keyboard(&self, list: &ItemList, place: Option<i32>) -> AxResult<bool> {
        self.bus.item_has_keyboard(list, place).await
    }

    async fn go_to_item(&self, list: &ItemList, place: i32) -> AxResult<Went> {
        self.bus.go_to_item(list, place).await
    }

    async fn cell_of(&self, node: &NodeId, layout_tables: bool) -> AxResult<Option<Cell>> {
        route!(node, self.bus.cell_of(node, layout_tables), self.wine.cell_of(node, layout_tables).await)
    }

    async fn cell_at(&self, table: &NodeId, row: i32, column: i32) -> AxResult<Option<NodeId>> {
        route!(table, self.bus.cell_at(table, row, column), self.wine.cell_at(table, row, column).await)
    }

    async fn table_size(&self, table: &NodeId) -> AxResult<(i32, i32)> {
        route!(table, self.bus.table_size(table), self.wine.table_size(table).await)
    }

    async fn shown_table_size(&self, table: &NodeId) -> AxResult<(Option<i32>, Option<i32>)> {
        route!(table, self.bus.shown_table_size(table), Ok((None, None)))
    }

    async fn activate(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.bus.activate(node), self.wine.activate(node).await)
    }

    async fn scroll_into_view(&self, node: &NodeId) -> AxResult<()> {
        route!(node, self.bus.scroll_into_view(node), Ok(()))
    }

    async fn active_window(&self) -> AxResult<Option<NodeId>> {
        // The bus's answer first: what a Wine host says of its own window in front is only for when it has none.
        match self.bus.active_window().await? {
            Some(active) => Ok(Some(active)),
            None => Ok(self.wine.front()),
        }
    }

    async fn active_window_on_bus(&self) -> AxResult<Option<NodeId>> {
        self.bus.active_window().await
    }

    async fn holds_keyboard(&self, node: &NodeId) -> Option<bool> {
        let front = crate::x11_windows::front();
        if is_wine(node) {
            return crate::x11_windows::holds_keyboard(front.as_ref(), |pid| self.wine.serves(pid));
        }
        let process = match front {
            Some(_) => self.bus.process_of_application(&node.app).await,
            None => None,
        };
        crate::x11_windows::holds_keyboard(front.as_ref(), |pid| Some(pid) == process)
    }

    fn watch_typing(&self, on: bool) {
        self.bus.watch_typing(on);
    }

    fn key_pressed(&self) {
        self.bus.key_pressed();
    }

    async fn application_name(&self, node: &NodeId) -> Option<String> {
        route!(node, self.bus.application_name(node), self.wine.program(node).await)
    }

    async fn text_state(&self, node: &NodeId) -> AxResult<TextState> {
        route!(node, self.bus.text_state(node), self.wine.text_state(node).await)
    }

    async fn text_unit(&self, node: &NodeId, offset: i32, unit: TextUnit) -> AxResult<TextSpan> {
        route!(node, self.bus.text_unit(node, offset, unit), self.wine.text_unit(node, offset, unit).await)
    }

    async fn text_range(&self, node: &NodeId, start: i32, end: i32) -> AxResult<String> {
        route!(node, self.bus.text_range(node, start, end), self.wine.text_range(node, start, end).await)
    }

    async fn set_caret(&self, node: &NodeId, offset: i32) -> AxResult<()> {
        route!(node, self.bus.set_caret(node, offset), self.wine.set_caret(node, offset).await)
    }

    async fn select_text(&self, node: &NodeId, start: i32, end: i32) -> AxResult<()> {
        route!(node, self.bus.select_text(node, start, end), Err(AxError::NotSupported))
    }

    async fn insert_text(&self, node: &NodeId, offset: i32, text: &str) -> AxResult<bool> {
        route!(node, self.bus.insert_text(node, offset, text), self.wine.insert_text(node, offset, text).await)
    }

    async fn delete_text(&self, node: &NodeId, start: i32, end: i32) -> AxResult<bool> {
        route!(node, self.bus.delete_text(node, start, end), Ok(false))
    }

    fn watch_text(&self, node: Option<&NodeId>) {
        self.bus.watch_text(Self::on_bus(node));
    }

    fn expect_text(&self, node: &NodeId) {
        if !is_wine(node) {
            self.bus.expect_text(node);
        }
    }

    fn watch_changes(&self, node: Option<&NodeId>) {
        self.bus.watch_changes(Self::on_bus(node));
    }

    fn watch_window(&self, window: Option<&NodeId>) {
        // A window of the bus came to the front: a Windows program's no longer is. None watched
        // says nothing of it: a Windows program's window that has the focus itself has no window
        // above it either (what is in front is followed by the bus's and the X server's word).
        if window.is_some_and(|w| !is_wine(w)) {
            self.wine.other_in_front();
        }
        self.bus.watch_window(Self::on_bus(window));
    }

    fn watch_document(&self, document: Option<&NodeId>) {
        self.bus.watch_document(Self::on_bus(document));
    }

    async fn selected_child(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        route!(node, self.bus.selected_child(node), self.wine.focused_item(node).await)
    }

    async fn details(&self, subject: Snapshot) -> Snapshot {
        if is_wine(subject.id()) {
            subject
        } else {
            self.bus.details(subject).await
        }
    }

    async fn selected_row(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        route!(node, self.bus.selected_row(node), self.wine.focused_item(node).await)
    }

    async fn outline(&self, node: &NodeId) -> AxResult<Outline> {
        route!(node, self.bus.outline(node), self.wine.outline(node).await)
    }

    async fn range_extents(&self, node: &NodeId, start: i32, end: i32) -> AxResult<Rect> {
        route!(node, self.bus.range_extents(node, start, end), self.wine.range_extents(node, start, end).await)
    }

    async fn character_extents(&self, node: &NodeId, offset: i32) -> AxResult<Rect> {
        route!(node, self.bus.character_extents(node, offset), self.wine.character_extents(node, offset).await)
    }

    async fn place_extents(&self, place: &TextPlace) -> AxResult<(NodeId, Rect)> {
        route!(&place.piece, self.bus.place_extents(place), Err(AxError::NotSupported))
    }

    async fn offset_at_point(&self, node: &NodeId, x: i32, y: i32) -> AxResult<i32> {
        route!(node, self.bus.offset_at_point(node, x, y), self.wine.offset_at_point(node, x, y).await)
    }

    async fn pointer(&self, node: &NodeId, x: i32, y: i32, action: PointerAction) -> AxResult<bool> {
        // A Windows program's places are the screen's own, or its virtual desktop's.
        route!(node, self.bus.pointer(node, x, y, action), {
            let (dx, dy) = self.wine.screen_corner(node).await;
            self.bus.pointer_on_screen(x + dx, y + dy, action).await
        })
    }

    fn has_pointer(&self) -> bool {
        self.bus.has_pointer()
    }

    async fn desktop_size(&self) -> Option<(i32, i32)> {
        self.bus.desktop_size().await
    }

    async fn pointer_button(&self, button: PointerButton) -> AxResult<bool> {
        self.bus.pointer_button(button).await
    }

    async fn stretch_styles(&self, node: &NodeId, stretches: &[(i32, i32)]) -> AxResult<Vec<Vec<auri_ax::StyleRun>>> {
        route!(node, self.bus.stretch_styles(node, stretches), Err(AxError::NotSupported))
    }

    async fn process(&self, node: &NodeId) -> Option<u32> {
        if is_wine(node) {
            None
        } else {
            self.bus.process(node).await
        }
    }

    async fn screen_offset(&self, node: &NodeId) -> AxResult<Option<(i32, i32)>> {
        // Windows says where things are on the screen, or on its virtual desktop.
        route!(node, self.bus.screen_offset(node), Ok(Some(self.wine.screen_corner(node).await)))
    }

    async fn window_at(&self, window: &ScreenWindow) -> AxResult<Option<(NodeId, (i32, i32))>> {
        // A window Wine shows a Windows program's in is read through its host.
        if let Some(found) = self.wine.window_at(window).await? {
            return Ok(Some(found));
        }
        self.bus.window_at(window).await
    }

    async fn pointed(&self, pointer: &auri_ax::PointerInWindow) -> AxResult<Option<auri_ax::Pointed>> {
        self.bus.pointed(pointer).await
    }

    async fn object_at(&self, root: &NodeId, x: i32, y: i32) -> AxResult<Option<NodeId>> {
        route!(root, self.bus.object_at(root, x, y), self.wine.object_at(root, x, y).await)
    }

    async fn index_in_parent(&self, node: &NodeId) -> AxResult<usize> {
        if !is_wine(node) {
            return self.bus.index_in_parent(node).await;
        }
        let parent = self.wine.parent(node).await?.ok_or(AxError::NotSupported)?;
        self.wine.children(&parent).await?.iter().position(|c| c == node).ok_or(AxError::Gone)
    }

    async fn child_at(&self, node: &NodeId, index: usize) -> AxResult<Option<NodeId>> {
        route!(node, self.bus.child_at(node, index), Ok(self.wine.children(node).await?.into_iter().nth(index)))
    }

    async fn child_count(&self, node: &NodeId) -> AxResult<usize> {
        route!(node, self.bus.child_count(node), Ok(self.wine.children(node).await?.len()))
    }

    async fn context_menu(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.bus.context_menu(node), Ok(false))
    }

    async fn location(&self, node: &NodeId) -> AxResult<Option<Rect>> {
        route!(node, self.bus.location(node), self.wine.location(node).await)
    }

    async fn piece_styles(&self, node: &NodeId) -> AxResult<Vec<StyleRun>> {
        route!(node, self.bus.piece_styles(node), Err(AxError::NotSupported))
    }

    async fn long_description(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.bus.long_description(node), Ok(false))
    }

    async fn details_text(&self, node: &NodeId) -> AxResult<Option<String>> {
        route!(node, self.bus.details_text(node), Ok(None))
    }

    async fn clicks(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.bus.clicks(node), Ok(false))
    }

    async fn language(&self, node: &NodeId) -> AxResult<Option<String>> {
        route!(node, self.bus.language(node), Ok(None))
    }

    async fn show_selection(&self, document: &NodeId, selected: Option<(&TextPlace, &TextPlace)>) -> AxResult<()> {
        route!(document, self.bus.show_selection(document, selected), Ok(()))
    }

    async fn text_format(&self, node: &NodeId, offset: i32) -> AxResult<TextFormat> {
        route!(node, self.bus.text_format(node, offset), self.wine.text_format(node, offset).await)
    }

    async fn place_format(&self, place: &TextPlace) -> AxResult<TextFormat> {
        route!(&place.piece, self.bus.place_format(place), Err(AxError::NotSupported))
    }

    async fn document_place(&self, document: &NodeId) -> AxResult<DocumentPlace> {
        route!(document, self.bus.document_place(document), Err(AxError::NotSupported))
    }

    async fn selection_count(&self, node: &NodeId) -> AxResult<i64> {
        route!(node, self.bus.selection_count(node), Ok(0))
    }

    async fn sheet_selection(&self, table: &NodeId) -> AxResult<SheetSelection> {
        route!(table, self.bus.sheet_selection(table), Err(AxError::NotSupported))
    }

    async fn input_line(&self, window: &NodeId) -> AxResult<Option<InputLine>> {
        route!(window, self.bus.input_line(window), Ok(None))
    }

    async fn sheet_cursor(&self, window: &NodeId, table: &NodeId) -> AxResult<Option<NodeId>> {
        route!(window, self.bus.sheet_cursor(window, table), Ok(None))
    }

    async fn slide_place(&self, document: &NodeId) -> AxResult<DocumentPlace> {
        route!(document, self.bus.slide_place(document), Err(AxError::NotSupported))
    }

    async fn comment_at(&self, node: &NodeId, offset: i32) -> AxResult<Option<Comment>> {
        route!(node, self.bus.comment_at(node, offset), Ok(None))
    }

    async fn spelling_error(&self, dialog: &NodeId) -> AxResult<Option<SpellingError>> {
        route!(dialog, self.bus.spelling_error(dialog), Ok(None))
    }

    async fn inner_text(&self, node: &NodeId) -> AxResult<String> {
        route!(node, self.bus.inner_text(node), self.wine.dialog_text(node).await)
    }

    async fn caret_holder(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        route!(root, self.bus.caret_holder(root), Ok(None))
    }

    async fn objects_in_text(&self, node: &NodeId) -> AxResult<Vec<Embedded>> {
        route!(node, self.bus.objects_in_text(node), Ok(Vec::new()))
    }

    async fn paragraphs_from(&self, paragraph: &NodeId, forward: bool, most: usize) -> AxResult<Vec<NodeId>> {
        route!(paragraph, self.bus.paragraphs_from(paragraph, forward, most), Err(AxError::NotSupported))
    }

    async fn text_marks(&self, paragraph: &NodeId, target: Target) -> AxResult<Vec<TextMark>> {
        route!(paragraph, self.bus.text_marks(paragraph, target), Err(AxError::NotSupported))
    }

    async fn floating_pictures(&self, document: &NodeId) -> AxResult<Vec<Floating>> {
        route!(document, self.bus.floating_pictures(document), Ok(Vec::new()))
    }

    async fn show_paragraph(&self, paragraph: &NodeId) -> AxResult<bool> {
        route!(paragraph, self.bus.show_paragraph(paragraph), Ok(false))
    }

    fn watch_toggles(&self, node: Option<&NodeId>) {
        self.bus.watch_toggles(Self::on_bus(node));
    }

    async fn withheld(&self, node: &NodeId) -> bool {
        // Below a lock screen, every Windows program is.
        route!(node, self.bus.withheld(node), self.lock.is_up())
    }
}

#[cfg(test)]
mod tests {
    /// A method with a body of its own in the trait is easily forgotten in one of the two: every program would then get
    /// that body's answer, "not supported".
    #[test]
    fn every_question_of_a_provider_is_handed_on_to_where_the_object_is() {
        let of = |source: &str, indented: &str| -> Vec<String> {
            let names = source.lines().filter_map(|line| line.strip_prefix(indented)?.split_once('(').map(|(name, _)| name.to_string()));
            names.map(|name| name.split('<').next().unwrap_or_default().to_string()).collect()
        };
        let asked = of(include_str!("../../auri-ax/src/provider.rs"), "    fn ");
        assert!(asked.len() > 80, "the trait was read: {}", asked.len());
        for (name, source) in [("the Wine link", include_str!("provider_mux.rs")), ("the Java link", include_str!("java_provider.rs"))] {
            let handed_on = [of(source, "    fn "), of(source, "    async fn ")].concat();
            let missing: Vec<&String> = asked.iter().filter(|name| !handed_on.contains(name)).collect();
            assert!(missing.is_empty(), "{name} does not hand on {missing:?}");
        }
    }
}
