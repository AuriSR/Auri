//! The selection of browse mode shown as the page's own: NVDA's native
//! selection mode, over AT-SPI as Orca sets a selection.
//!
//! Where the browser takes one selection over the whole document
//! (`Document.SetTextSelections`, which Chromium answers), that is what it
//! is given: from the object and offset where the selection starts to those
//! where it ends. Where it does not (Firefox), each piece of the selection
//! is selected in its own object (`Text.AddSelection`), which the browser
//! keeps as ranges side by side, as Orca does without the document's
//! question. What was shown before is taken away first.

use super::*;
use crate::calls::ObjRef;
use auri_ax::TextPlace;
use zbus::OwnedObjectPath;

/// Pieces given a selection of their own at most, where the browser takes
/// no selection over the whole document.
const MAX_PIECES_SELECTED: usize = 500;

/// One selection of a document as the platform gives it: where it starts,
/// where it ends, and whether its start is where it moves.
type TextSelection = (ObjRef, i32, ObjRef, i32, bool);

/// What was shown of the selection last, to be taken away.
#[derive(Default)]
pub(crate) struct Shown {
    /// The objects given a selection of their own, one each.
    objects: Vec<NodeId>,
    /// The document given one selection, and where it started: a selection
    /// of nothing there takes it away (the browser takes no empty list).
    whole: Option<(NodeId, NodeId, i32)>,
}

fn reference(n: &NodeId) -> AxResult<ObjRef> {
    let path = OwnedObjectPath::try_from(n.path.to_string()).map_err(|e| AxError::Application(e.to_string()))?;
    Ok((n.app.to_string(), path))
}

impl AtspiProvider {
    fn shown(&self) -> std::sync::MutexGuard<'_, Shown> {
        self.shown.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Show what is selected, from `start` to `end`, as the selection of
    /// `document`; `None` takes the selection shown away. `NotSupported`
    /// when the browser takes neither kind of selection.
    pub(in crate::provider) async fn show_document_selection(&self, document: &NodeId, selected: Option<(&TextPlace, &TextPlace)>) -> AxResult<()> {
        let earlier = std::mem::take(&mut *self.shown());
        for object in &earlier.objects {
            let _ = self.caller.call::<_, bool>(&object.app, &object.path, IFACE_TEXT, "RemoveSelection", &(0i32,)).await;
        }
        let Some((first, last)) = selected.filter(|(a, b)| a != b) else {
            if let Some((document, object, offset)) = earlier.whole {
                let at = (object, offset);
                self.select_whole(&document, &at, &at).await?;
            }
            return Ok(());
        };
        let (start, end) =
            tokio::join!(self.text_point(&first.piece, first.offset, true, false), self.text_point(&last.piece, last.offset, true, true));
        let (start, end) = (start?, end?);
        if self.select_whole(document, &start, &end).await? {
            self.shown().whole = Some((document.clone(), start.0, start.1));
            return Ok(());
        }
        // Object by object: each piece in its own object, what lies inside
        // objects of it at their placeholders.
        let mut objects = Vec::new();
        for (piece, a, b) in self.pieces_selected(document, first, last).await? {
            let (from, to) = tokio::join!(self.text_point(&piece, a, false, false), self.text_point(&piece, b, false, true));
            let ((object, from), (same, to)) = (from?, to?);
            if object != same || from >= to {
                continue;
            }
            match self.caller.call::<_, bool>(&object.app, &object.path, IFACE_TEXT, "AddSelection", &(from, to)).await {
                Ok(true) => objects.push(object),
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                _ => {}
            }
        }
        let any = !objects.is_empty();
        self.shown().objects = objects;
        if any {
            Ok(())
        } else {
            Err(AxError::NotSupported)
        }
    }

    /// The text of an object from `start` to `end` selected, in place of
    /// what is selected of it. In an editor of several objects, from the one
    /// that holds the start to the one that holds the end.
    pub(in crate::provider) async fn text_selected(&self, node: &NodeId, start: i32, end: i32) -> AxResult<()> {
        if let Some(text) = self.editor_text(node).await {
            let place = |offset: i32| text.locate(offset).map(|(path, at)| (self.node(&node.app, &path), at));
            let (from, to) = (place(start).ok_or(AxError::NotSupported)?, place(end).ok_or(AxError::NotSupported)?);
            if from.0 != to.0 {
                let document = self.page_of(node).await.ok_or(AxError::NotSupported)?;
                return if self.select_whole(&document, &from, &to).await? { Ok(()) } else { Err(AxError::NotSupported) };
            }
            return self.own_text_selected(&from.0, from.1, to.1).await;
        }
        self.own_text_selected(node, start, end).await
    }

    async fn own_text_selected(&self, node: &NodeId, start: i32, end: i32) -> AxResult<()> {
        // What there is becomes this one; where there is none, it is added.
        for (method, first) in [("SetSelection", true), ("AddSelection", false)] {
            let done: AxResult<bool> = match first {
                true => self.caller.call(&node.app, &node.path, IFACE_TEXT, method, &(0i32, start, end)).await,
                false => self.caller.call(&node.app, &node.path, IFACE_TEXT, method, &(start, end)).await,
            };
            match done {
                Ok(true) => return Ok(()),
                Err(e @ (AxError::Unresponsive | AxError::Gone)) => return Err(e),
                _ => {}
            }
        }
        Err(AxError::NotSupported)
    }

    /// The pieces from `first` to `last`, each with what of its text is
    /// selected (to its end: `usize::MAX`). At most `MAX_PIECES_SELECTED`,
    /// all within one bound.
    async fn pieces_selected(&self, document: &NodeId, first: &TextPlace, last: &TextPlace) -> AxResult<Vec<(NodeId, usize, usize)>> {
        if first.piece == last.piece {
            return Ok(vec![(first.piece.clone(), first.offset.min(last.offset), first.offset.max(last.offset))]);
        }
        let walk = async {
            let mut out = vec![(first.piece.clone(), first.offset, usize::MAX)];
            let mut current = first.piece.clone();
            while out.len() < MAX_PIECES_SELECTED {
                let Some(next) = self.next_piece(document, &current, true).await? else { break };
                if next == last.piece {
                    out.push((next, 0, last.offset));
                    break;
                }
                out.push((next.clone(), 0, usize::MAX));
                current = next;
            }
            Ok(out)
        };
        tokio::time::timeout(self.caller.timeout * WALK_DEADLINES * 2, walk).await.map_err(|_| AxError::Unresponsive)?
    }

    /// One selection over `document`, from `start` to `end`. False when the
    /// browser does not take it.
    async fn select_whole(&self, document: &NodeId, start: &(NodeId, i32), end: &(NodeId, i32)) -> AxResult<bool> {
        let selections: Vec<TextSelection> = vec![(reference(&start.0)?, start.1, reference(&end.0)?, end.1, false)];
        match self.caller.call::<_, bool>(&document.app, &document.path, IFACE_DOCUMENT, "SetTextSelections", &(selections,)).await {
            Ok(taken) => Ok(taken),
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(_) => Ok(false),
        }
    }
}
