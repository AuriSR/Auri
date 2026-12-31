//! Typing on the braille keyboard of a display, as NVDA's braille input
//! handler does it: each cell is read back through the input table; with
//! an uncontracted table the characters a cell makes are typed at once,
//! with a contracted one the word is typed when it ends (later cells change
//! what earlier ones mean); a cell that makes nothing yet (a number sign) is
//! kept, shown on the display at the cursor and said by its dots. Modifiers
//! held for the next cell make a shortcut of it, and where the focus takes
//! no typing the character typed is a key pressed (browse mode's letters).
//!
//! What it asks for is given back as [`Action`]s: the state owner types,
//! presses and speaks.

use crate::translate::BackTranslator;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// Dot 7: alone, the last cell is erased (NVDA's `bk:dot7`).
pub const DOT7: u8 = 0x40;
/// Dot 8: alone, Enter (NVDA's `bk:dot8`).
pub const DOT8: u8 = 0x80;
/// How long a caret movement after characters were typed is taken for theirs.
const OWN_CARET: Duration = Duration::from_millis(300);
/// The cell shown for each cell typed into a protected field.
const PROTECTED_CELL: u8 = 0xFF;

/// A modifier held, by the braille keyboard, for the next cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Modifier {
    Shift,
    Control,
    Alt,
    /// The Windows key of NVDA (Super).
    Super,
    /// NVDA's key: the shortcut is one of Auri's commands.
    Auri,
}

impl Modifier {
    /// Its name in a gesture (`control+a`).
    pub fn name(self) -> &'static str {
        match self {
            Modifier::Shift => "shift",
            Modifier::Control => "control",
            Modifier::Alt => "alt",
            Modifier::Super => "super",
            Modifier::Auri => "auri",
        }
    }
}

/// Where the cells go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// The focus takes typing (it has text, and no browse mode is over it).
    pub text: bool,
    /// What is typed is hidden (a password field).
    pub protected: bool,
    /// Typed characters are said.
    pub speak_typed: bool,
}

/// What the input asks of the state owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Type this where the caret is; `echo`: its characters are said as
    /// typed ones (not those of a contracted word, typed all at once).
    Type { text: String, echo: bool },
    /// Press this key (a character, `enter`, `backspace`, `space`) with these modifiers.
    Press { key: String, modifiers: Vec<Modifier> },
    /// Say these dots (NVDA's "dot 1 2").
    SayDots(u8),
    /// Say a character of a protected field (a star).
    SayProtected,
    /// Say these characters one by one: what a contracted word seems to be so far.
    SayGuess(String),
    /// NVDA's "Unsupported input".
    Unsupported,
    /// A modifier is now held for the next cell (`true`), or let go.
    Modifier(Modifier, bool),
}

/// The braille keyboard's input.
#[derive(Debug)]
pub struct Input {
    table: BackTranslator,
    /// The cells of the word being typed, so that what earlier cells set (a
    /// capital or number sign) holds.
    buffer: Vec<u8>,
    /// The text of the cells up to the cursor.
    text: String,
    /// The cells that made text: erasing one of them erases a character.
    with_text: BTreeSet<usize>,
    /// Where in `buffer` the cells not read back yet start.
    untranslated_start: usize,
    /// The cursor among those.
    untranslated_cursor: usize,
    /// When uncontracted characters were last typed.
    sent_at: Option<Instant>,
    /// The modifiers held for the next cell.
    modifiers: BTreeSet<Modifier>,
}

impl Input {
    pub fn new(table: BackTranslator) -> Input {
        Input {
            table,
            buffer: Vec::new(),
            text: String::new(),
            with_text: BTreeSet::new(),
            untranslated_start: 0,
            untranslated_cursor: 0,
            sent_at: None,
            modifiers: BTreeSet::new(),
        }
    }

    /// The input table.
    pub fn table(&self) -> &BackTranslator {
        &self.table
    }

    /// Another input table; what was typed is dropped.
    pub fn set_table(&mut self, table: BackTranslator) {
        self.table = table;
        self.flush();
    }

    /// The modifiers held for the next cell.
    pub fn modifiers(&self) -> &BTreeSet<Modifier> {
        &self.modifiers
    }

    /// Whether cells wait to be read back (NVDA's `bufferBraille`).
    pub fn pending(&self) -> bool {
        !self.buffer.is_empty()
    }

    /// The cursor among the cells not read back yet, to before the one at `at`.
    pub fn put_cursor(&mut self, at: usize) {
        self.untranslated_cursor = at.min(self.buffer.len().saturating_sub(self.untranslated_start));
    }

    /// The cells typed and not read back yet, as they are shown at the
    /// cursor, and the cursor among them.
    pub fn untranslated(&self, protected: bool) -> (Vec<u8>, usize) {
        let cells = self.buffer.get(self.untranslated_start..).unwrap_or_default();
        let cells = if protected { vec![PROTECTED_CELL; cells.len()] } else { cells.to_vec() };
        (cells, self.untranslated_cursor)
    }

    fn contracted_here(&self, cx: &Context) -> bool {
        self.table.contracted() && cx.text && self.modifiers.is_empty()
    }

    /// One cell typed (`0`: the space bar alone).
    pub fn cell(&mut self, dots: u8, cx: &Context, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        let pos = self.untranslated_start + self.untranslated_cursor;
        self.buffer.insert(pos, dots);
        self.untranslated_cursor += 1;
        // A space ends the word.
        let end_word = dots == 0;
        if !self.contracted_here(cx) || end_word {
            if self.translate_up_to_cursor(end_word, cx, now, &mut out) {
                if !end_word {
                    self.with_text.insert(pos);
                }
            } else if !self.text.is_empty() && !self.contracted_here(cx) && self.table.contracted() {
                out.push(Action::Unsupported);
                self.flush();
            } else {
                // A cell that made no text yet: a number sign.
                self.report_untranslated(pos, cx, &mut out);
            }
        } else {
            self.report_untranslated(pos, cx, &mut out);
        }
        out
    }

    /// Read back the cells up to the cursor, typing the text they make.
    /// True when they made text or a word ended.
    fn translate_up_to_cursor(&mut self, end_word: bool, cx: &Context, now: Instant, out: &mut Vec<Action>) -> bool {
        let contracted = self.contracted_here(cx);
        if contracted {
            // What the guesses used is of no use now.
            self.text.clear();
        }
        let old = self.text.chars().count();
        let pos = (self.untranslated_start + self.untranslated_cursor).min(self.buffer.len());
        let partial = (!cx.text || !self.modifiers.is_empty()) && self.table.contracted();
        self.text = self.table.back(&self.buffer[..pos], partial);
        let mut new: String = self.text.chars().skip(old).collect();
        let shortcut = !cx.text || !self.modifiers.is_empty();
        if !new.is_empty() {
            self.untranslated_start = pos;
            self.untranslated_cursor = 0;
            if shortcut {
                if new.chars().count() > 1 {
                    // Several characters cannot be one key.
                    new.clear();
                } else {
                    out.push(Action::Press { key: new.clone(), modifiers: self.modifiers.iter().copied().collect() });
                }
            } else {
                // A contracted word is typed when it ends: the caret moves for it after the next word was begun.
                self.sent_at = Some(now);
                out.push(Action::Type { text: new.clone(), echo: !contracted });
            }
        }
        if end_word || (!new.is_empty() && shortcut) {
            // Only one word is kept.
            self.buffer.drain(..pos);
            self.text.clear();
            self.with_text.clear();
            self.modifiers.clear();
            self.untranslated_start = 0;
            self.untranslated_cursor = 0;
        }
        !new.is_empty() || end_word
    }

    /// What is said of a cell that made no text yet: a guess at a
    /// contracted word, else its dots.
    fn report_untranslated(&mut self, pos: usize, cx: &Context, out: &mut Vec<Action>) {
        if cx.speak_typed {
            if cx.protected {
                out.push(Action::SayProtected);
            } else if !self.table.contracted() || !self.report_contracted(pos, out) {
                out.push(Action::SayDots(self.buffer[pos]));
            }
        }
        if self.table.contracted() && (!cx.speak_typed || cx.protected) {
            // Speech may be turned on in the middle of the word: the guess is kept up.
            self.guess(pos + 1);
        }
    }

    /// The text of the cells before `end`, read as a word that goes on; the text before.
    fn guess(&mut self, end: usize) -> String {
        let text = self.table.back(&self.buffer[..end.min(self.buffer.len())], true);
        std::mem::replace(&mut self.text, text)
    }

    /// Say the characters a cell of a contracted word seems to add; false
    /// when it changed what came before, or added nothing.
    fn report_contracted(&mut self, pos: usize, out: &mut Vec<Action>) -> bool {
        let old = self.guess(pos + 1);
        if !self.text.starts_with(&old) {
            return false;
        }
        let new = &self.text[old.len()..];
        if new.is_empty() {
            return false;
        }
        out.push(Action::SayGuess(new.chars().map(String::from).collect::<Vec<_>>().join(" ")));
        true
    }

    /// Erase the last cell (dot 7): a character it made is erased with
    /// Backspace. `before_caret` is the character before the caret now:
    /// when it is not the one expected, the caret moved and what was typed is dropped.
    pub fn erase(&mut self, cx: &Context, before_caret: Option<char>, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        let Some(index) = (self.untranslated_start + self.untranslated_cursor).checked_sub(1) else {
            self.sent_at = Some(now);
            out.push(Action::Press { key: "backspace".into(), modifiers: Vec::new() });
            return out;
        };
        let cell = self.buffer.remove(index);
        if self.with_text.contains(&index) {
            self.sent_at = Some(now);
            out.push(Action::Press { key: "backspace".into(), modifiers: Vec::new() });
            let expected = self.text.pop();
            if expected.is_none() || expected != before_caret {
                self.flush();
                return out;
            }
            self.with_text.remove(&index);
            self.untranslated_start -= 1;
            self.untranslated_cursor = 0;
            // Cells before it that made no text (a number sign) show again.
            for previous in (0..index).rev() {
                if self.with_text.contains(&previous) {
                    break;
                }
                self.untranslated_start = previous;
                self.untranslated_cursor += 1;
            }
        } else {
            if self.table.contracted() {
                self.guess(index + 1);
            }
            if cx.speak_typed && !cx.protected {
                out.push(Action::SayDots(cell));
            }
            // A cell before what is untranslated (one that read back as more than one character,
            // in a shortcut) leaves the cursor at its start: NVDA's goes below it, harmlessly.
            self.untranslated_cursor = self.untranslated_cursor.saturating_sub(1);
        }
        out
    }

    /// Read back what was typed, without a space or a line (dot 7 and 8).
    pub fn translate(&mut self, cx: &Context, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        self.translate_up_to_cursor(true, cx, now, &mut out);
        out
    }

    /// Read back what was typed and press Enter (dot 8).
    pub fn enter(&mut self, cx: &Context, now: Instant) -> Vec<Action> {
        let mut out = self.translate(cx, now);
        out.push(Action::Press { key: "enter".into(), modifiers: Vec::new() });
        out
    }

    /// Hold these modifiers for the next cell, or let go of those held.
    pub fn toggle(&mut self, modifiers: &[Modifier], cx: &Context, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        if !self.text.is_empty() {
            self.translate_up_to_cursor(true, cx, now, &mut out);
        }
        for m in modifiers {
            let held = self.modifiers.insert(*m);
            if !held {
                self.modifiers.remove(m);
            }
            out.push(Action::Modifier(*m, held));
        }
        out
    }

    /// One cell typed with modifiers the display held for it (BRLTTY's
    /// flags): they are added for this cell only. A space bar alone with
    /// them is that shortcut with Space.
    pub fn cell_with(&mut self, dots: u8, modifiers: &[Modifier], cx: &Context, now: Instant) -> Vec<Action> {
        if modifiers.is_empty() {
            return self.cell(dots, cx, now);
        }
        let mut out = Vec::new();
        if self.pending() {
            self.translate_up_to_cursor(true, cx, now, &mut out);
        }
        if dots == 0 {
            out.push(Action::Press { key: "space".into(), modifiers: modifiers.to_vec() });
            return out;
        }
        let added: Vec<Modifier> = modifiers.iter().copied().filter(|m| self.modifiers.insert(*m)).collect();
        out.extend(self.cell(dots, cx, now));
        for m in added {
            self.modifiers.remove(&m);
        }
        out
    }

    /// A key the display types itself (Backspace, Enter) with modifiers held:
    /// what was typed is read back first.
    pub fn key_with(&mut self, key: &str, modifiers: &[Modifier], cx: &Context, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        if self.pending() {
            self.translate_up_to_cursor(true, cx, now, &mut out);
        }
        out.push(Action::Press { key: key.into(), modifiers: modifiers.to_vec() });
        out
    }

    /// Everything typed is dropped.
    pub fn flush(&mut self) {
        self.buffer.clear();
        self.text.clear();
        self.with_text.clear();
        self.modifiers.clear();
        self.untranslated_start = 0;
        self.untranslated_cursor = 0;
    }

    /// The focus moved: what was typed is dropped.
    pub fn focus_moved(&mut self) {
        self.flush();
        // A caret there is not moved by what was typed here.
        self.sent_at = None;
    }

    /// The caret moved: unless characters were just typed (their own
    /// movement), what was typed is dropped.
    pub fn caret_moved(&mut self, now: Instant) {
        if self.buffer.is_empty() {
            return;
        }
        if let Some(sent) = self.sent_at.take() {
            if now.saturating_duration_since(sent) <= OWN_CARET {
                self.sent_at = Some(sent);
                return;
            }
        }
        self.flush();
    }
}

/// The dots of a cell as NVDA says them: "1 2 5".
pub fn dot_numbers(dots: u8) -> String {
    (0..8).filter(|d| dots & (1 << d) != 0).map(|d| (d + 1).to_string()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
