//! The lines a table is looked for in, as rows: what stands in which
//! column, with tabs as wide as a terminal makes them, a row that the
//! terminal parted over several lines as one, and the remarks among them.

use super::{Hints, TableCell, TableRow};
use crate::frame::Line;
use crate::outside::row_of_text;

/// Lines above and below that are looked through for the ends of a table.
const MOST_ROWS: usize = 5000;
/// How far apart the stops of a terminal are that a tab goes to.
const TAB: usize = 8;
/// The line of a row that went off the top of the terminal.
pub(crate) const GONE: usize = usize::MAX;

/// The column after a character that stands in this one, of a line that
/// begins in `from`.
fn after(column: usize, c: char, from: usize) -> usize {
    match c {
        '\t' => from + ((column - from) / TAB + 1) * TAB,
        _ => column + unicode_width::UnicodeWidthChar::width(c).unwrap_or(0).max(usize::from(c.is_control())),
    }
}

/// A line that may be a row: which it is, its text, and its columns.
#[derive(Clone)]
pub(crate) struct Row {
    pub at: usize,
    /// On how many lines it stands, when the terminal parted it.
    pub lines: usize,
    pub text: String,
    pub line: Line,
    /// Where each character of `line` is in the terminal, counted from the
    /// start of the first line on; the end of a line counts as one.
    places: Vec<usize>,
    /// Which characters of `text` begin another line of the terminal.
    parted: Vec<usize>,
}

/// The branches of a tree drawn before the first value of a row (`lsblk`,
/// `findmnt`) are no part of it: blanks stand there then.
fn without_branches(line: &mut Line) {
    let Some(first) = line.cells.iter().position(|c| *c != ' ') else { return };
    for (marks, branches) in [("│├└─╴ ", ["├", "└"]), ("|`- ", ["|-", "`-"])] {
        let end = (first..line.cells.len()).find(|c| !marks.contains(line.at(*c))).unwrap_or(first);
        let drawn = line.text(first, end);
        // The line across a frame goes on with other drawn lines.
        let framed = matches!(line.at(end), '\u{2500}'..='\u{257f}' | '+');
        if !framed && branches.iter().any(|branch| drawn.contains(branch)) {
            line.cells[first..end].fill(' ');
            return;
        }
    }
}

impl Row {
    pub fn of(at: usize, text: &str) -> Row {
        Row::joined(at, &[text])
    }

    /// One row from the lines it stands on.
    fn joined(at: usize, lines: &[&str]) -> Row {
        let mut parted = Vec::new();
        let mut long = 0;
        for line in &lines[..lines.len() - 1] {
            long += line.chars().count();
            parted.push(long);
        }
        let whole = lines.concat();
        let text = whole.trim_end().to_string();
        let (mut shown, mut places) = (String::new(), Vec::new());
        let (mut column, mut from) = (0, 0);
        let mut ends = parted.iter().peekable();
        let mut ended = 0;
        for (n, c) in text.chars().enumerate() {
            while ends.next_if(|end| **end <= n).is_some() {
                // The stops of a terminal are counted on each of its lines.
                from = column;
                ended += 1;
            }
            let to = after(column, c, from);
            let place = n + ended;
            if c == '\t' {
                shown.extend(std::iter::repeat_n(' ', to - column));
                places.extend(std::iter::repeat_n(place, to - column));
            } else {
                shown.push(c);
                places.push(place);
            }
            column = to;
        }
        let mut line = row_of_text(&shown);
        without_branches(&mut line);
        Row { at, lines: lines.len(), text, line, places, parted }
    }

    /// Where a column is in the terminal.
    fn place(&self, column: usize) -> usize {
        let at = self.line.offset_of(column);
        self.places.get(at).copied().unwrap_or_else(|| self.places.last().map_or(0, |last| last + 1))
    }

    /// Where a character of [`Row::text`] is in the terminal.
    pub fn place_of_char(&self, at: usize) -> usize {
        at + self.parted.iter().filter(|from| **from <= at).count()
    }

    /// What stands between two columns.
    pub fn cell(&self, from: usize, to: usize) -> TableCell {
        let to = to.min(self.line.cells.len());
        let mut shown = (from..to).filter(|c| self.line.at(*c) != ' ');
        match (shown.clone().next(), shown.next_back()) {
            (Some(first), Some(last)) => TableCell { text: self.line.text(first, last + 1), start: self.place(first) },
            _ => TableCell { text: String::new(), start: self.place(from.min(self.line.cells.len())) },
        }
    }

    pub fn with(&self, cells: Vec<TableCell>) -> TableRow {
        TableRow { line: self.at, lines: self.lines, cells }
    }

    /// Its words: from which column to which.
    pub fn words(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (column, _) in self.line.cells.iter().enumerate().filter(|(_, c)| **c != ' ') {
            match out.last_mut() {
                Some((_, end)) if *end == column => *end = column + 1,
                _ => out.push((column, column + 1)),
            }
        }
        out
    }

    /// Its words, with a mark before the first of them as part of that one.
    pub fn values(&self) -> Vec<(usize, usize)> {
        let mut words = self.words();
        let marked = words.len() > 1 && words[0].1 - words[0].0 == 1 && "●○◐×↻✓✗*→".contains(self.line.at(words[0].0));
        if marked {
            let mark = words.remove(0);
            words[0].0 = mark.0;
        }
        words
    }

    /// A line of nothing but drawn lines.
    pub fn is_rule(&self) -> bool {
        let drawn = |c: &char| matches!(c, '\u{2500}'..='\u{257f}' | '+' | '-' | '=' | '|' | ':' | ' ');
        let across = |c: &&char| matches!(**c, '-' | '=' | '─' | '━' | '═' | '╌' | '╍' | '┄' | '┅');
        self.line.cells.iter().all(drawn) && self.line.cells.iter().filter(across).count() > 1
    }

    /// A line that a file has for its readers.
    fn is_remark(&self) -> bool {
        self.text.trim_start().strip_prefix('#').is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()))
    }
}

/// Lines that stand together, and what is known of them.
#[derive(Clone, Default)]
pub(crate) struct Block {
    pub rows: Vec<Row>,
    /// The remarks among them: one may name the columns.
    pub remarks: Vec<Row>,
    /// The command that wrote them, when it is known.
    pub command: Option<String>,
}

/// The first and the last of the lines around `at` that `part` holds for.
fn run(lines: &[&str], at: usize, part: &dyn Fn(usize) -> bool) -> (usize, usize) {
    let first = (at.saturating_sub(MOST_ROWS)..at).rev().take_while(|i| part(*i)).last().unwrap_or(at);
    let last = (at + 1..lines.len().min(at + MOST_ROWS)).take_while(|i| part(*i)).last().unwrap_or(at);
    (first, last)
}

/// True for a line that is as wide as the terminal.
fn fills(line: &str, width: usize) -> bool {
    // As many bytes at least, or tabs: few lines are looked at closer. A tab goes no further than the last column.
    let end = |column: usize, c: char| if c == '\t' { after(column, c, 0).min(width - 1).max(column) } else { after(column, c, 0) };
    width > 0 && (line.len() >= width || line.contains('\t')) && line.chars().fold(0, end) == width
}

/// How most of some rows begin.
struct Beginning {
    /// What kind of thing their first words are: a figure, or a word.
    kinds: Vec<(bool, bool)>,
    /// Where their second word begins and ends, when it is in a column.
    second: (Option<usize>, Option<usize>),
}

impl Beginning {
    fn kinds(row: &Row) -> Vec<(bool, bool)> {
        let kind = |c: char| (c.is_ascii_digit(), c.is_alphabetic() || c == '/');
        row.words().iter().take(3).map(|word| kind(row.line.at(word.0))).collect()
    }

    fn of(rows: &[&Row]) -> Option<Beginning> {
        /// What more than half of them have: what is left when each cancels another one.
        fn most<T: PartialEq + Clone>(all: &[T]) -> Option<T> {
            let left = all.iter().fold((None, 0), |(one, times), other| match times {
                0 => (Some(other), 1),
                _ if one == Some(other) => (one, times + 1),
                _ => (one, times - 1),
            });
            left.0.filter(|one| 2 * all.iter().filter(|other| other == one).count() > all.len()).cloned()
        }
        let kinds = most(&rows.iter().map(|row| Beginning::kinds(row)).collect::<Vec<_>>())?;
        let words: Vec<(usize, usize)> = rows.iter().filter_map(|row| row.words().get(1).copied()).collect();
        let place = |of: fn(&(usize, usize)) -> usize| most(&words.iter().map(of).collect::<Vec<_>>());
        Some(Beginning { kinds, second: (place(|word| word.0), place(|word| word.1)) })
    }

    fn fits(&self, row: &Row) -> bool {
        let second = row.words().get(1).copied();
        let in_column = match self.second {
            (None, None) => true,
            (from, to) => second.is_some_and(|word| from == Some(word.0) || to == Some(word.1)),
        };
        in_column && self.kinds == Beginning::kinds(row)
    }
}

impl Hints<'_> {
    /// Over how many more lines the first of these goes on, when the
    /// terminal parted those as wide as it.
    fn goes_on_for(&self, lines: &[&str]) -> usize {
        let Some(width) = self.width else { return 0 };
        lines[..lines.len() - 1].iter().take_while(|line| fills(line, width)).count()
    }

    /// The line that names the columns, as the user said: all of it, where
    /// the terminal parted it.
    pub(crate) fn named(&self, lines: &[&str], parted: bool) -> Option<Row> {
        let header = self.header?;
        let at = lines.iter().rposition(|line| line.trim_end() == header.trim_end()).filter(|_| parted);
        Some(at.map_or_else(|| Row::of(GONE, header), |at| Row::joined(GONE, &lines[at..=at + self.goes_on_for(&lines[at..])])))
    }
}

impl Block {
    /// The lines around `at` with nothing blank and no prompt between them.
    /// `parted`: as they are when the terminal parted those as wide as it.
    pub fn around(lines: &[&str], at: usize, hints: &Hints, parted: bool) -> Option<Block> {
        // A line of blanks that went on, or that one before it goes on with.
        let filled = |i: usize| parted && hints.width.is_some_and(|width| fills(lines[i], width)) && !hints.is_prompt(lines[i]);
        let goes_on = |i: usize| filled(i) || i > 0 && filled(i - 1);
        let part = |i: usize| if lines[i].trim().is_empty() { goes_on(i) } else { !hints.is_prompt(lines[i]) };
        if at >= lines.len() || !part(at) {
            return None;
        }
        let (first, last) = run(lines, at, &part);
        let mut rows: Vec<Row> = Vec::new();
        // What went off the top belongs to the lines that are at the top now.
        if first == 0 {
            let from = hints.began.iter().rposition(|line| line.trim().is_empty()).map_or(0, |blank| blank + 1);
            let mut lines: Vec<&str> = hints.began[from..].iter().map(String::as_str).collect();
            while !lines.is_empty() {
                let more = if parted { hints.goes_on_for(&lines) } else { 0 };
                rows.push(Row::joined(GONE, &lines[..=more]));
                lines.drain(..=more);
            }
        }
        rows.extend((first..=last).map(|i| Row::of(i, lines[i])));
        let above = (0..first).rev().take(MOST_ROWS).find(|i| hints.is_prompt(lines[*i]));
        let command = above.map_or(hints.command, |prompt| hints.typed_at(lines[prompt])).filter(|command| !command.is_empty());
        Some(Block { rows, remarks: Vec::new(), command: command.map(str::to_string) })
    }

    /// The first line of it that the terminal shows, and the last.
    pub fn ends(&self) -> Option<(usize, usize)> {
        let mut shown = self.rows.iter().filter(|row| row.at != GONE);
        let first = shown.next()?;
        let last = shown.next_back().unwrap_or(first);
        Some((first.at, last.at + last.lines - 1))
    }

    /// The same with the remarks apart, where there are any. A file with
    /// remarks has blank lines between its rows too: with those over them.
    pub fn without_remarks(&self, lines: &[&str], hints: &Hints) -> Option<Block> {
        let part = |i: usize| !lines[i].trim().is_empty() && !hints.is_prompt(lines[i]);
        let remarked = |(first, last): (usize, usize)| (first..=last).any(|i| Row::of(i, lines[i]).is_remark());
        let (mut first, mut last) = self.ends()?;
        while first > 1 && last - first < MOST_ROWS && lines[first - 1].trim().is_empty() && part(first - 2) {
            let over = run(lines, first - 2, &part);
            if !remarked(over) && !remarked((first, last)) {
                break;
            }
            first = over.0;
        }
        while last + 2 < lines.len() && last - first < MOST_ROWS && lines[last + 1].trim().is_empty() && part(last + 2) {
            let under = run(lines, last + 2, &part);
            if !remarked(under) && !remarked((first, last)) {
                break;
            }
            last = under.1;
        }
        let all = (first..=last).filter(|i| !lines[*i].trim().is_empty()).map(|i| Row::of(i, lines[i]));
        let (remarks, rows): (Vec<Row>, Vec<Row>) = all.partition(Row::is_remark);
        (!remarks.is_empty() && !rows.is_empty()).then(|| Block { rows, remarks, command: self.command.clone() })
    }

    /// The same with the line that stands alone over it, a blank line between them.
    pub fn with_line_above(&self, lines: &[&str], hints: &Hints) -> Option<Block> {
        let part = |i: usize| !lines[i].trim().is_empty() && !hints.is_prompt(lines[i]);
        let first = self.ends()?.0;
        let above = first.checked_sub(2).filter(|above| lines[above + 1].trim().is_empty() && part(*above))?;
        if above > 0 && part(above - 1) {
            return None;
        }
        let rows = std::iter::once(Row::of(above, lines[above])).chain(self.rows.iter().cloned()).collect();
        Some(Block { rows, ..self.clone() })
    }

    /// The lines that follow one as wide as the terminal, from the top: they may be the rest of it.
    pub fn may_go_on(&self, lines: &[&str], width: usize) -> Vec<usize> {
        self.rows.windows(2).filter(|pair| pair[0].at != GONE && fills(lines[pair[0].at], width)).map(|pair| pair[1].at).collect()
    }

    /// The same with the lines in `rest` joined with those before them. A
    /// line can be just as wide as the terminal, and end there: one after
    /// it that begins as the rows do is another row.
    pub fn joined(&self, lines: &[&str], rest: &[usize]) -> Block {
        let sure: Vec<&Row> = self.rows.iter().filter(|row| row.at != GONE && rest.binary_search(&row.at).is_err()).collect();
        let usual = Beginning::of(&sure);
        let ended = |row: &Row| !lines[row.at - 1].ends_with(' ') && usual.as_ref().is_some_and(|usual| usual.fits(row));
        // Each row, and the last line it goes on over.
        let mut rows: Vec<(&Row, usize)> = Vec::new();
        for row in &self.rows {
            match rows.last_mut().filter(|(before, _)| before.at != GONE && rest.binary_search(&row.at).is_ok() && !ended(row)) {
                Some((_, last)) => *last = row.at,
                None => rows.push((row, row.at)),
            }
        }
        let whole = |(row, last): (&Row, usize)| if last == row.at { row.clone() } else { Row::joined(row.at, &lines[row.at..=last]) };
        Block { rows: rows.into_iter().map(whole).collect(), remarks: self.remarks.clone(), command: self.command.clone() }
    }
}
