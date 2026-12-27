//! The objects of Java programs, as Auri's agent reads them (`java/impl`),
//! made Auri's own: each question of the provider, asked of the agent and
//! its answer read. What the agent cannot say gets what an application that
//! does not offer it gives.

use crate::java_access::JavaAccess;
use crate::java_wire::{self as wire, Ask, Reader, Watched, Writer};
use auri_ax::{
    Alignment, AxError, AxResult, Cell, NodeId, Outline, Rect, Role, ScreenWindow, Snapshot, State, StateSet, TextFormat, TextPosition, TextSpan,
    TextState, TextUnit, Toolkit,
};

/// The agent answered what cannot be read.
fn malformed() -> AxError {
    AxError::Application("a Java agent's answer could not be read".into())
}

impl JavaAccess {
    /// Ask about `node` and read the answer with `read`.
    async fn asked<T>(&self, node: &NodeId, what: Ask, arguments: Writer, read: impl FnOnce(&mut Reader) -> Option<T>) -> AxResult<T> {
        let link = wire::link_of(node).ok_or(AxError::Gone)?;
        let body = self.ask(node, what, arguments.0).await?;
        read(&mut Reader::new(&body, link)).ok_or_else(malformed)
    }

    /// The program itself, which its windows are in: what it said of itself when it linked.
    fn application_snapshot(&self, link: u32) -> AxResult<Snapshot> {
        let program = self.program(link).ok_or(AxError::Gone)?;
        Ok(Snapshot {
            node: Some(wire::application(link)),
            role: Some(Role::Application),
            name: program.name,
            states: StateSet::of(&[State::Enabled, State::Sensitive, State::Showing, State::Visible]),
            toolkit: Toolkit::Java,
            ..Snapshot::default()
        })
    }

    fn is_application(node: &NodeId) -> bool {
        &*node.path == "0"
    }

    pub async fn snapshot(&self, node: &NodeId) -> AxResult<Snapshot> {
        self.asked(node, Ask::Snapshot, Writer::default(), |r| r.snapshot()).await
    }

    /// The objects above `node`, nearest first, the program last.
    pub async fn ancestors(&self, node: &NodeId) -> AxResult<Vec<Snapshot>> {
        if Self::is_application(node) {
            return Ok(Vec::new());
        }
        let link = wire::link_of(node).ok_or(AxError::Gone)?;
        let mut above = self.asked(node, Ask::Ancestors, Writer::default(), |r| r.snapshots()).await?;
        above.extend(self.application_snapshot(link));
        Ok(above)
    }

    pub async fn focused_within(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        self.asked(root, Ask::FocusedWithin, Writer::default(), |r| r.object()).await
    }

    pub async fn find_role(&self, root: &NodeId, role: Role) -> AxResult<Option<NodeId>> {
        let Some(number) = wire::role_number(role) else { return Ok(None) };
        self.asked(root, Ask::FindRole, Writer::default().u8(number), |r| r.object()).await
    }

    pub async fn content_text(&self, node: &NodeId) -> AxResult<String> {
        self.asked(node, Ask::ContentText, Writer::default(), |r| r.text()).await
    }

    pub async fn dialog_text(&self, node: &NodeId) -> AxResult<String> {
        self.asked(node, Ask::DialogText, Writer::default(), |r| r.text()).await
    }

    pub async fn grab_focus(&self, node: &NodeId) -> AxResult<bool> {
        self.asked(node, Ask::GrabFocus, Writer::default(), |r| r.bool()).await
    }

    pub async fn activate(&self, node: &NodeId) -> AxResult<bool> {
        self.asked(node, Ask::Activate, Writer::default(), |r| r.bool()).await
    }

    pub async fn context_menu(&self, node: &NodeId) -> AxResult<bool> {
        self.asked(node, Ask::ContextMenu, Writer::default(), |r| r.bool()).await
    }

    pub async fn scroll_into_view(&self, node: &NodeId) -> AxResult<()> {
        self.asked(node, Ask::ScrollIntoView, Writer::default(), |_| Some(())).await
    }

    pub async fn text_state(&self, node: &NodeId) -> AxResult<TextState> {
        self.asked(node, Ask::TextState, Writer::default(), |r| {
            let (caret, length, start, end) = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
            Some(TextState { caret, length, selection: (start >= 0 && end > start).then_some((start, end)) })
        })
        .await
    }

    pub async fn text_unit(&self, node: &NodeId, offset: i32, unit: TextUnit) -> AxResult<TextSpan> {
        let paragraph = u8::from(unit == TextUnit::Paragraph);
        self.asked(node, Ask::TextUnit, Writer::default().i32(offset).u8(paragraph), |r| {
            Some(TextSpan { start: r.i32()?, end: r.i32()?, text: r.text()?, whole: Vec::new() })
        })
        .await
    }

    pub async fn text_range(&self, node: &NodeId, start: i32, end: i32) -> AxResult<String> {
        self.asked(node, Ask::TextRange, Writer::default().i32(start).i32(end), |r| r.text()).await
    }

    pub async fn set_caret(&self, node: &NodeId, offset: i32) -> AxResult<()> {
        self.asked(node, Ask::SetCaret, Writer::default().i32(offset), |_| Some(())).await
    }

    pub async fn insert_text(&self, node: &NodeId, offset: i32, text: &str) -> AxResult<bool> {
        self.asked(node, Ask::InsertText, Writer::default().i32(offset).text(text), |r| r.bool()).await
    }

    pub async fn character_extents(&self, node: &NodeId, offset: i32) -> AxResult<Rect> {
        self.asked(node, Ask::CharacterExtents, Writer::default().i32(offset), |r| r.rect()).await
    }

    pub async fn range_extents(&self, node: &NodeId, start: i32, end: i32) -> AxResult<Rect> {
        self.asked(node, Ask::RangeExtents, Writer::default().i32(start).i32(end), |r| r.rect()).await
    }

    pub async fn offset_at_point(&self, node: &NodeId, x: i32, y: i32) -> AxResult<i32> {
        self.asked(node, Ask::OffsetAtPoint, Writer::default().i32(x).i32(y), |r| r.i32()).await
    }

    /// How the text at `offset` is written (`swing/Formats.java`).
    pub async fn text_format(&self, node: &NodeId, offset: i32) -> AxResult<TextFormat> {
        self.asked(node, Ask::TextFormat, Writer::default().i32(offset), |r| {
            let (start, end, flags) = (r.i32()?, r.i32()?, r.u8()?);
            let (font, size) = (r.text()?, r.text()?);
            let mut colour = || -> Option<Option<(u8, u8, u8)>> {
                Some(match r.bool()? {
                    true => Some((r.u8()?, r.u8()?, r.u8()?)),
                    false => None,
                })
            };
            let (color, background) = (colour()?, colour()?);
            let alignment = match r.u8()? {
                1 => Some(Alignment::Left),
                2 => Some(Alignment::Center),
                3 => Some(Alignment::Right),
                4 => Some(Alignment::Justify),
                _ => None,
            };
            Some(TextFormat {
                start,
                end,
                font: Some(font).filter(|f| !f.is_empty()),
                size: Some(size).filter(|s| !s.is_empty()),
                bold: flags & 1 != 0,
                italic: flags & 2 != 0,
                underline: flags & 4 != 0,
                strikethrough: flags & 8 != 0,
                position: match flags & 48 {
                    16 => TextPosition::Superscript,
                    32 => TextPosition::Subscript,
                    _ => TextPosition::Baseline,
                },
                color,
                background,
                alignment,
                ..TextFormat::default()
            })
        })
        .await
    }

    /// The item the user is on in a list, a tree, a table or a tab strip.
    pub async fn selected_item(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        self.asked(node, Ask::SelectedRow, Writer::default(), |r| r.object()).await
    }

    pub async fn selection_count(&self, node: &NodeId) -> AxResult<i64> {
        self.asked(node, Ask::SelectionCount, Writer::default(), |r| r.i32().map(i64::from)).await
    }

    pub async fn cell_of(&self, node: &NodeId) -> AxResult<Option<Cell>> {
        self.asked(node, Ask::CellOf, Writer::default(), |r| {
            if !r.bool()? {
                return Some(None);
            }
            let (cell, table) = (r.object()??, r.object()??);
            let (row, column, row_span, column_span) = (r.i32()?, r.i32()?, r.i32()?.max(1), r.i32()?.max(1));
            let (row_header, column_header) = (r.text()?, r.text()?);
            let headers = |text: String| Some(text).filter(|t| !t.is_empty()).into_iter().collect();
            Some(Some(Cell {
                node: cell,
                table,
                row,
                column,
                row_span,
                column_span,
                row_headers: headers(row_header),
                column_headers: headers(column_header),
                shown_row: None,
                shown_column: None,
                sort: None,
            }))
        })
        .await
    }

    pub async fn cell_at(&self, table: &NodeId, row: i32, column: i32) -> AxResult<Option<NodeId>> {
        self.asked(table, Ask::CellAt, Writer::default().i32(row).i32(column), |r| r.object()).await
    }

    pub async fn table_size(&self, table: &NodeId) -> AxResult<(i32, i32)> {
        self.asked(table, Ask::TableSize, Writer::default(), |r| Some((r.i32()?, r.i32()?))).await
    }

    pub async fn outline(&self, node: &NodeId) -> AxResult<Outline> {
        if Self::is_application(node) {
            let mut outline = Outline::new(node.clone(), Role::Application);
            outline.children = self.children(node, 0, 64).await?.0;
            return Ok(outline);
        }
        self.asked(node, Ask::Outline, Writer::default().i32(256), |r| r.outline()).await
    }

    /// The objects inside `node` from `start`, `most` of them at most, and how many it has in all.
    pub async fn children(&self, node: &NodeId, start: usize, most: usize) -> AxResult<(Vec<NodeId>, usize)> {
        let (start, most) = (i32::try_from(start).map_err(|_| AxError::Gone)?, i32::try_from(most).unwrap_or(i32::MAX));
        self.asked(node, Ask::Children, Writer::default().i32(start).i32(most), |r| {
            let total = usize::try_from(r.i32()?).unwrap_or(0);
            Some((r.objects()?, total))
        })
        .await
    }

    pub async fn index_in_parent(&self, node: &NodeId) -> AxResult<usize> {
        let index = self.asked(node, Ask::IndexInParent, Writer::default(), |r| r.i32()).await?;
        usize::try_from(index).map_err(|_| AxError::NotSupported)
    }

    pub async fn location(&self, node: &NodeId) -> AxResult<Option<Rect>> {
        self.asked(node, Ask::Location, Writer::default(), |r| {
            let (placed, rect) = (r.bool()?, r.rect()?);
            Some((placed && rect.has_area()).then_some(rect))
        })
        .await
    }

    pub async fn object_at(&self, root: &NodeId, x: i32, y: i32) -> AxResult<Option<NodeId>> {
        self.asked(root, Ask::ObjectAt, Writer::default().i32(x).i32(y), |r| r.object()).await
    }

    /// How far the window `node` is in lies from the corner of the screen.
    pub async fn screen_offset(&self, node: &NodeId) -> AxResult<Option<(i32, i32)>> {
        self.asked(node, Ask::ScreenOffset, Writer::default(), |r| {
            let (known, x, y) = (r.bool()?, r.i32()?, r.i32()?);
            Some(known.then_some((x, y)))
        })
        .await
    }

    /// The window of a linked program that the X server's `window` shows: the one of its windows that covers most
    /// of it, and where that is on the screen.
    pub async fn window_at(&self, window: &ScreenWindow) -> AxResult<Option<(NodeId, (i32, i32))>> {
        let Some(link) = window.pid.and_then(|pid| self.link_serving(pid)) else { return Ok(None) };
        let body = self.ask_link(link, Ask::Windows, Vec::new()).await?;
        let mut r = Reader::new(&body, link);
        let count = r.u16().ok_or_else(malformed)?;
        let mut best: Option<(i64, NodeId, (i32, i32))> = None;
        for _ in 0..count.min(256) {
            let (Some(Some(node)), Some(_title), Some(area), Some(_front)) = (r.object(), r.text(), r.rect(), r.bool()) else {
                return Err(malformed());
            };
            let Some(shared) = area.intersection(&window.area) else { continue };
            let covered = i64::from(shared.width) * i64::from(shared.height);
            // Its frame is around what the X server calls the window: most of the window is in it.
            if covered * 2 >= i64::from(window.area.width) * i64::from(window.area.height) && best.as_ref().is_none_or(|b| covered > b.0) {
                best = Some((covered, node, (area.x, area.y)));
            }
        }
        Ok(best.map(|(_, node, corner)| (node, corner)))
    }

    /// Follow what happens to `node` for one of the things an object is followed for; `None`: to nothing for it.
    /// In the order asked: what is asked for last is what is followed.
    pub fn watch(&self, purpose: Watched, node: Option<&NodeId>) {
        let _ = self.watches.send((purpose, node.cloned()));
    }

    /// Pass the watches on to the agents, one after the other, until nothing asks any more.
    pub(crate) async fn pass_watches(&self, mut asked: tokio::sync::mpsc::UnboundedReceiver<(Watched, Option<NodeId>)>) {
        // The link each purpose is followed in now.
        let mut followed: [Option<u32>; 3] = [None; 3];
        while let Some((purpose, node)) = asked.recv().await {
            let slot = purpose as usize;
            let link = node.as_ref().and_then(wire::link_of);
            // Another program's object was followed for it: no longer.
            if let Some(before) = followed[slot].filter(|before| Some(*before) != link) {
                let mut nothing = vec![purpose as u8];
                nothing.extend_from_slice(&(-1i32).to_le_bytes());
                nothing.push(0);
                let _ = self.ask_link(before, Ask::Watch, nothing).await;
            }
            followed[slot] = None;
            let (Some(link), Some(object)) = (link, node.as_ref().and_then(wire::object)) else { continue };
            let mut payload = vec![purpose as u8];
            payload.extend_from_slice(&object);
            if self.ask_link(link, Ask::Watch, payload).await.is_ok() {
                followed[slot] = Some(link);
            }
        }
    }
}
