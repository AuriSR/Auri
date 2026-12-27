//! The frames programs draw around parts of the screen: windows, panels,
//! dialogs. Found by their corners and sides, whatever draws them.

use crate::frame::Frame;

/// A rectangle of the screen: rows `top..bottom`, columns `left..right`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Area {
    pub top: usize,
    pub left: usize,
    pub bottom: usize,
    pub right: usize,
}

impl Area {
    pub fn contains(&self, row: usize, column: usize) -> bool {
        (self.top..self.bottom).contains(&row) && (self.left..self.right).contains(&column)
    }

    pub fn holds(&self, other: &Area) -> bool {
        self.top <= other.top && self.left <= other.left && self.bottom >= other.bottom && self.right >= other.right
    }

    pub fn overlaps(&self, other: &Area) -> bool {
        self.top < other.bottom && other.top < self.bottom && self.left < other.right && other.left < self.right
    }

    pub fn height(&self) -> usize {
        self.bottom.saturating_sub(self.top)
    }

    pub fn width(&self) -> usize {
        self.right.saturating_sub(self.left)
    }

    pub fn cells(&self) -> usize {
        self.height() * self.width()
    }

    /// What is inside a frame that takes this area: without its sides.
    pub fn inside(&self) -> Area {
        Area { top: self.top + 1, left: self.left + 1, bottom: self.bottom.saturating_sub(1), right: self.right.saturating_sub(1) }
    }
}

/// A frame drawn around a part of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boxed {
    /// With its sides.
    pub area: Area,
    /// What is written into its top side.
    pub title: String,
    /// It lies over what else is on the screen, in the middle: a dialog.
    pub floats: bool,
}

const TOP_LEFT: &str = "┌╭╔┏╒╓┍┎+";
const TOP_RIGHT: &str = "┐╮╗┓╕╖┑┒+";
const BOTTOM_LEFT: &str = "└╰╚┗╘╙┕┖+";
const BOTTOM_RIGHT: &str = "┘╯╝┛╛╜┙┚+";
const HORIZONTAL: &str = "─═━╌╍┄┅┈┉-";
const VERTICAL: &str = "│║┃╎╏┆┇┊┋|";
/// Where a side meets another line: still part of the side.
const JOINTS: &str = "├┤┬┴┼╟╢╤╧╪╫╬╠╣╦╩┠┨┯┷┿╂┣┫┳┻╋╞╡╥╨┝┥┰┸";

/// What a bar to scroll with is drawn with, where it takes the place of a frame's right side.
const SCROLL: &str = "▐█▌▲▼░▒▓↑↓▴▾";

pub fn is_horizontal(c: char) -> bool {
    HORIZONTAL.contains(c)
}

pub fn is_vertical(c: char) -> bool {
    VERTICAL.contains(c)
}

/// A character frames are drawn with.
pub fn is_line(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{257f}')
}

fn side(c: char) -> bool {
    is_vertical(c) || JOINTS.contains(c)
}

/// Rows a frame has at least: a top, something in it, a bottom.
const MIN_HEIGHT: usize = 3;
const MIN_WIDTH: usize = 4;

/// Frames looked for on one screen at most, and the characters looked at for them.
const MOST_BOXES: usize = 256;
const MOST_WORK: usize = 2_000_000;

/// The frames drawn on the screen, outer ones before those inside them.
pub fn boxes(frame: &Frame) -> Vec<Boxed> {
    let mut found: Vec<Boxed> = Vec::new();
    let rows = frame.lines.len();
    // A screen is not searched without end: one made of nothing but corners
    // and sides (a picture, a program that means harm) has no frames worth
    // the time, and the frames of a real program are found long before.
    let mut work = 0usize;
    'search: for top in 0..rows.saturating_sub(MIN_HEIGHT - 1) {
        let line = &frame.lines[top];
        for left in 0..line.width() {
            let corner = line.at(left);
            if !TOP_LEFT.contains(corner) {
                continue;
            }
            // Drawn with plain characters, a frame needs a line right after its corner.
            let plain = corner == '+';
            if plain && line.at(left + 1) != '-' {
                continue;
            }
            // The left side, down to the corner that ends it.
            let mut bottom = top + 1;
            while bottom < rows && side(frame.at(bottom, left)) && !(plain && frame.at(bottom, left) != '|') {
                bottom += 1;
            }
            if bottom >= rows || bottom < top + MIN_HEIGHT - 1 || !BOTTOM_LEFT.contains(frame.at(bottom, left)) {
                continue;
            }
            // The top side, to a corner under which the right side runs down to the same row.
            work += bottom - top;
            for right in left + MIN_WIDTH - 1..line.width() {
                let c = line.at(right);
                work += 1;
                if !TOP_RIGHT.contains(c) || !BOTTOM_RIGHT.contains(frame.at(bottom, right)) {
                    continue;
                }
                work += bottom - top + 2 * (right - left);
                if work > MOST_WORK {
                    break 'search;
                }
                if (top + 1..bottom).all(|r| side(frame.at(r, right)) || SCROLL.contains(frame.at(r, right)))
                    && lined(frame, top, left, right) >= 2
                    && 2 * lined(frame, bottom, left, right) >= right - left - 1
                {
                    let area = Area { top, left, bottom: bottom + 1, right: right + 1 };
                    found.push(Boxed { area, title: title(frame, top, left, right), floats: false });
                    break;
                }
            }
            if found.len() >= MOST_BOXES || work > MOST_WORK {
                break 'search;
            }
        }
    }
    found.sort_by_key(|b| (std::cmp::Reverse(b.area.cells()), b.area.top, b.area.left));
    let columns = (frame.columns as usize).max(frame.lines.iter().map(|l| l.width()).max().unwrap_or(0));
    let all: Vec<Area> = found.iter().map(|b| b.area).collect();
    for at in 0..found.len() {
        // A frame inside a dialog is a part of it, not a dialog of its own.
        let inside_one = found[..at].iter().any(|outer| outer.floats && outer.area.holds(&found[at].area));
        found[at].floats = !inside_one && floats(&found[at].area, &all, columns, rows);
    }
    found
}

/// How many characters of a side between two corners are line.
fn lined(frame: &Frame, row: usize, left: usize, right: usize) -> usize {
    (left + 1..right).filter(|c| is_horizontal(frame.at(row, *c)) || JOINTS.contains(frame.at(row, *c))).count()
}

/// What is written into the top side of a frame: its words, without the
/// lines and brackets around them.
fn title(frame: &Frame, row: usize, left: usize, right: usize) -> String {
    let Some(line) = frame.line(row) else { return String::new() };
    let raw = line.text(left + 1, right);
    let cleaned: String = raw.chars().map(|c| if is_line(c) || is_horizontal(c) && c != '-' || "┤├╡╞".contains(c) { ' ' } else { c }).collect();
    // Only what has a letter or a digit in it is a word of the title: not the
    // marks programs put at the ends of the side (`<`, `.[^]>`), nor runs of dashes.
    let words: Vec<&str> = cleaned.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).collect();
    words.join(" ").trim_matches(|c: char| "[]<>()-=".contains(c) || c.is_whitespace()).to_string()
}

/// A frame that lies over the rest in the middle of the screen: it has
/// room on both sides, as much on the one as on the other, and no frame
/// stands side by side with it.
fn floats(area: &Area, all: &[Area], columns: usize, rows: usize) -> bool {
    let (before, after) = (area.left, columns.saturating_sub(area.right));
    if before < 2 || after < 2 || before.abs_diff(after) > 3 {
        return false;
    }
    if area.top == 0 && area.bottom >= rows {
        return false;
    }
    // Frames that tile the screen share their sides or stand next to each other.
    !all.iter().any(|other| {
        other != area
            && !other.overlaps(area)
            && (other.right == area.left || other.left == area.right)
            && other.top < area.bottom
            && area.top < other.bottom
    })
}

/// The innermost frame around a place.
pub fn around(boxes: &[Boxed], row: usize, column: usize) -> Option<&Boxed> {
    boxes.iter().filter(|b| b.area.contains(row, column)).min_by_key(|b| b.area.cells())
}

/// Columns that a line runs down through most of these rows: where panes
/// that have no frames of their own are divided.
pub fn dividers(frame: &Frame, top: usize, bottom: usize) -> Vec<usize> {
    let height = bottom.saturating_sub(top);
    if height < MIN_HEIGHT {
        return Vec::new();
    }
    let width = frame.lines.iter().take(bottom).skip(top).map(|l| l.width()).max().unwrap_or(0);
    (0..width).filter(|column| 4 * (top..bottom).filter(|row| side(frame.at(*row, *column))).count() >= 3 * height).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(text: &str) -> Frame {
        Frame::of_text(text, 0)
    }

    #[test]
    fn a_dialog_is_found_with_its_title() {
        let f = frame(concat!(
            "                                        \n",
            "        ┌──────┤ Confirm ├───────┐      \n",
            "        │ Pick                   │      \n",
            "        │    <Ok>     <Cancel>   │      \n",
            "        └────────────────────────┘      \n",
            "                                        \n",
        ));
        let found = boxes(&f);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Confirm");
        assert_eq!(found[0].area, Area { top: 1, left: 8, bottom: 5, right: 34 });
    }

    #[test]
    fn panels_side_by_side_do_not_float() {
        let f = frame(concat!("┌─ Left ──┐┌─ Right ─┐\n", "│ a       ││ b       │\n", "└─────────┘└─────────┘\n",));
        let found = boxes(&f);
        assert_eq!(found.iter().map(|b| b.title.as_str()).collect::<Vec<_>>(), ["Left", "Right"]);
        assert!(found.iter().all(|b| !b.floats));
    }

    #[test]
    fn a_frame_of_plain_characters() {
        let f = frame(concat!("  +--- Name ---+  \n", "  | text       |  \n", "  +------------+  \n"));
        let found = boxes(&f);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Name");
    }

    #[test]
    fn text_with_a_plus_is_no_frame() {
        let f = frame("a + b\n| c |\n+ d +\n");
        assert!(boxes(&f).is_empty());
    }
}
