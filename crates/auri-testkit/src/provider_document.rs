//! What the in-memory provider answers of documents: finding, positions,
//! stepping through them, their pieces of text.

use super::*;
use crate::web::is_landmark;

impl MockProvider {
    /// The object has the role of a link and is none to follow, which only a
    /// question to it tells.
    pub fn set_not_followed(&self, id: &NodeId) {
        self.lock().not_followed.push(id.clone());
    }

    pub(crate) async fn document_find_all(&self, document: &NodeId, target: Target) -> AxResult<Vec<NodeId>> {
        let mut g = self.lock();
        g.searches += 1;
        if g.unresponsive_apps.contains(&document.app) {
            return Err(AxError::Unresponsive);
        }
        let wanted = |n: &MockNode| {
            let s = &n.snapshot;
            target.roles().contains(&s.role())
                && match target {
                    Target::Heading(Some(level)) => s.level == Some(u32::from(level)),
                    Target::VisitedLink => s.states.contains(State::Visited),
                    Target::UnvisitedLink => !s.states.contains(State::Visited),
                    // A combo box is a field to type into when text can be typed into it.
                    Target::Edit if s.role() == Role::ComboBox => s.states.contains(State::Editable),
                    _ => true,
                }
        };
        // Kinds that states decide, whatever the role.
        let wanted = |id: &NodeId, n: &MockNode| match target {
            Target::Focusable => n.snapshot.states.contains(State::Focusable) && n.snapshot.role() != Role::Document,
            Target::Error => n.snapshot.states.contains(State::InvalidEntry),
            Target::Grouping => wanted(n) && !n.snapshot.name.trim().is_empty(),
            Target::Clickable => g.web.clickable_element(id, n.snapshot.role()),
            Target::Table => wanted(n) && !g.web.layout.contains(id),
            Target::Landmark => is_landmark(&n.snapshot),
            _ => wanted(n),
        };
        // As in a browser, nothing tells what a reference is.
        if target == Target::Reference {
            return Err(AxError::NotSupported);
        }
        let there = |id: &NodeId, n: &MockNode| !n.gone || g.found_though_gone.contains(id);
        Ok(g.order.iter().filter(|id| g.inside(id, document) && g.nodes.get(*id).is_some_and(|n| there(id, n) && wanted(id, n))).cloned().collect())
    }

    pub(crate) async fn document_position(&self, node: &NodeId, document: &NodeId) -> AxResult<Vec<i32>> {
        let mut g = self.lock();
        g.positions.push(node.clone());
        if g.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        if g.nodes.get(node).is_some_and(|n| n.gone) {
            return Err(AxError::Gone);
        }
        let mut path = Vec::new();
        let mut cur = node.clone();
        while &cur != document {
            let parent = g.nodes.get(&cur).and_then(|n| n.parent.clone()).ok_or(AxError::Gone)?;
            let index = g.order.iter().filter(|id| g.nodes.get(*id).is_some_and(|n| n.parent.as_ref() == Some(&parent))).position(|id| id == &cur);
            // Between these are the places of runs, as the platform's provider gives them.
            path.push(index.ok_or(AxError::Gone)? as i32 * 2 + 1);
            cur = parent;
            if path.len() > 64 {
                return Err(AxError::Gone);
            }
        }
        path.reverse();
        Ok(path)
    }

    pub(crate) async fn document_at_position(&self, document: &NodeId, position: &[i32]) -> AxResult<NodeId> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&document.app) {
            return Err(AxError::Unresponsive);
        }
        g.nodes.get(document).filter(|n| !n.gone).ok_or(AxError::Gone)?;
        let mut cur = document.clone();
        for index in position {
            let child = g.order.iter().filter(|id| g.nodes.get(*id).is_some_and(|n| !n.gone && n.parent.as_ref() == Some(&cur))).nth(*index as usize / 2);
            match child {
                Some(child) => cur = child.clone(),
                None => break,
            }
        }
        Ok(cur)
    }

    pub(crate) async fn document_document_url(&self, document: &NodeId) -> AxResult<Option<String>> {
        let mut g = self.lock();
        g.web.addresses_asked += 1;
        if g.unresponsive_apps.contains(&document.app) {
            return Err(AxError::Unresponsive);
        }
        g.nodes.get(document).filter(|n| !n.gone).ok_or(AxError::Gone)?;
        Ok(g.addresses.get(document).cloned())
    }

    pub(crate) async fn document_link_target(&self, node: &NodeId) -> AxResult<Option<String>> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        Ok(g.addresses.get(node).cloned())
    }

    pub(crate) async fn document_step(&self, document: &NodeId, from: &NodeId, forward: bool) -> AxResult<Option<NodeId>> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&document.app) {
            return Err(AxError::Unresponsive);
        }
        // What is read: the objects of the document that have nothing inside
        // them, and those whose text holds what is inside them.
        let has_children = |id: &NodeId| g.nodes.values().any(|n| n.parent.as_ref() == Some(id) && !n.gone);
        let is_piece = |id: &NodeId| g.inline.contains_key(id) || (!has_children(id) && g.inline_in(id).is_none());
        let from = &g.inline_in(from).unwrap_or_else(|| from.clone());
        let stops: Vec<&NodeId> =
            g.order.iter().filter(|id| g.inside(id, document) && g.nodes.get(*id).is_some_and(|n| !n.gone) && is_piece(id)).collect();
        // Backwards from the document itself: its last piece.
        if from == document && !forward {
            return Ok(stops.last().map(|s| (*s).clone()));
        }
        let at = g.order.iter().position(|id| id == from);
        let place = |id: &NodeId| g.order.iter().position(|o| o == id);
        Ok(match (at, forward) {
            (None, true) => stops.first().map(|s| (*s).clone()),
            (None, false) => None,
            (Some(at), true) => stops.iter().find(|s| place(s).is_some_and(|p| p > at)).map(|s| (*s).clone()),
            (Some(at), false) => stops.iter().rev().find(|s| place(s).is_some_and(|p| p < at) && !g.inside(from, s)).map(|s| (*s).clone()),
        })
    }

    pub(crate) async fn document_step_past(&self, document: &NodeId, node: &NodeId) -> AxResult<Option<NodeId>> {
        let mut from = node.clone();
        // On through the pieces until one is no longer inside `node`.
        for _ in 0..10_000 {
            match self.step(document, &from, true).await? {
                Some(next) if self.lock().inside(&next, node) => from = next,
                other => return Ok(other),
            }
        }
        Ok(None)
    }

    pub(crate) async fn document_reading_text(&self, node: &NodeId) -> AxResult<String> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        let n = g.nodes.get(node).filter(|n| !n.gone).ok_or(AxError::Gone)?;
        Ok(g.content.get(node).cloned().unwrap_or_else(|| n.snapshot.name.clone()))
    }

    pub(crate) async fn document_piece_of(&self, document: &NodeId, node: &NodeId) -> AxResult<(NodeId, bool)> {
        let inside = {
            let g = self.lock();
            if g.unresponsive_apps.contains(&node.app) {
                return Err(AxError::Unresponsive);
            }
            g.nodes.get(node).filter(|n| !n.gone).ok_or(AxError::Gone)?;
            if let Some(piece) = g.inline_in(node) {
                return Ok((piece, true));
            }
            let holds = g.nodes.values().any(|n| n.parent.as_ref() == Some(node) && !n.gone) && !g.inline.contains_key(node);
            if !holds {
                return Ok((node.clone(), true));
            }
            g.order.iter().position(|id| id == node)
        };
        // Something that holds pieces: the first of them.
        match self.step(document, node, true).await? {
            Some(first) if inside.is_some() && self.lock().inside(&first, node) => Ok((first, false)),
            _ => Ok((node.clone(), true)),
        }
    }

    pub(crate) async fn document_piece_text(&self, node: &NodeId) -> AxResult<auri_ax::PieceText> {
        let mut g = self.lock();
        if g.unresponsive_apps.contains(&node.app) {
            return Err(AxError::Unresponsive);
        }
        g.text_reads += 1;
        g.nodes.get(node).filter(|n| !n.gone).ok_or(AxError::Gone)?;
        let (text, inside) = g.flat(node);
        let mut inline: Vec<auri_ax::Inline> = inside
            .iter()
            .filter_map(|(start, end, object)| {
                let o = g.nodes.get(object).filter(|o| !o.gone)?;
                Some(auri_ax::Inline {
                    start: *start,
                    end: *end,
                    node: object.clone(),
                    role: o.snapshot.role(),
                    states: o.snapshot.states,
                    current: o.snapshot.current,
                    details: o.snapshot.details,
                    description: o.snapshot.description_for_hearing.then(|| o.snapshot.description.clone()),
                    math: g.math.get(object).cloned(),
                    level: o.snapshot.level,
                })
            })
            .collect();
        inline.sort_by_key(|i| (i.start, std::cmp::Reverse(i.end)));
        Ok(auri_ax::PieceText { text, inline, truncated: false, languages: Vec::new() })
    }
}
