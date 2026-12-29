//! A terminal's screen as it is seen from outside: the text the terminal
//! gives of itself, where its caret is, the colours the rows are drawn in
//! (when they were asked for) and which program is in front in it.
//!
//! What a terminal does not say is told from the rest: whether a program
//! took the terminal's other screen (everything that was there went at once
//! while a program that reads single keys came in front), and whether it
//! shows a cursor.

use crate::cell::{Cell, Style};
use crate::frame::{Frame, Line};
use unicode_width::UnicodeWidthChar;

/// The program in front in a terminal, as the system knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Front {
    pub name: String,
    /// It is the shell itself: it waits for a command.
    pub shell: bool,
    /// It takes single keys, not whole lines.
    pub raw: bool,
    /// What is typed is shown. False while a password is asked for.
    pub echo: bool,
}

/// Programs that show another computer's or another system's terminal: what
/// is in front there is not known.
const RELAYS: &[&str] = &[
    "ssh",
    "mosh-client",
    "telnet",
    "docker",
    "podman",
    "kubectl",
    "lxc",
    "incus",
    "machinectl",
    "distrobox",
    "adb",
    "minicom",
    "picocom",
    "su",
    "sudo",
    "doas",
    "run0",
    "script",
    "nsenter",
    "chroot",
    "toolbox",
    "waydroid",
    "virsh",
    "et",
    "abduco",
    "dtach",
];

impl Front {
    pub fn relays(&self) -> bool {
        !self.shell && RELAYS.contains(&self.name.as_str())
    }

    /// It takes the keys one by one and is no shell: it may draw the screen.
    pub fn draws(&self) -> bool {
        !self.shell && self.raw && !self.relays()
    }
}

/// How the places of a row are drawn: from which column on which style holds.
pub type Runs = Vec<(u16, Style)>;

/// What is seen of a terminal at one moment.
#[derive(Clone, Debug, Default)]
pub struct Glimpse {
    pub rows: Rows,
    /// How many columns the terminal has, when that is known.
    pub columns: Option<usize>,
    /// The colours of the rows, when they were asked for.
    pub runs: Option<Vec<Runs>>,
    pub front: Option<Front>,
    /// Whether a cursor is seen at the caret, where the screen was looked at.
    pub cursor: Option<bool>,
}

/// Makes the frames of one terminal.
#[derive(Debug, Default)]
pub struct Outside {
    /// The rows that held something while the shell was in front.
    before: Vec<String>,
    /// The program in front took the screen (or did not); not known yet: none.
    taken: Option<bool>,
    program: String,
    /// The rows and the caret as they were last.
    last: Option<(Vec<Line>, (u16, u16))>,
    /// The colours of its rows then.
    last_runs: Option<Vec<Runs>>,
    /// What is typed is shown somewhere else than at the caret: the program
    /// draws a cursor of its own and hides the terminal's.
    elsewhere: bool,
    /// Where the caret was while a bar moved in other rows: as long as it is
    /// there, it is taken for one that does not show.
    parked: Option<(u16, u16)>,
}

/// The characters of a row by column.
pub fn row_of_text(text: &str) -> Line {
    let mut line = Line::default();
    for c in text.chars() {
        match c.width().unwrap_or(0) {
            // A mark joins the character before it.
            0 if !c.is_control() => {
                if let Some(at) = line.cells.iter().rposition(|c| *c != Cell::TAIL) {
                    line.joined.push((at as u16, c));
                }
            }
            0 => line.cells.push(' '),
            2 => line.cells.extend([c, Cell::TAIL]),
            _ => line.cells.push(c),
        }
    }
    line
}

/// The text of a terminal, parted into the rows of its screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    pub lines: Vec<Line>,
    /// How many characters of the text lie before each row.
    pub starts: Vec<usize>,
    /// The row and the column of the caret.
    pub cursor: (u16, u16),
}

impl Rows {
    /// The rows of `text`: a row longer than the terminal is wide goes on in the next.
    pub fn of(text: &str, caret: usize, columns: Option<usize>) -> Rows {
        let mut rows = Rows::default();
        let mut cursor = None;
        let mut seen = 0usize;
        for line in text.split('\n') {
            let mut row = String::new();
            let mut width = 0;
            let mut start = seen;
            for c in line.chars() {
                let wide = c.width().unwrap_or(1);
                if columns.is_some_and(|most| most > 0 && width + wide > most) {
                    rows.push(Line { wrapped: true, ..row_of_text(&row) }, start);
                    row.clear();
                    width = 0;
                    start = seen;
                }
                if cursor.is_none() && seen == caret {
                    cursor = Some((rows.lines.len(), width));
                }
                row.push(c);
                width += wide;
                seen += 1;
            }
            if cursor.is_none() && seen == caret {
                cursor = Some((rows.lines.len(), width));
            }
            seen += 1;
            rows.push(row_of_text(&row), start);
        }
        let (row, column) = cursor.unwrap_or((rows.lines.len().saturating_sub(1), rows.lines.last().map_or(0, Line::width)));
        let cut = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        rows.cursor = (cut(row), cut(column));
        rows
    }

    fn push(&mut self, line: Line, start: usize) {
        self.lines.push(line);
        self.starts.push(start);
    }

    /// The last `most` of them: what a terminal shows of a text that holds more.
    pub fn last(mut self, most: usize) -> Rows {
        // A text may end in a line break that no row follows.
        while self.lines.len() > most.max(self.cursor.0 as usize + 1) && self.lines.last().is_some_and(Line::is_blank) {
            self.lines.pop();
            self.starts.pop();
        }
        let over = self.lines.len().saturating_sub(most);
        if most > 0 && over > 0 && over <= self.cursor.0 as usize {
            self.lines.drain(..over);
            self.starts.drain(..over);
            self.cursor.0 -= over as u16;
        }
        self
    }

    /// True when there is something below the row the caret is on: no shell
    /// that only waits for a command has it.
    pub fn below(&self) -> bool {
        self.lines.iter().skip(self.cursor.0 as usize + 1).any(|line| !line.is_blank())
    }
}

/// Gives a row its colours, and leaves out the blanks it ends in that show nothing.
fn painted(mut line: Line, runs: Runs, columns: usize) -> Line {
    let mut out: Runs = Vec::new();
    // From where on nothing but the plain ground is.
    let mut keep = line.cells.iter().rposition(|c| *c != ' ').map_or(0, |i| i + 1);
    for (i, (start, style)) in runs.iter().enumerate() {
        let end = runs.get(i + 1).map_or(columns, |next| next.0 as usize);
        let blank = (*start as usize..end).all(|c| matches!(line.at(c), ' '));
        let style = if blank { style.of_a_blank() } else { *style };
        if style != Style::default() {
            keep = keep.max(end);
        }
        if out.last().map_or(style != Style::default(), |(_, last)| *last != style) {
            out.push((*start, style));
        }
    }
    line.cells.resize(keep, ' ');
    while out.last().is_some_and(|(start, _)| *start as usize >= keep) {
        out.pop();
    }
    line.runs = out;
    line
}

fn texts(lines: &[Line]) -> Vec<String> {
    lines.iter().map(Line::whole).filter(|row| !row.trim().is_empty()).collect()
}

impl Outside {
    /// True when what was there before the program is gone from the screen
    /// at once: not one of its last rows still stands anywhere.
    fn gone(&self, lines: &[Line]) -> bool {
        if self.before.is_empty() {
            return false;
        }
        // Nothing at all: it was cleared, and what the program draws comes next.
        let now = texts(lines);
        // The row of the command itself may have been written over in part: the three rows before the end count.
        let last = &self.before[self.before.len().saturating_sub(4)..];
        !last.iter().any(|row| now.contains(row))
    }

    fn alternate(&mut self, front: Option<&Front>, lines: &[Line]) -> Option<bool> {
        let front = front?;
        if front.name != self.program {
            self.program = front.name.clone();
            self.taken = None;
            self.elsewhere = false;
            self.parked = None;
        }
        if front.relays() {
            return None;
        }
        if !front.draws() {
            if front.shell {
                self.before = texts(lines);
                self.taken = None;
            }
            return Some(false);
        }
        // Come to while the program runs already: what was there before it is not known.
        if self.before.is_empty() {
            return None;
        }
        if self.taken != Some(true) && self.gone(lines) {
            self.taken = Some(true);
        }
        Some(self.taken.unwrap_or(false))
    }

    /// Whether the program shows the terminal's cursor, where the screen
    /// itself was not looked at: one character that came somewhere else
    /// than at the caret tells that it does not, and a bar that moved while
    /// the caret stayed in another row.
    fn shows_cursor(&mut self, front: Option<&Front>, lines: &[Line], cursor: (u16, u16), runs: Option<&[Runs]>) -> bool {
        let before = self.last.replace((lines.to_vec(), cursor));
        let runs_before = std::mem::replace(&mut self.last_runs, runs.map(<[Runs]>::to_vec));
        if !front.is_some_and(Front::draws) {
            return true;
        }
        if let Some((old, was)) = before.filter(|(old, _)| old.len() == lines.len()) {
            let mut rows = (0..lines.len()).filter(|r| old[*r].cells != lines[*r].cells);
            if let (Some(row), None) = (rows.next(), rows.next()) {
                let width = old[row].width().max(lines[row].width());
                let mut places = (0..width).filter(|c| old[row].at(*c) != lines[row].at(*c));
                if let (Some(place), None) = (places.next(), places.next()) {
                    if old[row].at(place) == ' ' && lines[row].at(place).is_alphanumeric() {
                        self.elsewhere = (row, place) != (was.0 as usize, was.1 as usize);
                    }
                }
            }
            if let (Some(old_runs), Some(runs)) = (runs_before.filter(|_| was == cursor), runs) {
                let painted = |r: &usize| old[*r].cells == lines[*r].cells && old_runs.get(*r) != runs.get(*r);
                let rows: Vec<usize> = (0..lines.len()).filter(painted).collect();
                if rows.len() == 2 && !rows.contains(&(cursor.0 as usize)) {
                    self.parked = Some(cursor);
                }
            }
        }
        !self.elsewhere && self.parked != Some(cursor)
    }

    /// What the terminal shows, as a frame.
    pub fn frame(&mut self, glimpse: Glimpse) -> Frame {
        let Rows { lines, cursor, .. } = glimpse.rows;
        let drawn = glimpse.front.as_ref().is_some_and(Front::draws);
        let alternate = self.alternate(glimpse.front.as_ref(), &lines);
        let guessed = self.shows_cursor(glimpse.front.as_ref(), &lines, cursor, glimpse.runs.as_deref());
        let cursor_guessed = drawn && glimpse.cursor.is_none();
        let cursor_visible = !glimpse.front.as_ref().is_some_and(Front::draws) || glimpse.cursor.unwrap_or(guessed);
        let styled = glimpse.runs.is_some();
        let widest = lines.iter().map(Line::width).max().unwrap_or(0).max(cursor.1 as usize + 1);
        let columns = glimpse.columns.unwrap_or(widest).max(1);
        let mut runs = glimpse.runs.unwrap_or_default().into_iter();
        let lines = lines.into_iter().map(|line| painted(line, runs.next().unwrap_or_default(), columns)).collect();
        Frame { columns: columns.min(u16::MAX as usize) as u16, lines, cursor, cursor_visible, cursor_guessed, alternate, drawn, styled, ..Frame::default() }
    }
}
