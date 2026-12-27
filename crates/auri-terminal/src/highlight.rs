//! Where a program shows that the user is: the bar it draws over a row of
//! a list, the colour it gives the chosen button, the mark it puts before
//! an item. None of it is said by the program: it is found by what moved
//! from one frame to the next.

use crate::cell::{Cell, Ground, Style};
use crate::frame::{Frame, Line};
use crate::widgets::POINTERS;
use std::collections::HashMap;

/// Columns `start..end` of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stretch {
    pub row: usize,
    pub start: usize,
    pub end: usize,
}

impl Stretch {
    pub fn text(&self, frame: &Frame) -> String {
        frame.line(self.row).map_or(String::new(), |l| l.text(self.start, self.end))
    }

    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }
}

/// How a place looks, as far as it tells a highlighted place from others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    /// What it stands on.
    Ground(Ground),
    /// How its character is drawn: for programs that highlight by the
    /// colour or the weight of the text alone.
    Text(Style),
}

fn ground(line: Option<&Line>, column: usize) -> Ground {
    line.map_or(Style::default(), |l| l.style(column)).ground()
}

/// A stretch of a row all of whose places went from one look to another.
#[derive(Clone, Copy, Debug)]
struct Turn {
    stretch: Stretch,
    from: Look,
    to: Look,
}

/// The stretches whose look changed between two frames. By their ground;
/// or, `by_text`, by how their characters are drawn (blanks left out).
fn turns(old: &Frame, new: &Frame, by_text: bool) -> Vec<Turn> {
    let mut found: Vec<Turn> = Vec::new();
    let columns = old.columns.max(new.columns) as usize;
    for row in 0..old.lines.len().min(new.lines.len()) {
        let (before, after) = (&old.lines[row], &new.lines[row]);
        if before.runs == after.runs && !by_text {
            continue;
        }
        let width = columns.max(before.width()).max(after.width());
        let mut open: Option<Turn> = None;
        for column in 0..width {
            let pair = if by_text {
                // Only where a character stands in both, drawn another way on the same ground.
                let (a, b) = (before.style(column), after.style(column));
                let lettered = !matches!(before.at(column), ' ' | Cell::TAIL) && !matches!(after.at(column), ' ' | Cell::TAIL);
                (lettered && a != b && a.ground() == b.ground()).then_some((Look::Text(a), Look::Text(b)))
            } else {
                let (a, b) = (ground(Some(before), column), ground(Some(after), column));
                (a != b).then_some((Look::Ground(a), Look::Ground(b)))
            };
            match (pair, open.as_mut()) {
                // By text, a stretch goes on after the blank between two of its words.
                (Some((from, to)), Some(turn))
                    if turn.from == from && turn.to == to && (turn.stretch.end == column || (by_text && column == turn.stretch.end + 1)) =>
                {
                    turn.stretch.end = column + 1;
                }
                // By text, the blanks between words do not end a stretch.
                (None, Some(turn)) if by_text && after.at(column) == ' ' && column < turn.stretch.end + 2 => {}
                (pair, _) => {
                    found.extend(open.take());
                    if let Some((from, to)) = pair {
                        open = Some(Turn { stretch: Stretch { row, start: column, end: column + 1 }, from, to });
                    }
                }
            }
        }
        found.extend(open);
    }
    if !by_text {
        // What is highlighted together counts as one: the number of an item
        // and its words, the columns of a row between the lines that divide them.
        let mut joined: Vec<Turn> = Vec::with_capacity(found.len());
        for turn in found {
            match joined.last_mut() {
                Some(last)
                    if last.stretch.row == turn.stretch.row
                        && last.from == turn.from
                        && last.to == turn.to
                        && turn.stretch.start <= last.stretch.end + 3 =>
                {
                    last.stretch.end = turn.stretch.end;
                }
                _ => joined.push(turn),
            }
        }
        return joined;
    }
    found
}

/// The whole stretch of the row that has the look of `turn.to` around it.
fn widened(new: &Frame, turn: &Turn) -> Stretch {
    let Some(line) = new.line(turn.stretch.row) else { return turn.stretch };
    let Look::Ground(to) = turn.to else { return turn.stretch };
    let width = (new.columns as usize).max(line.width());
    let mut stretch = turn.stretch;
    while stretch.start > 0 && ground(Some(line), stretch.start - 1) == to {
        stretch.start -= 1;
    }
    while stretch.end < width && ground(Some(line), stretch.end) == to {
        stretch.end += 1;
    }
    stretch
}

/// Where the highlight may have gone: the stretches that took the look
/// other stretches lost, the two having exchanged looks, likeliest first.
/// Of the two looks of an exchange the highlight is the one fewer places
/// have around where it happened (a bar is rarer than what it lies on; the
/// whole screen is not asked, whose ground may be the colour of the bar);
/// of two as rare, `favoured`, the look the user was last found on. Among
/// stretches of one look: the nearest to the cursor when it shows, the longest.
pub fn moved(old: &Frame, new: &Frame, favoured: Option<Look>) -> Vec<(Stretch, Look)> {
    for by_text in [false, true] {
        let turns = turns(old, new, by_text);
        // A screen drawn anew in other colours is no highlight that moved.
        if turns.len() > 400 {
            continue;
        }
        // The other half: a stretch that lost the look this one took (a bar
        // that went from one row to another, the colour of what is chosen
        // that went from a list to a button); or, where a bar takes the
        // colour of what it lies on (one for a folder, another for a file),
        // a stretch of the same columns that went back to the look this one had.
        let partner = |gain: &Turn| {
            turns.iter().any(|loss| {
                loss.stretch != gain.stretch
                    && (loss.from == gain.to
                        || (loss.to == gain.from
                            && loss.stretch.row != gain.stretch.row
                            && loss.stretch.start == gain.stretch.start
                            && loss.from != gain.from))
            })
        };
        let mut gained: Vec<&Turn> = turns.iter().filter(|t| partner(t)).collect();
        if gained.is_empty() {
            continue;
        }
        let rows =
            (gained.iter().map(|t| t.stretch.row).min().unwrap_or(0).saturating_sub(1), gained.iter().map(|t| t.stretch.row).max().unwrap_or(0) + 2);
        let columns = (
            gained.iter().map(|t| t.stretch.start).min().unwrap_or(0).saturating_sub(2),
            gained.iter().map(|t| t.stretch.end).max().unwrap_or(0) + 2,
        );
        let mut counted: Vec<(Look, usize)> = Vec::new();
        for turn in &gained {
            if !counted.iter().any(|(look, _)| *look == turn.to) {
                let count = (rows.0..rows.1.min(new.lines.len()))
                    .map(|row| (columns.0..columns.1).filter(|c| look_at(&new.lines[row], *c, by_text) == turn.to).count())
                    .sum();
                counted.push((turn.to, count));
            }
        }
        let count = |look: Look| counted.iter().find(|(known, _)| *known == look).map_or(usize::MAX, |(_, n)| *n);
        let rank = |look: Look| (count(look), Some(look) != favoured);
        // Of an exchange, only the stretches that took the likelier look.
        gained.retain(|t| rank(t.to) <= rank(t.from));
        let cursor = new.cursor_visible.then_some((new.cursor.0 as usize, new.cursor.1 as usize));
        gained.sort_by_key(|t| {
            let far = cursor.map_or(0, |(row, column)| 1000 * row.abs_diff(t.stretch.row) + column.abs_diff(t.stretch.start));
            (rank(t.to), far, std::cmp::Reverse(t.stretch.len()), t.stretch.row, t.stretch.start)
        });
        return gained.into_iter().map(|t| (widened(new, t), t.to)).collect();
    }
    Vec::new()
}

/// Stretches that took another ground while their words stayed, nothing
/// having lost that ground: a menu bar the user went up to, its first word lit.
pub fn lit(old: &Frame, new: &Frame) -> Vec<(Stretch, Look)> {
    let turns = turns(old, new, false);
    if turns.len() > 4 {
        return Vec::new();
    }
    let lone = |turn: &&Turn| {
        let same = old.line(turn.stretch.row).map(|l| l.text(turn.stretch.start, turn.stretch.end)) == Some(turn.stretch.text(new));
        // Lit, not put out: what is around it in its row has another ground.
        let stands = widened(new, turn).len() <= turn.stretch.len() + 2;
        same && stands && turn.stretch.text(new).chars().any(char::is_alphanumeric) && !turns.iter().any(|other| other.from == turn.to)
    };
    turns.iter().filter(lone).map(|turn| (widened(new, turn), turn.to)).collect()
}

fn look_at(line: &Line, column: usize, by_text: bool) -> Look {
    if by_text {
        Look::Text(line.style(column))
    } else {
        Look::Ground(line.style(column).ground())
    }
}

/// True while the stretch still has the look it was highlighted with.
pub fn still(frame: &Frame, stretch: &Stretch, look: Look) -> bool {
    let Some(line) = frame.line(stretch.row) else { return false };
    match look {
        Look::Ground(g) => (stretch.start..stretch.end).all(|c| ground(Some(line), c) == g),
        Look::Text(style) => (stretch.start..stretch.end).any(|c| line.at(c) != ' ' && line.style(c) == style),
    }
}

/// Stretches that stand out of an area by their ground: every run of a
/// ground that is not the one most of the area has, with text on it.
pub fn standing_out(frame: &Frame, top: usize, left: usize, bottom: usize, right: usize) -> Vec<(Stretch, Ground)> {
    let mut counts: HashMap<Ground, usize> = HashMap::new();
    let mut runs: Vec<(Stretch, Ground)> = Vec::new();
    for (row, line) in frame.lines.iter().enumerate().take(bottom).skip(top) {
        let mut open: Option<(Stretch, Ground)> = None;
        for column in left..right {
            let g = ground(Some(line), column);
            *counts.entry(g).or_default() += 1;
            match open.as_mut() {
                Some((stretch, known)) if *known == g => stretch.end = column + 1,
                _ => {
                    runs.extend(open.take());
                    open = Some((Stretch { row, start: column, end: column + 1 }, g));
                }
            }
        }
        runs.extend(open);
    }
    // Of grounds that fill as much, the one met last: the same answer every time.
    let first = |g: &Ground| runs.iter().position(|(_, known)| known == g).unwrap_or(0);
    let Some(most) = counts.iter().max_by_key(|(g, n)| (**n, first(g))).map(|(g, _)| *g) else { return Vec::new() };
    runs.retain(|(stretch, g)| *g != most && !stretch.text(frame).trim().is_empty());
    runs
}

/// A mark that points at a row, and where: the column of the mark and the
/// row it now stands in, when between two frames it left one row for
/// another in the same column.
pub fn pointer_moved(old: &Frame, new: &Frame) -> Option<(usize, usize)> {
    let rows = old.lines.len().min(new.lines.len());
    let mut came: Vec<(usize, usize, char)> = Vec::new();
    let mut went: Vec<(usize, usize, char)> = Vec::new();
    for row in 0..rows {
        let (before, after) = (&old.lines[row], &new.lines[row]);
        if before.cells == after.cells {
            continue;
        }
        // The mark stands before the words of its row: within its first places.
        let first = |line: &Line| (0..line.width()).find(|c| !matches!(line.at(*c), ' ' | '│' | '┃' | '║' | '|'));
        for (line, other, list) in [(after, before, &mut came), (before, after, &mut went)] {
            if let Some(column) = first(line) {
                let mark = line.at(column);
                if POINTERS.contains(mark) && other.at(column) != mark && matches!(line.at(column + 1), ' ' | Cell::TAIL) {
                    list.push((row, column, mark));
                }
            }
        }
    }
    let (row, column, _) = came.iter().find(|(row, column, mark)| went.iter().any(|(r, c, m)| r != row && c == column && m == mark))?;
    Some((*row, *column))
}

/// The row a mark points at now, when the frame has rows in a column of
/// which exactly one bears a mark: `(row, column)`.
pub fn pointed(frame: &Frame, top: usize, bottom: usize) -> Option<(usize, usize)> {
    let mut marks: Vec<(usize, usize)> = Vec::new();
    for (row, line) in frame.lines.iter().enumerate().take(bottom).skip(top) {
        let Some(column) = (0..line.width()).find(|c| !matches!(line.at(*c), ' ' | '│' | '┃' | '║' | '|')) else { continue };
        if POINTERS.contains(line.at(column)) && line.at(column + 1) == ' ' && !line.text(column + 2, line.width()).trim().is_empty() {
            marks.push((row, column));
        }
    }
    // One mark, with rows beside it that have words where its words are and no mark.
    let [(row, column)] = marks[..] else { return None };
    let beside = [row.wrapping_sub(1), row + 1].into_iter().any(|r| {
        frame
            .line(r)
            .is_some_and(|l| l.at(column) == ' ' && l.at(column + 2) != ' ' && (0..column).all(|c| matches!(l.at(c), ' ' | '│' | '┃' | '║' | '|')))
    });
    beside.then_some((row, column))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Emulator;

    fn frame(bytes: &str) -> Frame {
        let mut emulator = Emulator::new(30, 6);
        emulator.write(bytes.as_bytes());
        Frame::of(emulator.screen())
    }

    #[test]
    fn a_bar_that_went_down_a_row() {
        let old = frame("\x1b[7m one      \x1b[m\r\n two      \r\n three    ");
        let new = frame(" one      \r\n\x1b[7m two      \x1b[m\r\n three    ");
        let (stretch, _) = moved(&old, &new, None).into_iter().next().expect("the bar moved");
        assert_eq!((stretch.row, stretch.text(&new).trim()), (1, "two"));
    }

    #[test]
    fn a_button_chosen_by_colour() {
        let old = frame("  \x1b[44m<Ok>\x1b[m    <Cancel>");
        let new = frame("  <Ok>    \x1b[44m<Cancel>\x1b[m");
        let (stretch, _) = moved(&old, &new, None).into_iter().next().expect("the choice moved");
        assert_eq!(stretch.text(&new), "<Cancel>");
    }

    #[test]
    fn text_that_only_changed_colour_elsewhere_is_no_move() {
        let old = frame("\x1b[31mred\x1b[m plain");
        let new = frame("\x1b[32mred\x1b[m plain");
        assert!(moved(&old, &new, None).is_empty());
    }

    #[test]
    fn highlight_by_the_colour_of_the_text() {
        let old = frame("\x1b[1;35mone\x1b[m\r\ntwo\r\nthree");
        let new = frame("one\r\n\x1b[1;35mtwo\x1b[m\r\nthree");
        let (stretch, look) = moved(&old, &new, None).into_iter().next().expect("the highlight moved");
        assert_eq!(stretch.text(&new), "two");
        assert!(matches!(look, Look::Text(_)));
        assert!(still(&new, &stretch, look));
    }

    #[test]
    fn a_mark_that_points() {
        let old = frame("> one\r\n  two\r\n  three");
        let new = frame("  one\r\n> two\r\n  three");
        assert_eq!(pointer_moved(&old, &new), Some((1, 0)));
        assert_eq!(pointed(&new, 0, 6), Some((1, 0)));
        // Lines of a quoted mail are no list with a mark.
        assert_eq!(pointed(&frame("> one\r\n> two"), 0, 6), None);
    }
}
