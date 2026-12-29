//! What the user is on, described as the objects of a window are: a
//! button in a dialog, an item of a list in a panel.

use crate::frame::Frame;
use crate::highlight::{pointed, standing_out, Stretch};
use crate::layout::{around, dividers, is_line, Area, Boxed};
use crate::widgets::{buttons, classify, clean, marks, Item};
use auri_ax::{Role, State, StateSet};
use std::collections::HashMap;

/// A thing on the screen, as it is said.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// Tells it from the other things of the screen while it stays where it is.
    pub key: String,
    pub role: Role,
    pub name: String,
    pub states: StateSet,
    /// How far a bar is, from 0 to 100.
    pub percent: Option<f64>,
    pub level: Option<u32>,
    /// Which of how many it is.
    pub position: Option<(u32, u32)>,
    /// What a dialog says: the text in it that is no control.
    pub text: String,
    pub area: Area,
}

impl Element {
    fn of(item: Item, key: String, area: Area) -> Element {
        Element {
            key,
            role: item.role,
            name: item.name,
            states: item.states,
            percent: item.percent,
            level: item.level,
            position: None,
            text: String::new(),
            area,
        }
    }

    /// The same thing as `other`, whatever state it is in.
    pub fn same_thing(&self, other: &Element) -> bool {
        self.key == other.key && self.role == other.role && self.name == other.name
    }
}

/// The columns of a row that belong together with a place: between the
/// sides of the frame around it, or between the lines that divide the screen.
pub fn pane(frame: &Frame, boxes: &[Boxed], row: usize, column: usize) -> (usize, usize) {
    let width = (frame.columns as usize).max(frame.line(row).map_or(0, |l| l.width()));
    let (mut left, mut right) = match around(boxes, row, column) {
        Some(boxed) => (boxed.area.left + 1, boxed.area.right - 1),
        None => (0, width),
    };
    // Lines that run down the screen through this row divide it further.
    let around_rows = (row.saturating_sub(3), (row + 4).min(frame.lines.len()));
    for divider in dividers(frame, around_rows.0, around_rows.1) {
        if divider < column && divider + 1 > left {
            left = divider + 1;
        } else if divider > column && divider < right {
            right = divider;
        }
    }
    (left.min(right), right)
}

/// A stretch without the blanks and lines at its ends.
pub fn trimmed(frame: &Frame, stretch: Stretch) -> Stretch {
    let Some(line) = frame.line(stretch.row) else { return stretch };
    let idle = |c: char| c == ' ' || c == '\0' || is_line(c);
    let mut out = stretch;
    while out.start < out.end && idle(line.at(out.start)) {
        out.start += 1;
    }
    while out.end > out.start && idle(line.at(out.end - 1)) {
        out.end -= 1;
    }
    out
}

/// The stretch a highlight means: no wider than its pane, and the whole
/// button when it lies in one. A bar that goes over the lines between the
/// columns of one frame is a row of all of them (a file, its size, its date).
pub fn fitted(frame: &Frame, boxes: &[Boxed], stretch: Stretch) -> Stretch {
    let middle = (stretch.start + stretch.end) / 2;
    let (mut left, mut right) = pane(frame, boxes, stretch.row, middle);
    if let Some(sides) = around(boxes, stretch.row, middle).map(|b| b.area) {
        if stretch.start > sides.left && stretch.end < sides.right {
            (left, right) = (left.min(stretch.start), right.max(stretch.end));
        }
    }
    let mut out = Stretch { row: stretch.row, start: stretch.start.max(left), end: stretch.end.min(right).max(stretch.start.max(left)) };
    if let Some(line) = frame.line(stretch.row) {
        let cells: Vec<char> = (0..right).map(|c| line.at(c)).collect();
        let inner = trimmed(frame, out);
        if let Some((start, end, _)) =
            buttons(&cells).into_iter().find(|(start, end, _)| *start <= inner.start && inner.end <= *end && !inner.is_empty())
        {
            out = Stretch { row: stretch.row, start, end };
        }
    }
    out
}

/// What the cursor stands on, when that is something of a kind: a button,
/// a box to tick, a branch; in a dialog, any row.
pub fn at_cursor(frame: &Frame, boxes: &[Boxed]) -> Option<Stretch> {
    if !frame.cursor_visible {
        return None;
    }
    let (row, column) = (frame.cursor.0 as usize, frame.cursor.1 as usize);
    let line = frame.line(row)?;
    let (left, right) = pane(frame, boxes, row, column);
    let cells: Vec<char> = (0..right).map(|c| line.at(c)).collect();
    if let Some((start, end, _)) = buttons(&cells).into_iter().find(|(start, end, _)| (*start..*end).contains(&column) && *start >= left) {
        return Some(Stretch { row, start, end });
    }
    let mut whole = trimmed(frame, Stretch { row, start: left, end: right });
    if whole.is_empty() {
        // An empty row of a dialog the cursor waits in: a field nothing is written in yet.
        let waits = around(boxes, row, column).is_some_and(|b| b.floats || boxes.iter().any(|outer| outer.floats && outer.area.holds(&b.area)));
        return waits.then_some(Stretch { row, start: column, end: column + 1 });
    }
    // Several boxes to tick in one row: the one the cursor is in, up to the next.
    let starts: Vec<usize> = marks(&cells).into_iter().filter(|at| *at >= left).collect();
    if starts.len() > 1 {
        let at = starts.iter().rposition(|start| *start <= column + 1).unwrap_or(0);
        let end = starts.get(at + 1).copied().unwrap_or(whole.end);
        whole = trimmed(frame, Stretch { row, start: starts[at].max(whole.start), end });
    }
    let text = whole.text(frame);
    let item = classify(&text);
    let in_dialog = around(boxes, row, column).is_some_and(|b| b.floats);
    // Words in parentheses are a button in a dialog; elsewhere they are words (a pager's "(END)").
    let words = item.role == Role::Button && text.trim_start().starts_with('(');
    (in_dialog || !(words || matches!(item.role, Role::ListItem | Role::ProgressBar))).then_some(whole)
}

/// True for a stretch that lies in the top or the bottom side of a frame:
/// the title of a panel, lit up while the panel is the one in use.
pub fn in_a_side(found: &[Boxed], stretch: &Stretch) -> bool {
    found
        .iter()
        .any(|b| (stretch.row == b.area.top || stretch.row + 1 == b.area.bottom) && b.area.left <= stretch.start && stretch.end <= b.area.right)
}

/// Where the user is on a screen nothing is known of yet, inside `area`:
/// what the cursor stands on, the one stretch that stands out, the one row
/// a mark points at.
pub fn standing(frame: &Frame, boxes: &[Boxed], area: Area) -> Option<Stretch> {
    if frame.cursor_visible && area.contains(frame.cursor.0 as usize, frame.cursor.1 as usize) {
        if let Some(stretch) = at_cursor(frame, boxes) {
            // A bar the caret stands in, where nothing tells whether it shows: what is lit is what is chosen.
            let bar = lit_alone(frame, boxes, area).filter(|_| frame.cursor_guessed).map(|bar| fitted(frame, boxes, bar));
            let chosen = bar.filter(|bar| bar.row == stretch.row && bar.len() >= 3 && (bar.start..bar.end).contains(&(frame.cursor.1 as usize)));
            return Some(chosen.unwrap_or(stretch));
        }
    }
    if let Some(stretch) = lit_alone(frame, boxes, area) {
        let fit = fitted(frame, boxes, stretch);
        if fit.len() >= 3 && fit.text(frame).chars().any(char::is_alphanumeric) {
            return Some(fit);
        }
        // A place or two lit with no word on them: the mark of the row the user is on.
        let (left, right) = pane(frame, boxes, fit.row, fit.start);
        let whole = trimmed(frame, Stretch { row: fit.row, start: left, end: right });
        return (!frame.cursor_visible && !whole.is_empty()).then_some(whole);
    }
    let (row, column) = pointed(frame, area.top, area.bottom)?;
    let (_, right) = pane(frame, boxes, row, column);
    let stretch = Stretch { row, start: column + 2, end: right };
    (!stretch.is_empty()).then_some(stretch)
}

/// The one stretch inside `area` that stands on a ground nothing else there
/// has: the bar of a list, the chosen button.
fn lit_alone(frame: &Frame, boxes: &[Boxed], area: Area) -> Option<Stretch> {
    if frame.styled {
        let out = standing_out(frame, area.top, area.left, area.bottom, area.right);
        // Not the line a program keeps at the top or the bottom of the screen for its name or its state.
        let rows = frame.lines.len();
        let edge = |s: &Stretch| s.row == 0 || s.row + 1 >= rows || in_a_side(boxes, s);
        let out: Vec<(Stretch, _)> = out.into_iter().filter(|(s, _)| !edge(s)).collect();
        let mut times: HashMap<_, usize> = HashMap::new();
        for (_, g) in &out {
            *times.entry(*g).or_default() += 1;
        }
        let alone: Vec<&(Stretch, _)> = out.iter().filter(|(_, g)| times.get(g) == Some(&1)).collect();
        if let [(stretch, _)] = alone[..] {
            return Some(*stretch);
        }
    }
    None
}

/// What a dialog says: its first rows of text that are no controls.
fn dialog_text(frame: &Frame, area: &Area) -> String {
    let inside = area.inside();
    let mut said: Vec<String> = Vec::new();
    for row in inside.top..inside.bottom {
        let Some(line) = frame.line(row) else { break };
        let text = clean(&line.text(inside.left, inside.right));
        if text.is_empty() {
            if said.is_empty() {
                continue;
            }
            break;
        }
        let cells: Vec<char> = (inside.left..inside.right).map(|c| line.at(c)).collect();
        // The top of a frame inside it: what follows belongs to that frame.
        let frame_top = cells.iter().any(|c| ('\u{2500}'..='\u{257f}').contains(c) && !matches!(c, '│' | '║' | '┃'));
        if frame_top || classify(&text).role != Role::ListItem || !buttons(&cells).is_empty() || said.len() >= 8 {
            break;
        }
        said.push(text);
    }
    said.join(" ")
}

/// Which of how many rows of a list a row is, when the whole list shows:
/// rows above and below with words in the same columns, the last of them
/// followed by an empty row.
fn position(frame: &Frame, stretch: &Stretch, top: usize, bottom: usize, framed: bool) -> Option<(u32, u32)> {
    let middle = (stretch.start + stretch.end) / 2;
    let ground = |row: usize| frame.style(row, middle).ground();
    // The rows of a list stand on one ground; the row that heads them, on another.
    let usual = [stretch.row.wrapping_sub(1), stretch.row + 1, stretch.row.wrapping_sub(2), stretch.row + 2]
        .into_iter()
        .find(|r| (top..bottom).contains(r))
        .map(ground);
    // A line drawn across ends a list: what is below it is something else.
    let ruled = |text: &str| text.contains("───") || text.contains("━━━") || text.contains("═══");
    let filled = |row: usize| {
        frame.line(row).map(|l| l.text(stretch.start, stretch.end)).is_some_and(|text| !clean(&text).is_empty() && !ruled(&text))
            && (row == stretch.row || Some(ground(row)) == usual)
    };
    let mut first = stretch.row;
    while first > top && filled(first - 1) {
        first -= 1;
    }
    let mut last = stretch.row;
    while last + 1 < bottom && filled(last + 1) {
        last += 1;
    }
    // A scroll bar beside the rows: there may be more of them than show, headings among them.
    let bar = |column: usize| (first..=last).all(|row| "░▒▓█▮▯■□↑↓▲▼".contains(frame.at(row, column)));
    if last > first && (stretch.end.saturating_sub(1)..frame.columns as usize).any(bar) {
        return None;
    }
    // A list that reaches the edge of its pane may go on beyond it.
    let whole = last + 1 < bottom
        && frame.line(last + 1).map(|l| l.text(stretch.start, stretch.end)).is_some_and(|text| clean(&text).is_empty() || ruled(&text));
    // Rows that reach the top of the screen with no frame around them: the first may be a title.
    let whole = whole && (first > top || framed);
    (whole && last > first).then(|| ((stretch.row - first + 1) as u32, (last - first + 1) as u32))
}

/// What names a field to write in: the nearest row above it that ends in a
/// colon, the lines of a frame around the field apart.
fn label(frame: &Frame, stretch: &Stretch, left: usize, right: usize) -> String {
    (1..=3)
        .filter_map(|up| stretch.row.checked_sub(up))
        .filter_map(|row| frame.line(row).map(|l| clean(&l.text(left, right))))
        .find(|text| !text.is_empty())
        .filter(|text| text.ends_with(':'))
        .map_or(String::new(), |text| text.trim_end_matches(':').trim().to_string())
}

/// The user is on `stretch`: what that is and what it is in, outermost first.
/// `popups`: frames that came up over what was there. `by_cursor`: the
/// cursor is what says the user is there, no highlight.
pub fn path(frame: &Frame, boxes: &[Boxed], popups: &[Area], stretch: Stretch, by_cursor: bool) -> Vec<Element> {
    let middle = (stretch.start + stretch.end) / 2;
    let mut out: Vec<Element> = Vec::new();
    let mut in_menu = false;
    let mut in_dialog = false;
    let mut inner: Option<Area> = None;
    let holding: Vec<&Boxed> = boxes.iter().filter(|b| b.area.contains(stretch.row, middle)).collect();
    // What lies under a dialog or a menu is not what the user is in.
    let over = holding.iter().position(|b| b.floats).or_else(|| holding.iter().position(|b| popups.contains(&b.area))).unwrap_or(0);
    for boxed in &holding[over..] {
        let area = boxed.area;
        inner = Some(area);
        let popup = popups.contains(&area);
        let role = match (boxed.floats, popup) {
            (true, _) => Role::Dialog,
            // A frame that came up and is narrow: a menu that dropped down.
            (false, true) if 2 * area.width() < frame.columns as usize => Role::Menu,
            (false, true) => Role::Dialog,
            _ => Role::Panel,
        };
        in_menu = role == Role::Menu;
        in_dialog |= role == Role::Dialog;
        let mut name = boxed.title.clone();
        if role == Role::Menu && name.is_empty() && (1..=2).contains(&area.top) {
            // A menu under a bar is named by the word of the bar that is lit.
            if let [(lit, _)] = standing_out(frame, 0, 0, 1, frame.columns as usize)[..] {
                name = clean(&lit.text(frame));
            }
        }
        if role == Role::Panel && name.is_empty() {
            continue;
        }
        let key = format!("box:{},{},{},{}", area.top, area.left, area.bottom, area.right);
        let mut element = Element::of(Item { role, name, states: StateSet::EMPTY, percent: None, level: None }, key, area);
        if role == Role::Dialog {
            element.text = dialog_text(frame, &area);
        }
        out.push(element);
    }
    let text = stretch.text(frame);
    let mut item = classify(&text);
    // The first row of the screen with several words, one of them highlighted: a menu bar.
    let row_text = frame.line(stretch.row).map_or(String::new(), |l| l.whole());
    let on_bar = stretch.row == 0 && inner.is_none() && 2 * stretch.len() < row_text.trim().chars().count() && item.role == Role::ListItem;
    if on_bar {
        let area = Area { top: 0, left: 0, bottom: 1, right: frame.columns as usize };
        out.push(Element::of(
            Item { role: Role::MenuBar, name: String::new(), states: StateSet::EMPTY, percent: None, level: None },
            "menubar".into(),
            area,
        ));
    }
    if item.role == Role::ListItem && (on_bar || in_menu) {
        item.role = Role::MenuItem;
    }
    let area = Area { top: stretch.row, left: stretch.start, bottom: stretch.row + 1, right: stretch.end };
    // The cursor in a row of a dialog that is no control of another kind: a field to write in.
    let entry = by_cursor && in_dialog && item.role == Role::ListItem && frame.cursor_visible && frame.cursor.0 as usize == stretch.row;
    // Where it is not known whether the cursor shows, one before the first
    // letter of a row is hidden: the bar of a menu stands there. In a field it stands after what is written in it.
    let hidden = frame.cursor_guessed && !clean(&text).is_empty() && frame.cursor.1 as usize == trimmed(frame, stretch).start;
    let entry = entry && !hidden;
    let mut subject = Element::of(item, format!("at:{},{}", stretch.row, stretch.start), area);
    if entry {
        // The words that name it are in the dialog, outside a frame drawn around the field alone.
        let named = holding[over..].iter().find(|b| b.floats).map_or(inner, |b| Some(b.area));
        let (left, right) = named.map_or((0, frame.columns as usize), |a| (a.left + 1, a.right - 1));
        subject.role = Role::Entry;
        subject.text = std::mem::take(&mut subject.name);
        subject.name = label(frame, &stretch, left, right);
        subject.states = subject.states.with(State::Editable);
    } else if matches!(subject.role, Role::ListItem | Role::MenuItem | Role::CheckBox | Role::RadioButton) && !on_bar {
        let (top, bottom) = inner.map_or((0, frame.lines.len()), |a| (a.top + 1, a.bottom - 1));
        subject.position = position(frame, &stretch, top, bottom, inner.is_some());
    }
    if subject.role == Role::ListItem {
        subject.states = subject.states.with(State::Selectable);
    }
    out.push(subject);
    out
}

/// A dialog nothing in which is found to be where the user is: the dialog itself.
pub fn dialog(frame: &Frame, boxed: &Boxed) -> Element {
    let area = boxed.area;
    let key = format!("box:{},{},{},{}", area.top, area.left, area.bottom, area.right);
    let mut element =
        Element::of(Item { role: Role::Dialog, name: boxed.title.clone(), states: StateSet::EMPTY, percent: None, level: None }, key, area);
    element.text = dialog_text(frame, &area);
    element
}
