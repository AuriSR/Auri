//! What changed on a terminal's screen, and what of it is worth saying.
//!
//! A program that draws its own screen (an editor, a file manager, a
//! dialog) does not write lines one after another: it moves a bar, opens a
//! frame, redraws a pane. The tracker is shown every frame once the
//! program has finished drawing it, and is told of the keys that go to the
//! program. For each frame it says whether the change is one of lines (to
//! be read as what a shell writes is read) and what the user came to.

use crate::changes::{added, blank, changed_rows, echoed, flowed, grew, own, screenlike, scrolled, spoken, typed, wrote};
use crate::elements::{at_cursor, dialog, path, standing, Element};
use crate::erased::erased;
use crate::frame::Frame;
use crate::highlight::{still, Look, Stretch};
use crate::layout::{boxes, Area, Boxed};
use crate::widgets::{classify, clean};
use std::time::Duration;

/// The kind of a key that went to the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A character: which, when it is known.
    Typing(Option<char>),
    Enter,
    Tab,
    /// An arrow key, Home, End, a page key.
    Move,
    /// Backspace, alone or with a key that makes it take a word.
    Erase,
    Delete,
    Paste,
    /// Escape, a function key, a key with Control or Alt.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The user came to something: what it is in, outermost first, and it.
    Focus(Vec<Element>),
    /// What the user is on changed where it stands.
    Changed { before: Box<Element>, after: Box<Element> },
    /// How far a bar the program draws is, with the words of its row.
    Progress { name: String, percent: f64 },
    /// A program that drew the screen ended: what it left written where the
    /// shell goes on. Or it wrote text on a screen it has to itself.
    Wrote(String),
    /// A character the user typed, shown where the cursor was.
    Typed(char),
    /// The cursor went somewhere in the text of a program that has the
    /// screen to itself: what is to be read there.
    Caret { unit: Unit, text: String },
}

/// How much is read where the cursor went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Character,
    Word,
    Line,
}

/// What to do about a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verdict {
    /// The change is to be read as lines are: what was typed, what a
    /// command wrote, where the caret went.
    pub lines: bool,
    pub events: Vec<Event>,
}

/// How long a key explains what a program draws.
pub(crate) const EXPLAINS: Duration = Duration::from_millis(1500);

/// Where the user was found last.
#[derive(Clone, Debug)]
struct Place {
    stretch: Stretch,
    /// The look it is highlighted with; none when a mark or the cursor is on it.
    look: Option<Look>,
    text: String,
    /// The cursor is what said the user is there.
    by_cursor: bool,
}

#[derive(Default)]
pub struct Tracker {
    pub(crate) last: Option<Frame>,
    /// The frame when the last key went: what later frames are compared with.
    pub(crate) base: Option<Frame>,
    pub(crate) key: Option<(Key, Duration)>,
    /// How many typing keys went whose characters were not seen yet.
    pub(crate) keys: usize,
    /// The program draws a cursor of its own, seen to go with what was typed.
    pub(crate) draws_cursor: bool,
    /// How many keys that take characters away went since one was seen to.
    pub(crate) erases: usize,
    /// What the last key took away was said.
    taken: bool,
    place: Option<Place>,
    /// The look the user was last found highlighted with.
    look: Option<Look>,
    /// The frames of the last frame.
    known: Vec<Boxed>,
    /// Frames that came up over what was there, and still are: menus, dialogs.
    popped: Vec<Area>,
    /// What was said last of where the user is.
    told: Option<Vec<Element>>,
    /// The bar told last: its row's words and how far it was.
    progress: Option<(String, f64)>,
    /// The terminal's own screen as it was when a program took the other one.
    before: Option<Frame>,
    /// The program in front, by its name, and whether it changed since the last frame.
    program: String,
    ended: bool,
    /// Something was said of what the last key did.
    answered: bool,
    /// A program took the screen and nothing of what it drew was looked at yet.
    fresh: bool,
}

impl Tracker {
    pub fn new() -> Tracker {
        Tracker::default()
    }

    /// A key went to the program.
    pub fn key(&mut self, key: Key, now: Duration) {
        let late = self.key.is_none_or(|(_, at)| now.saturating_sub(at) > EXPLAINS);
        self.keys = if matches!(key, Key::Typing(_)) { 1 + if late { 0 } else { self.keys } } else { 0 };
        self.erases = if matches!(key, Key::Erase | Key::Delete) { 1 + if late { 0 } else { self.erases } } else { 0 };
        self.taken = false;
        self.key = Some((key, now));
        self.base = self.last.clone();
        self.answered = false;
    }

    /// What keys took away was seen.
    pub(crate) fn took(&mut self) {
        (self.erases, self.taken, self.answered) = (0, true, true);
    }

    /// The program in front in the terminal is this one now.
    pub fn program(&mut self, name: &str) {
        if self.program != name {
            self.ended = !self.program.is_empty();
            self.draws_cursor = false;
            self.program = name.to_string();
        }
    }

    /// The rows from `first` to the cursor's that are not what they were in `old`, as text.
    fn left(old: &Frame, new: &Frame, first: usize) -> Vec<Event> {
        let last = (new.cursor.0 as usize).min(new.lines.len().saturating_sub(1));
        let rows: Vec<String> = (first.min(last)..=last)
            .filter(|row| old.lines.get(*row).map(|l| &l.cells) != new.lines.get(*row).map(|l| &l.cells))
            .map(|row| crate::widgets::clean(&new.row_text(row)))
            .filter(|text| !text.is_empty())
            .collect();
        if rows.is_empty() {
            Vec::new()
        } else {
            vec![Event::Wrote(rows.join("\n"))]
        }
    }

    fn left_the_program(&mut self) {
        self.place = None;
        self.told = None;
        self.known.clear();
        self.popped.clear();
        self.progress = None;
    }

    /// The terminal is another one, or was left: nothing is known.
    pub fn forget(&mut self) {
        *self = Tracker::default();
    }

    /// The frame seen last.
    pub fn last(&self) -> Option<&Frame> {
        self.last.as_ref()
    }

    /// What was last said to be where the user is: for a command that asks.
    pub fn told(&self) -> Option<&[Element]> {
        self.told.as_deref()
    }

    /// The program finished drawing: what is to be said of it.
    pub fn frame(&mut self, new: Frame, now: Duration) -> Verdict {
        let mut last = self.last.take();
        let new = self.cursor_found(&mut last, new);
        let Some(prev) = last else {
            // The first sight of a terminal: what is on it is where later looks start from.
            let events = if screenlike(&new) { self.arrived(&new) } else { Vec::new() };
            self.last = Some(new);
            return Verdict { lines: events.is_empty(), events };
        };
        // Looked at again, and nothing is new.
        if !self.ended && new == prev {
            self.last = Some(new);
            return Verdict { lines: !screenlike(&prev), events: Vec::new() };
        }
        let base = self.base.take();
        let verdict = self.judge(&prev, base.as_ref(), &new, now);
        let typed = verdict.events.iter().filter(|event| matches!(event, Event::Typed(_))).count();
        self.keys = self.keys.saturating_sub(typed);
        self.answered |= verdict.lines || !verdict.events.is_empty();
        self.base = base;
        self.last = Some(new);
        verdict
    }

    fn judge(&mut self, prev: &Frame, base: Option<&Frame>, new: &Frame, now: Duration) -> Verdict {
        let key = self.key.filter(|(_, at)| now.saturating_sub(*at) <= EXPLAINS).map(|(key, _)| key);
        let changed = changed_rows(prev, new);
        let ended = std::mem::take(&mut self.ended);
        // A program took the terminal's other screen: what the terminal's own showed is kept.
        if own(new) && !own(prev) {
            self.before = Some(prev.clone());
            self.fresh = true;
        }
        // It gave the screen back: of what is there now, only what was not there before it began.
        if !own(new) && own(prev) && new.alternate == Some(false) {
            self.left_the_program();
            // What it leaves on the screen is no dialog that comes up.
            self.known = boxes(new);
            // One that drew in the terminal's own screen: what it added last.
            let events = match self.before.take() {
                Some(before) if prev.alternate == Some(true) => {
                    // The rest of the command that was typed when the screen was last seen is nothing new.
                    let row = before.cursor.0 as usize;
                    let typed = before.row_text(row);
                    let went_on = !typed.trim().is_empty() && new.row_text(row).starts_with(typed.trim_end());
                    Tracker::left(&before, new, if went_on { row + 1 } else { 0 })
                }
                _ => added(prev, new),
            };
            return Verdict { lines: false, events };
        }
        // A program that drew over the terminal's own screen ended: what it
        // drew is still there, and is nothing the shell wrote. What it left
        // in the rows just above where the shell goes on is its answer.
        if ended && self.told.is_some() && !own(new) {
            self.left_the_program();
            self.known = boxes(new);
            let events = Tracker::left(prev, new, (new.cursor.0 as usize).saturating_sub(2));
            return Verdict { lines: false, events };
        }
        if let Some(events) = self.progress(new, &changed, key) {
            return Verdict { lines: false, events };
        }
        if !screenlike(new) {
            self.place = None;
            self.told = None;
            self.known.clear();
            self.popped.clear();
            return Verdict { lines: true, events: Vec::new() };
        }
        let base = match (key, base) {
            (Some(_), Some(base)) => base,
            _ => prev,
        };
        // A program took the screen: where the user is in it.
        if screenlike(new) && !screenlike(prev) {
            let events = self.arrived(new);
            if !events.is_empty() {
                return Verdict { lines: false, events };
            }
        }
        // A terminal may paint the bar of a dialog a moment after its words are there.
        if self.place.is_none() && self.told.is_some() && self.progress.is_none() && prev.same_text(new) && prev != new {
            let events = self.arrived(new);
            if self.place.is_some() {
                return Verdict { lines: false, events };
            }
        }
        // A program took the whole screen and shows no cursor: its first row
        // tells that it came up, unless that is a meter or a clock (figures);
        // the rest is the user's to go through.
        if self.fresh && !blank(new) {
            self.fresh = false;
            let first = (0..new.lines.len()).map(|row| spoken(&new.row_text(row))).find(|text| !text.is_empty());
            let named =
                |text: &String| !text.chars().any(char::is_numeric) && new.alternate == Some(true) && !new.cursor_visible && self.told.is_none();
            if let Some(text) = first.filter(named) {
                return Verdict { lines: false, events: vec![Event::Wrote(text)] };
            }
        }
        let found = boxes(new);
        // Frames that came up, and frames that went.
        let came: Vec<&Boxed> = found.iter().filter(|b| !self.known.iter().any(|k| k.area == b.area)).collect();
        let went = self.known.iter().any(|k| (k.floats || self.popped.contains(&k.area)) && !found.iter().any(|b| b.area == k.area));
        // One that came up over a screen that otherwise stayed is a popup: a
        // dialog, a menu. Frames that come with a whole new screen are not.
        let popup = match came[..] {
            [one] | [one, _] => {
                let one = came.iter().find(|b| b.floats).copied().unwrap_or(one);
                let outside = changed.iter().filter(|r| !(one.area.top..one.area.bottom).contains(r)).count();
                (one.floats || 4 * outside <= new.lines.len()).then_some(one)
            }
            _ => came.iter().rev().find(|b| b.floats).copied(),
        };
        // Frames that show again where a dialog went were under it, and did not come up.
        let popup = popup.filter(|b| b.floats || !went);
        self.popped.retain(|a| found.iter().any(|b| b.area == *a));
        let was_popped: Vec<Area> = self.popped.iter().copied().chain(self.known.iter().filter(|k| k.floats).map(|k| k.area)).collect();
        if let Some(boxed) = popup {
            self.popped.push(boxed.area);
        }
        self.known = found.clone();
        let mut place: Option<Place> = None;
        if key.is_some() || went {
            place = self.moved_to(base, new, &found);
        }
        // A frame that comes up beside a menu the user is moving in (what
        // the item is for) is not where the user went.
        let within = place.as_ref().is_some_and(|p| {
            let middle = (p.stretch.start + p.stretch.end) / 2;
            was_popped.iter().any(|a| a.contains(p.stretch.row, middle)) && !popup.is_some_and(|b| b.area.contains(p.stretch.row, middle))
        });
        if let Some(boxed) = popup.filter(|b| (b.floats || key.is_some()) && !within) {
            let place = standing(new, &found, boxed.area.inside()).map(|stretch| self.placed(new, stretch, None));
            let told = match &place {
                Some(place) => Some(path(new, &found, &self.popped, place.stretch, place.by_cursor)),
                None if boxed.floats => Some(vec![dialog(new, boxed)]),
                None => None,
            };
            if let Some(told) = told {
                self.place = place;
                self.told = Some(told.clone());
                return Verdict { lines: false, events: vec![Event::Focus(told)] };
            }
        }
        // Typed characters shown where the cursor was are echoed as in a
        // shell, whatever else the keys made the program draw.
        let (was, is) = (prev.cursor, new.cursor);
        let echoed = echoed(prev, new, &changed, key, self.keys);
        // What the user is on shows something else where it stands: a list
        // that scrolled under its bar, a box that was ticked.
        let mut in_place = false;
        if place.is_none() {
            if let Some(old) = self.place.clone() {
                let stands = match old.look {
                    Some(look) => still(new, &old.stretch, look),
                    None => true,
                };
                let text = old.stretch.text(new);
                let kind = classify(&text).role;
                let same_kind = kind == classify(&old.text).role;
                // A button does not come to say something else: the screen was drawn over.
                if !stands || clean(&text).is_empty() || !same_kind || (kind == auri_ax::Role::Button && text != old.text) {
                    self.place = None;
                } else if old.by_cursor && kind == auri_ax::Role::ListItem {
                    // A field the user writes in: what is typed is read as it is typed.
                    self.place = Some(Place { text, ..old });
                } else if text != old.text && (key.is_some() || went) {
                    in_place = true;
                    place = Some(Place { text, ..old });
                }
            }
        }
        // The cursor went to a control: a button, a box to tick, a row of a dialog.
        let navigated = matches!(key, Some(Key::Tab | Key::Move | Key::Enter | Key::Other));
        if place.is_none() && (navigated || went) && was != is {
            place = at_cursor(new, &found).map(|stretch| Place { by_cursor: true, ..self.placed(new, stretch, None) });
        }
        // A dialog went and nothing says where the user is now: what stands out.
        if place.is_none() && went {
            let all = Area { top: 0, left: 0, bottom: new.lines.len(), right: new.columns as usize };
            place = standing(new, &found, all).map(|stretch| self.placed(new, stretch, None));
        }
        let mut events = Vec::new();
        if let Some(place) = place {
            let told = path(new, &found, &self.popped, place.stretch, place.by_cursor);
            let before = self.told.as_ref().and_then(|t| t.last());
            let after = told.last();
            // What a list comes to show under its bar while the user types to
            // narrow it is said once, wherever the bar is drawn.
            let typed = matches!(key, Some(Key::Typing(_) | Key::Erase | Key::Delete));
            let said = |a: &Element, b: &Element| a == b || (typed && a.role == b.role && a.name == b.name && a.states == b.states);
            match (before, after) {
                (Some(before), Some(after)) if said(before, after) && !went => {}
                (Some(before), Some(after)) if in_place && before.same_thing(after) => {
                    events.push(Event::Changed { before: Box::new(before.clone()), after: Box::new(after.clone()) });
                }
                _ => events.push(Event::Focus(told.clone())),
            }
            if place.look.is_some() {
                self.look = place.look;
            }
            self.place = Some(place);
            self.told = Some(told);
        }
        let whole = own(new);
        if let Some(text) = echoed {
            // Where a program draws the screen the character is said from
            // here: what else the key drew (a title that says the text
            // changed) is no text that was written.
            if whole || self.told.is_some() {
                events.splice(0..0, text.chars().map(Event::Typed));
                return Verdict { lines: false, events };
            }
            return Verdict { lines: true, events };
        }
        if !events.is_empty() {
            return Verdict { lines: false, events };
        }
        // The cursor went elsewhere in the text of an editor, a pager, a
        // shell in a pane: what is there is read, a line when it went to
        // another row, a character when one place aside, else a word.
        // A character typed where the program draws a cursor of its own.
        if whole && !new.cursor_visible && changed.len() == 1 {
            let events = typed(prev, new, changed[0], key, self.keys);
            if !events.is_empty() {
                return Verdict { lines: false, events };
            }
        }
        // What Backspace took away where a program draws the screen, and what Delete brought to the cursor.
        if whole || self.told.is_some() {
            if let Some(event) = erased(prev, new, key) {
                self.took();
                return Verdict { lines: false, events: vec![event] };
            }
        }
        // A character typed into the row the cursor stays in is read as what was typed.
        let writes = matches!(key, Some(Key::Typing(_) | Key::Erase | Key::Delete | Key::Paste));
        let typed_here = writes && was.0 == is.0 && changed.contains(&(is.0 as usize));
        if whole
            && own(prev)
            && !blank(new)
            && key.is_some()
            && !typed_here
            && new.cursor_visible
            && was != is
            && (changed.len() <= 1 || scrolled(prev, new, &changed) || self.caret_only(prev, new, &changed))
            && !flowed(prev, new, &changed)
        {
            return Verdict { lines: false, events: vec![self.came_to(prev, new, &found, &changed)] };
        }
        let lines = match key {
            // Nothing a key explains: a clock, a meter, a program at work. On
            // a screen a program has to itself it is not said. In the
            // terminal's own screen what was added is: rows that went on,
            // rows that came; a row written over (a mark that turns while
            // the program works, a clock) is not.
            // What a program adds to a screen it draws in the terminal's
            // own (an answer that comes by itself) is told from the rows.
            None if whole => {
                if new.alternate != Some(true) && own(prev) {
                    events = added(prev, new);
                }
                false
            }
            None => new.first != prev.first || grew(prev, new, &changed),
            // On a screen a program has to itself, with a cursor and no
            // frames, it shows text: a pager that went a page on, an editor
            // that opened a file. What it wrote is told from the rows.
            Some(_) if whole => {
                // One row, without a cursor, after the key was answered: a
                // title, a mark that turns while the program loads.
                let one = changed.len() <= 1 && prev.own_cursor == new.own_cursor;
                let shown = !new.hides_cursor();
                let below = changed.iter().all(|row| row + 2 >= new.lines.len());
                if self.taken && below {
                    // What the key took away was said: the position in the text an editor shows below is no answer to it.
                } else if (one && (shown || !self.answered)) || (shown && found.is_empty()) {
                    events = wrote(prev, new, &changed);
                } else if new.alternate != Some(true) && (self.answered || !own(prev)) {
                    // In the terminal's own screen: the answer that began to
                    // come while the key still explained what was drawn, or
                    // what a program that was started by the key drew first.
                    events = added(prev, new);
                }
                false
            }
            Some(_) => true,
        };
        Verdict { lines, events }
    }
}

#[path = "tracker_caret.rs"]
mod caret;
#[path = "tracker_places.rs"]
mod places;
