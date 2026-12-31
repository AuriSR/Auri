//! What Auri reads, from every place it is told about: Java programs read
//! through Auri's agent in them (`java_access.rs`), and everything else
//! (`provider_mux.rs`: the accessibility bus, and Windows programs under
//! Wine). A node says where it is from; each question goes there.
//!
//! A Java program has no documents as a browser has pages: what browse mode
//! asks of one gets what an application that does not offer it gives.

use crate::java_access::JavaAccess;
use crate::java_wire::{is_java, Watched};
use crate::provider_mux::Mux;
use crate::wine_access::WineAccess;
use auri_ax::{
    AxError, AxResult, Cell, Comment, DocumentPlace, Embedded, Floating, InputLine, ItemList, NodeId, Outline, PieceText, PointerAction, PointerButton, Pressed, Provider, Rect,
    Role, ScreenWindow, SheetSelection, Snapshot, SpellingError, StyleRun, Target, TextFormat, TextMark, TextPlace, TextSpan, TextState, TextUnit, Went,
};
use std::sync::Arc;

pub struct Sources {
    rest: Mux,
    java: Arc<JavaAccess>,
    wine: Arc<WineAccess>,
}

impl Sources {
    pub fn new(rest: Mux, java: Arc<JavaAccess>, wine: Arc<WineAccess>) -> Sources {
        java.below(rest.lock_screen());
        Sources { rest, java, wine }
    }

    /// The node a watch is for, when it is not a Java program's.
    fn of_rest(node: Option<&NodeId>) -> Option<&NodeId> {
        node.filter(|n| !is_java(n))
    }

    /// The node a watch is for, when it is a Java program's.
    fn of_java(node: Option<&NodeId>) -> Option<&NodeId> {
        node.filter(|n| is_java(n))
    }
}

/// Ask the rest, or answer for a Java program's node with `java`.
macro_rules! route {
    ($node:expr, $rest:expr, $java:expr) => {
        if is_java($node) {
            $java
        } else {
            $rest.await
        }
    };
}

impl Provider for Sources {
    async fn snapshot(&self, node: &NodeId) -> AxResult<Snapshot> {
        route!(node, self.rest.snapshot(node), self.java.snapshot(node).await)
    }

    async fn ancestors(&self, node: &NodeId) -> AxResult<Vec<Snapshot>> {
        route!(node, self.rest.ancestors(node), self.java.ancestors(node).await)
    }

    async fn ancestors_of(&self, subject: &Snapshot) -> AxResult<Vec<Snapshot>> {
        route!(subject.id(), self.rest.ancestors_of(subject), self.java.ancestors(subject.id()).await)
    }

    async fn focused_within(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        route!(root, self.rest.focused_within(root), self.java.focused_within(root).await)
    }

    async fn find_role(&self, root: &NodeId, role: Role) -> AxResult<Option<NodeId>> {
        route!(root, self.rest.find_role(root, role), self.java.find_role(root, role).await)
    }

    async fn content_text(&self, node: &NodeId) -> AxResult<String> {
        route!(node, self.rest.content_text(node), self.java.content_text(node).await)
    }

    async fn dialog_text(&self, node: &NodeId) -> AxResult<String> {
        route!(node, self.rest.dialog_text(node), self.java.dialog_text(node).await)
    }

    async fn find_all(&self, document: &NodeId, target: Target) -> AxResult<Vec<NodeId>> {
        route!(document, self.rest.find_all(document, target), Err(AxError::NotSupported))
    }

    async fn find_likely(&self, document: &NodeId, target: Target) -> AxResult<Option<Vec<NodeId>>> {
        route!(document, self.rest.find_likely(document, target), Ok(None))
    }

    async fn is_of_kind(&self, node: &NodeId, target: Target) -> AxResult<bool> {
        route!(node, self.rest.is_of_kind(node, target), Ok(true))
    }

    async fn position(&self, node: &NodeId, document: &NodeId) -> AxResult<Vec<i32>> {
        route!(node, self.rest.position(node, document), Err(AxError::NotSupported))
    }

    async fn at_position(&self, document: &NodeId, position: &[i32]) -> AxResult<NodeId> {
        route!(document, self.rest.at_position(document, position), Err(AxError::NotSupported))
    }

    async fn document_url(&self, document: &NodeId) -> AxResult<Option<String>> {
        route!(document, self.rest.document_url(document), Ok(None))
    }

    async fn link_target(&self, node: &NodeId) -> AxResult<Option<String>> {
        route!(node, self.rest.link_target(node), Ok(None))
    }

    fn refresh_document(&self, document: &NodeId) {
        if !is_java(document) {
            self.rest.refresh_document(document);
        }
    }

    async fn step(&self, document: &NodeId, from: &NodeId, forward: bool) -> AxResult<Option<NodeId>> {
        route!(document, self.rest.step(document, from, forward), Err(AxError::NotSupported))
    }

    async fn step_past(&self, document: &NodeId, node: &NodeId) -> AxResult<Option<NodeId>> {
        route!(document, self.rest.step_past(document, node), Err(AxError::NotSupported))
    }

    async fn reading_text(&self, node: &NodeId) -> AxResult<String> {
        route!(node, self.rest.reading_text(node), Err(AxError::NotSupported))
    }

    async fn piece_of(&self, document: &NodeId, node: &NodeId) -> AxResult<(NodeId, bool)> {
        route!(document, self.rest.piece_of(document, node), Err(AxError::NotSupported))
    }

    async fn piece_text(&self, node: &NodeId) -> AxResult<PieceText> {
        route!(node, self.rest.piece_text(node), Err(AxError::NotSupported))
    }

    async fn piece_text_with_languages(&self, node: &NodeId) -> AxResult<PieceText> {
        route!(node, self.rest.piece_text_with_languages(node), Err(AxError::NotSupported))
    }

    async fn grab_focus(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.rest.grab_focus(node), self.java.grab_focus(node).await)
    }

    async fn offered_actions(&self, notification: &NodeId) -> AxResult<Vec<(NodeId, String)>> {
        route!(notification, self.rest.offered_actions(notification), Ok(Vec::new()))
    }

    async fn press_offered(&self, action: &NodeId) -> AxResult<Pressed> {
        route!(action, self.rest.press_offered(action), Err(AxError::NotSupported))
    }

    // The lists of Swing go to an item by its first letters themselves.
    async fn item_list(&self, item: &NodeId) -> AxResult<Option<ItemList>> {
        route!(item, self.rest.item_list(item), Ok(None))
    }

    async fn item_texts(&self, list: &ItemList, places: &[i32]) -> Vec<Option<String>> {
        self.rest.item_texts(list, places).await
    }

    async fn item_has_keyboard(&self, list: &ItemList, place: Option<i32>) -> AxResult<bool> {
        self.rest.item_has_keyboard(list, place).await
    }

    async fn go_to_item(&self, list: &ItemList, place: i32) -> AxResult<Went> {
        self.rest.go_to_item(list, place).await
    }

    async fn cell_of(&self, node: &NodeId, layout_tables: bool) -> AxResult<Option<Cell>> {
        route!(node, self.rest.cell_of(node, layout_tables), self.java.cell_of(node).await)
    }

    async fn cell_at(&self, table: &NodeId, row: i32, column: i32) -> AxResult<Option<NodeId>> {
        route!(table, self.rest.cell_at(table, row, column), self.java.cell_at(table, row, column).await)
    }

    async fn table_size(&self, table: &NodeId) -> AxResult<(i32, i32)> {
        route!(table, self.rest.table_size(table), self.java.table_size(table).await)
    }

    async fn shown_table_size(&self, table: &NodeId) -> AxResult<(Option<i32>, Option<i32>)> {
        route!(table, self.rest.shown_table_size(table), Ok((None, None)))
    }

    async fn activate(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.rest.activate(node), self.java.activate(node).await)
    }

    async fn scroll_into_view(&self, node: &NodeId) -> AxResult<()> {
        route!(node, self.rest.scroll_into_view(node), self.java.scroll_into_view(node).await)
    }

    async fn active_window(&self) -> AxResult<Option<NodeId>> {
        // The bus's answer, then a Windows program's window (told in front after a Java program's, or the Java
        // one would have been let go): what a program read through a bridge says of itself is only for when
        // the bus names no window.
        match self.rest.active_window().await? {
            Some(active) => Ok(Some(active)),
            None => Ok(self.java.front()),
        }
    }

    async fn active_window_on_bus(&self) -> AxResult<Option<NodeId>> {
        self.rest.active_window_on_bus().await
    }

    async fn holds_keyboard(&self, node: &NodeId) -> Option<bool> {
        match crate::java_wire::link_of(node) {
            Some(link) => crate::x11_windows::holds_keyboard(crate::x11_windows::front().as_ref(), |pid| self.java.link_serving(pid) == Some(link)),
            None => self.rest.holds_keyboard(node).await,
        }
    }

    fn watch_typing(&self, on: bool) {
        self.rest.watch_typing(on);
    }

    fn key_pressed(&self) {
        self.rest.key_pressed();
    }

    async fn application_name(&self, node: &NodeId) -> Option<String> {
        route!(
            node,
            self.rest.application_name(node),
            crate::java_wire::link_of(node).and_then(|l| self.java.program(l)).map(|p| p.name).filter(|n| !n.is_empty())
        )
    }

    async fn text_state(&self, node: &NodeId) -> AxResult<TextState> {
        route!(node, self.rest.text_state(node), self.java.text_state(node).await)
    }

    async fn text_unit(&self, node: &NodeId, offset: i32, unit: TextUnit) -> AxResult<TextSpan> {
        route!(node, self.rest.text_unit(node, offset, unit), self.java.text_unit(node, offset, unit).await)
    }

    async fn text_range(&self, node: &NodeId, start: i32, end: i32) -> AxResult<String> {
        route!(node, self.rest.text_range(node, start, end), self.java.text_range(node, start, end).await)
    }

    async fn set_caret(&self, node: &NodeId, offset: i32) -> AxResult<()> {
        route!(node, self.rest.set_caret(node, offset), self.java.set_caret(node, offset).await)
    }

    async fn select_text(&self, node: &NodeId, start: i32, end: i32) -> AxResult<()> {
        route!(node, self.rest.select_text(node, start, end), Err(AxError::NotSupported))
    }

    async fn insert_text(&self, node: &NodeId, offset: i32, text: &str) -> AxResult<bool> {
        route!(node, self.rest.insert_text(node, offset, text), self.java.insert_text(node, offset, text).await)
    }

    async fn delete_text(&self, node: &NodeId, start: i32, end: i32) -> AxResult<bool> {
        route!(node, self.rest.delete_text(node, start, end), Ok(false))
    }

    fn watch_text(&self, node: Option<&NodeId>) {
        self.java.watch(Watched::Text, Self::of_java(node));
        self.rest.watch_text(Self::of_rest(node));
    }

    fn expect_text(&self, node: &NodeId) {
        if !is_java(node) {
            self.rest.expect_text(node);
        }
    }

    fn watch_changes(&self, node: Option<&NodeId>) {
        self.java.watch(Watched::Changes, Self::of_java(node));
        self.rest.watch_changes(Self::of_rest(node));
    }

    fn watch_window(&self, window: Option<&NodeId>) {
        match window {
            // A Java program's window is in front: a Windows program's no longer is.
            Some(window) if is_java(window) => {
                self.wine.other_in_front();
                self.rest.watch_window(None);
            }
            // Another's is: a Java program's no longer.
            Some(_) => {
                self.java.other_in_front();
                self.rest.watch_window(window);
            }
            None => self.rest.watch_window(None),
        }
    }

    fn watch_document(&self, document: Option<&NodeId>) {
        self.rest.watch_document(Self::of_rest(document));
    }

    async fn selected_child(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        route!(node, self.rest.selected_child(node), self.java.selected_item(node).await)
    }

    async fn details(&self, subject: Snapshot) -> Snapshot {
        // The agent says everything of an object at once.
        if is_java(subject.id()) {
            subject
        } else {
            self.rest.details(subject).await
        }
    }

    async fn selected_row(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        route!(node, self.rest.selected_row(node), self.java.selected_item(node).await)
    }

    async fn outline(&self, node: &NodeId) -> AxResult<Outline> {
        route!(node, self.rest.outline(node), self.java.outline(node).await)
    }

    async fn range_extents(&self, node: &NodeId, start: i32, end: i32) -> AxResult<Rect> {
        route!(node, self.rest.range_extents(node, start, end), self.java.range_extents(node, start, end).await)
    }

    async fn character_extents(&self, node: &NodeId, offset: i32) -> AxResult<Rect> {
        route!(node, self.rest.character_extents(node, offset), self.java.character_extents(node, offset).await)
    }

    async fn place_extents(&self, place: &TextPlace) -> AxResult<(NodeId, Rect)> {
        route!(&place.piece, self.rest.place_extents(place), Err(AxError::NotSupported))
    }

    async fn offset_at_point(&self, node: &NodeId, x: i32, y: i32) -> AxResult<i32> {
        route!(node, self.rest.offset_at_point(node, x, y), self.java.offset_at_point(node, x, y).await)
    }

    async fn pointer(&self, node: &NodeId, x: i32, y: i32, action: PointerAction) -> AxResult<bool> {
        route!(node, self.rest.pointer(node, x, y, action), {
            // The agent says where its window is on the screen.
            match self.java.screen_offset(node).await? {
                Some((dx, dy)) => self.rest.pointer_on_screen(x + dx, y + dy, action).await,
                None => Ok(false),
            }
        })
    }

    fn has_pointer(&self) -> bool {
        self.rest.has_pointer()
    }

    async fn desktop_size(&self) -> Option<(i32, i32)> {
        self.rest.desktop_size().await
    }

    async fn pointer_button(&self, button: PointerButton) -> AxResult<bool> {
        self.rest.pointer_button(button).await
    }

    async fn stretch_styles(&self, node: &NodeId, stretches: &[(i32, i32)]) -> AxResult<Vec<Vec<auri_ax::StyleRun>>> {
        route!(node, self.rest.stretch_styles(node, stretches), Err(AxError::NotSupported))
    }

    async fn process(&self, node: &NodeId) -> Option<u32> {
        if is_java(node) {
            None
        } else {
            self.rest.process(node).await
        }
    }

    async fn screen_offset(&self, node: &NodeId) -> AxResult<Option<(i32, i32)>> {
        route!(node, self.rest.screen_offset(node), self.java.screen_offset(node).await)
    }

    async fn window_at(&self, window: &ScreenWindow) -> AxResult<Option<(NodeId, (i32, i32))>> {
        // A window of a Java program that is linked is read through its agent.
        if let Some(found) = self.java.window_at(window).await? {
            return Ok(Some(found));
        }
        self.rest.window_at(window).await
    }

    async fn pointed(&self, pointer: &auri_ax::PointerInWindow) -> AxResult<Option<auri_ax::Pointed>> {
        self.rest.pointed(pointer).await
    }

    async fn object_at(&self, root: &NodeId, x: i32, y: i32) -> AxResult<Option<NodeId>> {
        route!(root, self.rest.object_at(root, x, y), self.java.object_at(root, x, y).await)
    }

    async fn index_in_parent(&self, node: &NodeId) -> AxResult<usize> {
        route!(node, self.rest.index_in_parent(node), self.java.index_in_parent(node).await)
    }

    async fn child_at(&self, node: &NodeId, index: usize) -> AxResult<Option<NodeId>> {
        route!(node, self.rest.child_at(node, index), Ok(self.java.children(node, index, 1).await?.0.into_iter().next()))
    }

    async fn child_count(&self, node: &NodeId) -> AxResult<usize> {
        route!(node, self.rest.child_count(node), Ok(self.java.children(node, 0, 0).await?.1))
    }

    async fn context_menu(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.rest.context_menu(node), self.java.context_menu(node).await)
    }

    async fn location(&self, node: &NodeId) -> AxResult<Option<Rect>> {
        route!(node, self.rest.location(node), self.java.location(node).await)
    }

    async fn piece_styles(&self, node: &NodeId) -> AxResult<Vec<StyleRun>> {
        route!(node, self.rest.piece_styles(node), Err(AxError::NotSupported))
    }

    async fn long_description(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.rest.long_description(node), Ok(false))
    }

    async fn details_text(&self, node: &NodeId) -> AxResult<Option<String>> {
        route!(node, self.rest.details_text(node), Ok(None))
    }

    async fn clicks(&self, node: &NodeId) -> AxResult<bool> {
        route!(node, self.rest.clicks(node), Ok(false))
    }

    async fn language(&self, node: &NodeId) -> AxResult<Option<String>> {
        route!(node, self.rest.language(node), Ok(None))
    }

    async fn show_selection(&self, document: &NodeId, selected: Option<(&TextPlace, &TextPlace)>) -> AxResult<()> {
        route!(document, self.rest.show_selection(document, selected), Ok(()))
    }

    async fn text_format(&self, node: &NodeId, offset: i32) -> AxResult<TextFormat> {
        route!(node, self.rest.text_format(node, offset), self.java.text_format(node, offset).await)
    }

    async fn place_format(&self, place: &TextPlace) -> AxResult<TextFormat> {
        let offset = i32::try_from(place.offset).map_err(|_| AxError::Gone);
        route!(&place.piece, self.rest.place_format(place), self.java.text_format(&place.piece, offset?).await)
    }

    async fn document_place(&self, document: &NodeId) -> AxResult<DocumentPlace> {
        route!(document, self.rest.document_place(document), Err(AxError::NotSupported))
    }

    async fn selection_count(&self, node: &NodeId) -> AxResult<i64> {
        route!(node, self.rest.selection_count(node), self.java.selection_count(node).await)
    }

    async fn sheet_selection(&self, table: &NodeId) -> AxResult<SheetSelection> {
        route!(table, self.rest.sheet_selection(table), Err(AxError::NotSupported))
    }

    async fn input_line(&self, window: &NodeId) -> AxResult<Option<InputLine>> {
        route!(window, self.rest.input_line(window), Ok(None))
    }

    async fn sheet_cursor(&self, window: &NodeId, table: &NodeId) -> AxResult<Option<NodeId>> {
        route!(window, self.rest.sheet_cursor(window, table), Ok(None))
    }

    async fn slide_place(&self, document: &NodeId) -> AxResult<DocumentPlace> {
        route!(document, self.rest.slide_place(document), Err(AxError::NotSupported))
    }

    async fn comment_at(&self, node: &NodeId, offset: i32) -> AxResult<Option<Comment>> {
        route!(node, self.rest.comment_at(node, offset), Ok(None))
    }

    async fn spelling_error(&self, dialog: &NodeId) -> AxResult<Option<SpellingError>> {
        route!(dialog, self.rest.spelling_error(dialog), Ok(None))
    }

    async fn inner_text(&self, node: &NodeId) -> AxResult<String> {
        route!(node, self.rest.inner_text(node), self.java.content_text(node).await)
    }

    async fn caret_holder(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        route!(root, self.rest.caret_holder(root), Ok(None))
    }

    async fn objects_in_text(&self, node: &NodeId) -> AxResult<Vec<Embedded>> {
        route!(node, self.rest.objects_in_text(node), Ok(Vec::new()))
    }

    async fn paragraphs_from(&self, paragraph: &NodeId, forward: bool, most: usize) -> AxResult<Vec<NodeId>> {
        route!(paragraph, self.rest.paragraphs_from(paragraph, forward, most), Err(AxError::NotSupported))
    }

    async fn text_marks(&self, paragraph: &NodeId, target: Target) -> AxResult<Vec<TextMark>> {
        route!(paragraph, self.rest.text_marks(paragraph, target), Err(AxError::NotSupported))
    }

    async fn floating_pictures(&self, document: &NodeId) -> AxResult<Vec<Floating>> {
        route!(document, self.rest.floating_pictures(document), Ok(Vec::new()))
    }

    async fn show_paragraph(&self, paragraph: &NodeId) -> AxResult<bool> {
        route!(paragraph, self.rest.show_paragraph(paragraph), Ok(false))
    }

    fn watch_toggles(&self, node: Option<&NodeId>) {
        self.java.watch(Watched::Toggles, Self::of_java(node));
        self.rest.watch_toggles(Self::of_rest(node));
    }

    async fn withheld(&self, node: &NodeId) -> bool {
        // Below a lock screen, every Java program is.
        route!(node, self.rest.withheld(node), self.java.locked())
    }
}
