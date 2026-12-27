//! What the computer is asked of a terminal the user is in, beside what the
//! terminal says of itself: which program is in front in it and how it
//! takes the keys, and in which colours the screen shows its rows. Nothing
//! runs in the terminal for this, and nothing is written for its shell.

use super::ScreenArea;
use auri_ax::NodeId;
use auri_terminal::Front;
use std::time::Duration;

/// Which terminal is asked for.
#[derive(Clone, Debug)]
pub struct TerminalAsk {
    pub node: NodeId,
    /// The process that shows it, which may show others too.
    pub process: u32,
    /// How long it has had the focus, once a key went to it since.
    pub typed_in: Option<Duration>,
}

/// What the system knows of a terminal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalFront {
    pub front: Front,
    pub columns: u16,
    pub rows: u16,
}

/// The cells of a terminal on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellsAsk {
    /// Where all of them are.
    pub area: ScreenArea,
    pub columns: u16,
    pub rows: u16,
    /// The row and the column of the caret.
    pub caret: (u16, u16),
    /// In how many cells from the caret on a cursor is looked for. More than
    /// one where the text of the row ends at the caret: a terminal leaves out
    /// the blanks a row ends in, and a cursor after them stays where it is.
    pub look: u16,
}

/// What the screen shows of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cells {
    /// The colour each cell stands on, row by row.
    pub grounds: Vec<[u8; 3]>,
    /// The column in the row of the caret where a cursor is seen, if one is.
    pub cursor: Option<u16>,
}
