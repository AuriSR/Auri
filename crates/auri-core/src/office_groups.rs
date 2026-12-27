//! The things of a text document of LibreOffice that are many paragraphs
//! one after the other: a table, a list, a quotation. The first of them is
//! where a key goes, and comma goes past the last.

use super::nav::{Found, Search, What, SEARCH_BUDGET};
use super::*;
use auri_ax::{AxResult, MarkKind, Target};

/// Items of a list that are counted.
const MAX_ITEMS: usize = 500;

/// The group a paragraph with these marks is in goes on from the one met
/// before it, on the way `forward` or back.
fn goes_on(before: Option<&MarkKind>, now: &MarkKind, forward: bool) -> bool {
    match (before, now) {
        // Back in the table around the one that ended is no table entered.
        (Some(MarkKind::Table(before)), MarkKind::Table(now)) => now.first().is_some_and(|table| before.contains(table)),
        (Some(MarkKind::Item(before)), MarkKind::Item(now)) if forward => before.goes_on_with(now),
        (Some(MarkKind::Item(before)), MarkKind::Item(now)) => now.goes_on_with(before),
        (Some(before), now) => before == now,
        (None, _) => false,
    }
}

/// Whether a paragraph with the mark `now` is still in the group of `last`,
/// the mark of the paragraph met before it on the way `forward` or back: of
/// a table, whatever tables are inside it.
fn still_in(last: &MarkKind, now: Option<&MarkKind>, forward: bool) -> bool {
    match (last, now) {
        (MarkKind::Table(table), Some(MarkKind::Table(around))) => table.first().is_some_and(|t| around.contains(t)),
        (last, Some(now)) => goes_on(Some(last), now, forward),
        (_, None) => false,
    }
}

/// The first paragraph of a group, as what is gone to.
fn first_of(node: NodeId, kind: MarkKind) -> Found {
    let what = if matches!(kind, MarkKind::Item(_)) { What::List(1) } else { What::Mark(kind) };
    Found { node, start: 0, end: 0, text: String::new(), what }
}

impl<P: Provider> Core<P> {
    /// The first paragraph of the next (or previous) table, list or
    /// quotation. The one the caret is in is not the previous one.
    pub(super) async fn next_group(&self, from: &NodeId, own: Option<MarkKind>, target: Target, forward: bool) -> AxResult<Search> {
        let deadline = Tick::now() + SEARCH_BUDGET;
        let mut before = own;
        let mut last = from.clone();
        // Going back, the last paragraph of the group is met first.
        let mut met: Option<(NodeId, MarkKind)> = None;
        loop {
            let some = self.marked_from(&last, forward, target).await?;
            let Some((reached, _)) = some.last() else {
                return Ok(met.map_or(Search::Nothing, |(node, kind)| Search::Found(first_of(node, kind))));
            };
            last = reached.clone();
            for (node, marks) in some {
                let now = marks.into_iter().next().map(|m| m.kind);
                if let Some((first, kind)) = met.as_mut() {
                    if !still_in(kind, now.as_ref(), forward) {
                        return Ok(Search::Found(first_of(first.clone(), kind.clone())));
                    }
                    *first = node;
                    if let Some(item @ MarkKind::Item(_)) = now {
                        *kind = item;
                    }
                    continue;
                }
                if let Some(kind) = now.as_ref().filter(|now| !goes_on(before.as_ref(), now, forward)) {
                    if forward {
                        return Ok(Search::Found(first_of(node, kind.clone())));
                    }
                    met = Some((node, kind.clone()));
                }
                before = now;
            }
            if Tick::now() >= deadline {
                // Of a group met going back, what was seen of it is gone to.
                return Ok(met.map_or(Search::Stopped(last), |(node, kind)| Search::Found(first_of(node, kind))));
            }
        }
    }

    /// How many items the list that starts with the paragraph `first` has.
    pub(super) async fn items_from(&self, first: &NodeId) -> usize {
        let mut count = 1;
        let mut last = first.clone();
        let own = self.provider.text_marks(first, Target::ListItem).await.unwrap_or_default();
        let Some(mut item) = own.into_iter().next().map(|m| m.kind) else { return count };
        while count < MAX_ITEMS {
            let Ok(some) = self.marked_from(&last, true, Target::ListItem).await else { break };
            let Some((reached, _)) = some.last() else { break };
            last = reached.clone();
            for (_, marks) in some {
                match marks.into_iter().next().map(|m| m.kind).filter(|now| goes_on(Some(&item), now, true)) {
                    Some(now) => item = now,
                    None => return count,
                }
                count += 1;
            }
        }
        count
    }

    /// Comma and Shift+comma: past the end, or to the start, of the table or
    /// the list the caret is in.
    pub(super) async fn leave_office_container(&mut self, past_end: bool, at: Instant) {
        let Some((from, _)) = self.office_caret() else { return };
        for target in [Target::Table, Target::List] {
            let own = match self.provider.text_marks(&from, target).await {
                Ok(marks) => marks.into_iter().next().map(|m| m.kind),
                Err(e) => return self.say_document_error(e, at),
            };
            let Some(own) = own else { continue };
            let to = match self.edge_of_group(&from, &own, target, past_end).await {
                Ok(Search::Found(to)) => to,
                // Nothing after it: the caret stays at the end of the document.
                Ok(Search::Nothing) => return self.say_result(&self.msg(Message::Bottom), Some(at)),
                // Still inside it: that is told, and the key goes on from there.
                Ok(Search::Stopped(node)) => Found { node, start: 0, end: 0, text: String::new(), what: What::Stopped },
                Err(e) => return self.say_document_error(e, at),
            };
            return self.land_in_office(to, at).await;
        }
        self.say_result(&self.msg(Message::NotInContainer), Some(at));
    }

    /// The first paragraph after the group the paragraph `from` is in, or
    /// the first one of the group itself.
    async fn edge_of_group(&self, from: &NodeId, own: &MarkKind, target: Target, past_end: bool) -> AxResult<Search> {
        let deadline = Tick::now() + SEARCH_BUDGET;
        let line = |node: NodeId| Search::Found(Found { node, start: 0, end: 0, text: String::new(), what: What::Line });
        let mut within = own.clone();
        let mut last = from.clone();
        loop {
            let some = self.marked_from(&last, past_end, target).await?;
            if some.is_empty() {
                return Ok(if past_end { Search::Nothing } else { line(last) });
            }
            for (node, marks) in some {
                let now = marks.into_iter().next().map(|m| m.kind);
                if !still_in(&within, now.as_ref(), past_end) {
                    return Ok(line(if past_end { node } else { last }));
                }
                if let Some(item @ MarkKind::Item(_)) = now {
                    within = item;
                }
                last = node;
            }
            if Tick::now() >= deadline {
                return Ok(Search::Stopped(last));
            }
        }
    }
}
