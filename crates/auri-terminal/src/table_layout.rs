//! The tables that are written plainly: rows parted by drawn lines, fields
//! parted by marks, the long list of files, the lines of a log, and lines
//! of a name and what it is.

use super::{Found, Known, Label, Row, TableCell, TableRow};
use std::collections::{HashMap, HashSet};

/// What programs draw between two columns.
const BETWEEN: &[char] = &['│', '┃', '║', '|'];

/// The rows of a block without the line that the user says names the
/// columns, and which line that is when it is among them.
pub(super) fn parts<'a>(block: &'a [Row], named: Option<&Row>) -> (Option<usize>, Vec<&'a Row>) {
    let first = block.first().filter(|row| named.is_some_and(|named| named.text == row.text));
    (first.map(|row| row.at), block.iter().skip(usize::from(first.is_some())).collect())
}

pub(super) fn label(cell: &TableCell) -> Label {
    if cell.text.is_empty() {
        Label::None
    } else {
        Label::Text(cell.text.clone())
    }
}

/// The value that most of the rows agree on, and how many do.
pub(super) fn agreed(counts: impl Iterator<Item = usize>) -> Option<(usize, usize)> {
    let mut seen: HashMap<usize, usize> = HashMap::new();
    counts.for_each(|n| *seen.entry(n).or_default() += 1);
    seen.into_iter().max_by_key(|(value, times)| (*times, *value))
}

/// Rows parted by lines drawn from top to bottom.
pub(super) fn drawn(block: &[Row], named: Option<&Row>) -> Option<Found> {
    let between = |Row { line, .. }: &Row| -> Vec<usize> { (0..line.cells.len()).filter(|c| BETWEEN.contains(&line.at(*c))).collect() };
    let (header, body) = parts(block, named);
    let rows: Vec<&Row> = body.iter().copied().filter(|row| !row.is_rule()).collect();
    // A tree is drawn with some of the same lines.
    if rows.iter().any(|row| row.text.contains(['├', '└'])) {
        return None;
    }
    let (most, times) = agreed(rows.iter().map(|row| between(row).len()).filter(|n| *n > 0))?;
    if 5 * times < 3 * rows.len() || (rows.len() < 2 && named.is_none()) {
        return None;
    }
    // Where the lines stand, for a row that holds one of their characters in its text.
    let usual = rows.iter().map(|row| between(row)).find(|at| at.len() == most)?;
    let part = |row: &Row| -> Option<Vec<TableCell>> {
        let at = between(row);
        let at = if at.len() == most { at } else { at.into_iter().filter(|c| usual.contains(c)).collect() };
        let starts = std::iter::once(0).chain(at.iter().map(|c| c + 1));
        let ends = at.iter().copied().chain([row.line.cells.len().max(at.last().map_or(0, |c| c + 1))]);
        (at.len() == most).then(|| starts.zip(ends).map(|(from, to)| row.cell(from, to)).collect())
    };
    let mut found: Vec<TableRow> = rows.iter().filter_map(|row| Some(row.with(part(row)?))).collect();
    let mut titles = named.and_then(part);
    let mut header = header;
    // The row above the first line drawn across names the columns.
    let ruled = body.iter().skip_while(|row| row.is_rule()).nth(1).is_some_and(|row| row.is_rule());
    if titles.is_none() && ruled && found.len() > 1 {
        let first = found.remove(0);
        header = Some(first.line);
        titles = Some(first.cells);
    }
    // Nothing lies outside the lines of a frame.
    let empty = |found: &[TableRow], titles: &Option<Vec<TableCell>>, at: usize| {
        found.iter().all(|row| row.cells[at].text.is_empty()) && titles.as_ref().is_none_or(|t| t[at].text.is_empty())
    };
    for at in [most, 0] {
        if empty(&found, &titles, at) {
            found.iter_mut().for_each(|row| drop(row.cells.remove(at)));
            if let Some(titles) = titles.as_mut() {
                titles.remove(at);
            }
        }
    }
    let columns = found.first()?.cells.len();
    let labels = titles.map_or_else(|| vec![Label::None; columns], |t| t.iter().map(label).collect());
    Some(Found { labels, rows: found, header, names_rows: false })
}

/// The fields of a line between marks; a mark in quotes is part of its field.
fn split_fields(row: &Row, mark: char) -> Vec<TableCell> {
    let text = row.text.as_str();
    let mut fields = Vec::new();
    let (mut field, mut start, mut quoted) = (String::new(), 0, false);
    let length = text.chars().count();
    for (at, c) in text.chars().chain([mark]).enumerate() {
        if c == '"' && mark != '\t' {
            quoted = !quoted;
        } else if c == mark && (!quoted || at == length) {
            fields.push(TableCell { text: field.trim().to_string(), start: row.place_of_char(start) });
            (field, start) = (String::new(), at + 1);
        } else {
            field.push(c);
        }
    }
    fields
}

/// Fields parted by tabs, commas, semicolons or colons.
pub(super) fn fields(block: &[Row], named: Option<&Row>) -> Option<Found> {
    let (header, body) = parts(block, named);
    // Words with commas between them are followed by blanks, and columns that stand under one another are parted by them.
    let apart = 3 * body.iter().filter(|row| row.text.trim().contains("  ")).count() > body.len();
    for (mark, least) in [('\t', 2), (',', 2), (';', 2), (':', 4)] {
        let spaced: usize = body.iter().map(|row| row.text.matches(&format!("{mark} ")).count()).sum();
        let all: usize = body.iter().map(|row| row.text.matches(mark).count()).sum();
        let rows: Vec<TableRow> = body.iter().map(|row| row.with(split_fields(row, mark))).collect();
        let Some((columns, times)) = agreed(rows.iter().map(|row| row.cells.len())) else { continue };
        let enough = times >= if named.is_some() { 1 } else { 2 };
        // Some commands put tabs until a column is reached: then rows have
        // more of them than others, and where they lead to is what counts.
        let few = if mark == '\t' { 10 * times < 9 * rows.len() } else { 5 * times < 4 * rows.len() };
        if columns < least || !enough || few || (mark != '\t' && (apart || 4 * spaced > all + 2)) {
            continue;
        }
        // "Name:" and what it is, a tab between them.
        if mark == '\t' && columns == 2 && 2 * rows.iter().filter(|row| row.cells[0].text.ends_with(':')).count() > rows.len() {
            continue;
        }
        // The colons of a time, after other words.
        if mark == ':' && rows.iter().any(|row| row.cells[0].text.contains(' ')) {
            continue;
        }
        let mut found: Vec<TableRow> = rows.into_iter().filter(|row| row.cells.len() == columns).collect();
        let mut titles = named.map(|row| split_fields(row, mark)).filter(|titles| titles.len() == columns);
        let mut header = header;
        // The first row, when nothing in it is a value and something below it is a figure, or it alone is in capitals.
        let figure = |cell: &TableCell| cell.text.chars().next().is_some_and(|c| c.is_ascii_digit() || "-+./".contains(c));
        let name = |cell: &TableCell| !cell.text.is_empty() && !figure(cell);
        let figures = |found: &[TableRow]| found[1..].iter().any(|row| row.cells.iter().any(figure));
        let capitals = |row: &TableRow| !row.cells.iter().any(|cell| cell.text.chars().any(char::is_lowercase));
        let differs = |found: &[TableRow]| figures(found) || capitals(&found[0]) && !found[1..].iter().any(capitals);
        if titles.is_none() && mark != ':' && found.len() > 1 && found[0].cells.iter().all(name) && differs(&found) {
            let first = found.remove(0);
            header = Some(first.line);
            titles = Some(first.cells);
        }
        let labels = titles.map_or_else(|| vec![Label::None; columns], |t| t.iter().map(label).collect());
        return Some(Found { labels, rows: found, header, names_rows: false });
    }
    None
}

/// The long list of files (`ls -l`): it names no columns, and they are known.
pub(super) fn files(rows: &[Row]) -> Option<Found> {
    use Known::*;
    let of_file = |row: &Row| -> Option<TableRow> {
        let (words, line) = (row.words(), &row.line);
        let word = |n: usize| words.get(n).map(|(from, to)| line.text(*from, *to)).unwrap_or_default();
        let kind = word(0);
        let mut letters = kind.chars();
        let known = letters.next().is_some_and(|c| "-dlbcpsD".contains(c)) && (9..=10).contains(&letters.clone().count());
        if !known || !letters.take(9).all(|c| "rwxsStTlL-".contains(c)) {
            return None;
        }
        // A device has two numbers in place of a size.
        let size = 4 + usize::from(word(4).ends_with(','));
        // The day may be written as one word (2026-12-23), and the zone after the time.
        let day = word(size + 1);
        let one = day.len() == 10 && day.chars().all(|c| c.is_ascii_digit() || c == '-');
        let zone = one && word(size + 3).len() == 5 && word(size + 3).starts_with(['+', '-']);
        let time = size + if one && !zone { 2 } else { 3 };
        let from = |n: usize| words.get(n).map(|w| w.0);
        let end = |n: usize| words.get(n).map(|w| w.1);
        let mut cells: Vec<TableCell> = (0..4).map(|n| Some(row.cell(from(n)?, end(n)?))).collect::<Option<_>>()?;
        cells.push(row.cell(from(4)?, end(size)?));
        cells.push(row.cell(from(size + 1)?, end(time)?));
        cells.push(row.cell(from(time + 1)?, line.cells.len()));
        Some(row.with(cells))
    };
    known_rows(rows, [Permissions, Links, Owner, Group, Size, Modified, Name], of_file)
}

/// The rows that `read` knows, when most of them are of its kind.
fn known_rows<const N: usize>(rows: &[Row], names: [Known; N], read: impl Fn(&Row) -> Option<TableRow>) -> Option<Found> {
    let found: Vec<TableRow> = rows.iter().filter_map(read).collect();
    let labels = names.into_iter().map(Label::Known).collect();
    (5 * found.len() >= 3 * rows.len() && !found.is_empty()).then_some(Found { labels, rows: found, header: None, names_rows: false })
}

/// The lines of a log: when, on which computer, which program, and what.
/// The log of the kernel says only when and what.
pub(super) fn log(rows: &[Row]) -> Option<Found> {
    use Known::*;
    let clock = |text: &str| {
        let mut parts = text.split([':', '.', ',', '+', '-']);
        (0..3).all(|_| parts.next().is_some_and(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_digit())))
    };
    // "Dec 23 09:01:12", or the same as one word: "2026-12-23T09:01:12+0300".
    let times = |row: &Row, words: &[(usize, usize)]| -> Option<usize> {
        let word = |n: usize| words.get(n).map(|(from, to)| row.line.text(*from, *to)).unwrap_or_default();
        let one = word(0);
        if one.split_once('T').is_some_and(|(day, time)| day.len() == 10 && clock(time)) {
            return Some(1);
        }
        let month = (2..=5).contains(&one.chars().count()) && one.chars().all(|c| c.is_alphabetic() || c == '.');
        (month && word(1).parse::<u8>().is_ok_and(|day| day < 32) && clock(&word(2))).then_some(3)
    };
    let of_system = |row: &Row| -> Option<TableRow> {
        let words = row.words();
        let when = times(row, &words)?;
        let [host, program, ..] = words.get(when..)? else { return None };
        // The name of a program may be of several words: up to the colon.
        let end = (program.0..row.line.width()).find(|c| row.line.at(*c) == ':' && row.line.at(c + 1) == ' ')?;
        Some(row.with(vec![row.cell(0, words[when - 1].1), row.cell(host.0, host.1), row.cell(program.0, end), row.cell(end + 1, row.line.width())]))
    };
    let of_kernel = |row: &Row| -> Option<TableRow> {
        let end = row.text.strip_prefix('[')?.split_once("] ")?.0;
        let time = end.trim().split_once('.').is_some_and(|(a, b)| !b.is_empty() && [a, b].iter().all(|p| p.chars().all(|c| c.is_ascii_digit())));
        time.then(|| row.with(vec![row.cell(1, end.len() + 1), row.cell(end.len() + 2, row.line.width())]))
    };
    let least = |found: &Found| found.rows.len() > 1;
    let system = known_rows(rows, [Time, Computer, Program, Message], of_system).filter(least);
    system.or_else(|| known_rows(rows, [Time, Message], of_kernel).filter(least))
}

/// Lines of a name and what it is: "MemTotal: 98252748 kB", "LANG=C". What
/// stands under such a line, further in than its value, goes on with it. A
/// line before the first may say of what they all are.
pub(super) fn pairs(rows: &[Row]) -> Option<Found> {
    // The row, and the column its value begins in.
    let pair = |row: &Row| -> Option<(TableRow, usize)> {
        let text = row.line.whole();
        let assigned = text.split_once('=').filter(|(name, _)| {
            let name = name.trim_end();
            name.starts_with(|c: char| c.is_alphabetic() || c == '_') && name.chars().all(|c| c.is_alphanumeric() || "_-.".contains(c))
        });
        // A colon with a blank after it, not one in an address or a time.
        let told = text.match_indices(':').map(|(at, _)| at).find(|at| text[at + 1..].chars().next().is_none_or(|c| c == ' '));
        let end = assigned.map(|(name, _)| name.len()).or(told)?;
        let end = text[..end].chars().count();
        let (from, column) = (row.words().first()?.0, row.line.column_of(end));
        let name = row.cell(from, column);
        // "ac2c030 feat: ..." and "01:00.1 Audio device: ..." begin with what is no word.
        let first = name.text.split_whitespace().next()?;
        let number = first.starts_with(|c: char| c.is_ascii_digit()) || first.len() > 6 && first.chars().all(|c| c.is_ascii_hexdigit());
        let is_name = !number && name.text.chars().any(char::is_alphabetic) && name.text.split_whitespace().count() < 10;
        // The gap within "ACPI  Timer: x" is one between columns.
        let value = row.words().iter().find(|word| word.0 > column).map_or(usize::MAX, |word| word.0);
        (is_name && !name.text.contains("  ")).then(|| (row.with(vec![name, row.cell(column + 1, row.line.width())]), value))
    };
    let mut found: Vec<TableRow> = Vec::new();
    let (mut others, mut value) = (0, usize::MAX);
    for (n, row) in rows.iter().enumerate() {
        let from = row.words().first().map_or(0, |word| word.0);
        let further = from >= value && row.at != super::GONE;
        match pair(row).filter(|_| !further) {
            Some((new, begins)) => {
                value = begins;
                found.push(new);
            }
            None if further && !found.is_empty() => {
                let last = found.last_mut()?;
                let more = row.cell(from, row.line.width()).text;
                // What went off the top is no row of what is shown.
                if last.line != super::GONE {
                    last.lines = row.at + row.lines - last.line;
                }
                last.cells[1].text = format!("{} {more}", last.cells[1].text).trim().to_string();
            }
            None if n == 0 => {}
            None => others += 1,
        }
    }
    let different = found.iter().map(|row| row.cells[0].text.as_str()).collect::<HashSet<_>>().len();
    // Several to a line, in columns: their names are not in one.
    let several = found.iter().filter(|row| row.cells[1].text.split("  ").skip(1).any(|part| part.contains(": "))).count();
    if found.len() < 3 || 4 * others > found.len() || 5 * different < 4 * found.len() || 2 * several > found.len() {
        return None;
    }
    let labels = vec![Label::Known(Known::Name), Label::Known(Known::Value)];
    Some(Found { labels, rows: found, header: None, names_rows: true })
}
