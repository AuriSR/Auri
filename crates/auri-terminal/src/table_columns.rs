//! Columns that only stand under one another: where they are cut, and
//! which line names them.
//!
//! The names of a header are told by the rows under it, and the rows by
//! their names. Where a header has as many words as each of the rows, each
//! word is a column, however far a long value pushed the rest aside
//! (`vmstat`). Where it has not, a value has blanks in it, or there is none,
//! and the columns are told by where the names and the values stand.

use super::layout::{agreed, label, parts};
use super::names::{self, over_two_lines};
use super::{Found, Label, Row, TableCell, TableRow};
use crate::frame::Line;

/// Lines that are tried for the header: over it may stand one that names
/// groups of columns, or one that sums up.
const TRIED: usize = 4;
/// How much better a header further down has to fit, of 100.
const BETTER: usize = 10;

/// The runs of columns from `from` to `to` in which nothing stands in nearly all of the rows.
fn gutters(rows: &[&Row], from: usize, to: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for column in (from..to).filter(|c| 10 * open(rows, *c).len() >= 9 * rows.len()) {
        match out.last_mut() {
            Some((_, end)) if *end == column => *end = column + 1,
            _ => out.push((column, column + 1)),
        }
    }
    out
}

/// Where two columns part whose names stand more than a blank apart: the
/// first ends at `end`, the second goes from `start` to `reach`. In a row
/// with several blanks one after the other there the two part among them; in
/// one without, at a blank.
fn parting(rows: &[&Row], end: usize, start: usize, reach: usize) -> usize {
    let blank = |line: &Line, c: usize| line.at(c) == ' ';
    let wide = |line: &Line, c: usize| blank(line, c) && (blank(line, c + 1) || c > 0 && blank(line, c - 1));
    let fits = |c: usize| {
        let fit = |row: &&&Row| wide(&row.line, c) || blank(&row.line, c) && !(end..start).any(|c| wide(&row.line, c));
        rows.iter().filter(fit).count()
    };
    let best = (end..start).map(fits).max().unwrap_or(0);
    let mut fitting = (end..start).filter(|c| fits(*c) == best);
    // Values that end where their name ends reach out to the left.
    let ending = rows.iter().filter(|row| !blank(&row.line, reach - 1) && blank(&row.line, reach)).count();
    let beginning = rows.iter().filter(|row| !blank(&row.line, start) && blank(&row.line, start - 1)).count();
    if ending > beginning { fitting.next() } else { fitting.next_back() }.unwrap_or(start)
}

/// How many of the rows hold something from one column to another.
fn holding(rows: &[&Row], from: usize, to: usize) -> usize {
    rows.iter().filter(|row| (from..to.min(row.line.cells.len())).any(|c| row.line.at(c) != ' ')).count()
}

/// The rows in which nothing stands at a column.
fn open<'a>(rows: &[&'a Row], column: usize) -> Vec<&'a Row> {
    rows.iter().copied().filter(|row| row.line.at(column) == ' ').collect()
}

/// The columns at which a line is cut, moved to an end of the word that
/// stands across one: a value longer than its column is wide. True when none was.
pub(super) fn fitted(line: &Line, cuts: &[usize]) -> (Vec<usize>, bool) {
    let mut out: Vec<usize> = Vec::with_capacity(cuts.len());
    let mut regular = true;
    for cut in cuts {
        let mut cut = (*cut).max(out.last().copied().unwrap_or(0));
        if cut > 0 && line.at(cut - 1) != ' ' && line.at(cut) != ' ' {
            regular = false;
            let from = (0..cut).rev().take_while(|c| line.at(*c) != ' ').last().unwrap_or(cut);
            let to = (cut..line.cells.len()).take_while(|c| line.at(*c) != ' ').last().map_or(cut, |c| c + 1);
            let before = out.last().copied().unwrap_or(0);
            cut = if cut - from >= to - cut || from < before { to } else { from };
        }
        out.push(cut);
    }
    (out, regular)
}

pub(super) fn cut(row: &Row, cuts: &[usize]) -> Vec<TableCell> {
    let starts = std::iter::once(0).chain(cuts.iter().copied());
    let ends = cuts.iter().copied().chain([usize::MAX]);
    starts.zip(ends).map(|(from, to)| row.cell(from, to)).collect()
}

/// Where the columns are cut that `named` names.
fn by_header(named: &Row, rows: &[&Row]) -> Vec<usize> {
    let names = named.words();
    let mut cuts: Vec<(usize, bool)> = Vec::new();
    // Something stands before the first name in most rows: a column without one.
    if let Some((first, _)) = names.first() {
        let before = gutters(rows, 1, *first).into_iter().filter(|(a, _)| 2 * holding(rows, 0, *a) >= rows.len());
        cuts.extend(before.max_by_key(|(a, b)| b - a).map(|(a, b)| ((a + b) / 2, true)));
    }
    for pair in names.windows(2) {
        let (end, start) = (pair[0].1, pair[1].0);
        if start - end > 1 {
            cuts.push((parting(rows, end, start, pair[1].1), true));
        } else if 3 * open(rows, end).len() >= 2 * rows.len() {
            // One blank: two names, or two words of one. A value too long
            // for its column may stand across it in some rows.
            cuts.push((end, false));
        }
    }
    // Two words of one name: nothing stands under one of them, in the rows
    // where nothing stands across both.
    let mut at = 0;
    while at < cuts.len() {
        let from = if at == 0 { 0 } else { cuts[at - 1].0 };
        let to = cuts.get(at + 1).map_or(usize::MAX, |c| c.0);
        let (column, sure) = cuts[at];
        let open = open(rows, column);
        if !sure && (holding(&open, from, column) == 0 || holding(&open, column, to) == 0) {
            cuts.remove(at);
        } else {
            at += 1;
        }
    }
    cuts.into_iter().map(|(column, _)| column).collect()
}

/// Rows cut where the names of a header, or the gaps between them, stand.
fn rows_cut(body: &[&Row], cuts: &[usize]) -> Vec<TableRow> {
    let lines: Vec<(&Row, Vec<usize>, bool)> = body
        .iter()
        .map(|row| {
            let (own, regular) = fitted(&row.line, cuts);
            (*row, own, regular)
        })
        .collect();
    // Where every value but the last is one word, a row that does not fit is cut by its words.
    let one_word = |cells: &[TableCell]| cells[..cells.len() - 1].iter().all(|c| !c.text.is_empty() && !c.text.contains(' '));
    let by_words =
        lines.iter().any(|(.., regular)| *regular) && lines.iter().filter(|(.., regular)| *regular).all(|(row, own, _)| one_word(&cut(row, own)));
    lines
        .iter()
        .map(|(row, own, regular)| {
            let words = row.words();
            let by_words = !regular && by_words && words.len() > cuts.len();
            row.with(if by_words { cut(row, &words[1..=cuts.len()].iter().map(|w| w.0).collect::<Vec<_>>()) } else { cut(row, own) })
        })
        .collect()
}

/// A cell for each word of a row, the last with all that is left.
pub(super) fn worded(row: &Row, columns: usize) -> Vec<TableCell> {
    let words = row.values();
    let end = |n: usize| if n + 1 == columns { row.line.width() } else { words[n].1 };
    (0..columns.min(words.len())).map(|n| row.cell(words[n].0, end(n))).collect()
}

/// Cells for the names of a header and for the rows under it.
type Cells = (Vec<TableCell>, Vec<TableRow>);

/// True when a value stands under a name, or right beside it.
fn at(value: (usize, usize), name: (usize, usize)) -> bool {
    value.0 <= name.1 && value.1 >= name.0
}

/// A column for each word of the header, where the rows have as many: all
/// of them, or one more, when their first is what the row is of. `cuts`:
/// where the names would part the columns.
fn word_for_word(header: &Row, body: &[&Row], cuts: &[usize]) -> Option<Cells> {
    let titles = header.words();
    if titles.len() < 2 {
        return None;
    }
    let words: Vec<Vec<(usize, usize)>> = body.iter().map(|row| row.values()).collect();
    let count = words.first()?.len();
    let unnamed_first =
        count == titles.len() + 1 && 2 * words.iter().filter(|row| row.first().is_some_and(|word| word.1 <= titles[0].0)).count() > words.len();
    let first = usize::from(unnamed_first);
    if count != titles.len() + first || words.iter().any(|row| row.len() != count) {
        return None;
    }
    // The values stand at their names. Or longer ones pushed them aside, and
    // cut where the names stand they would be torn.
    let at_names = (0..titles.len()).map(|n| words.iter().filter(|row| at(row[n + first], titles[n])).count()).sum::<usize>();
    let torn = body.iter().filter(|row| !fitted(&row.line, cuts).1).count();
    if 5 * at_names < 4 * titles.len() * words.len() && 2 * torn < body.len() {
        return None;
    }
    let unnamed = unnamed_first.then(TableCell::default);
    let cells: Vec<TableCell> = unnamed.into_iter().chain(titles.iter().map(|(from, to)| header.cell(*from, *to))).collect();
    let rows = body.iter().map(|row| row.with(worded(row, cells.len()))).collect();
    Some((cells, rows))
}

/// The same where the last column has several words: every word before it
/// stands under its name, or right beside it.
fn word_for_word_but_the_last(header: &Row, body: &[&Row]) -> Option<Cells> {
    let titles = header.words();
    let last = titles.len().checked_sub(1).filter(|last| *last > 1)?;
    let words: Vec<Vec<(usize, usize)>> = body.iter().map(|row| row.values()).collect();
    if words.is_empty() || words.iter().any(|row| row.len() <= last) {
        return None;
    }
    let under = |n: usize| words.iter().filter(|row| at(row[n], titles[n])).count();
    let begins = words.iter().filter(|row| row[last].0 >= titles[last - 1].1).count();
    let stand: Vec<usize> = (0..last).map(under).chain([begins]).collect();
    if 5 * stand.iter().sum::<usize>() < 4 * stand.len() * words.len() || stand.iter().any(|n| 2 * n < words.len()) {
        return None;
    }
    let cells = titles.iter().map(|(from, to)| header.cell(*from, *to)).collect();
    Some((cells, body.iter().map(|row| row.with(worded(row, titles.len()))).collect()))
}

/// The columns that a header names, and whether there is no doubt of them.
fn under_names(header: &Row, body: &[&Row]) -> (Cells, bool) {
    let cuts = by_header(header, body);
    if let Some(cells) = word_for_word(header, body, &cuts) {
        return (cells, true);
    }
    let words = word_for_word_but_the_last(header, body).filter(|(titles, _)| titles.len() > cuts.len() + 1);
    (words.unwrap_or_else(|| (cut(header, &cuts), rows_cut(body, &cuts))), false)
}

/// Columns that a line names.
pub(super) fn named(block: &[Row], given: Option<&Row>) -> Option<Found> {
    let found = |header: Option<usize>, titles: &[TableCell], rows: Vec<TableRow>| {
        let labels: Vec<Label> = titles.iter().map(label).collect();
        // What stands first and is named by nothing is what the row is of.
        let names_rows = labels[0] == Label::None && rows.iter().all(|row| !row.cells[0].text.is_empty());
        Found { labels, rows, header, names_rows }
    };
    let without_rules = |rows: &[Row]| -> Vec<Row> { rows.iter().filter(|row| !row.is_rule()).cloned().collect() };
    if let Some(given) = given {
        let (header, body) = parts(block, Some(given));
        let body: Vec<&Row> = body.into_iter().filter(|row| !row.is_rule()).collect();
        let given = names::without_lines(given, &body);
        let ((titles, rows), _) = under_names(&given, &body);
        return (titles.len() > 1).then(|| found(header, &titles, rows));
    }
    let lines = without_rules(block);
    let mut best: Option<(bool, usize, Found)> = None;
    for at in 0..TRIED.min(lines.len().saturating_sub(1)) {
        let body: Vec<&Row> = lines[at + 1..].iter().collect();
        let header = names::without_lines(&lines[at], &body);
        let ((titles, rows), exact) = under_names(&header, &body);
        if titles.len() < 2 || !names::are_names(&header, &titles, &rows) {
            continue;
        }
        // Under other lines a header is one that says more than they do, or that cannot be anything else.
        let more = lines[..at].iter().all(|over| over.words().len() < header.words().len());
        if !(more || exact || !header.text.chars().any(char::is_lowercase)) {
            continue;
        }
        let mut found = found(Some(lines[at].at), &titles, rows);
        if let Some(over) = at.checked_sub(1) {
            over_two_lines(&mut found.labels, &titles, &header, &lines[over]);
        }
        let fit = found.fit(lines.len() - 1);
        let better = best.as_ref().is_none_or(|(sure, was, _)| if exact == *sure { fit > was + BETTER } else { exact });
        if better {
            best = Some((exact, fit, found));
        }
    }
    best.map(|(.., found)| found)
}

/// Columns that a remark names, one for each word of the rows.
pub(super) fn named_by_remark(rows: &[Row], remarks: &[Row]) -> Option<Found> {
    let (columns, times) = agreed(rows.iter().map(|row| row.values().len())).filter(|(n, _)| *n > 2)?;
    let alike: Vec<&Row> = rows.iter().filter(|row| row.values().len() == columns).collect();
    let titles = remarks.iter().rev().find_map(|remark| names::of_remark(remark, &alike, columns))?;
    let labels = titles.into_iter().map(Label::Text).collect();
    let found = alike.iter().map(|row| row.with(worded(row, columns))).collect();
    (5 * times >= 4 * rows.len()).then_some(Found { labels, rows: found, header: None, names_rows: false })
}

/// Columns that nothing names: told by the gaps between them, or by the
/// words, where each row has as many and the gaps show fewer.
pub(super) fn unnamed(block: &[Row], named: Option<&Row>) -> Option<Found> {
    let (header, body) = parts(block, named);
    let body: Vec<&Row> = body.into_iter().filter(|row| !row.is_rule()).collect();
    if body.len() < 2 {
        return None;
    }
    let gaps = by_gaps(&body);
    let words = words_alike(&body);
    let found = match (gaps, words) {
        (Some(gaps), Some(words)) => {
            let every = words.rows.len() == body.len()
                && words.rows.iter().flat_map(|row| &row.cells).any(|c| c.text.starts_with(|c: char| c.is_ascii_digit()));
            if every && words.labels.len() > gaps.labels.len() && words.fit(body.len()) >= gaps.fit(body.len()) {
                words
            } else {
                gaps
            }
        }
        (gaps, words) => gaps.or(words)?,
    };
    Some(Found { header, ..found })
}

/// Columns told by where nothing stands in nearly all of the rows.
fn by_gaps(body: &[&Row]) -> Option<Found> {
    // A line of fewer words than the others (a sum before the list) is no row.
    let (usual, _) = agreed(body.iter().map(|row| row.words().len()))?;
    let body: Vec<&Row> = body.iter().copied().filter(|row| 2 * row.words().len() >= usual).collect();
    let width = body.iter().map(|row| row.line.cells.len()).max().unwrap_or(0);
    let gutters = gutters(&body, 1, width);
    let mut cuts: Vec<usize> = Vec::new();
    for (a, b) in gutters.iter().copied() {
        let from = cuts.last().copied().unwrap_or(0);
        let sides = holding(&body, from, a).min(holding(&body, b, usize::MAX));
        if b < width && 2 * sides >= body.len() && (b - a > 1 || body.len() > 2) {
            cuts.push((a + b) / 2);
        }
    }
    // Blanks of a few lines of text fall under one another by chance.
    let by_chance = body.len() < 4 && cuts.len() < 3 && !gutters.iter().any(|(a, b)| b - a > 1 && *b < width);
    (!cuts.is_empty() && !by_chance).then(|| Found::unnamed(cuts.len() + 1, rows_cut(&body, &cuts)))
}

/// Rows of as many words each: a column for each word.
fn words_alike(body: &[&Row]) -> Option<Found> {
    let (count, times) = agreed(body.iter().map(|row| row.words().len()))?;
    // Lines of text are not alike.
    if count < 2 || body.len() < 3 || 10 * times < 9 * body.len() || (count > 4 && body.len() < 6 && times < body.len()) {
        return None;
    }
    let cells = |row: &Row| row.words().iter().map(|(from, to)| row.cell(*from, *to)).collect::<Vec<_>>();
    let rows = body.iter().filter(|row| row.words().len() == count).map(|row| row.with(cells(row))).collect();
    Some(Found::unnamed(count, rows))
}
