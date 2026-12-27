//! How two frames of a terminal's screen differ, as far as it tells what
//! kind of change it was: lines that went on, a region that scrolled, a
//! command that wrote below where the cursor was.

use crate::cell::Cell;
use crate::elements::pane;
use crate::erased::{beyond, letter};
use crate::frame::{Frame, Line};
use crate::tracker::{Event, Key, Unit};
use crate::widgets::{clean, POINTERS};
use std::collections::HashSet;

/// True for a screen a program draws as a whole: it took the terminal's
/// other screen, it hides the cursor, or there is something below the
/// cursor (a shell never has anything below its prompt).
pub fn screenlike(frame: &Frame) -> bool {
    frame.alternate == Some(true) || (frame.styled && frame.hides_cursor()) || below(frame)
}

/// True when there is something below the row of the cursor.
fn below(frame: &Frame) -> bool {
    frame.lines.iter().skip(frame.cursor.0 as usize + 1).any(|l| !l.is_blank())
}

/// True for a screen with nothing on it.
pub(crate) fn blank(frame: &Frame) -> bool {
    frame.lines.iter().all(|line| line.is_blank())
}

/// The rows that are not the same in two frames.
pub(crate) fn changed_rows(old: &Frame, new: &Frame) -> Vec<usize> {
    let rows = old.lines.len().max(new.lines.len());
    (0..rows).filter(|r| old.lines.get(*r).map(|l| &l.cells) != new.lines.get(*r).map(|l| &l.cells)).collect()
}

/// True when the rows of a region went up or down as they are: a pager, a
/// log, the text of an editor scrolling.
pub(crate) fn scrolled(old: &Frame, new: &Frame, changed: &[usize]) -> bool {
    let (Some(first), Some(last)) = (changed.first().copied(), changed.last().copied()) else { return false };
    if last - first < 2 {
        return false;
    }
    (1..=3.min(last - first)).any(|by| {
        let up = (first..=last - by).filter(|r| new.lines.get(*r).map(|l| &l.cells) == old.lines.get(r + by).map(|l| &l.cells)).count();
        let down = (first + by..=last).filter(|r| new.lines.get(*r).map(|l| &l.cells) == old.lines.get(r - by).map(|l| &l.cells)).count();
        4 * up.max(down) >= 3 * (last - first + 1 - by)
    })
}

/// True when every row that changed went on from what it held, or was empty:
/// text a program adds, not text it writes over.
pub(crate) fn grew(old: &Frame, new: &Frame, changed: &[usize]) -> bool {
    !changed.is_empty()
        && changed.iter().all(|row| {
            let before = old.lines.get(*row).map_or(String::new(), |l| l.whole());
            let after = new.lines.get(*row).map_or(String::new(), |l| l.whole());
            after.trim_end().starts_with(before.trim_end()) && after.trim_end().len() > before.trim_end().len()
        })
}

/// A screen the program has to itself: the terminal's other screen, one
/// without a cursor, or one a program that takes single keys draws below the cursor too.
pub(crate) fn own(frame: &Frame) -> bool {
    frame.alternate == Some(true) || (frame.styled && frame.hides_cursor()) || (frame.drawn && frame.alternate.is_some() && below(frame))
}

/// True when what changed lies between where the cursor was and where it
/// is now, further down: a command wrote its lines, in a pane of a program
/// that splits the screen. The last two rows, where such programs keep
/// their own line, apart.
pub(crate) fn flowed(old: &Frame, new: &Frame, changed: &[usize]) -> bool {
    let (was, is) = (old.cursor.0 as usize, new.cursor.0 as usize);
    let rows = new.lines.len();
    let ours: Vec<usize> = changed.iter().copied().filter(|r| *r + 2 < rows).collect();
    new.cursor_visible && is > was && ours.len() > 1 && ours.iter().all(|r| (was..=is).contains(r))
}

/// What a key made a program write on a screen it has to itself, where no
/// control was found: the line the cursor is on when the text around it was
/// drawn anew (an editor opened a file), else the rows that are new, those
/// that only went up or down apart. Of a screen parted in panes, what is in
/// the pane the cursor is in.
pub(crate) fn wrote(old: &Frame, new: &Frame, changed: &[usize]) -> Vec<Event> {
    // A cursor of the program's own is only in the line the user writes in: what it writes is anywhere.
    let (rows, shown) = (new.lines.len(), !new.hides_cursor());
    let (row, column) = (new.cursor.0 as usize, new.cursor.1 as usize);
    let part = |frame: &Frame, row: usize| {
        let (left, right) = if shown { pane(new, &[], row, column) } else { (0, usize::MAX) };
        frame.line(row).map_or(String::new(), |line| line.text(left, right).trim_end().to_string())
    };
    // The screen was only cleared: what the program draws on it comes next.
    if blank(new) {
        return Vec::new();
    }
    let changed: Vec<usize> = changed.iter().copied().filter(|row| part(old, *row) != part(new, *row)).collect();
    let moved = scrolled(old, new, &changed);
    if !moved && !flowed(old, new, &changed) && shown && row + 1 < rows && changed.len() > 3 && changed.contains(&row) {
        return vec![Event::Caret { unit: Unit::Line, text: part(new, row) }];
    }
    let (first, last) = (changed.first().copied().unwrap_or(0), changed.last().copied().unwrap_or(0));
    let held: HashSet<String> = if moved { (first..=last).map(|other| part(old, other)).collect() } else { HashSet::new() };
    let was_there = |row: usize| moved && held.contains(&part(new, row));
    // A mark before a row that says it is the one chosen is no word; a row
    // of a mark alone (the "~" below the end of a text) says nothing.
    let said = |row: usize| spoken(&part(new, row));
    // Without a cursor a row that nearly says what it said is a clock or a meter, not an answer to the key.
    let ticks = |row: usize| !shown && alike(&part(old, row), &part(new, row));
    let text: Vec<String> = changed
        .iter()
        .filter(|row| !was_there(**row) && !ticks(**row))
        .map(|row| said(*row))
        .filter(|text| !text.is_empty() && text != "~")
        .collect();
    if text.is_empty() {
        Vec::new()
    } else {
        vec![Event::Wrote(text.join("\n"))]
    }
}

/// The words of a row: a mark before it that says it is the one chosen is
/// no word, nor is what a picture is drawn with (blocks, dots, stars).
pub(crate) fn spoken(row: &str) -> String {
    let cleaned = clean(row);
    let text = cleaned.trim_start_matches(|c: char| !c.is_ascii() && POINTERS.contains(c));
    let word = |token: &&str| {
        token.chars().any(char::is_alphanumeric)
            || (token.chars().count() <= 3 && token.chars().all(|c| c.is_ascii_punctuation() && c != '*' && c != '.'))
    };
    text.split_whitespace().filter(word).collect::<Vec<_>>().join(" ")
}

/// True for a row written over with nearly what it held: a clock, a mark that turns, a count.
fn alike(before: &str, now: &str) -> bool {
    let same = now.chars().zip(before.chars()).filter(|(a, b)| a == b).count();
    !before.trim().is_empty() && 2 * same >= now.chars().count().max(before.chars().count())
}

/// What a program added, with no key asking for it, to a screen it draws in
/// the terminal's own (an answer that comes word by word): the rows that
/// were empty and hold text now, what went on at the end of a row, and a
/// row that says something else altogether. A row written over with nearly
/// what it held (a mark that turns, a clock, a count of seconds) is not
/// said, nor one that only went to another place.
pub(crate) fn added(old: &Frame, new: &Frame) -> Vec<Event> {
    let shift = new.first.saturating_sub(old.first) as usize;
    let held: Vec<String> = old.lines.iter().map(|line| clean(&line.whole())).collect();
    let mut text = Vec::new();
    for (row, line) in new.lines.iter().enumerate() {
        let now = line.whole();
        let before = row.checked_add(shift).and_then(|at| old.lines.get(at)).map_or(String::new(), |l| l.whole());
        let said = spoken(&now);
        if now == before || said.is_empty() || held.contains(&clean(&now)) {
            continue;
        }
        if clean(&before).is_empty() {
            text.push(said);
        } else if let Some(more) = now.strip_prefix(before.as_str()) {
            text.push(clean(more));
        } else {
            if !alike(&before, &now) {
                text.push(said);
            }
        }
    }
    text.retain(|row| !row.is_empty());
    if text.is_empty() {
        Vec::new()
    } else {
        vec![Event::Wrote(text.join("\n"))]
    }
}

/// What a program shows of `keys` typing keys pressed since the last frame,
/// when `text` is all of it: no more characters than there were keys, or one
/// character over and over, from a key held down.
fn from_keys(text: &str, key: Option<Key>, keys: usize) -> bool {
    let count = text.chars().count();
    let last = text.chars().last();
    let held = || text.chars().all(|c| Some(c) == last);
    count > 0
        && (count <= keys || held())
        && match key {
            Some(Key::Typing(Some(typed))) => last == Some(typed),
            Some(Key::Typing(None)) => true,
            _ => false,
        }
}

/// The text of the first `columns` of `line`, with the blanks it leaves out at its end.
fn padded(line: &Line, columns: usize) -> String {
    let left_out = columns.saturating_sub(line.width());
    line.text(0, columns) + &" ".repeat(left_out)
}

/// What stands in `text` after `letters`, whatever blanks are between these.
/// Those of them that were not in it are left.
fn after<'a>(text: &'a str, letters: &mut Vec<char>) -> Option<&'a str> {
    let mut rest = text.chars();
    let mut found = 0;
    while found < letters.len() {
        match rest.next() {
            Some(c) if c.is_whitespace() => {}
            Some(c) if c == letters[found] => found += 1,
            Some(_) => return None,
            None => break,
        }
    }
    letters.drain(..found);
    Some(rest.as_str())
}

/// What was typed past the edge of a row: `before` stood in it up to the
/// cursor; now `above` does, and the next row up to the cursor is `below`,
/// where the word that did not fit went with what was typed. A blank typed at
/// the edge may be shown nowhere: it is one when as many `keys` were pressed.
fn past_the_edge(before: String, above: &Line, below: String, (columns, keys): (usize, usize)) -> Option<String> {
    let mut letters: Vec<char> = before.chars().filter(|c| !c.is_whitespace()).collect();
    let mut blanks = before.chars().rev().take_while(|c| c.is_whitespace()).count();
    // The blanks before the cursor were typed before.
    let mut new = |text: &str| {
        let known = text.chars().take_while(|c| c.is_whitespace()).count().min(blanks);
        blanks -= known;
        text.chars().skip(known).collect::<String>()
    };
    let whole = above.whole();
    let first = after(&whole, &mut letters)?;
    if !letters.is_empty() {
        let below = after(&below, &mut letters)?;
        return letters.is_empty().then(|| new(below));
    }
    let first = new(first);
    if below.trim().is_empty() {
        // Blanks alone: typed when the row is full and no more of them came than keys, else the program's own.
        let text = first + &" ".repeat(columns.saturating_sub(above.width())) + &below;
        return (!below.is_empty() && text.chars().count() <= keys).then_some(text);
    }
    // The next row may begin with blanks of the program's own.
    let below = below.trim_start();
    let shown = first.chars().count() + below.chars().count();
    let edge = blanks == 0 && above.width() < columns && shown < keys;
    Some(first + if edge { " " } else { "" } + below)
}

/// The characters typed since the last frame, shown where the cursor was,
/// whatever else the keys made the program draw.
pub(crate) fn echoed(old: &Frame, new: &Frame, changed: &[usize], key: Option<Key>, keys: usize) -> Option<String> {
    let ((row, from), (now, to)) = (
        (old.cursor.0 as usize, old.cursor.1 as usize),
        (new.cursor.0 as usize, new.cursor.1 as usize),
    );
    if !new.cursor_visible || !matches!(key, Some(Key::Typing(_))) {
        return None;
    }
    // In a row that is full many a program leaves the cursor on the last character: it stands behind it.
    let edge = (new.columns as usize).saturating_sub(1);
    let behind = |frame: &Frame, row: usize, column: usize| column + usize::from(column == edge && frame.at(row, column) != ' ');
    let (from, to) = (behind(old, row, from), behind(new, now, to));
    let line = new.line(row)?;
    // A key that only moves the cursor writes nothing. Blanks at the end of a row do not show as a change of it.
    let written = |row: usize| changed.contains(&row);
    // Nothing but the frame the program draws around the text.
    let ends = |line: &Line| !line.cells.iter().skip(from).any(|c| letter(*c));
    let text = if now == row && to > from && (written(row) || (ends(line) && old.line(row).is_some_and(ends))) {
        (from..to).map(|column| new.at(row, column)).filter(|c| *c != Cell::TAIL).collect::<String>()
    } else if now == row + 1 && (written(now) || new.line(now)?.is_blank()) {
        past_the_edge(padded(old.line(row)?, from), line, padded(new.line(now)?, to), (new.columns as usize, keys))
            .or_else(|| beyond(new, old, row).filter(|text| !text.is_empty()))?
    } else {
        return None;
    };
    from_keys(&text, key, keys).then_some(text)
}

/// Keys wrote characters, or took one away, where the program draws a cursor
/// of its own: the places of `row` that are not what they were.
pub(crate) fn typed(old: &Frame, new: &Frame, row: usize, key: Option<Key>, keys: usize) -> Vec<Event> {
    let (Some(before), Some(after)) = (old.line(row), new.line(row)) else { return Vec::new() };
    let differ: Vec<usize> = (0..before.width().max(after.width())).filter(|column| before.at(*column) != after.at(*column)).collect();
    let Some(at) = differ.first().copied() else { return Vec::new() };
    if key == Some(Key::Erase) {
        let one = differ.len() == 1 && after.at(at) == ' ';
        return if one { vec![Event::Caret { unit: Unit::Character, text: before.at(at).to_string() }] } else { Vec::new() };
    }
    let Some(last) = differ.iter().copied().rfind(|column| after.at(*column) != ' ') else { return Vec::new() };
    let empty = differ.iter().all(|column| before.at(*column) == ' ');
    // What an empty field said to do with it goes as the first character comes.
    let hint = || after.width() <= last + 1 && differ.iter().any(|column| *column > last && before.at(*column).is_alphabetic());
    let text: String = (at..=last).map(|column| after.at(column)).filter(|c| *c != Cell::TAIL).collect();
    if (empty || hint()) && from_keys(&text, key, keys) {
        text.chars().map(Event::Typed).collect()
    } else {
        Vec::new()
    }
}
