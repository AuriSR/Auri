//! Where the user is on a screen a program draws: the place a bar or a
//! mark went to, the first sight of a dialog, a bar that says how far a
//! task is.

use super::{Event, Key, Place, Tracker};
use crate::cell::Cell;
use crate::elements::{dialog, fitted, in_a_side, pane, path, standing, trimmed};
use crate::frame::Frame;
use crate::highlight::{lit, moved, pointer_moved, Look, Stretch};
use crate::layout::{boxes, Boxed};
use crate::progress::meter;
use crate::widgets::{bar, classify, clean};

/// How far a task is, where a row says it in figures alone.
fn figures(text: &str) -> Option<f64> {
    clean(text).strip_suffix('%').and_then(|n| n.trim().parse::<f64>().ok()).filter(|n| (0.0..=100.0).contains(n))
}

impl Tracker {
    /// The cursor moved in text and little else changed: the rows that hold
    /// a ruler or a status (the last two of the screen) apart.
    pub(super) fn caret_only(&self, prev: &Frame, new: &Frame, changed: &[usize]) -> bool {
        if !new.cursor_visible || prev.cursor == new.cursor {
            return false;
        }
        let rows = new.lines.len();
        changed.iter().filter(|r| **r + 2 < rows).count() <= 1
    }

    /// A screen seen for the first time: the dialog on it, or what stands out as where the user is.
    pub(super) fn arrived(&mut self, new: &Frame) -> Vec<Event> {
        let found = boxes(new);
        self.known = found.clone();
        self.popped.clear();
        // Only in a dialog is it plain enough where the user is: on a
        // screen of panes more than one thing stands out, and to name the
        // wrong one is worse than to wait for the user's first key.
        let Some(boxed) = found.iter().rev().find(|b| b.floats) else { return Vec::new() };
        let place = standing(new, &found, boxed.area.inside()).map(|stretch| self.placed(new, stretch, None));
        let told = match &place {
            Some(place) => path(new, &found, &self.popped, place.stretch, place.by_cursor),
            None => vec![dialog(new, boxed)],
        };
        // One that only shows how far a task is: that is what it says.
        let bar = |row: usize| {
            new.line(row)
                .map(|l| l.text(boxed.area.left + 1, boxed.area.right.saturating_sub(1)))
                .and_then(|text| bar(&text).or_else(|| figures(&text)))
        };
        let far = if place.is_none() { (boxed.area.top..boxed.area.bottom).find_map(bar) } else { None };
        self.place = place;
        self.told = Some(told.clone());
        let mut events = vec![Event::Focus(told)];
        // One that has not begun is told when it goes on.
        if let Some(percent) = far.filter(|percent| *percent > 0.0) {
            self.progress = Some((String::new(), percent));
            events.push(Event::Progress { name: String::new(), percent });
        }
        events
    }

    pub(super) fn placed(&self, new: &Frame, stretch: Stretch, look: Option<Look>) -> Place {
        let by_cursor = look.is_none()
            && new.cursor_visible
            && new.cursor.0 as usize == stretch.row
            && (stretch.start..=stretch.end).contains(&(new.cursor.1 as usize));
        Place { stretch, look, text: stretch.text(new), by_cursor }
    }

    /// Where a highlight or a mark went since the key.
    pub(super) fn moved_to(&self, base: &Frame, new: &Frame, found: &[Boxed]) -> Option<Place> {
        let candidates = moved(base, new, self.look);
        // Highlights all over a screen drawn anew are no bar that moved.
        let candidates = if candidates.len() > 4 { Vec::new() } else { candidates };
        for (stretch, look) in candidates {
            // The title of a panel lit up says which panel is in use, not what the user is on in it.
            if in_a_side(found, &stretch) {
                continue;
            }
            let lit_up = stretch.len();
            let stretch = fitted(new, found, stretch);
            let text = clean(&stretch.text(new));
            let (left, right) = pane(new, found, stretch.row, (stretch.start + stretch.end) / 2);
            let whole = trimmed(new, Stretch { row: stretch.row, start: left, end: right });
            // A place or two lit up, with no word on them: the mark of a box
            // to tick the user is on, when the program hides the cursor (the
            // row is what the user is on); beside a cursor that shows, a
            // bracket an editor lights up, which is no place the user went to.
            // A bar across the pane is a row whatever it holds (".." in a list of files).
            let bar_across = !text.is_empty() && 2 * lit_up > right - left;
            if stretch.len() < 3 || !(bar_across || text.chars().any(char::is_alphanumeric)) {
                if !new.cursor_visible && !whole.is_empty() {
                    return Some(self.placed(new, whole, None));
                }
                continue;
            }
            // A word lit up inside the text the cursor is in (what a search
            // found) is read as its line is.
            let button = || classify(&text).role == auri_ax::Role::Button && found.iter().any(|b| b.floats && b.area.contains(stretch.row, stretch.start));
            let in_text = new.cursor_visible && new.cursor.0 as usize == stretch.row && 2 * stretch.len() < whole.len() && !button();
            if !in_text {
                return Some(self.placed(new, stretch, Some(look)));
            }
        }
        let lone: Vec<(Stretch, Look)> = lit(base, new)
            .into_iter()
            .map(|(stretch, look)| (fitted(new, found, stretch), look))
            .filter(|(stretch, _)| !in_a_side(found, stretch) && stretch.len() >= 2)
            .collect();
        if let [(stretch, look)] = lone[..] {
            return Some(self.placed(new, stretch, Some(look)));
        }
        let (row, column) = pointer_moved(base, new)?;
        let (_, right) = pane(new, found, row, column);
        let stretch = trimmed(new, Stretch { row, start: column + 2, end: right });
        (!stretch.is_empty()).then(|| self.placed(new, stretch, None))
    }

    /// A bar on the rows that changed went on: told, when nothing was typed
    /// into it and it is not what the user is on. A bar that stands where
    /// it stood is nothing to say, and nothing to read as a line either.
    pub(super) fn progress(&mut self, new: &Frame, changed: &[usize], key: Option<Key>) -> Option<Vec<Event>> {
        if changed.is_empty() || changed.len() > 3 || matches!(key, Some(Key::Typing(_) | Key::Erase | Key::Delete)) {
            return None;
        }
        // On a screen a program has to itself meters go up and down all the
        // time: only in a dialog there is a bar one that says how far a task is.
        let found = boxes(new);
        let of_dialog = |row: usize, column: usize| found.iter().any(|b| b.floats && b.area.contains(row, column));
        for row in changed {
            let Some(line) = new.line(*row) else { continue };
            let text = line.whole();
            let lettered = |c: &usize| !matches!(line.at(*c), ' ' | Cell::TAIL);
            let middle = ((0..line.width()).find(lettered).unwrap_or(0) + (0..line.width()).rev().find(lettered).unwrap_or(0)) / 2;
            let dialog = of_dialog(*row, middle);
            if new.alternate == Some(true) && !dialog {
                continue;
            }
            // A dialog may say it in figures alone, on a row of its own.
            let in_dialog = || bar(&text).or_else(|| figures(&text)).map(|percent| (String::new(), percent));
            let told = if dialog { in_dialog() } else { meter(&text, None, false).map(|m| (m.name, m.percent)) };
            let Some((name, percent)) = told else { continue };
            if self.place.as_ref().is_some_and(|p| p.stretch.row == *row) {
                continue;
            }
            // Among lines a command wrote with it (in the shell, not in a dialog) the bar is a line as they are: all are read.
            let alone =
                changed.iter().all(|other| other == row || new.line(*other).is_none_or(|l| l.whole().trim().is_empty() || bar(&l.whole()).is_some()));
            if !dialog && !alone {
                return None;
            }
            let words = |text: &str| {
                clean(&clean(text).chars().filter(|c| !c.is_ascii_digit() && !"%█▓■▰⣿━▏▎▍▌▋▊▉░▒□▱╸╺#=>.[]-".contains(*c)).collect::<String>())
            };
            let name = if dialog { words(&text) } else { name };
            if self.progress.as_ref().is_some_and(|(known, was)| *known == name && *was == percent) {
                return Some(Vec::new());
            }
            self.progress = Some((name.clone(), percent));
            return Some(vec![Event::Progress { name, percent }]);
        }
        None
    }
}
