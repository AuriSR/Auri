//! The picture of a window that flat review moves over: pieces of what the
//! window shows, gathered into lines by where they are, and a position in
//! it by line, piece, word and character.
//!
//! Nothing here asks an application anything: the picture is built once by
//! `review_build` and moved over as often as the user likes.

use auri_ax::{NodeId, Rect, Role};
use std::collections::HashMap;

/// Two pieces that overlap from top to bottom are on one line when their
/// middles are at most this many pixels apart.
const SAME_LINE_PIXELS: i32 = 5;
/// Objects passed on the way up from an object that shows nothing itself.
const MAX_ANCESTORS: usize = 64;

/// What a piece says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core) enum Kind {
    /// Text of the object: the characters `start..end` of it (a line break at the end is not kept).
    Text { start: i32, end: i32 },
    /// The name of the object, or what it is when it has no name.
    Name,
    /// Whether it is checked, pressed, selected.
    State,
    /// What it is and its value: a slider, a scroll bar, a progress bar.
    Value,
}

/// One piece of what a window shows. Not printable: it holds text content.
#[derive(Clone)]
pub(in crate::core) struct Piece {
    pub node: NodeId,
    pub role: Role,
    pub kind: Kind,
    pub chars: Vec<char>,
    pub rect: Rect,
    /// Which line of its object this is: two lines of one object are never one line of the window.
    pub row: u32,
    /// The rectangle is that of the text itself; otherwise it is the object's.
    pub exact: bool,
}

impl Piece {
    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    /// The words of the piece as (first character, length): a run of
    /// characters that are not white space, with the white space after it.
    /// White space at the very start belongs to no word; a piece without any
    /// word is one word.
    pub fn words(&self) -> Vec<(usize, usize)> {
        let (chars, mut out, mut i) = (&self.chars, Vec::new(), 0);
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        while i < chars.len() {
            let start = i;
            while i < chars.len() && !chars[i].is_whitespace() {
                i += 1;
            }
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            out.push((start, i - start));
        }
        if out.is_empty() {
            out.push((0, chars.len()));
        }
        out
    }

    /// True when the caret of the piece's object, at `caret`, is in this piece.
    fn holds(&self, caret: i32) -> bool {
        matches!(self.kind, Kind::Text { start, end } if start <= caret && caret < end.max(start + 1))
    }
}

/// True when what was read so far does not end in white space, and so is
/// set apart from what follows by a space.
fn needs_space(read: &str) -> bool {
    read.chars().next_back().is_some_and(|c| !c.is_whitespace())
}

pub(in crate::core) struct Line {
    pub pieces: Vec<Piece>,
}

impl Line {
    /// The line as it is read: its pieces from left to right, a space
    /// between two of them where the first does not end in one.
    pub fn text(&self) -> String {
        let mut text = String::new();
        for piece in &self.pieces {
            if needs_space(&text) {
                text.push(' ');
            }
            text.extend(piece.chars.iter());
        }
        text
    }
}

/// A place in the picture. Always a valid one of the picture it was made for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::core) struct Position {
    pub line: usize,
    pub piece: usize,
    pub word: usize,
    pub character: usize,
}

pub(in crate::core) struct Model {
    /// The window, dialog, menu or object that was looked at.
    pub root: NodeId,
    /// Where it was then: a root of another size is another picture.
    pub root_rect: Option<Rect>,
    pub lines: Vec<Line>,
    /// More is on screen than was looked at.
    pub partial: bool,
    /// What each object looked at is inside of.
    pub parents: HashMap<NodeId, NodeId>,
}

/// True when two pieces are on one line of the window: they overlap from top
/// to bottom and their middles are close. A scroll bar is on a line with
/// nothing but itself, and so is each line of one object's text.
fn same_line(a: &Piece, b: &Piece) -> bool {
    if a.role == Role::ScrollBar || b.role == Role::ScrollBar {
        return a.node == b.node;
    }
    if a.node == b.node && a.row != b.row {
        return false;
    }
    let (top, bottom) = (a.rect.y.max(b.rect.y), a.rect.bottom().min(b.rect.bottom()));
    if top >= bottom {
        return false;
    }
    // Twice the middles, so that half pixels are not lost.
    let middle = |r: &Rect| 2 * i64::from(r.y) + i64::from(r.height);
    (middle(&a.rect) - middle(&b.rect)).abs() <= 2 * i64::from(SAME_LINE_PIXELS)
}

/// Gather pieces into lines from top to bottom, each from left to right.
/// Pieces at the same height keep the order they were found in. A scroll
/// bar, which is a line of its own beside all it scrolls, comes after that:
/// it is placed by its lower end.
pub(in crate::core) fn cluster(mut pieces: Vec<Piece>) -> Vec<Line> {
    pieces.sort_by_key(|p| if p.role == Role::ScrollBar { p.rect.bottom() - 1 } else { p.rect.y });
    let mut lines: Vec<Line> = Vec::new();
    for piece in pieces {
        match lines.last_mut() {
            Some(line) if line.pieces.last().is_some_and(|last| same_line(&piece, last)) => line.pieces.push(piece),
            _ => lines.push(Line { pieces: vec![piece] }),
        }
    }
    for line in &mut lines {
        line.pieces.sort_by_key(|p| p.rect.x);
    }
    lines
}

impl Model {
    pub fn piece(&self, at: Position) -> Option<&Piece> {
        self.lines.get(at.line)?.pieces.get(at.piece)
    }

    /// The word the position is on, as (first character, length) in its piece.
    fn word(&self, at: Position) -> Option<(usize, usize)> {
        self.piece(at)?.words().get(at.word).copied()
    }

    pub fn line_text(&self, at: Position) -> String {
        self.lines.get(at.line).map(Line::text).unwrap_or_default()
    }

    pub fn word_text(&self, at: Position) -> String {
        match (self.piece(at), self.word(at)) {
            (Some(piece), Some((start, length))) => piece.chars[start..start + length].iter().collect(),
            _ => String::new(),
        }
    }

    pub fn character(&self, at: Position) -> Option<char> {
        let (start, length) = self.word(at)?;
        self.piece(at)?.chars.get(start + at.character).copied().filter(|_| at.character < length)
    }

    /// How many characters of its piece are before the position.
    pub fn offset_in_piece(&self, at: Position) -> Option<i32> {
        Some((self.word(at)?.0 + at.character) as i32)
    }

    /// Where the position is in the text of its object, when it is in text.
    pub fn text_offset(&self, at: Position) -> Option<i32> {
        match self.piece(at)?.kind {
            Kind::Text { start, .. } => Some(start + self.offset_in_piece(at)?),
            _ => None,
        }
    }

    /// Where the character of the position is in the window, as well as the
    /// piece tells: its share of the piece's rectangle.
    pub fn character_rect(&self, at: Position) -> Option<Rect> {
        let piece = self.piece(at)?;
        let index = (self.word(at)?.0 + at.character) as i64;
        let (count, width) = (piece.chars.len().max(1) as i64, i64::from(piece.rect.width));
        Some(Rect::new(piece.rect.x + (width * index / count) as i32, piece.rect.y, ((width / count) as i32).max(1), piece.rect.height))
    }

    /// True when the position names a line, a piece and a word of the picture.
    pub fn holds(&self, at: Position) -> bool {
        self.word(at).is_some_and(|(_, length)| at.character < length.max(1))
    }

    fn last_piece(&self, line: usize) -> usize {
        self.lines.get(line).map_or(0, |l| l.pieces.len().saturating_sub(1))
    }

    /// The last word of the piece the position is in, and its last character.
    fn at_end_of_piece(&self, mut at: Position) -> Position {
        let words = self.piece(at).map(Piece::words).unwrap_or_default();
        at.word = words.len().saturating_sub(1);
        at.character = words.last().map_or(0, |(_, length)| length.saturating_sub(1));
        at
    }

    pub fn home(&self) -> Position {
        Position::default()
    }

    /// The last character of the last line.
    pub fn end(&self) -> Position {
        let line = self.lines.len().saturating_sub(1);
        self.at_end_of_piece(Position { line, piece: self.last_piece(line), ..Default::default() })
    }

    /// The last character of the last line that has text: the bottom of what
    /// a terminal shows, whose rows below the prompt are empty.
    pub fn end_of_text(&self) -> Position {
        let written = |line: &usize| !self.line_text(Position { line: *line, ..Default::default() }).trim().is_empty();
        match (0..self.lines.len()).rev().find(written) {
            Some(line) => self.line_end(Position { line, ..Default::default() }),
            None => self.end(),
        }
    }

    /// The last character of the line the position is on.
    pub fn line_end(&self, at: Position) -> Position {
        self.at_end_of_piece(Position { line: at.line, piece: self.last_piece(at.line), ..Default::default() })
    }

    pub fn previous_line(&self, at: Position) -> Option<Position> {
        (at.line > 0).then(|| Position { line: at.line - 1, ..Default::default() })
    }

    pub fn next_line(&self, at: Position) -> Option<Position> {
        (at.line + 1 < self.lines.len()).then(|| Position { line: at.line + 1, ..Default::default() })
    }

    fn previous_piece(&self, at: Position) -> Option<Position> {
        if at.piece > 0 {
            return Some(Position { line: at.line, piece: at.piece - 1, ..Default::default() });
        }
        let line = at.line.checked_sub(1)?;
        Some(Position { line, piece: self.last_piece(line), ..Default::default() })
    }

    fn next_piece(&self, at: Position) -> Option<Position> {
        if at.piece < self.last_piece(at.line) {
            return Some(Position { line: at.line, piece: at.piece + 1, ..Default::default() });
        }
        self.next_line(at)
    }

    /// The word before: the last word of the piece before when the position
    /// is on the first word of its piece, across lines.
    pub fn previous_word(&self, at: Position) -> Option<Position> {
        if at.word > 0 {
            return Some(Position { word: at.word - 1, character: 0, ..at });
        }
        let before = self.at_end_of_piece(self.previous_piece(at)?);
        Some(Position { character: 0, ..before })
    }

    pub fn next_word(&self, at: Position) -> Option<Position> {
        if at.word + 1 < self.piece(at)?.words().len() {
            return Some(Position { word: at.word + 1, character: 0, ..at });
        }
        self.next_piece(at)
    }

    pub fn previous_character(&self, at: Position) -> Option<Position> {
        if at.character > 0 {
            return Some(Position { character: at.character - 1, ..at });
        }
        let word = self.previous_word(at)?;
        Some(Position { character: self.word(word).map_or(0, |(_, length)| length.saturating_sub(1)), ..word })
    }

    pub fn next_character(&self, at: Position) -> Option<Position> {
        if at.character + 1 < self.word(at)?.1 {
            return Some(Position { character: at.character + 1, ..at });
        }
        self.next_word(at)
    }

    /// The character of the line above (or below) that is over (or under)
    /// the one the position is on: the first whose right edge reaches the
    /// middle of it, and the last of the line when none does.
    pub fn vertically(&self, at: Position, down: bool) -> Option<Position> {
        let from = self.character_rect(at)?;
        let target = from.x + from.width / 2;
        let mut to = if down { self.next_line(at)? } else { self.previous_line(at)? };
        while self.character_rect(to).is_some_and(|r| r.right() < target) {
            match self.next_character(to).filter(|next| next.line == to.line) {
                Some(next) => to = next,
                None => break,
            }
        }
        Some(to)
    }

    /// The pieces of `node`, from the top.
    fn places_of(&self, node: &NodeId) -> Vec<Position> {
        let all = self.lines.iter().enumerate().flat_map(|(line, l)| l.pieces.iter().enumerate().map(move |(piece, p)| (line, piece, p)));
        all.filter(|(_, _, p)| &p.node == node).map(|(line, piece, _)| Position { line, piece, ..Default::default() }).collect()
    }

    /// The position of a character of the text of `node`, when the picture
    /// shows that character: wherever its line is now.
    pub fn showing(&self, node: &NodeId, offset: i32) -> Option<Position> {
        let holding = self.places_of(node).into_iter().find(|at| self.piece(*at).is_some_and(|p| p.holds(offset)))?;
        Some(self.at_caret(&[holding], Some(offset)))
    }

    /// The position in a piece of `node`: the word its caret is in when it
    /// has one, its first piece otherwise. An object that shows nothing
    /// itself is looked for through what it is inside of, and then through
    /// what is inside it.
    pub fn locate(&self, node: &NodeId, caret: Option<i32>) -> Option<Position> {
        let own = self.places_of(node);
        if !own.is_empty() {
            return Some(self.at_caret(&own, caret));
        }
        let mut above = self.parents.get(node);
        for _ in 0..MAX_ANCESTORS {
            let Some(parent) = above else { break };
            if let Some(first) = self.places_of(parent).first() {
                return Some(*first);
            }
            above = self.parents.get(parent);
        }
        let inside = |piece: &Piece| {
            let mut above = self.parents.get(&piece.node);
            (0..MAX_ANCESTORS).any(|_| match above {
                Some(parent) if parent == node => true,
                Some(parent) => {
                    above = self.parents.get(parent);
                    false
                }
                None => false,
            })
        };
        let all = self.lines.iter().enumerate().flat_map(|(line, l)| l.pieces.iter().enumerate().map(move |(piece, p)| (line, piece, p)));
        all.filter(|(_, _, p)| inside(p)).map(|(line, piece, _)| Position { line, piece, ..Default::default() }).next()
    }

    /// Of the pieces of one object, the one its caret is in, at the word and
    /// the character of the caret. A caret after all of them is in the last.
    fn at_caret(&self, places: &[Position], caret: Option<i32>) -> Position {
        let Some(caret) = caret else { return places[0] };
        let text = |at: &&Position| self.piece(**at).is_some_and(|p| matches!(p.kind, Kind::Text { .. }));
        let holding = places.iter().filter(text).find(|at| self.piece(**at).is_some_and(|p| p.holds(caret)));
        let Some(at) = holding.or_else(|| places.iter().rfind(text)).copied() else { return places[0] };
        let Some(piece) = self.piece(at) else { return at };
        let Kind::Text { start, .. } = piece.kind else { return at };
        let offset = (caret - start).max(0) as usize;
        let words = piece.words();
        match words.iter().position(|(first, length)| (*first..first + length).contains(&offset)) {
            Some(word) => Position { word, character: offset - words[word].0, ..at },
            // After the last character: its last word.
            None if offset >= piece.chars.len() => self.at_end_of_piece(at),
            None => at,
        }
    }

    /// The characters of a line as they are read, and for each the piece it
    /// is in and its place there (`None` for the space between two pieces).
    pub fn line_map(&self, line: usize) -> (Vec<char>, Vec<Option<(usize, usize)>>) {
        let (mut chars, mut places) = (Vec::new(), Vec::new());
        for (index, piece) in self.lines.get(line).map(|l| l.pieces.as_slice()).unwrap_or_default().iter().enumerate() {
            if chars.last().is_some_and(|c: &char| !c.is_whitespace()) {
                chars.push(' ');
                places.push(None);
            }
            let _ = index;
            chars.extend(piece.chars.iter());
            places.extend((0..piece.chars.len()).map(|offset| Some((index, offset))));
        }
        (chars, places)
    }

    /// The character of the picture nearest a point of the window: in the
    /// piece nearest it, first from top to bottom, then from side to side,
    /// and of two that hold it the smaller (the title of a window is as big
    /// as the window); the character at its share of the piece, as
    /// `character_rect` places characters. `None` for an empty picture.
    pub fn nearest(&self, x: i32, y: i32) -> Option<Position> {
        // How far a span is from a coordinate: nothing when it holds it.
        let away = |from: i32, to: i32, at: i32| if at < from { from - at } else if at >= to { at - to + 1 } else { 0 };
        let (line, piece) = self
            .lines
            .iter()
            .enumerate()
            .flat_map(|(l, line)| line.pieces.iter().enumerate().map(move |(p, piece)| (l, p, piece)))
            .min_by_key(|(_, _, p)| {
                let r = p.rect;
                (away(r.y, r.bottom(), y), away(r.x, r.x + r.width, x), i64::from(r.width) * i64::from(r.height))
            })
            .map(|(l, p, _)| (l, p))?;
        let p = &self.lines[line].pieces[piece];
        let count = p.chars.len().max(1);
        let share = if p.rect.width > 0 { i64::from(x - p.rect.x) * count as i64 / i64::from(p.rect.width) } else { 0 };
        let offset = usize::try_from(share.max(0)).unwrap_or(0).min(count - 1);
        Some(self.place_of(line, piece, offset))
    }

    /// Where a position is among the characters of its piece.
    fn char_index(&self, at: Position) -> usize {
        self.word(at).map_or(0, |(start, _)| start + at.character)
    }

    /// The text from one position to another, both characters included, in
    /// either order: lines end in a line break, pieces of a line are apart
    /// as the line reads (NVDA's select then copy of its review cursor).
    pub fn text_between(&self, a: Position, b: Position) -> String {
        if self.lines.is_empty() {
            return String::new();
        }
        let key = |p: Position| (p.line, p.piece, self.char_index(p));
        let (low, high) = if key(a) <= key(b) { (a, b) } else { (b, a) };
        let (low_key, high_key) = (key(low), key(high));
        let mut text = String::new();
        for (line, of_line) in self.lines.iter().enumerate().take(high.line.saturating_add(1)).skip(low.line) {
            if line > low.line {
                text.push('\n');
            }
            let mut on_line = String::new();
            for (index, piece) in of_line.pieces.iter().enumerate() {
                let first = if (line, index) == (low_key.0, low_key.1) { low_key.2 } else { 0 };
                let end = if (line, index) == (high_key.0, high_key.1) { (high_key.2 + 1).min(piece.chars.len()) } else { piece.chars.len() };
                let inside = (line, index) >= (low_key.0, low_key.1) && (line, index) <= (high_key.0, high_key.1);
                if !inside || first >= end {
                    continue;
                }
                if needs_space(&on_line) {
                    on_line.push(' ');
                }
                on_line.extend(&piece.chars[first..end]);
            }
            text.push_str(&on_line);
        }
        text
    }

    /// The position of a character of a piece: the word that holds it, and
    /// its place in that word. White space before the first word is the
    /// start of that word.
    pub fn place_of(&self, line: usize, piece: usize, offset: usize) -> Position {
        let at = Position { line, piece, ..Default::default() };
        let words = self.piece(at).map(Piece::words).unwrap_or_default();
        let word = words.iter().rposition(|(first, _)| *first <= offset).unwrap_or(0);
        let character = offset.saturating_sub(words.get(word).map_or(0, |(first, _)| *first));
        Position { word, character, ..at }
    }
}

#[cfg(test)]
#[path = "review_model_tests.rs"]
mod tests;
