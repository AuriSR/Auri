//! Comparing two looks at a terminal's screen.

use auri_text::Range;

/// Lines that must still be there, further up or down, for a screen to count as scrolled.
const SCROLL_OVERLAP: usize = 3;
/// Lines compared at most while looking for how a screen scrolled: far more
/// than any screen needs, where a wrong guess differs at its first line. A
/// screen that needs more (one of many alike lines) is taken as redrawn.
const MAX_COMPARED_LINES: usize = 200_000;

/// Whether `a` and `b` hold the same lines, what was compared taken from
/// `budget`. `None` once the budget is spent.
fn same_lines(a: &[String], b: &[String], budget: &mut usize) -> Option<bool> {
    if a.len() != b.len() {
        return Some(false);
    }
    let alike = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    *budget = budget.checked_sub((alike + 1).min(a.len()))?;
    Some(alike == a.len())
}

/// How many lines of `text` lie before `offset`.
pub(super) fn row_of(text: &[char], offset: usize) -> usize {
    text[..offset.min(text.len())].iter().filter(|c| **c == '\n').count()
}

/// The line of `text` that `offset` is on, without its line break.
pub(super) fn line_around(text: &[char], offset: usize) -> Range {
    let offset = offset.min(text.len());
    let start = text[..offset].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
    let end = text[offset..].iter().position(|c| *c == '\n').map_or(text.len(), |i| offset + i);
    Range { start, end }
}

/// What changed between two looks at a screen: where, what went, what came.
/// Screens are compared line by line first: a screen that scrolled shows its
/// old lines further up, and what is new is what follows them.
pub(super) fn difference(old: &[char], new: &[char]) -> Option<(usize, String, String)> {
    if old == new {
        return None;
    }
    // What the two have in common at both ends, and what lies between.
    let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let most = old.len().min(new.len()) - prefix;
    let suffix = old.iter().rev().zip(new.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
    let went: String = old[prefix..old.len() - suffix].iter().collect();
    let came: String = new[prefix..new.len() - suffix].iter().collect();
    // A change inside one line (typing, erasing, a line of the history
    // recalled) is exactly that.
    if !went.contains('\n') && !came.contains('\n') {
        return Some((prefix, went, came));
    }
    let lines = |text: &[char]| -> Vec<String> {
        let mut rows: Vec<String> = text.iter().collect::<String>().split('\n').map(str::to_string).collect();
        while rows.last().is_some_and(|r| r.trim().is_empty()) {
            rows.pop();
        }
        rows
    };
    let (before, after) = (lines(old), lines(new));
    // Only empty rows came or went below the text (Enter, before the command writes anything).
    if before == after {
        return Some((prefix, went, came));
    }
    let mut budget = MAX_COMPARED_LINES;
    let mut spent = false;
    if let Some(last) = before.len().checked_sub(1) {
        // The old lines, from the `scrolled`-th on, still stand at the top
        // (the last of them may have grown): what follows them is new.
        for scrolled in 0..before.len() {
            let kept = &before[scrolled..last];
            if after.len() <= kept.len() {
                continue;
            }
            let Some(same) = same_lines(&after[..kept.len()], kept, &mut budget) else {
                spent = true;
                break;
            };
            let fits = same && after[kept.len()].starts_with(before[last].as_str());
            if fits && (scrolled > 0 || after.len() > before.len() || after[kept.len()] != before[last]) {
                // Where the new text starts: after the lines that stayed, and
                // after what the last of the old lines already said.
                let mut at = after[..kept.len()].iter().map(|row| row.chars().count() + 1).sum::<usize>() + before[last].chars().count();
                let grown = &after[kept.len()][before[last].len()..];
                let below = after[kept.len() + 1..].join("\n");
                let came = match (grown.is_empty(), below.is_empty()) {
                    (true, _) => {
                        at += 1;
                        below
                    }
                    (false, true) => grown.to_string(),
                    (false, false) => format!("{grown}\n{below}"),
                };
                return Some((at, String::new(), came));
            }
        }
    }
    // A screen that scrolled under a line that stays (the prompt of a
    // pager, the status line of an editor): the lines that came into view,
    // at the bottom when it went forward, at the top when it went back.
    if !spent && before.len() >= SCROLL_OVERLAP + 2 && after.len() >= SCROLL_OVERLAP + 2 {
        let (old_body, new_body) = (&before[..before.len() - 1], &after[..after.len() - 1]);
        let offset_of = |row: usize| after[..row].iter().map(|r| r.chars().count() + 1).sum::<usize>();
        for by in 1..old_body.len().saturating_sub(SCROLL_OVERLAP) {
            let stays = old_body.len() - by;
            if new_body.len() > stays {
                match same_lines(&old_body[by..], &new_body[..stays], &mut budget) {
                    None => break,
                    Some(true) => return Some((offset_of(stays), String::new(), new_body[stays..].join("\n"))),
                    Some(false) => {}
                }
            }
            if new_body.len() > by && old_body.len() >= new_body.len() - by {
                match same_lines(&new_body[by..], &old_body[..new_body.len() - by], &mut budget) {
                    None => break,
                    Some(true) => return Some((0, String::new(), new_body[..by].join("\n"))),
                    Some(false) => {}
                }
            }
        }
    }
    // More than one line changed (the screen was redrawn, cleared, or
    // scrolled further than it is high): what is there now is taken in
    // whole lines, as far as the last one that is not empty.
    let start = line_around(new, prefix).start;
    let end = line_around(new, new.len() - suffix).end;
    let came: String = new[start..end.max(start)].iter().collect();
    Some((start, went, came.trim_end_matches('\n').to_string()))
}

/// True for what a terminal writes that is not text: the codes of an arrow key shown as they are.
pub(super) fn is_noise(text: &str) -> bool {
    let trimmed = text.trim();
    trimmed.starts_with("\u{1b}[") || trimmed.starts_with("^[[") || trimmed.starts_with("^[O")
}
