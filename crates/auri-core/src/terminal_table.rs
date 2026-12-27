//! Table mode in terminals: the table keys in what a command wrote.
//!
//! A terminal holds no tables, only characters: with table mode on, the
//! columns are found in the text (`auri_terminal::Table`), and the keys of
//! browse mode for tables move in them. Down and Up say the cell come to
//! and nothing else; a column come to is said with its header first. The
//! Auri Cursor goes along, so that a cell can be read by character or
//! copied, and where the Auri Cursor was brought meanwhile is where the
//! table keys go on from.
//!
//! The header is found in the text too. Where it is not, or not the right
//! line, the key that sets the headers of a spreadsheet sets them here: the
//! line the user is on names the columns. The command that was typed and the
//! first lines it wrote are kept until the next one: a header that went off
//! the top of the terminal still names the columns, and some commands are
//! known that name none.

use super::*;
use auri_i18n::{known_column_name, terminal_text, TerminalMessage};
use auri_terminal::{Hints, Label, Table};

/// Cells said at most by the commands that read a whole row or column.
const MAX_CELLS_READ: usize = 100;
/// Lines that are kept of the beginning of what a command wrote.
const LINES_KEPT: usize = 8;

#[derive(Default)]
pub(in crate::core) struct Tables {
    on: bool,
    /// When the last of the table commands was run.
    last: Option<Instant>,
    place: Option<Place>,
    /// The line the user set to name the columns.
    set: Option<Names>,
    /// The line that was seen to name them, since the last command of the shell.
    seen: Option<Names>,
    /// The column that names the rows as the user said, or that none does.
    row_names: Option<Option<usize>>,
    /// The last command of the shell.
    began: Option<Began>,
}

/// A command of the shell, and the first lines it wrote.
struct Began {
    node: NodeId,
    command: String,
    lines: Vec<String>,
    /// Enter was pressed since, where nothing was seen to be typed: another
    /// command may have run.
    over: bool,
}

struct Names {
    node: NodeId,
    line: String,
    /// No other command of the shell was run since.
    current: bool,
}

/// The cell come to last: its line, by what stands there and where that was.
struct Place {
    node: NodeId,
    line: usize,
    text: String,
    column: usize,
}

/// The table the user is in, as the terminal shows it now.
struct Look {
    node: NodeId,
    /// Where the text looked at starts, as the terminal counts it.
    base: i32,
    lines: Vec<String>,
    table: Table,
    row: usize,
    column: usize,
    /// The user has not been in this table before.
    fresh: bool,
}

impl Look {
    fn text(&self, row: usize, column: usize) -> &str {
        &self.table.rows[row].cells[column].text
    }

    /// Where a line starts, as the terminal counts it.
    fn start_of(&self, line: usize) -> i32 {
        self.base + self.lines[..line].iter().map(|l| l.chars().count() as i32 + 1).sum::<i32>()
    }
}

/// The line a character of `text` is on.
fn line_of(text: &str, at: i32) -> usize {
    text.chars().take(at.max(0) as usize).filter(|c| *c == '\n').count()
}

/// The last command that was typed at a prompt among the lines.
fn last_command<'a>(lines: &[&'a str], hints: &Hints) -> Option<(usize, &'a str)> {
    (0..lines.len()).rev().find_map(|at| Some((at, hints.typed_at(lines[at]).filter(|typed| !typed.is_empty())?)))
}

/// The line that reads `text`, the nearest to where it was.
fn nearest(lines: &[&str], text: &str, was: usize) -> Option<usize> {
    (0..lines.len()).filter(|i| lines[*i].trim_end() == text.trim_end()).min_by_key(|i| i.abs_diff(was))
}

impl<P: Provider> Core<P> {
    fn terminal_msg(&self, message: TerminalMessage) -> String {
        terminal_text(self.cfg.language, message)
    }

    /// The keys for tables are Auri's in a terminal while table mode is on.
    pub(in crate::core) fn terminal_table_layer(&self) -> u32 {
        if self.terminal_tables.on && self.terminal.is_some() {
            browse::layers::OFFICE_TABLE
        } else {
            0
        }
    }

    /// A key went to the terminal. Enter runs a command: what is written
    /// from now on is another table.
    pub(super) fn terminal_table_key(&mut self) {
        if self.terminal.is_none() || !matches!(self.terminal_cause(), Some(KeyCause::Enter)) {
            return;
        }
        let Some(node) = self.text.as_ref().map(|t| t.node.clone()) else { return };
        let line = self.terminal_line().unwrap_or_default();
        let hints = Hints { prompt: self.prompts.get(&node).map(String::as_str), ..Hints::default() };
        // Nothing there: nothing is run, or what was typed was not looked at
        // yet and is seen over what it writes. Else a line for a program.
        let typed = hints.typed_at(&line).filter(|typed| !typed.is_empty()).map(str::to_string);
        let tables = &mut self.terminal_tables;
        (tables.place, tables.seen, tables.row_names) = (None, None, None);
        if let Some(set) = tables.set.as_mut() {
            set.current = false;
        }
        if let Some(command) = typed {
            tables.began = Some(Began { node, command, lines: Vec::new(), over: false });
        } else if let Some(began) = tables.began.as_mut().filter(|_| hints.is_prompt(&line)) {
            began.over = true;
        }
    }

    /// The terminal was looked at: the last command in it and the first
    /// lines it wrote are kept, for when they are off the top.
    pub(super) fn terminal_table_began(&mut self, node: &NodeId, text: &str) {
        let hints = Hints { prompt: self.prompts.get(node).map(String::as_str), ..Hints::default() };
        let lines: Vec<&str> = text.split('\n').collect();
        let Some((at, command)) = last_command(&lines, &hints) else {
            // The command went by, or its prompt is not known: the header of the last table there is kept.
            let header = || Table::above(&lines, lines.len() - 1, &hints)?.header;
            if let Some(line) = self.terminal_tables.on.then(header).flatten() {
                self.terminal_tables.seen = Some(Names { node: node.clone(), line: lines[line].to_string(), current: true });
            }
            return;
        };
        let mut wrote: Vec<&str> = lines[at + 1..].iter().copied().take_while(|line| !hints.is_prompt(line)).take(LINES_KEPT).collect();
        wrote.truncate(wrote.iter().rposition(|line| !line.trim().is_empty()).map_or(0, |last| last + 1));
        // Nothing yet, or a command that is still being typed.
        if wrote.is_empty() {
            return;
        }
        let known = self.terminal_tables.began.as_ref().filter(|began| began.node == *node && began.command == command && !began.over);
        if known.is_none_or(|began| began.lines.len() < wrote.len()) {
            let lines = wrote.into_iter().map(str::to_string).collect();
            self.terminal_tables.began = Some(Began { node: node.clone(), command: command.to_string(), lines, over: false });
        }
    }

    /// The table the user is in, else the last one the terminal shows;
    /// `Err` with what to say when there is none.
    async fn terminal_table(&self) -> Result<Look, String> {
        let none = || self.terminal_msg(TerminalMessage::NoTable);
        let node = self.text.as_ref().map(|t| t.node.clone()).ok_or_else(none)?;
        let (text, caret, _, base) = self.terminal_text(&node).await.map_err(|e| match e {
            AxError::Unresponsive => self.msg(Message::ApplicationNotResponding),
            _ => none(),
        })?;
        let lines: Vec<&str> = text.split('\n').collect();
        let caret_line = line_of(&text, caret);
        let tables = &self.terminal_tables;
        let kept = tables.place.as_ref().filter(|place| place.node == node);
        // The line the user is on: where the Auri Cursor was brought since
        // the last table command, else that of the cell come to last.
        let reviewed = self.review_in_text(&node, tables.last).and_then(|(start, text, offset)| {
            let was = lines
                .iter()
                .scan(base, |at, line| Some(std::mem::replace(at, *at + line.chars().count() as i32 + 1)))
                .take_while(|s| *s <= start)
                .count();
            Some((nearest(&lines, &text, was.saturating_sub(1))?, Some(offset)))
        });
        // The last command, where its prompt is off the top: no other is there but one being typed.
        let prompt = self.prompts.get(&node).map(String::as_str);
        let shell = Hints { prompt, ..Hints::default() };
        let typed = last_command(&lines, &shell);
        let typing = typed.is_some_and(|(at, _)| lines[at + 1..].iter().all(|line| line.trim().is_empty()));
        let began = tables.began.as_ref().filter(|began| began.node == node && typed.is_none_or(|(_, typed)| typing && typed != began.command));
        // Enter with nothing typed leaves its prompt there; without one, a command ran that was never seen.
        let began = began.filter(|began| !began.over || lines.iter().filter(|line| shell.is_prompt(line)).count() > 1);
        let width = self.terminal_program(&node).await.map(|front| usize::from(front.columns)).filter(|columns| *columns > 0);
        let on = reviewed.or_else(|| Some((nearest(&lines, &kept?.text, kept?.line)?, None)));
        let find = |header: Option<&str>| {
            let command = began.map(|began| began.command.as_str());
            let hints = Hints { prompt, header, command, began: began.map_or(&[], |began| &began.lines), width };
            let within = on.and_then(|(line, offset)| Some((Table::around(&lines, line, &hints)?, Some(line), offset)));
            let last = || Table::above(&lines, caret_line, &hints).or_else(|| Table::above(&lines, lines.len() - 1, &hints));
            within.or_else(|| Some((last()?, None, None)))
        };
        // The line the user set names the columns of its own table, also
        // once it is off the top, until the next command is run.
        let set = tables.set.as_ref().filter(|set| set.node == node);
        let shown = set.is_some_and(|set| nearest(&lines, &set.line, 0).is_some());
        let set = set.filter(|set| shown || set.current).and_then(|set| find(Some(&set.line))).filter(|(table, ..)| !shown || table.header.is_some());
        let mut found = match set {
            Some(found) => found,
            None => find(None).ok_or_else(none)?,
        };
        // Its header went off the top: the one that was seen there names its columns.
        if found.0.labels.iter().all(|label| *label == Label::None) {
            let seen = tables.seen.as_ref().filter(|seen| seen.node == node).and_then(|seen| find(Some(&seen.line)));
            found = seen.filter(|(named, ..)| named.rows.len() >= found.0.rows.len()).unwrap_or(found);
        }
        let (table, line, offset) = found;
        let row = line.map_or(0, |line| table.row_at(line));
        // A row may stand on several lines.
        let before = |line: usize| lines[table.rows[row].line.min(line)..line].iter().map(|l| l.chars().count() as i32 + 1).sum::<i32>();
        let offset = offset.map(|offset| offset + line.map_or(0, before));
        let column = match offset {
            Some(offset) => table.rows[row].cells.iter().rposition(|cell| !cell.text.is_empty() && cell.start as i32 <= offset).unwrap_or(0),
            None => kept.map_or(0, |place| place.column).min(table.labels.len() - 1),
        };
        let fresh = line.is_none() && kept.is_none();
        Ok(Look { node, base, lines: lines.into_iter().map(str::to_string).collect(), table, row, column, fresh })
    }

    /// The name of a column: its header, else its number.
    fn column_name(&self, look: &Look, column: usize) -> String {
        match &look.table.labels[column] {
            Label::Text(text) => text.clone(),
            Label::Known(which) => known_column_name(self.cfg.language, *which as usize).to_string(),
            Label::None => self.msg(Message::Column { number: column as i32 + 1 }),
        }
    }

    fn table_cell_text(&self, look: &Look, row: usize, column: usize) -> String {
        match look.text(row, column) {
            "" => self.msg(Message::Blank),
            text => text.to_string(),
        }
    }

    /// What is said of a cell: what names its row when the row is another,
    /// what names its column when the column is, and what it holds.
    fn table_cell_words(&self, look: &Look, row: usize, column: usize, row_changed: bool, column_changed: bool) -> String {
        let mut parts = Vec::new();
        let headers = self.cfg.formatting.table_headers;
        let of_rows = self.terminal_tables.row_names.unwrap_or(look.table.names_rows.then_some(0));
        let names = of_rows.filter(|names| row_changed && headers.rows() && *names != column && *names < look.table.labels.len());
        parts.extend(names.map(|names| look.text(row, names).to_string()).filter(|name| !name.is_empty()));
        let named = look.table.labels[column] != Label::None;
        if column_changed && if named { headers.columns() } else { self.cfg.formatting.cell_coordinates } {
            parts.push(self.column_name(look, column));
        }
        parts.push(self.table_cell_text(look, row, column));
        parts.join(" ")
    }

    /// The user is in this cell now, and so is the Auri Cursor.
    fn enter_table_cell(&mut self, look: &Look, row: usize, column: usize) {
        if let Some(header) = look.table.header {
            self.terminal_tables.seen = Some(Names { node: look.node.clone(), line: look.lines[header].clone(), current: true });
        }
        let place = &look.table.rows[row];
        self.terminal_tables.place = Some(Place { node: look.node.clone(), line: place.line, text: look.lines[place.line].clone(), column });
        let offset = look.start_of(place.line) + place.cells[column].start as i32;
        self.review_to_text(look.node.clone(), offset, look.text(row, column).to_string());
    }

    fn table_size_words(&self, look: &Look) -> String {
        self.terminal_msg(TerminalMessage::Table { rows: look.table.rows.len(), columns: look.table.labels.len() })
    }

    /// A command for tables, in a terminal with table mode on, and the
    /// command that switches it. False for any other.
    pub(in crate::core) async fn terminal_table_command(&mut self, id: &str, repeat: u8, at: Instant) -> bool {
        if id == "terminal.table-mode" {
            self.toggle_table_mode(at).await;
            return true;
        }
        if !id.starts_with("table.") || !self.terminal_tables.on || self.terminal.is_none() || self.reading_result() {
            return false;
        }
        if id == "table.set-column-headers" {
            self.set_terminal_headers(repeat, at).await;
        } else {
            match self.terminal_table().await {
                Ok(look) => self.in_terminal_table(id, repeat, look, at),
                Err(why) => self.say_result(&why, Some(at)),
            }
        }
        self.terminal_tables.last = Some(at);
        true
    }

    async fn toggle_table_mode(&mut self, at: Instant) {
        let on = !self.terminal_tables.on;
        let began = self.terminal_tables.began.take();
        self.terminal_tables = Tables { on, began, ..Tables::default() };
        self.apply_layers();
        let mut said = self.terminal_msg(TerminalMessage::TableMode { on });
        if on && self.terminal.is_some() {
            said = match self.terminal_table().await {
                Ok(look) => {
                    let cell = self.table_cell_words(&look, look.row, look.column, true, true);
                    self.enter_table_cell(&look, look.row, look.column);
                    format!("{said}, {}. {cell}", self.table_size_words(&look))
                }
                Err(why) => format!("{said}. {why}"),
            };
            self.terminal_tables.last = Some(at);
        }
        self.say_result(&said, Some(at));
    }

    fn in_terminal_table(&mut self, id: &str, repeat: u8, look: Look, at: Instant) {
        let (row, column) = (look.row, look.column);
        let (last_row, last_column) = (look.table.rows.len() - 1, look.table.labels.len() - 1);
        let mut said = Vec::new();
        let to = match id {
            // In a table not been in before, its first cell is come to.
            _ if look.fresh && ["table.next-row", "table.previous-row", "table.next-column", "table.previous-column"].contains(&id) => {
                Some((row, column))
            }
            "table.next-row" => (row < last_row).then_some((row + 1, column)),
            "table.previous-row" => row.checked_sub(1).map(|row| (row, column)),
            "table.next-column" => (column < last_column).then_some((row, column + 1)),
            "table.previous-column" => column.checked_sub(1).map(|column| (row, column)),
            "table.first-row" => Some((0, column)),
            "table.last-row" => Some((last_row, column)),
            "table.first-column" => Some((row, 0)),
            "table.last-column" => Some((row, last_column)),
            "table.read-row" | "table.read-row-from-here" | "table.read-column" | "table.read-column-from-here" => {
                let from = |here: usize| if id.ends_with("from-here") { here } else { 0 };
                let cells: Vec<String> = if id.starts_with("table.read-row") {
                    (from(column)..=last_column).map(|c| self.table_cell_text(&look, row, c)).collect()
                } else {
                    (from(row)..=last_row).take(MAX_CELLS_READ).map(|r| self.table_cell_text(&look, r, column)).collect()
                };
                self.say_result(&cells.join(", "), Some(at));
                return self.enter_table_cell(&look, row, column);
            }
            "table.set-row-headers" => return self.set_terminal_row_names(repeat, &look, at),
            // The rest are of documents and spreadsheets.
            _ => return self.skip("a command for tables that has no use in a terminal", Some(look.node)),
        };
        if look.fresh {
            said.push(format!("{}.", self.table_size_words(&look)));
        }
        if to.is_none() {
            said.push(format!("{}.", self.msg(Message::EdgeOfTable)));
        }
        let (to_row, to_column) = to.unwrap_or((row, column));
        said.push(self.table_cell_words(&look, to_row, to_column, look.fresh || to_row != row, look.fresh || to_column != column));
        self.enter_table_cell(&look, to_row, to_column);
        self.say_result(&said.join(" "), Some(at));
    }

    /// The line the user is on names the columns. Pressed twice, what the
    /// user set is forgotten, and what Auri finds counts again.
    async fn set_terminal_headers(&mut self, repeat: u8, at: Instant) {
        if repeat > 2 {
            return;
        }
        let Some(node) = self.text.as_ref().map(|t| t.node.clone()) else { return };
        if repeat == 2 {
            self.terminal_tables.set = None;
        } else {
            let reviewed = self.review_in_text(&node, self.terminal_tables.last).map(|(_, text, _)| text);
            let line = match reviewed {
                Some(line) => line,
                None => match self.terminal_table().await {
                    Ok(look) => look.lines[look.table.rows[look.row].line].clone(),
                    Err(why) => return self.say_result(&why, Some(at)),
                },
            };
            self.terminal_tables.set = Some(Names { node, line, current: true });
        }
        let look = match self.terminal_table().await {
            Ok(look) => look,
            Err(why) => {
                self.terminal_tables.set = None;
                return self.say_result(&why, Some(at));
            }
        };
        let named = look.table.labels.iter().any(|label| *label != Label::None);
        let names: Vec<String> = (0..look.table.labels.len()).map(|c| self.column_name(&look, c)).collect();
        let message = if named { TerminalMessage::ColumnHeaders(names.join(", ")) } else { TerminalMessage::NoColumnHeaders };
        self.enter_table_cell(&look, look.row, look.column);
        self.say_result(&self.terminal_msg(message), Some(at));
    }

    /// The column the user is in names the rows; pressed twice, none does.
    fn set_terminal_row_names(&mut self, repeat: u8, look: &Look, at: Instant) {
        if repeat > 2 {
            return;
        }
        self.terminal_tables.row_names = Some((repeat < 2).then_some(look.column));
        let message = if repeat < 2 { TerminalMessage::RowHeaders(self.column_name(look, look.column)) } else { TerminalMessage::NoRowHeaders };
        self.enter_table_cell(look, look.row, look.column);
        self.say_result(&self.terminal_msg(message), Some(at));
    }
}
