//! The provider trait itself: each question is bounded here and handed to
//! the part of the provider that answers it.

use super::*;

/// Longest line, paragraph, or range handed on, in characters. An application
/// may claim anything; nobody listens to more than this in one piece.
const MAX_UNIT_CHARS: usize = 10_000;

fn bounded(mut span: TextSpan) -> TextSpan {
    if let Some((byte, _)) = span.text.char_indices().nth(MAX_UNIT_CHARS) {
        span.text.truncate(byte);
        // The span covers what it holds: one character of text for every offset in it.
        span.end = span.start.saturating_add(MAX_UNIT_CHARS as i32);
    }
    span
}

/// Longest text read in one piece when a unit has to be found locally, and of a text read to its end.
pub(super) const MAX_LOCAL_TEXT: i32 = 200_000;
#[path = "trait_impl_climb.rs"]
mod ancestry;

impl Provider for AtspiProvider {
    async fn text_state(&self, node: &NodeId) -> AxResult<TextState> {
        if let Some(text) = self.editor_text(node).await {
            return self.editor_state(node, &text).await;
        }
        if let Some(screen) = self.konsole_screen(node).await? {
            return Ok(screen.state());
        }
        let (caret, length, selections) = tokio::join!(
            self.int_property(node, "CaretOffset"),
            self.int_property(node, "CharacterCount"),
            self.caller.call::<_, i32>(&node.app, &node.path, IFACE_TEXT, "GetNSelections", &()),
        );
        let (caret, length) = (caret?, length?);
        let selection = match selections {
            Ok(n) if n > 0 => {
                let (a, b): (i32, i32) = self.caller.call(&node.app, &node.path, IFACE_TEXT, "GetSelection", &(0i32,)).await?;
                (a != b).then_some((a.min(b), a.max(b)))
            }
            _ => None,
        };
        Ok(TextState { caret, length, selection })
    }

    async fn text_unit(&self, node: &NodeId, offset: i32, unit: TextUnit) -> AxResult<TextSpan> {
        if let Some(text) = self.editor_text(node).await {
            let (start, end) = match unit {
                TextUnit::Line => self.editor_line(node, &text, offset).await,
                TextUnit::Paragraph => text.line_at(offset),
            };
            return Ok(bounded(TextSpan { start, end, text: text.range(start, end), whole: text.wholes(start, end) }));
        }
        if let Some(screen) = self.konsole_screen(node).await? {
            let (start, end) = screen.line(offset);
            return Ok(bounded(TextSpan { start, end, text: screen.range(start, end), whole: Vec::new() }));
        }
        let granularity = match unit {
            TextUnit::Line => GRANULARITY_LINE,
            TextUnit::Paragraph => GRANULARITY_PARAGRAPH,
        };
        let modern: AxResult<(String, i32, i32)> =
            self.caller.call(&node.app, &node.path, IFACE_TEXT, "GetStringAtOffset", &(offset, granularity)).await;
        match modern {
            Ok((text, start, end)) if start >= 0 && end >= start => {
                let span = TextSpan { start, end, text, whole: Vec::new() };
                let ends_one = span.text.is_empty() && offset > 0;
                let ending = if ends_one { self.unit_ending_at(node, offset, granularity).await } else { None };
                return Ok(bounded(ending.unwrap_or(span)));
            }
            Err(e @ (AxError::Gone | AxError::Unresponsive)) => return Err(e),
            _ => {}
        }
        // Older or partial implementations.
        if unit == TextUnit::Line {
            let (text, start, end): (String, i32, i32) =
                self.caller.call(&node.app, &node.path, IFACE_TEXT, "GetTextAtOffset", &(offset, BOUNDARY_LINE_START)).await?;
            if start >= 0 && end >= start {
                return Ok(bounded(TextSpan { start, end, text, whole: Vec::new() }));
            }
            return Ok(TextSpan { start: offset, end: offset, ..TextSpan::default() });
        }
        let length = self.int_property(node, "CharacterCount").await?;
        if length > MAX_LOCAL_TEXT {
            return Err(AxError::NotSupported);
        }
        let all = self.text_range(node, 0, length).await?;
        let r = auri_text::paragraph_at(&all, offset.max(0) as usize);
        Ok(bounded(TextSpan {
            start: r.start as i32,
            end: r.end as i32,
            text: auri_text::slice(&all, r.start, r.end).to_string(),
            whole: Vec::new(),
        }))
    }

    async fn text_range(&self, node: &NodeId, start: i32, end: i32) -> AxResult<String> {
        let start = start.max(0);
        if let Some(text) = self.editor_text(node).await {
            return Ok(text.range(start, if end < 0 { text.len() } else { end }));
        }
        if let Some(screen) = self.konsole_screen(node).await? {
            return Ok(screen.range(start, end));
        }
        // Ends the other way round (a selection made backwards) are the text between them, as toolkits answer.
        let (start, end) = if (0..start).contains(&end) { (end, start) } else { (start, end) };
        // A negative end means "to the end" to the application: never pass one on unbounded.
        let limit = start.saturating_add(MAX_LOCAL_TEXT);
        let end = if end < 0 { limit } else { end.min(limit) };
        let mut text: String = self.caller.call(&node.app, &node.path, IFACE_TEXT, "GetText", &(start, end)).await?;
        // An application may answer with more than was asked: nobody listens to more.
        if let Some((byte, _)) = text.char_indices().nth(usize::try_from(end.saturating_sub(start)).unwrap_or(0)) {
            text.truncate(byte);
        }
        Ok(text)
    }

    async fn insert_text(&self, node: &NodeId, offset: i32, text: &str) -> AxResult<bool> {
        // The length is in bytes, as most toolkits take it; Qt cuts the text to that many UTF-16
        // units (its AT-SPI adaptor resizes the string), so it is given those.
        let units = if self.ensure_application(&node.app).await.toolkit == Toolkit::Qt { text.encode_utf16().count() } else { text.len() };
        let length = i32::try_from(units).unwrap_or(i32::MAX);
        match self.caller.call::<_, bool>(&node.app, &node.path, crate::wire::IFACE_EDITABLE_TEXT, "InsertText", &(offset, text, length)).await {
            Ok(done) => Ok(done),
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(e) => {
                tracing::debug!(error = %e, "the text could not be inserted");
                Ok(false)
            }
        }
    }

    async fn delete_text(&self, node: &NodeId, start: i32, end: i32) -> AxResult<bool> {
        match self.caller.call::<_, bool>(&node.app, &node.path, crate::wire::IFACE_EDITABLE_TEXT, "DeleteText", &(start, end)).await {
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            done => Ok(done.unwrap_or(false)),
        }
    }

    async fn set_caret(&self, node: &NodeId, offset: i32) -> AxResult<()> {
        if let Some(text) = self.editor_text(node).await {
            return self.editor_set_caret(node, &text, offset).await;
        }
        let moved: bool = self.caller.call(&node.app, &node.path, IFACE_TEXT, "SetCaretOffset", &(offset,)).await?;
        if moved {
            Ok(())
        } else {
            Err(AxError::NotSupported)
        }
    }

    async fn select_text(&self, node: &NodeId, start: i32, end: i32) -> AxResult<()> {
        self.text_selected(node, start, end).await
    }

    fn watch_text(&self, node: Option<&NodeId>) {
        *self.text_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = node.map(|n| (n.app.clone(), n.path.clone()));
        *self.text_expected.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    fn expect_text(&self, node: &NodeId) {
        *self.text_expected.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((node.app.clone(), node.path.clone()));
    }

    fn watch_typing(&self, on: bool) {
        self.typing_watch.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    fn key_pressed(&self) {
        self.edited_page_key.notify_one();
    }

    fn watch_changes(&self, node: Option<&NodeId>) {
        *self.change_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = node.map(|n| (n.app.clone(), n.path.clone()));
    }

    async fn selected_child(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        self.selection_within(node).await
    }

    fn watch_window(&self, window: Option<&NodeId>) {
        *self.window_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = window.map(|n| (n.app.clone(), n.path.clone()));
    }

    fn watch_document(&self, document: Option<&NodeId>) {
        self.watch_page(document);
    }

    async fn details(&self, subject: Snapshot) -> Snapshot {
        self.with_details(subject).await
    }

    async fn selected_row(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        match self.told_selection(node).await {
            Ok((_, told)) => Ok(told),
            // An object that keeps no selection has none.
            Err(AxError::NotSupported | AxError::Application(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    async fn snapshot(&self, node: &NodeId) -> AxResult<Snapshot> {
        self.read(node).await
    }

    async fn ancestors(&self, node: &NodeId) -> AxResult<Vec<Snapshot>> {
        // A run of a block is inside its block (see `document::runs`).
        if let Some((block, _)) = super::document::run_of(node) {
            return self.chain_above(node, Some(block)).await;
        }
        let v = self.caller.property(&node.app, &node.path, IFACE_ACCESSIBLE, "Parent").await?;
        let parent = ObjRef::try_from(v).ok().and_then(|r| self.node_of(&r));
        self.chain_above(node, parent).await
    }

    async fn ancestors_of(&self, subject: &Snapshot) -> AxResult<Vec<Snapshot>> {
        match &subject.parent {
            Some(parent) => self.chain_above(subject.id(), Some(parent.clone())).await,
            // The read did not say: the object has nothing above it, or its
            // application did not answer that question. Asked again, which
            // tells the two apart.
            None => self.ancestors(subject.id()).await,
        }
    }

    async fn focused_within(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        let found = self.search(root, None).await?;
        if found.as_ref().is_none_or(|n| n == root) { Ok(self.shown_in_stage(root).await.or(found)) } else { Ok(found) }
    }

    async fn dialog_text(&self, node: &NodeId) -> AxResult<String> {
        let words = self.unrelated_labels(node).await?;
        if !words.trim().is_empty() {
            return Ok(words);
        }
        // The alerts of GNOME's programs (libadwaita) have what they say many
        // boxes below them, and name it as what describes them.
        Ok(self.words_of_relation(node, RELATION_DESCRIBED_BY).await.unwrap_or_default())
    }

    async fn find_all(&self, document: &NodeId, target: auri_ax::Target) -> AxResult<Vec<NodeId>> {
        self.elements(document, target).await
    }

    async fn find_likely(&self, document: &NodeId, target: auri_ax::Target) -> AxResult<Option<Vec<NodeId>>> {
        self.likely_elements(document, target).await
    }

    async fn is_of_kind(&self, node: &NodeId, target: auri_ax::Target) -> AxResult<bool> {
        self.is_likely_element(node, target).await
    }

    async fn position(&self, node: &NodeId, document: &NodeId) -> AxResult<Vec<i32>> {
        self.path_in(node, document).await
    }

    async fn at_position(&self, document: &NodeId, position: &[i32]) -> AxResult<NodeId> {
        self.object_at(document, position).await
    }

    async fn document_url(&self, document: &NodeId) -> AxResult<Option<String>> {
        self.address_of(document).await
    }

    async fn link_target(&self, node: &NodeId) -> AxResult<Option<String>> {
        self.link_address(node).await
    }

    fn refresh_document(&self, document: &NodeId) {
        self.refresh_page(document);
    }

    async fn step(&self, document: &NodeId, from: &NodeId, forward: bool) -> AxResult<Option<NodeId>> {
        self.next_piece(document, from, forward).await
    }

    async fn step_past(&self, document: &NodeId, node: &NodeId) -> AxResult<Option<NodeId>> {
        self.walk_pieces(document, node, true, false).await
    }

    async fn reading_text(&self, node: &NodeId) -> AxResult<String> {
        // Each call has its deadline; the text of an object with many objects
        // inside it is many calls. The whole is bounded too.
        match tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, self.text_to_read(node)).await {
            Ok(text) => text,
            Err(_) => Ok(self.name(node).await.unwrap_or_default().trim().to_string()),
        }
    }

    async fn piece_of(&self, document: &NodeId, node: &NodeId) -> AxResult<(NodeId, bool)> {
        self.piece_around(document, node).await
    }

    async fn piece_text(&self, node: &NodeId) -> AxResult<auri_ax::PieceText> {
        self.flat_piece(node).await
    }

    async fn piece_text_with_languages(&self, node: &NodeId) -> AxResult<auri_ax::PieceText> {
        self.flat_piece_with_languages(node).await
    }

    async fn grab_focus(&self, node: &NodeId) -> AxResult<bool> {
        self.take_focus(node).await
    }

    async fn offered_actions(&self, notification: &NodeId) -> AxResult<Vec<(NodeId, String)>> {
        self.actions_of_notification(notification).await
    }

    async fn press_offered(&self, action: &NodeId) -> AxResult<auri_ax::Pressed> {
        self.press_action(action).await
    }

    async fn item_list(&self, item: &NodeId) -> AxResult<Option<auri_ax::ItemList>> {
        self.list_of_item(item).await
    }

    async fn item_texts(&self, list: &auri_ax::ItemList, places: &[i32]) -> Vec<Option<String>> {
        self.texts_of_items(list, places).await
    }

    async fn item_has_keyboard(&self, list: &auri_ax::ItemList, place: Option<i32>) -> AxResult<bool> {
        self.keyboard_on_item(list, place).await
    }

    async fn go_to_item(&self, list: &auri_ax::ItemList, place: i32) -> AxResult<auri_ax::Went> {
        self.move_to_item(list, place).await
    }

    async fn cell_of(&self, node: &NodeId, layout_tables: bool) -> AxResult<Option<auri_ax::Cell>> {
        match tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, self.cell_around(node, layout_tables)).await {
            Ok(cell) => cell,
            Err(_) => Ok(None),
        }
    }

    async fn cell_at(&self, table: &NodeId, row: i32, column: i32) -> AxResult<Option<NodeId>> {
        self.cell_in(table, row, column).await
    }

    async fn table_size(&self, table: &NodeId) -> AxResult<(i32, i32)> {
        self.size_of_table(table).await
    }

    async fn shown_table_size(&self, table: &NodeId) -> AxResult<(Option<i32>, Option<i32>)> {
        self.shown_size_of_table(table).await
    }

    async fn activate(&self, node: &NodeId) -> AxResult<bool> {
        self.do_action(node).await
    }

    async fn scroll_into_view(&self, node: &NodeId) -> AxResult<()> {
        self.scroll_to(node).await
    }

    async fn content_text(&self, node: &NodeId) -> AxResult<String> {
        // On a web page the text of the object itself, with what is inside
        // it in place: an alert's words are often its own text, with no
        // object inside that has a name.
        if self.is_web_app(&node.app) {
            let said = self.page_content(node).await;
            if !said.is_empty() {
                return Ok(said);
            }
        }
        let own = self.name(node).await?;
        Ok(self.name_from_content(node, CONTENT_DEPTH + 1, own.trim()).await.unwrap_or_default())
    }

    async fn find_role(&self, root: &NodeId, role: Role) -> AxResult<Option<NodeId>> {
        self.search(root, Some(role)).await
    }

    async fn active_window(&self) -> AxResult<Option<NodeId>> {
        let quick = Duration::from_millis(300).min(self.caller.timeout);
        let apps: Vec<ObjRef> = self.caller.call(REGISTRY_BUS, ROOT_PATH, IFACE_ACCESSIBLE, "GetChildren", &()).await?;
        let checks = apps.iter().filter(|app| !self.draws_x11_frames(&app.0)).map(|app| async move {
            let tops: Vec<ObjRef> = self.caller.probe(quick, &app.0, app.1.as_str(), IFACE_ACCESSIBLE, "GetChildren", &()).await.ok()?;
            for t in tops.iter().take(32) {
                let st: Vec<u32> = self.caller.probe(quick, &t.0, t.1.as_str(), IFACE_ACCESSIBLE, "GetState", &()).await.ok()?;
                if StateSet::from_words(&st).contains(State::Active) {
                    let process = match self.another_in_front.get() {
                        Some(elsewhere) => self.caller.process(&t.0).await.filter(|pid| elsewhere(*pid)),
                        None => None,
                    };
                    if process.is_none() {
                        return self.node_of(t);
                    }
                    tracing::debug!(app = %t.0, "a window says it is active, and the X server has another program's in front");
                    return None;
                }
            }
            None
        });
        match join_all(checks).await.into_iter().flatten().next() {
            None => Ok(self.focused_stage(&apps).await),
            active => Ok(active),
        }
    }

    async fn withheld(&self, node: &NodeId) -> bool {
        self.caller.withholds(&node.app).await
    }

    async fn application_name(&self, node: &NodeId) -> Option<String> {
        self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&node.app).map(|i| i.name.clone())
    }

    async fn outline(&self, node: &NodeId) -> AxResult<auri_ax::Outline> {
        self.outline_of(node).await
    }

    async fn range_extents(&self, node: &NodeId, start: i32, end: i32) -> AxResult<auri_ax::Rect> {
        match self.editor_text(node).await {
            Some(text) => self.editor_rect(node, &text, start, Some(end)).await,
            None => match self.konsole_screen(node).await? {
                Some(screen) => self.konsole_rect(node, &screen, start, Some(end)).await,
                None => self.range_rect(node, start, end).await,
            },
        }
    }

    async fn place_extents(&self, place: &auri_ax::TextPlace) -> AxResult<(NodeId, auri_ax::Rect)> {
        // The piece's text counts a link's text as its own; the object's counts the link as one character.
        let (object, offset) = self.text_point(&place.piece, place.offset, true, false).await?;
        let rect = self.character_extents(&object, offset).await?;
        Ok((object, rect))
    }

    async fn character_extents(&self, node: &NodeId, offset: i32) -> AxResult<auri_ax::Rect> {
        match self.editor_text(node).await {
            Some(text) => self.editor_rect(node, &text, offset, None).await,
            None => match self.konsole_screen(node).await? {
                Some(screen) => self.konsole_rect(node, &screen, offset, None).await,
                None => self.character_rect(node, offset).await,
            },
        }
    }

    async fn offset_at_point(&self, node: &NodeId, x: i32, y: i32) -> AxResult<i32> {
        match self.editor_text(node).await {
            Some(text) => self.editor_offset_at(node, &text, x, y).await,
            None => match self.konsole_screen(node).await? {
                Some(screen) => self.konsole_offset_at(node, &screen, x, y).await,
                None => self.offset_at(node, x, y).await,
            },
        }
    }

    async fn pointer(&self, node: &NodeId, x: i32, y: i32, action: auri_ax::PointerAction) -> AxResult<bool> {
        self.point(node, x, y, action).await
    }

    fn has_pointer(&self) -> bool {
        self.pointer_there()
    }

    async fn desktop_size(&self) -> Option<(i32, i32)> {
        self.wayland_size().await
    }

    async fn pointer_button(&self, button: auri_ax::PointerButton) -> AxResult<bool> {
        self.press_pointer(button).await
    }

    async fn screen_offset(&self, node: &NodeId) -> AxResult<Option<(i32, i32)>> {
        self.screen_offset_of(node).await
    }

    async fn window_at(&self, window: &auri_ax::ScreenWindow) -> AxResult<Option<(NodeId, (i32, i32))>> {
        self.window_at_of(window).await
    }

    async fn pointed(&self, pointer: &auri_ax::PointerInWindow) -> AxResult<Option<auri_ax::Pointed>> {
        self.pointed_of(pointer).await
    }

    async fn object_at(&self, root: &NodeId, x: i32, y: i32) -> AxResult<Option<NodeId>> {
        self.object_at_of(root, x, y).await
    }

    async fn index_in_parent(&self, node: &NodeId) -> AxResult<usize> {
        let index = AtspiProvider::index_in_parent(self, node).await?;
        usize::try_from(index).map_err(|_| AxError::Gone)
    }

    async fn child_at(&self, node: &NodeId, index: usize) -> AxResult<Option<NodeId>> {
        let Ok(index) = i32::try_from(index) else { return Ok(None) };
        AtspiProvider::child_at(self, node, index).await
    }

    async fn child_count(&self, node: &NodeId) -> AxResult<usize> {
        self.child_count_of(node).await
    }

    async fn context_menu(&self, node: &NodeId) -> AxResult<bool> {
        self.open_menu(node).await
    }

    async fn location(&self, node: &NodeId) -> AxResult<Option<auri_ax::Rect>> {
        self.location_of(node).await
    }

    async fn stretch_styles(&self, node: &NodeId, stretches: &[(i32, i32)]) -> AxResult<Vec<Vec<auri_ax::StyleRun>>> {
        self.styled_stretches(node, stretches).await
    }

    async fn process(&self, node: &NodeId) -> Option<u32> {
        self.caller.process(&node.app).await
    }

    async fn piece_styles(&self, node: &NodeId) -> AxResult<Vec<auri_ax::StyleRun>> {
        self.styled_piece(node).await
    }

    async fn long_description(&self, node: &NodeId) -> AxResult<bool> {
        self.show_long_description(node).await
    }

    async fn show_selection(&self, document: &NodeId, selected: Option<(&auri_ax::TextPlace, &auri_ax::TextPlace)>) -> AxResult<()> {
        self.show_document_selection(document, selected).await
    }

    async fn clicks(&self, node: &NodeId) -> AxResult<bool> {
        self.first_action_clicks(node).await
    }

    async fn details_text(&self, node: &NodeId) -> AxResult<Option<String>> {
        self.text_of_details(node).await
    }

    async fn language(&self, node: &NodeId) -> AxResult<Option<String>> {
        self.language_of(node).await
    }

    async fn text_format(&self, node: &NodeId, offset: i32) -> AxResult<auri_ax::TextFormat> {
        self.format_at(node, offset).await
    }

    async fn place_format(&self, place: &auri_ax::TextPlace) -> AxResult<auri_ax::TextFormat> {
        let (node, offset) = self.text_point(&place.piece, place.offset, true, false).await?;
        self.format_at(&node, offset).await
    }

    async fn document_place(&self, document: &NodeId) -> AxResult<auri_ax::DocumentPlace> {
        self.place_in_document(document).await
    }

    async fn selection_count(&self, node: &NodeId) -> AxResult<i64> {
        match self.caller.property(&node.app, &node.path, IFACE_SELECTION, "NSelectedChildren").await {
            Ok(v) => Ok(i64::from(i32::try_from(v).unwrap_or(0).max(0))),
            Err(AxError::NotSupported | AxError::Application(_)) => Ok(0),
            Err(e) => Err(e),
        }
    }

    async fn sheet_selection(&self, table: &NodeId) -> AxResult<auri_ax::SheetSelection> {
        self.selection_of_sheet(table).await
    }

    async fn input_line(&self, window: &NodeId) -> AxResult<Option<auri_ax::InputLine>> {
        self.line_of_input(window).await
    }

    async fn sheet_cursor(&self, window: &NodeId, table: &NodeId) -> AxResult<Option<NodeId>> {
        self.sheet_cursor(window, table).await
    }

    async fn slide_place(&self, document: &NodeId) -> AxResult<auri_ax::DocumentPlace> {
        self.slide_place(document).await
    }

    async fn comment_at(&self, node: &NodeId, offset: i32) -> AxResult<Option<auri_ax::Comment>> {
        self.comment_near(node, offset).await
    }

    async fn spelling_error(&self, dialog: &NodeId) -> AxResult<Option<auri_ax::SpellingError>> {
        self.error_in_dialog(dialog).await
    }

    async fn caret_holder(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        if self.known_libreoffice(&root.app) { self.office_caret_holder(root).await } else { self.page_inside(root).await }
    }

    async fn inner_text(&self, node: &NodeId) -> AxResult<String> {
        Ok(self.texts_inside(node, 3).await)
    }

    async fn objects_in_text(&self, node: &NodeId) -> AxResult<Vec<auri_ax::Embedded>> {
        self.objects_in_text(node).await
    }

    async fn paragraphs_from(&self, paragraph: &NodeId, forward: bool, most: usize) -> AxResult<Vec<NodeId>> {
        self.flowing_from(paragraph, forward, most).await
    }

    async fn text_marks(&self, paragraph: &NodeId, target: auri_ax::Target) -> AxResult<Vec<auri_ax::TextMark>> {
        self.marks_in(paragraph, target).await
    }

    async fn floating_pictures(&self, document: &NodeId) -> AxResult<Vec<auri_ax::Floating>> {
        self.pictures_beside(document).await
    }

    async fn show_paragraph(&self, paragraph: &NodeId) -> AxResult<bool> {
        self.bring_on_screen(paragraph).await
    }

    fn watch_toggles(&self, node: Option<&NodeId>) {
        *self.toggle_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = node.map(|n| n.app.clone());
    }
}

impl AtspiProvider {
    /// Whether the text events of objects other than the watched one are told ([`Provider::watch_typing`]).
    pub(crate) fn watches_typing(&self) -> bool {
        self.typing_watch.load(std::sync::atomic::Ordering::Relaxed)
    }
}
