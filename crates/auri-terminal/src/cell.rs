//! One place of a terminal's screen: a character and how it is drawn.

/// A colour as a program asks for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Color {
    /// The terminal's own colour of text or of the ground.
    #[default]
    Default,
    /// One of the 256 numbered colours.
    Indexed(u8),
    Rgb(u8, u8, u8),
}

/// How a character is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    /// The [`Style::BOLD`] and following bits.
    pub flags: u16,
}

impl Style {
    pub const BOLD: u16 = 1;
    pub const DIM: u16 = 1 << 1;
    pub const ITALIC: u16 = 1 << 2;
    pub const UNDERLINE: u16 = 1 << 3;
    pub const BLINK: u16 = 1 << 4;
    pub const INVERSE: u16 = 1 << 5;
    pub const HIDDEN: u16 = 1 << 6;
    pub const STRIKE: u16 = 1 << 7;

    pub fn has(self, flag: u16) -> bool {
        self.flags & flag != 0
    }

    /// The ground the character stands on as it is seen: the colour of the
    /// text when the two are exchanged.
    pub fn ground(self) -> Ground {
        match (self.has(Style::INVERSE), self.fg, self.bg) {
            (false, _, bg) => Ground::Of(bg),
            // Exchanged with no colour of text asked for: the terminal's own
            // colour of text as the ground, which no colour names.
            (true, Color::Default, _) => Ground::Exchanged,
            (true, fg, _) => Ground::Of(fg),
        }
    }

    /// The same without what does not show on a blank: a blank is the same
    /// blank whatever the colour and weight of the text on it.
    pub fn of_a_blank(self) -> Style {
        if self.has(Style::INVERSE) {
            Style { flags: self.flags & (Style::INVERSE | Style::UNDERLINE | Style::STRIKE), ..self }
        } else {
            Style { fg: Color::Default, bg: self.bg, flags: self.flags & (Style::UNDERLINE | Style::STRIKE) }
        }
    }
}

/// What a character is seen to stand on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ground {
    Of(Color),
    /// The terminal's colour of text, as the ground.
    Exchanged,
}

/// A place of the screen. A character two columns wide takes its place and
/// the next, which holds [`Cell::TAIL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub style: Style,
}

impl Cell {
    /// What the second column of a wide character holds.
    pub const TAIL: char = '\0';

    pub fn blank(style: Style) -> Cell {
        Cell { ch: ' ', style }
    }

    pub fn is_tail(&self) -> bool {
        self.ch == Cell::TAIL
    }
}

impl Default for Cell {
    fn default() -> Self {
        Cell::blank(Style::default())
    }
}

/// A row of the screen.
#[cfg(feature = "emulator")]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub cells: Vec<Cell>,
    /// The row went on into the next one: the two are one line of the program's.
    pub wrapped: bool,
    /// Marks that join the character before them (accents, variation
    /// selectors), by the column of that character.
    pub joined: Vec<(u16, char)>,
}

#[cfg(feature = "emulator")]
impl Row {
    pub fn new(columns: usize) -> Row {
        Row { cells: vec![Cell::default(); columns], wrapped: false, joined: Vec::new() }
    }

    pub fn clear(&mut self, style: Style) {
        self.cells.fill(Cell::blank(style));
        self.wrapped = false;
        self.joined.clear();
    }

    /// The text of the row without the blanks it ends in.
    pub fn text(&self) -> String {
        let mut out = String::with_capacity(self.cells.len());
        let mut marks = self.joined.clone();
        marks.sort_by_key(|(at, _)| *at);
        let mut next = 0;
        for (column, cell) in self.cells.iter().enumerate() {
            while marks.get(next).is_some_and(|(at, _)| (*at as usize) < column) {
                next += 1;
            }
            if cell.is_tail() {
                continue;
            }
            out.push(cell.ch);
            while let Some((_, mark)) = marks.get(next).filter(|(at, _)| *at as usize == column) {
                out.push(*mark);
                next += 1;
            }
        }
        out.truncate(out.trim_end_matches(' ').len());
        out
    }

    /// Forget the marks joined to the characters of these columns.
    pub(crate) fn unjoin(&mut self, from: usize, to: usize) {
        if !self.joined.is_empty() {
            self.joined.retain(|(at, _)| !(from..to).contains(&(*at as usize)));
        }
    }
}
