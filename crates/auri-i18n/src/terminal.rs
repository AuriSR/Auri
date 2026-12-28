//! What Auri says in terminals: of the tables commands write there.

use crate::catalog::{get, get_in};
use crate::{count, say};
use crate::Language;

/// Something Auri says in a terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalMessage {
    /// Table mode switched on or off.
    TableMode {
        on: bool,
    },
    /// A table was found, and its size.
    Table {
        rows: usize,
        columns: usize,
    },
    NoTable,
    /// What names the columns: the names, one after the other.
    ColumnHeaders(String),
    NoColumnHeaders,
    /// What names the rows: the name of the column that does.
    RowHeaders(String),
    NoRowHeaders,
    /// What a command writes is not said until the prompt, or is again.
    Quiet {
        on: bool,
    },
    /// Lines of the terminal that change without a word, counted from one.
    QuietRegion {
        first: usize,
        last: usize,
    },
    NoLongerQuiet {
        first: usize,
        last: usize,
    },
    NoQuietRegion,
    NotInTerminal,
}

/// "line 3" or "lines 3 to 5".
fn lines(language: Language, first: usize, last: usize) -> String {
    match first == last {
        true => say!(language, "line {number}", number = first),
        false => say!(language, "lines {first} to {last}", first, last),
    }
}

/// The words for `message` in `language`.
pub fn terminal_text(language: Language, message: TerminalMessage) -> String {
    use TerminalMessage::*;
    let fixed = |text| get(language, text).to_string();
    match message {
        TableMode { on: true } => fixed("Table mode on"),
        TableMode { on: false } => fixed("Table mode off"),
        Table { rows, columns } => say!(
            language,
            "table with {rows} and {columns}",
            rows = count!(language, rows, "1 row", "{count} rows"),
            columns = count!(language, columns, "1 column", "{count} columns")
        ),
        NoTable => fixed("No table"),
        ColumnHeaders(names) => say!(language, "Column headers: {names}", names),
        NoColumnHeaders => fixed("No column headers"),
        RowHeaders(name) => say!(language, "Row headers: {name}", name),
        NoRowHeaders => fixed("No row headers"),
        Quiet { on: true } => fixed("Quiet until the prompt"),
        Quiet { on: false } => fixed("No longer quiet"),
        QuietRegion { first, last } => say!(language, "Quiet region, {lines}", lines = lines(language, first, last)),
        NoLongerQuiet { first, last } => say!(language, "No longer quiet, {lines}", lines = lines(language, first, last)),
        NoQuietRegion => fixed("No quiet region"),
        NotInTerminal => fixed("Not in a terminal"),
    }
}

/// The names of the columns that commands write without a name, in the order
/// `auri_terminal::Known` has them.
pub const KNOWN_COLUMNS: [&str; 51] = [
    "Permissions",
    "Links",
    "Owner",
    "Group",
    "Size",
    "Modified",
    "Name",
    "Value",
    "Time",
    "Computer",
    "Program",
    "Message",
    "Lines",
    "Words",
    "Characters",
    "Bytes",
    "File",
    "Line",
    "Text",
    "Count",
    "Number",
    "Command",
    "Device",
    "Mount point",
    "Type",
    "Options",
    "Dump",
    "Check",
    "User",
    "Password",
    "User ID",
    "Group ID",
    "Comment",
    "Home folder",
    "Shell",
    "Members",
    "Address",
    "Interface",
    "State",
    "Commit",
    "Subject",
    "Added",
    "Removed",
    "Package",
    "Version",
    "New version",
    "Checksum",
    "Bus",
    "ID",
    "Terminal",
    "From",
];

/// The name of a column that a command writes without one, by its place in [`KNOWN_COLUMNS`].
pub fn known_column_name(language: Language, column: usize) -> &'static str {
    get_in(language, "terminal column", KNOWN_COLUMNS.get(column).copied().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn every_message_is_said_in_both_languages() {
        use TerminalMessage::*;
        let all = [
            TableMode { on: true },
            TableMode { on: false },
            Table { rows: 2, columns: 3 },
            NoTable,
            ColumnHeaders("a".into()),
            NoColumnHeaders,
            RowHeaders("a".into()),
            NoRowHeaders,
            Quiet { on: true },
            Quiet { on: false },
            QuietRegion { first: 3, last: 3 },
            QuietRegion { first: 3, last: 5 },
            NoLongerQuiet { first: 3, last: 5 },
            NoQuietRegion,
            NotInTerminal,
        ];
        for message in all {
            let (english, turkish) = (terminal_text(English, message.clone()), terminal_text(Turkish, message));
            assert!(!english.is_empty() && !turkish.is_empty() && english != turkish);
        }
        assert_eq!(terminal_text(English, Table { rows: 1, columns: 2 }), "table with 1 row and 2 columns");
        assert_eq!(terminal_text(English, QuietRegion { first: 3, last: 5 }), "Quiet region, lines 3 to 5");
        assert!(KNOWN_COLUMNS.iter().all(|name| !name.is_empty()));
    }
}
