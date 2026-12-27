//! The lines that name columns: which can be one, and what two of them say.

use super::{Label, Row, TableCell, TableRow};
use std::collections::HashMap;

/// A header with lines drawn between groups of its names (`/proc/net/dev`),
/// where the rows have none, without them.
pub(super) fn without_lines(header: &Row, body: &[&Row]) -> Row {
    let mut header = header.clone();
    if header.text.contains('|') && !body.iter().any(|row| row.text.contains('|')) {
        header.line.cells.iter_mut().filter(|c| **c == '|').for_each(|c| *c = ' ');
    }
    header
}

/// True when a line names the columns of some rows: it is in capitals, or
/// has words over figures, and none of its words is a value.
pub(super) fn are_names(header: &Row, titles: &[TableCell], rows: &[TableRow]) -> bool {
    let whole = header.line.whole();
    // "1K-blocks" is a name all the same.
    let unit = |text: &str| text.rsplit_once('-').is_some_and(|(_, of)| of.len() > 2 && of.chars().all(char::is_alphabetic));
    let figure = |text: &str| text.chars().next().is_some_and(|c| c.is_ascii_digit() && !unit(text) || (c == '-' && text.len() > 1));
    // "Adapter: Virtual device" says what something is, and names nothing.
    let says = |word: &str| word.ends_with([':', '=']);
    if titles.len() < 2 || whole.split_whitespace().any(|word| figure(word) || says(word)) || !whole.chars().any(char::is_alphabetic) {
        return false;
    }
    // Lines of text have many words that stand over nothing.
    if whole.split_whitespace().count() > 2 * titles.len() {
        return false;
    }
    let capitals = !whole.chars().any(char::is_lowercase);
    // A letter that is a name may be a value under it too.
    let repeated = |(at, title): &(usize, &TableCell)| !title.text.is_empty() && rows.iter().any(|row| row.cells[*at].text == title.text);
    if titles.iter().enumerate().filter(repeated).count() > usize::from(capitals) {
        return false;
    }
    let figures = |at: usize| 2 * rows.iter().filter(|row| row.cells[at].text.chars().any(|c| c.is_ascii_digit())).count() >= rows.len();
    // "Limit  Soft Limit  Units", over rows that are not written that way.
    let capital = |cell: &TableCell| cell.text.starts_with(char::is_uppercase);
    let written_as_names = titles.len() > 2 && titles.iter().all(capital) && !rows.iter().any(|row| row.cells.iter().all(capital));
    capitals || written_as_names || titles.iter().enumerate().any(|(at, title)| !title.text.chars().any(|c| c.is_ascii_digit()) && figures(at))
}

/// The names in a remark, one for each of so many columns: marked as such
/// ("# <file system> <dir> <type>"), or a word over each of them.
pub(super) fn of_remark(remark: &Row, rows: &[&Row], columns: usize) -> Option<Vec<String>> {
    let marked: Vec<String> = remark.text.split('<').skip(1).filter_map(|part| Some(part.split_once('>')?.0.trim().to_string())).collect();
    if marked.len() == columns {
        return Some(marked);
    }
    let mut bare = remark.clone();
    if let Some(sign) = bare.line.cells.iter_mut().find(|c| **c == '#') {
        *sign = ' ';
    }
    let words = bare.words();
    let over = |n: usize| {
        // The first name comes after the sign, and may be aside.
        let aside = if n == 0 { 2 } else { 0 };
        let stands = |row: &&&Row| row.values().get(n).is_some_and(|value| value.0.abs_diff(words[n].0) <= aside || value.1 == words[n].1);
        2 * rows.iter().filter(stands).count() > rows.len()
    };
    (words.len() == columns && (0..columns).all(over)).then(|| words.iter().map(|(from, to)| bare.line.text(*from, *to)).collect())
}

/// A name over several columns: what it is, and from where to where it goes.
type Group = (String, usize, usize);

/// The groups that the line over a header names, and whether it draws how far each goes.
fn groups(over: &Row) -> (Vec<Group>, bool) {
    let bare = |text: String| text.trim_matches(['-', '=', '_', ' ']).to_string();
    let width = over.line.width();
    if over.text.contains('|') {
        let ends: Vec<usize> = (0..width).filter(|c| over.line.at(*c) == '|').collect();
        let starts = std::iter::once(0).chain(ends.iter().map(|end| end + 1));
        let parts = starts.zip(ends.iter().copied().chain([usize::MAX]));
        return (parts.map(|(from, to)| (bare(over.line.text(from, to.min(width))), from, to)).collect(), true);
    }
    let drawn = ["--", "==", "__"].iter().any(|line| over.text.contains(line));
    let mut out: Vec<Group> = Vec::new();
    for (from, to) in over.words() {
        match out.last_mut() {
            // "December 2026" is one name.
            Some((name, _, end)) if from == *end + 1 && !drawn => (*name, *end) = (format!("{name} {}", over.line.text(from, to)), to),
            _ => out.push((over.line.text(from, to), from, to)),
        }
    }
    (out.into_iter().map(|(name, from, to)| (bare(name), from, to)).collect(), drawn)
}

/// A line over the header that names groups of columns: a name that several
/// columns have is said with that of its group ("reads total", "writes
/// total"), and a column without a name has the one that stands over it.
pub(super) fn over_two_lines(labels: &mut [Label], titles: &[TableCell], header: &Row, over: &Row) {
    let (groups, drawn) = groups(over);
    let mut times: HashMap<&str, usize> = HashMap::new();
    titles.iter().filter(|title| !title.text.is_empty()).for_each(|title| *times.entry(title.text.as_str()).or_default() += 1);
    let most = times.values().copied().max().unwrap_or(0);
    let mut met: HashMap<&str, usize> = HashMap::new();
    for (label, title) in labels.iter_mut().zip(titles).filter(|(_, title)| times.get(title.text.as_str()).is_some_and(|n| *n > 1)) {
        let nth = met.entry(title.text.as_str()).or_default();
        let middle = header.line.column_of(title.start) + title.text.chars().count() / 2;
        let group = if drawn {
            groups.iter().find(|(_, from, to)| (*from..*to).contains(&middle))
        } else {
            groups.get(*nth).filter(|_| groups.len() == most)
        };
        *nth += 1;
        if let Some((name, ..)) = group.filter(|(name, ..)| !name.is_empty()) {
            *label = Label::Text(format!("{name} {}", title.text));
        }
    }
    let first = groups.first().filter(|(name, from, _)| drawn && *from == 0 && !name.is_empty());
    if let (Some(label @ Label::None), Some((name, ..))) = (labels.first_mut(), first) {
        *label = Label::Text(name.clone());
    }
}
