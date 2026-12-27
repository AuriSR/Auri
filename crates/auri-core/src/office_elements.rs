//! The list of the elements of a text document of LibreOffice, and looking
//! for text in it, in the windows (or the spoken list) of browse mode.

use super::nav::{Found, What};
use super::*;
use crate::core::find::{needle_of, occurrence_of};
use crate::core::modal::{one_line, ElementsList, Item, KINDS, OFFICE_KINDS};
use auri_ax::{AxResult, MarkKind, TextMark};
use futures_util::future::join_all;

/// Elements listed at most, and how long listing them may take.
const MAX_LISTED: usize = 500;
const LIST_BUDGET: Duration = Duration::from_millis(2000);
/// How long looking for a text may take.
const FIND_BUDGET: Duration = Duration::from_secs(3);
/// Paragraphs walked at a time, and asked at once.
const WALKED_AT_ONCE: usize = 64;
const ASKED_AT_ONCE: usize = 16;
/// Characters of a paragraph looked through, and of a label.
const MAX_LOOKED_THROUGH: i32 = 100_000;
const MAX_LABEL: i32 = 400;

/// Where a listed element stands. LibreOffice does away with the object of
/// a paragraph that is not on the screen a while after Auri asked for it:
/// the paragraph is found again by the way that led to it.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::core) struct Placed {
    /// How many paragraphs after the one with the caret; before it: less than 0.
    paragraphs: i32,
    /// Where in the text of its paragraph.
    start: i32,
}

/// A paragraph, how many after the caret's it is, and what it holds.
type Holding = (NodeId, i32, Vec<TextMark>);

impl<P: Provider> Core<P> {
    /// The elements of a kind of a document, in its order, the list on the
    /// one the caret is on or after. The caret: its paragraph, and where in it.
    pub(in crate::core) async fn office_elements(&self, kind: usize, (from, caret): (NodeId, i32)) -> AxResult<ElementsList> {
        let (_, target) = KINDS[kind];
        // A document of an office program has no fields, buttons or landmarks.
        if !OFFICE_KINDS.contains(&KINDS[kind].0) {
            return Ok(ElementsList::new(kind, Vec::new(), 0, false));
        }
        let began = Tick::now();
        let own = self.provider.text_marks(&from, target).await?;
        let mut more = false;
        let mut before: Vec<Holding> = Vec::new();
        let mut after: Vec<Holding> = Vec::new();
        // Half of the time at most for what is before the caret: what is after it is listed too.
        for (forward, out, budget) in [(false, &mut before, LIST_BUDGET / 2), (true, &mut after, LIST_BUDGET)] {
            let deadline = began + budget;
            let mut last = from.clone();
            let mut passed = 0;
            loop {
                if Tick::now() >= deadline || out.iter().map(|(_, _, marks)| marks.len()).sum::<usize>() >= MAX_LISTED {
                    more = true;
                    break;
                }
                let some = self.marked_from(&last, forward, target).await?;
                let Some((reached, _)) = some.last() else { break };
                last = reached.clone();
                for (node, marks) in some {
                    passed += if forward { 1 } else { -1 };
                    if !marks.is_empty() {
                        out.push((node, passed, marks));
                    }
                }
            }
        }
        before.reverse();
        let passed = before.iter().map(|(_, _, marks)| marks.len()).sum::<usize>() + own.iter().filter(|m| m.start <= caret).count();
        let marks: Vec<(NodeId, i32, TextMark)> = before
            .into_iter()
            .chain([(from, 0, own)])
            .chain(after)
            .flat_map(|(node, paragraphs, marks)| marks.into_iter().map(move |m| (node.clone(), paragraphs, m)))
            .collect();
        // Those around the caret, where there are too many.
        let first = if marks.len() > MAX_LISTED { passed.saturating_sub(MAX_LISTED / 2).min(marks.len() - MAX_LISTED) } else { 0 };
        more |= marks.len() > MAX_LISTED;
        let shown: Vec<(NodeId, i32, TextMark)> = marks.into_iter().skip(first).take(MAX_LISTED).collect();
        let mut items = Vec::with_capacity(shown.len());
        for some in shown.chunks(ASKED_AT_ONCE) {
            let named = join_all(some.iter().map(|(node, paragraphs, mark)| async move {
                let label = one_line(&self.office_label(node, mark).await);
                let level = match mark.kind {
                    MarkKind::Heading(level) => Some(level).filter(|l| *l > 0),
                    _ => None,
                };
                (!label.is_empty()).then(|| Item { node: node.clone(), placed: Placed { paragraphs: *paragraphs, start: mark.start }, label, level })
            }))
            .await;
            items.extend(named);
        }
        // One with nothing to be called by is not listed, and does not count.
        let current = items.iter().take((passed - first.min(passed)).saturating_sub(1)).flatten().count();
        let items: Vec<Item> = items.into_iter().flatten().collect();
        Ok(ElementsList::new(kind, items, current, more))
    }

    /// What an element is called in the list.
    async fn office_label(&self, node: &NodeId, mark: &TextMark) -> String {
        if mark.kind == MarkKind::Comment {
            let comment = self.provider.comment_at(node, mark.start).await.ok().flatten();
            return comment
                .map_or_else(String::new, |c| self.office_msg(OfficeMessage::CommentText { text: c.text, author: c.author, date: c.date }));
        }
        let text = self.provider.text_range(node, mark.start, mark.end.min(mark.start + MAX_LABEL)).await.unwrap_or_default();
        let change = match mark.kind {
            MarkKind::Inserted => OfficeMessage::Inserted,
            MarkKind::Deleted => OfficeMessage::Deleted,
            MarkKind::Reformatted => OfficeMessage::Reformatted,
            _ => return text,
        };
        format!("{text}, {}", self.office_msg(change))
    }

    /// An element of the list was chosen: the caret goes to it, and a link
    /// is followed when it was to be activated.
    pub(in crate::core) async fn go_to_office_element(&mut self, node: NodeId, placed: Placed, activate: bool, at: Instant) {
        let target = KINDS[self.kind_listed()].1;
        let (node, marks) = match self.provider.text_marks(&node, target).await {
            Ok(marks) => (node, marks),
            Err(_) => {
                let Some((from, _)) = self.office_caret() else { return };
                let away = usize::try_from(placed.paragraphs.unsigned_abs()).unwrap_or(0);
                let way = self.provider.paragraphs_from(&from, placed.paragraphs > 0, away).await;
                let Some(node) = way.ok().filter(|way| way.len() == away).and_then(|mut way| way.pop()) else { return self.unread(Some(node)) };
                match self.provider.text_marks(&node, target).await {
                    Ok(marks) => (node, marks),
                    Err(e) => return self.say_document_error(e, at),
                }
            }
        };
        let start = placed.start;
        let mark = marks.into_iter().find(|m| m.start == start);
        // The document was changed meanwhile: its line is read.
        let (end, what) = mark.map_or((start, What::Line), |m| (m.end, What::Mark(m.kind)));
        if activate {
            if let What::Mark(MarkKind::Link(address)) = &what {
                let text = self.provider.text_range(&node, start, end).await.unwrap_or_default();
                let address = address.clone();
                return self.follow_office_address(&address, &text, at).await;
            }
        }
        self.land_in_office(Found { node, start, end, text: String::new(), what }, at).await
    }

    /// Look for `text` from the caret on (back from it, when not `forward`),
    /// and read the line it is in.
    pub(in crate::core) async fn find_in_office(&mut self, text: &str, case_sensitive: bool, forward: bool, at: Instant) {
        let (Some(document), Some((from, caret))) = (self.office_text_here().cloned(), self.office_caret()) else { return };
        let needle = needle_of(text, case_sensitive);
        let search = |text: &str, from: usize, before: Option<usize>| {
            let chars: Vec<char> = text.chars().collect();
            occurrence_of(&chars, &needle, from, before.map(|b| b.min(chars.len())), case_sensitive).and_then(|at| i32::try_from(at).ok())
        };
        let found_at = |node: NodeId, start: i32| Found { node, start, end: start, text: String::new(), what: What::Line };
        let own = match self.paragraph_text(&from, MAX_LOOKED_THROUGH).await {
            Ok(own) => own,
            Err(e) => return self.say_document_error(e, at),
        };
        let caret = usize::try_from(caret).unwrap_or(0);
        let near = if forward { search(&own, caret + 1, None) } else { search(&own, 0, Some(caret)) };
        if let Some(start) = near {
            return self.land_in_office(found_at(from, start), at).await;
        }
        let deadline = Tick::now() + FIND_BUDGET;
        let mut last = from;
        loop {
            let paragraphs = match self.provider.paragraphs_from(&last, forward, WALKED_AT_ONCE).await {
                Ok(paragraphs) => paragraphs,
                Err(e) => return self.say_document_error(e, at),
            };
            let Some(reached) = paragraphs.last() else { return self.tell_not_found(&document, text, at) };
            last = reached.clone();
            for some in paragraphs.chunks(ASKED_AT_ONCE) {
                let texts = join_all(some.iter().map(|p| self.paragraph_text(p, MAX_LOOKED_THROUGH))).await;
                for (node, text) in some.iter().zip(texts) {
                    let text = text.unwrap_or_default();
                    let there = if forward { search(&text, 0, None) } else { search(&text, 0, Some(usize::MAX)) };
                    if let Some(start) = there {
                        return self.land_in_office(found_at(node.clone(), start), at).await;
                    }
                }
            }
            if Tick::now() >= deadline {
                return self.land_in_office(Found { node: last, start: 0, end: 0, text: String::new(), what: What::Stopped }, at).await;
            }
        }
    }
}
