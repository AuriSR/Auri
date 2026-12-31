//! The caret of a text of Qt that is only read, moved by Auri.
//!
//! In a text of several lines that cannot be changed (the help and the
//! licence of a program, the messages of a chat), the arrows of Qt scroll,
//! and the caret stays where it is: there is nothing to follow, and the text
//! cannot be read by line, word or character. Qt puts the caret where the
//! accessibility interface asks for it all the same. So the keys that move a
//! caret are Auri's there, and Auri moves it. What is said is what is said
//! wherever the caret moves, from the report of the application.

use super::*;
use crate::{KeyCause, MoveUnit};
use auri_ax::{State, TextSpan, TextUnit, Toolkit};
use auri_text::word_unit_at;

/// Where the text of a line ends: before its line break, however the toolkit writes that.
fn line_end(line: &TextSpan) -> i32 {
    line.start + line.text.trim_end_matches(['\n', '\r', '\u{2028}', '\u{2029}']).chars().count() as i32
}

/// Whether the caret of this object is moved by Auri.
pub(super) fn is_read_by_auri(subject: &Snapshot) -> bool {
    let states = subject.states;
    subject.toolkit == Toolkit::Qt
        && !subject.libreoffice
        && subject.role() == Role::Entry
        && states.contains(State::MultiLine)
        && states.contains(State::ReadOnly)
        && !states.contains(State::Editable)
}

impl<P: Provider> Core<P> {
    /// The group of keys that move the caret, while the focus is in such a text.
    pub(super) fn read_only_layer(&self) -> u32 {
        let moved = self.text.as_ref().is_some_and(|t| t.moved_by_auri && !t.marked);
        if moved {
            browse::layers::READ_ONLY
        } else {
            0
        }
    }

    /// A key that moves the caret of such a text. False when the focus is in none.
    pub(super) async fn read_only_command(&mut self, id: &str, at: Instant) -> bool {
        if self.read_only_layer() == 0 {
            return false;
        }
        let (unit, forward) = match id {
            "browse.next" => (MoveUnit::Line, true),
            "browse.previous" => (MoveUnit::Line, false),
            "browse.next-character" => (MoveUnit::Character, true),
            "browse.previous-character" => (MoveUnit::Character, false),
            "browse.next-word" => (MoveUnit::Word, true),
            "browse.previous-word" => (MoveUnit::Word, false),
            "browse.line-start" => (MoveUnit::LineEdge, false),
            "browse.line-end" => (MoveUnit::LineEdge, true),
            "browse.top" => (MoveUnit::DocumentEdge, false),
            "browse.bottom" => (MoveUnit::DocumentEdge, true),
            _ => return false,
        };
        self.stop_say_all();
        let Some(node) = self.text.as_ref().map(|t| t.node.clone()) else { return true };
        let state = match self.provider.text_state(&node).await {
            Ok(state) => state,
            Err(_) => {
                self.unread(Some(node));
                return true;
            }
        };
        let to = self.read_only_target(state.caret, state.length, unit, forward).await;
        // The key moved the caret, as far as what is said of it goes.
        self.last_key = Some(LastKey { cause: KeyCause::Move { unit, select: false }, pressed: at, released: Some(Instant::now()) });
        if to != state.caret && self.provider.set_caret(&node, to).await.is_err() {
            // Qt did not take it: the key does what it does there.
            self.pass_key(at);
            return true;
        }
        if to == state.caret {
            // Nowhere to go: what the caret is on is said again, as NVDA says it.
            if let Some(t) = self.text.as_mut() {
                t.caret = to;
            }
            self.on_caret_moved(node, to, Instant::now()).await;
        }
        true
    }

    /// Where the caret goes from `caret` in a text of `length` characters.
    async fn read_only_target(&mut self, caret: i32, length: i32, unit: MoveUnit, forward: bool) -> i32 {
        let line = match self.line_at(caret).await {
            Some(line) => line,
            // The empty line past the last line break.
            None => TextSpan { start: caret, end: caret, ..TextSpan::default() },
        };
        let to = match (unit, forward) {
            (MoveUnit::DocumentEdge, false) => 0,
            (MoveUnit::DocumentEdge, true) => length,
            (MoveUnit::LineEdge, false) => line.start,
            (MoveUnit::LineEdge, true) => line_end(&line),
            (MoveUnit::Character, true) => caret + 1,
            (MoveUnit::Character, false) => caret - 1,
            (MoveUnit::Word, true) => {
                let word = word_unit_at(&line.text, (caret - line.start).max(0) as usize, true);
                (line.start + word.end as i32).max(caret + 1)
            }
            (MoveUnit::Word, false) if caret > line.start => {
                line.start + word_unit_at(&line.text, (caret - 1 - line.start) as usize, true).start as i32
            }
            (MoveUnit::Word, false) => caret - 1,
            // The same column of the next line, or its end where it is shorter.
            _ => match self.read_only_line_beside(&line, length, forward).await {
                Some(there) => (there.start + (caret - line.start)).min(line_end(&there)).max(there.start),
                None => caret,
            },
        };
        to.clamp(0, length)
    }

    /// The line after or before `line`; none at the edge of the text.
    async fn read_only_line_beside(&self, line: &TextSpan, length: i32, forward: bool) -> Option<TextSpan> {
        let node = self.text.as_ref()?.node.clone();
        // Of a line without its line break, the end is still in it, and the next one starts after that.
        let places = if forward { [line.end, line.end + 1] } else { [line.start - 1, line.start - 2] };
        for place in places.into_iter().filter(|place| (0..=length).contains(place)) {
            match self.provider.text_unit(&node, place, TextUnit::Line).await {
                Ok(there) if forward && there.start > line.start || !forward && there.start < line.start => return Some(there),
                // The empty line past the last line break, which some toolkits answer with an error.
                Err(_) if forward && line_end(line) < line.end => return Some(TextSpan { start: place, end: place, ..TextSpan::default() }),
                _ => {}
            }
        }
        None
    }
}
