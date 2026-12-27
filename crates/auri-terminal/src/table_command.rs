//! What a command typed at the prompt says of the table it writes: the
//! columns of commands that name none, and the names of those whose header
//! can be gone (`ps aux | grep ssh`).

use super::columns::worded;
use super::{Found, Known, Label, Row, TableCell, TableRow};
use Known::*;
use Part::*;

/// What a row is made of, from its start on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// One word.
    Word(Known),
    /// One word, and a colon after it that is none of it.
    Colon(Known),
    /// Two words that are one value.
    Two(Known),
    /// A word that is the same in every row, and no value.
    Same(&'static str),
    /// All that is left, or nothing.
    Rest(Known),
}

/// The columns of a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Columns {
    /// Told by words.
    Words(Vec<Part>),
    /// Told by a mark between them; the last has all that is left.
    Parted(char, &'static [Known]),
    /// The names of the header, one word each.
    Header(&'static [&'static str]),
}

/// The parts of a command line that are piped into one another, as words;
/// `None` when it is more than one command, or a program of the shell.
fn piped(line: &str) -> Option<Vec<Vec<String>>> {
    let mut all: Vec<Vec<String>> = vec![Vec::new()];
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => word.get_or_insert_default().push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, ';' | '&' | '`' | '$' | '(' | '{') => return None,
            (None, '|') if chars.peek() == Some(&'|') => return None,
            (None, '|') => {
                all.last_mut()?.extend(word.take());
                all.push(Vec::new());
            }
            (None, ' ' | '\t') => all.last_mut()?.extend(word.take()),
            (None, _) => word.get_or_insert_default().push(c),
        }
    }
    all.last_mut()?.extend(word);
    all.iter().all(|words| !words.is_empty()).then_some(all)
}

/// A command with its options and what it is run on.
struct Call {
    name: String,
    /// Letters of the short options, all together.
    letters: String,
    /// The long ones, without their values.
    long: Vec<String>,
    words: Vec<String>,
    /// It reads what another command writes, or a file given to it that way.
    fed: bool,
}

impl Call {
    fn of(words: &[String], fed: bool) -> Option<Call> {
        let before = |word: &&String| matches!(word.as_str(), "sudo" | "doas" | "time" | "command" | "nice" | "env") || is_setting(word);
        let mut words = words.iter().skip_while(before);
        let name = words.next()?.rsplit('/').next()?.to_string();
        let mut call = Call { name, letters: String::new(), long: Vec::new(), words: Vec::new(), fed };
        while let Some(word) = words.next() {
            if let Some(long) = word.strip_prefix("--").filter(|long| !long.is_empty()) {
                call.long.push(long.split('=').next()?.to_string());
            } else if let Some(letters) = word.strip_prefix('-').filter(|letters| !letters.is_empty()) {
                call.letters.push_str(letters);
            } else if let Some(file) = word.strip_prefix('<') {
                call.fed = true;
                if file.is_empty() {
                    words.next();
                }
            } else if let Some((_, file)) = word.split_once('>') {
                // Where the messages of errors go; what else is written elsewhere is not seen.
                if !word.starts_with("2>") {
                    return None;
                }
                if file.is_empty() {
                    words.next();
                }
            } else {
                call.words.push(word.clone());
            }
        }
        Some(call)
    }

    /// One of these letters is among the short options.
    fn has(&self, letters: &str) -> bool {
        self.letters.contains(|c| letters.contains(c))
    }

    fn only(&self, letters: &str) -> bool {
        self.letters.chars().all(|c| letters.contains(c))
    }

    fn long(&self, names: &[&str]) -> bool {
        self.long.iter().any(|long| names.contains(&long.as_str()))
    }

    /// It lets lines through as they are.
    fn lets_through(&self) -> bool {
        match self.name.as_str() {
            "sort" | "head" | "tail" | "tac" | "less" | "more" | "most" | "tee" => true,
            "cat" => self.words.is_empty() && self.letters.is_empty(),
            "grep" | "egrep" | "fgrep" | "rg" => self.only("ivwxEFPe") && self.words.len() < 2 && !self.long(&["count", "only-matching"]),
            "uniq" => self.letters.is_empty(),
            _ => false,
        }
    }
}

/// `LANG=C`, before a command.
fn is_setting(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// The columns that the command typed writes, when they are known.
pub(super) fn of(line: &str) -> Option<Columns> {
    let parts = piped(line)?;
    let calls: Vec<Call> = parts.iter().enumerate().map(|(n, words)| Call::of(words, n > 0)).collect::<Option<_>>()?;
    let last = calls.iter().enumerate().rev().find(|(n, call)| *n == 0 || !call.lets_through()).map(|(_, call)| call)?;
    of_file(last).or_else(|| of_call(last))
}

/// A file of the system that is shown as it is.
fn of_file(call: &Call) -> Option<Columns> {
    let shows =
        matches!(call.name.as_str(), "cat" | "head" | "tail" | "less" | "more" | "sort" | "tac") || call.name == "grep" && call.only("ivwxEFPe");
    let which = match call.name.as_str() {
        "getent" => call.words.first()?.as_str(),
        _ if shows => call.words.last()?.strip_prefix("/etc/")?,
        _ => return None,
    };
    Some(match which {
        "passwd" => Columns::Parted(':', &[User, Password, UserId, GroupId, Comment, HomeFolder, Shell]),
        "group" => Columns::Parted(':', &[Group, Password, GroupId, Members]),
        "hosts" | "ahosts" => Columns::Words(vec![Word(Address), Rest(Name)]),
        "fstab" => Columns::Words(vec![Word(Device), Word(MountPoint), Word(Type), Word(Options), Word(Dump), Word(Check)]),
        _ => return None,
    })
}

const PS_USERS: &[&str] = &["USER", "PID", "%CPU", "%MEM", "VSZ", "RSS", "TTY", "STAT", "START", "TIME", "COMMAND"];
const PS_FULL: &[&str] = &["UID", "PID", "PPID", "C", "STIME", "TTY", "TIME", "CMD"];
const PS_STATES: &[&str] = &["PID", "TTY", "STAT", "TIME", "COMMAND"];
const PS_PLAIN: &[&str] = &["PID", "TTY", "TIME", "CMD"];

fn of_call(call: &Call) -> Option<Columns> {
    let words = |parts: &[Part]| Some(Columns::Words(parts.to_vec()));
    let first = call.words.first().map_or("", String::as_str);
    match call.name.as_str() {
        "ps" => {
            // "aux" is written with a line before it and without.
            let letters: String = call.letters.chars().chain(first.chars()).collect();
            if !letters.chars().all(|c| "auxwfeA".contains(c))
                || call.words.len() > 1
                || !call.long.iter().all(|long| long == "sort" || long == "forest")
            {
                return None;
            }
            let full = call.letters.contains('f') && !letters.contains(['u', 'x', 'a']);
            Some(Columns::Header(match () {
                () if letters.contains('u') => PS_USERS,
                () if full => PS_FULL,
                () if letters.contains(['a', 'x']) => PS_STATES,
                () => PS_PLAIN,
            }))
        }
        "lsmod" => Some(Columns::Header(&["Module", "Size", "Used by"])),
        "wc" if call.only("lwmc") && call.long.is_empty() => {
            let chosen = |letter: char| if call.letters.is_empty() { letter != 'm' } else { call.letters.contains(letter) };
            let counts = [('l', Lines), ('w', Words), ('m', Characters), ('c', Bytes)];
            let mut parts: Vec<Part> = counts.into_iter().filter(|(letter, _)| chosen(*letter)).map(|(_, known)| Word(known)).collect();
            parts.extend((!call.words.is_empty()).then_some(Rest(File)));
            (parts.len() > 1).then_some(Columns::Words(parts))
        }
        "du" if !call.long(&["time", "inodes"]) => words(&[Word(Size), Rest(File)]),
        "mount" if call.words.is_empty() && call.only("lt") => {
            words(&[Word(Device), Same("on"), Word(MountPoint), Same("type"), Word(Type), Rest(Options)])
        }
        // "-br", "-brief", and "-br -c" for colours.
        "ip" if call.letters.contains("br") && !call.has("sj") => match first {
            "l" | "li" | "link" => words(&[Word(Interface), Word(State), Rest(Address)]),
            "a" | "addr" | "address" => words(&[Word(Interface), Word(State), Rest(Address)]),
            _ => None,
        },
        "git" => {
            let numbers = call.long(&["numstat"]);
            match first {
                "log" | "show" | "diff" if numbers => words(&[Word(Added), Word(Removed), Rest(File)]),
                "log" | "reflog" if call.long(&["oneline"]) && !call.long(&["graph", "stat"]) => words(&[Word(Commit), Rest(Subject)]),
                "status" if call.has("s") || call.long(&["short", "porcelain"]) => words(&[Word(State), Rest(File)]),
                "shortlog" if call.has("s") => words(&[Word(Count), Rest(Name)]),
                "remote" if call.has("v") => words(&[Word(Name), Word(Address), Rest(Type)]),
                _ => None,
            }
        }
        "md5sum" | "sha1sum" | "sha224sum" | "sha256sum" | "sha384sum" | "sha512sum" | "b2sum" if !call.has("c") => {
            words(&[Word(Checksum), Rest(File)])
        }
        "lsusb" if call.letters.is_empty() => {
            words(&[Same("Bus"), Word(Bus), Same("Device"), Colon(Device), Same("ID"), Word(Identifier), Rest(Name)])
        }
        "lspci" if call.only("nD") => words(&[Word(Address), Rest(Name)]),
        "who" if call.letters.is_empty() && call.words.is_empty() => words(&[Word(User), Word(Terminal), Two(Time), Rest(From)]),
        "history" => words(&[Word(Number), Rest(Command)]),
        "uniq" if call.letters == "c" => words(&[Word(Count), Rest(Text)]),
        "pacman" | "yay" | "paru" if call.letters.starts_with('Q') => match &call.letters[1..] {
            "u" => words(&[Word(Package), Word(Version), Same("->"), Word(NewVersion)]),
            "l" => words(&[Word(Package), Rest(File)]),
            more if more.chars().all(|c| "edtnm".contains(c)) => words(&[Word(Package), Word(Version)]),
            _ => None,
        },
        "checkupdates" => words(&[Word(Package), Word(Version), Same("->"), Word(NewVersion)]),
        // The number of the line, with the file before it where there are more.
        "grep" | "rg" if call.has("n") && call.only("nirRHEFPvwIe") && !call.fed => {
            let files = call.has("rRH") || call.words.len() > 2 || call.words.last().is_some_and(|word| word.contains('*'));
            Some(Columns::Parted(':', if files { &[File, Line, Text] } else { &[Line, Text] }))
        }
        _ => None,
    }
}

impl Part {
    fn known(self) -> Option<Known> {
        match self {
            Word(known) | Colon(known) | Two(known) | Rest(known) => Some(known),
            Same(_) => None,
        }
    }
}

/// The values of a row made of these parts.
fn by_words(row: &Row, parts: &[Part]) -> Option<Vec<TableCell>> {
    let words = row.words();
    let mut at = 0;
    let mut cells = Vec::new();
    for part in parts {
        let taken = if matches!(part, Two(_)) { 2 } else { 1 };
        let cell = match part {
            Rest(_) => {
                let from = words.get(at).map_or(row.line.width(), |word| word.0);
                at = words.len();
                row.cell(from, row.line.width())
            }
            _ => {
                let cell = row.cell(words.get(at)?.0, words.get(at + taken - 1)?.1);
                at += taken;
                cell
            }
        };
        match part {
            Same(same) if cell.text != *same => return None,
            Same(_) => {}
            Colon(_) => cells.push(TableCell { text: cell.text.trim_end_matches(':').to_string(), ..cell }),
            _ => cells.push(cell),
        }
    }
    (at == words.len()).then_some(cells)
}

/// The values of a row with a mark between them.
fn by_mark(row: &Row, mark: char, columns: usize) -> Option<Vec<TableCell>> {
    let mut start = 0;
    let cells: Vec<TableCell> = row
        .text
        .splitn(columns, mark)
        .map(|part| {
            let before = part.chars().take_while(|c| c.is_whitespace()).count();
            let cell = TableCell { text: part.trim().to_string(), start: row.place_of_char(start + before) };
            start += part.chars().count() + 1;
            cell
        })
        .collect();
    (cells.len() == columns).then_some(cells)
}

impl Columns {
    /// The rows of a command that names no columns, when they are as known.
    pub fn shape(&self, rows: &[Row]) -> Option<Found> {
        let names: Vec<Known> = match self {
            Columns::Words(parts) => parts.iter().filter_map(|part| part.known()).collect(),
            Columns::Parted(_, names) => names.to_vec(),
            Columns::Header(_) => return None,
        };
        let cells = |row: &Row| match self {
            Columns::Words(parts) => by_words(row, parts),
            Columns::Parted(mark, names) => by_mark(row, *mark, names.len()),
            Columns::Header(_) => None,
        };
        let known = |cells: &Vec<TableCell>| cells.iter().zip(&names).all(|(cell, known)| known.can_be(&cell.text));
        let found: Vec<TableRow> = rows.iter().filter_map(|row| Some(row.with(cells(row).filter(known)?))).collect();
        let labels = names.iter().map(|known| Label::Known(*known)).collect();
        (5 * found.len() >= 4 * rows.len() && !found.is_empty()).then_some(Found { labels, rows: found, header: None, names_rows: false })
    }

    /// The rows of a command whose header is not among them.
    pub fn header(&self, rows: &[Row]) -> Option<Found> {
        let Columns::Header(names) = self else { return None };
        let number = |name: &str| ["PID", "PPID", "VSZ", "RSS", "Size", "%CPU", "%MEM"].contains(&name);
        let is_row = |cells: &[TableCell]| {
            let figures = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit() || ".,".contains(c));
            cells.len() == names.len() && names.iter().zip(cells).all(|(name, cell)| !number(name) || figures(&cell.text))
        };
        let found: Vec<TableRow> = rows.iter().map(|row| row.with(worded(row, names.len()))).filter(|row| is_row(&row.cells)).collect();
        let labels = names.iter().map(|name| Label::Text(name.to_string())).collect();
        (5 * found.len() >= 4 * rows.len() && !found.is_empty()).then_some(Found { labels, rows: found, header: None, names_rows: false })
    }
}

#[cfg(test)]
#[path = "table_command_tests.rs"]
mod tests;
