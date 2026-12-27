//! Columns that a command writes without naming them, and what can be in them.

/// A column that is known by what wrote it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Permissions,
    Links,
    Owner,
    Group,
    Size,
    Modified,
    Name,
    Value,
    Time,
    Computer,
    Program,
    Message,
    Lines,
    Words,
    Characters,
    Bytes,
    File,
    Line,
    Text,
    Count,
    Number,
    Command,
    Device,
    MountPoint,
    Type,
    Options,
    Dump,
    Check,
    User,
    Password,
    UserId,
    GroupId,
    Comment,
    HomeFolder,
    Shell,
    Members,
    Address,
    Interface,
    State,
    Commit,
    Subject,
    Added,
    Removed,
    Package,
    Version,
    NewVersion,
    Checksum,
    Bus,
    Identifier,
    Terminal,
    From,
}

impl Known {
    /// How many there are.
    pub const COUNT: usize = Known::From as usize + 1;

    /// True for a value that can be in such a column: that a command wrote
    /// something is told by what was typed, and can be wrong.
    pub(crate) fn can_be(self, value: &str) -> bool {
        use Known::*;
        let digits = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
        match self {
            Lines | Words | Characters | Bytes | Line | Count | UserId | GroupId | Dump | Check | Bus => digits(value),
            Number => digits(value.trim_end_matches('*')),
            Added | Removed => value == "-" || digits(value),
            Size => value.starts_with(|c: char| c.is_ascii_digit()),
            Commit => value.len() >= 4 && value.chars().all(|c| c.is_ascii_hexdigit()),
            Checksum => value.len() >= 32 && value.trim_start_matches('\\').chars().all(|c| c.is_ascii_hexdigit()),
            Identifier => value.contains(':'),
            Options => value.is_empty() || value.contains(['(', ',']) || !value.contains(' '),
            _ => true,
        }
    }
}
