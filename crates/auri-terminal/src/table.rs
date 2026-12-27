//! A table in what a command wrote: its rows, its columns and what names
//! them, from the text alone.
//!
//! What is written plainly is taken first: rows parted by drawn lines
//! (`psql`, `mysql`, box drawing), the long list of files, the lines of a
//! log, fields parted by commas, semicolons, colons or tabs. Then columns
//! that only stand under one another, by far the most common: which line
//! names them, and how, is tried in several ways, and the one that fits the
//! rows best is taken. Then lines of a name and what it is. A command that
//! names no columns may be known, and so may its columns.
//!
//! What fits none of them is no table: nothing is better than a wrong one.

#[path = "table_columns.rs"]
mod columns;
#[path = "table_command.rs"]
mod command;
#[path = "table_known.rs"]
mod known;
#[path = "table_layout.rs"]
mod layout;
#[path = "table_names.rs"]
mod names;
#[path = "table_rows.rs"]
mod rows;
pub use known::Known;
use rows::{Block, Row, GONE};

/// What names a column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Label {
    /// The words of the header.
    Text(String),
    /// A column that the command names nowhere, and that is known.
    Known(Known),
    None,
}

/// One cell: its text, and where that starts, in characters from the start
/// of the line its row begins on. The end of a line counts as one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableCell {
    pub text: String,
    pub start: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableRow {
    /// Which of the lines it is, or begins on.
    pub line: usize,
    /// On how many lines it stands: a terminal parts one that is wider than it.
    pub lines: usize,
    /// As many as the table has columns.
    pub cells: Vec<TableCell>,
}

impl TableRow {
    /// True when it stands on this line too.
    fn is_on(&self, line: usize) -> bool {
        line.checked_sub(self.line).is_some_and(|further| further < self.lines)
    }
}

/// A table that was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub labels: Vec<Label>,
    /// Its rows without the header, from the top.
    pub rows: Vec<TableRow>,
    /// The line of the header, when it has one and it is among the lines.
    pub header: Option<usize>,
    /// The first column names the rows.
    pub names_rows: bool,
}

/// What is known of the lines beside their text.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hints<'a> {
    /// What the shell writes when it waits for a command: such a line is no row.
    pub prompt: Option<&'a str>,
    /// The line that names the columns, as the user said or as it was when
    /// it was still among the lines.
    pub header: Option<&'a str>,
    /// The command that wrote what is at the top of the lines, where its
    /// prompt is no longer among them, and the first lines it wrote.
    pub command: Option<&'a str>,
    pub began: &'a [String],
    /// How many columns the terminal has.
    pub width: Option<usize>,
}

/// A table as a layout finds it: its columns named, its rows, its header.
pub(crate) struct Found {
    pub labels: Vec<Label>,
    pub rows: Vec<TableRow>,
    pub header: Option<usize>,
    pub names_rows: bool,
}

impl Found {
    /// Columns that nothing names yet.
    fn unnamed(columns: usize, rows: Vec<TableRow>) -> Found {
        Found { labels: vec![Label::None; columns], rows, header: None, names_rows: false }
    }

    fn is_named(&self) -> bool {
        self.labels.iter().any(|label| *label != Label::None)
    }

    /// How well the values of each row go with those above and below them,
    /// of 100: figures under figures, words under words. Several figures in
    /// one cell are of several columns. `empty`: whether nothing goes with
    /// the values of a column, by how many of its rows have one, of 100.
    fn fit_of_rows(&self, empty: impl Fn(usize) -> bool) -> Vec<usize> {
        let kind = |cell: &TableCell| -> Option<bool> {
            let figure = |word: &str| word.chars().next().is_some_and(|c| c.is_ascii_digit() || "-+.".contains(c));
            let bare = |word: &str| word.chars().all(|c| c.is_ascii_digit() || c == '.');
            (cell.text.split_whitespace().filter(|word| bare(word)).count() < 2).then(|| figure(&cell.text))
        };
        let usual: Vec<(usize, bool)> = (0..self.labels.len())
            .map(|at| {
                let held = || self.rows.iter().map(|row| &row.cells[at]).filter(|cell| !cell.text.is_empty());
                let figures = held().filter(|cell| kind(cell) == Some(true)).count();
                (100 * held().count() / self.rows.len().max(1), 2 * figures > held().count())
            })
            .collect();
        let fits = |(cell, (held, figures)): (&TableCell, &(usize, bool))| match cell.text.is_empty() {
            true => empty(*held),
            false => kind(cell) == Some(*figures),
        };
        self.rows.iter().map(|row| 100 * row.cells.iter().zip(&usual).filter(|both| fits(*both)).count() / usual.len().max(1)).collect()
    }

    /// How well it fits all of the `lines` it was found in, of 100.
    fn fit(&self, lines: usize) -> usize {
        self.fit_of_rows(|held| held <= 50).iter().sum::<usize>() / lines.max(1)
    }

    /// True when the lines in `rest`, from the top, each after one as wide as the
    /// terminal, are rows as good as the others, and not what is left of those.
    fn has_as_rows(&self, rest: &[usize], block: &Block) -> bool {
        let fits = self.fit_of_rows(|_| false);
        let fit = |of_rest: bool| {
            let lines = block
                .rows
                .iter()
                .map(|row| row.at)
                .filter(|at| *at != GONE && Some(*at) != self.header && rest.binary_search(at).is_ok() == of_rest)
                .count();
            let sum: usize =
                self.rows.iter().zip(&fits).filter(|(row, _)| rest.binary_search(&row.line).is_ok() == of_rest).map(|(_, fit)| fit).sum();
            sum.checked_div(lines)
        };
        // Every line may be after such a one: then a command made them fit the terminal.
        let of_others = fit(false).unwrap_or(100);
        fit(true).is_none_or(|of_rest| of_rest >= 50 && of_others >= 30 && (10 * of_rest >= 7 * of_others || fit(false).is_none()))
    }
}

/// The beginning of a prompt that stays when the rest changes with the
/// folder (the user and the machine, mostly), and the mark it ends in.
fn prompt_ends(prompt: &str) -> Option<(&str, char)> {
    let prompt = prompt.trim();
    let end = prompt.find([':', ' ', '~', '/']).unwrap_or(prompt.len());
    let mark = prompt.chars().next_back().filter(|c| !c.is_alphanumeric())?;
    Some((&prompt[..end], mark)).filter(|(head, _)| head.chars().filter(|c| c.is_alphanumeric()).count() >= 3)
}

impl Hints<'_> {
    /// What was typed at the prompt that a line begins with; `None` for a
    /// line that is no prompt.
    pub fn typed_at<'l>(&self, line: &'l str) -> Option<&'l str> {
        let prompt = self.prompt.map(|p| p.rsplit('\n').next().unwrap_or(p).trim_end()).filter(|p| !p.is_empty())?;
        if let Some(rest) = line.strip_prefix(prompt).filter(|rest| rest.is_empty() || rest.starts_with(' ')) {
            return Some(rest.trim());
        }
        // The mark too: a list of processes begins its rows with the user's name as well.
        let (head, mark) = prompt_ends(prompt)?;
        let rest = line.strip_prefix(head)?;
        if head.ends_with(mark) {
            return Some(rest.trim());
        }
        rest.split_once(mark).map(|(_, typed)| typed.trim())
    }

    /// True for a line the shell waits on, or waited on.
    pub fn is_prompt(&self, line: &str) -> bool {
        self.typed_at(line).is_some()
    }
}

/// The table that some lines are, `named` by the user.
fn find(block: &Block, named: Option<&Row>) -> Option<Found> {
    let of_command = || block.command.as_deref().filter(|_| named.is_none()).and_then(command::of);
    let holds = |found: &Found| found.labels.len() > 1 && !found.rows.is_empty();
    let unless_named = |way: fn(&[Row]) -> Option<Found>| if named.is_none() { way(&block.rows) } else { None };
    let found = layout::drawn(&block.rows, named)
        .filter(holds)
        .or_else(|| of_command()?.shape(&block.rows).filter(holds))
        .or_else(|| unless_named(layout::files))
        .or_else(|| unless_named(layout::log))
        .or_else(|| columns::named_by_remark(&block.rows, &block.remarks))
        .or_else(|| layout::fields(&block.rows, named).filter(holds))
        .or_else(|| columns::named(&block.rows, named).filter(holds))
        .or_else(|| unless_named(layout::pairs))
        .or_else(|| columns::unnamed(&block.rows, named).filter(holds));
    if found.as_ref().is_some_and(Found::is_named) {
        return found;
    }
    of_command().and_then(|command| command.header(&block.rows)).filter(holds).or(found)
}

/// Lines that may be a table, and the line that the user says names its columns.
struct Lines {
    block: Block,
    named: Option<Row>,
}

impl Lines {
    /// What is above the line named by the user is not of the table.
    fn of(mut block: Block, named: Option<Row>) -> Lines {
        if let Some(from) = named.as_ref().and_then(|named| block.rows.iter().rposition(|row| row.text == named.text)) {
            block.rows.drain(..from);
        }
        Lines { block, named }
    }

    fn table(&self) -> Option<Found> {
        find(&self.block, self.named.as_ref())
    }

    /// The table that they are, or that `parted` is: the lines as they are
    /// when the terminal parted those wider than it. They are taken so where
    /// the lines that would be the rest of others are no rows of their own.
    /// `at`: the line that is to be in the table.
    fn whole(&self, parted: &Lines, at: usize, lines: &[&str], width: Option<usize>) -> Option<Found> {
        let found = self.table();
        let rest = |block: &Block| width.filter(|width| *width > 1).map(|width| block.may_go_on(lines, width)).unwrap_or_default();
        let all = rest(&parted.block);
        if all.is_empty() || found.as_ref().is_some_and(|found| found.has_as_rows(&rest(&self.block), &self.block)) {
            return found;
        }
        let joined = Lines::of(parted.block.joined(lines, &all), parted.named.clone()).table();
        // Lines with nothing between them were taken together only for this.
        let holds = |found: &Found| found.header.is_some_and(|header| header >= at) || found.rows.iter().any(|row| row.is_on(at));
        if self.block.ends() == parted.block.ends() {
            joined
        } else {
            joined.filter(holds).or(found)
        }
    }
}

/// How many blocks of lines are looked through for the last table: more than any screen has.
const MOST_BLOCKS: usize = 200;

impl Table {
    /// The table the line `at` is in.
    pub fn around(lines: &[&str], at: usize, hints: &Hints) -> Option<Table> {
        let block = Block::around(lines, at, hints, false)?;
        let around = |block: Block| Lines { block, named: None };
        let mut found = None;
        if hints.header.is_none() {
            found = block.without_remarks(lines, hints).map(around).and_then(|lines_of| lines_of.whole(&lines_of, at, lines, hints.width));
        }
        if found.is_none() {
            let parted = Lines { block: Block::around(lines, at, hints, true)?, named: hints.named(lines, true) };
            found = Lines::of(block.clone(), hints.named(lines, false)).whole(&parted, at, lines, hints.width);
        }
        // What names them may stand over a blank line.
        if hints.header.is_none() && !found.as_ref().is_some_and(Found::is_named) {
            if let Some(over) = block.with_line_above(lines, hints).map(around) {
                let above = over.whole(&over, at, lines, hints.width);
                found = above.filter(|above| above.header == Some(over.block.rows[0].at)).or(found);
            }
        }
        let mut found = found?;
        found.rows.retain(|row| row.line != GONE);
        let Found { labels, rows, header, names_rows } = found;
        (labels.len() > 1 && !rows.is_empty()).then(|| Table { labels, rows, header: header.filter(|line| *line != GONE), names_rows })
    }

    /// The last table that ends at the line `at` or above it.
    pub fn above(lines: &[&str], at: usize, hints: &Hints) -> Option<Table> {
        let mut at = Some(at.min(lines.len().checked_sub(1)?));
        let mut tried = 0;
        while let Some(line) = at.filter(|_| tried < MOST_BLOCKS) {
            match Block::around(lines, line, hints, false) {
                Some(block) => {
                    tried += 1;
                    if let Some(table) = Table::around(lines, line, hints) {
                        return Some(table);
                    }
                    at = block.ends().and_then(|(first, _)| first.checked_sub(1));
                }
                None => at = line.checked_sub(1),
            }
        }
        None
    }

    /// The row on a line; for the header and what is beside the rows, the nearest below, else the last.
    pub fn row_at(&self, line: usize) -> usize {
        self.rows.iter().position(|row| row.line + row.lines > line).unwrap_or(self.rows.len() - 1)
    }
}

#[cfg(test)]
#[path = "table_corpus_tests.rs"]
mod corpus_tests;
#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;
