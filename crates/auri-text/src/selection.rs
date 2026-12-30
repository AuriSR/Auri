//! What changed between two selections.

use crate::Range;

/// One part of a selection change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionChange {
    Selected(Range),
    Unselected(Range),
}

/// The ranges that became selected or unselected going from `old` to `new`.
/// `None` is "nothing selected". At most two changes result.
pub fn selection_change(old: Option<Range>, new: Option<Range>) -> Vec<SelectionChange> {
    let old = old.filter(|r| !r.is_empty());
    let new = new.filter(|r| !r.is_empty());
    match (old, new) {
        (None, None) => Vec::new(),
        (None, Some(n)) => vec![SelectionChange::Selected(n)],
        (Some(o), None) => vec![SelectionChange::Unselected(o)],
        (Some(o), Some(n)) if o.end <= n.start || n.end <= o.start => {
            vec![SelectionChange::Unselected(o), SelectionChange::Selected(n)]
        }
        (Some(o), Some(n)) => {
            let mut out = Vec::new();
            let mut part = |start: usize, end: usize, selected: bool| {
                if start < end {
                    let r = Range { start, end };
                    out.push(if selected { SelectionChange::Selected(r) } else { SelectionChange::Unselected(r) });
                }
            };
            // before the common part
            part(n.start.min(o.start), n.start.max(o.start), n.start < o.start);
            // after the common part
            part(n.end.min(o.end), n.end.max(o.end), n.end > o.end);
            out
        }
    }
}

/// What is selected once `removed` characters at `at` are gone and `inserted`
/// ones stand there: the same text, or what is left of it.
pub fn selection_after_edit(selection: Option<Range>, at: usize, removed: usize, inserted: usize) -> Option<Range> {
    let gone = |offset: usize| if offset >= at + removed { offset - removed } else { offset.min(at) };
    let selection = selection.map(|r| Range { start: gone(r.start), end: gone(r.end) }).filter(|r| !r.is_empty())?;
    // What is inserted right before or right after it is no part of it.
    let start = if selection.start >= at { selection.start + inserted } else { selection.start };
    let end = if selection.end > at { selection.end + inserted } else { selection.end };
    Some(Range { start, end })
}

#[cfg(test)]
mod tests {
    use super::*;
    use SelectionChange::*;

    fn r(start: usize, end: usize) -> Option<Range> {
        Some(Range { start, end })
    }
    fn rr(start: usize, end: usize) -> Range {
        Range { start, end }
    }

    #[test]
    fn growing_shrinking_and_replacing() {
        assert_eq!(selection_change(None, r(3, 4)), vec![Selected(rr(3, 4))]);
        assert_eq!(selection_change(r(3, 4), r(3, 6)), vec![Selected(rr(4, 6))]);
        assert_eq!(selection_change(r(3, 6), r(3, 5)), vec![Unselected(rr(5, 6))]);
        assert_eq!(selection_change(r(3, 6), r(1, 6)), vec![Selected(rr(1, 3))]);
        assert_eq!(selection_change(r(1, 6), r(2, 6)), vec![Unselected(rr(1, 2))]);
        assert_eq!(selection_change(r(3, 6), None), vec![Unselected(rr(3, 6))]);
        assert_eq!(selection_change(r(0, 2), r(5, 9)), vec![Unselected(rr(0, 2)), Selected(rr(5, 9))]);
        assert_eq!(selection_change(r(2, 4), r(0, 9)), vec![Selected(rr(0, 2)), Selected(rr(4, 9))]);
        assert_eq!(selection_change(r(2, 4), r(2, 4)), vec![]);
        assert_eq!(selection_change(r(2, 2), None), vec![], "an empty range is no selection");
    }

    #[test]
    fn a_selection_keeps_its_text_when_text_goes_or_comes_around_it() {
        for ((at, removed, inserted), left) in [
            ((0, 2, 0), r(1, 4)),
            ((6, 3, 0), r(3, 6)),
            ((4, 1, 0), r(3, 5)),
            ((2, 2, 0), r(2, 4)),
            ((3, 3, 0), None),
            ((0, 9, 1), None),
            ((3, 0, 2), r(5, 8)),
            ((6, 0, 2), r(3, 6)),
            ((4, 0, 2), r(3, 8)),
        ] {
            assert_eq!(selection_after_edit(r(3, 6), at, removed, inserted), left, "{at} {removed} {inserted}");
        }
        assert_eq!(selection_after_edit(None, 0, 0, 4), None);
    }
}
