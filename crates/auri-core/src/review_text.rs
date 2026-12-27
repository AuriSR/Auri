//! The text of one object as pieces for flat review.
//!
//! Text that says where its lines are is asked line by line, and the lines
//! inside what is visible become pieces with their own rectangles. Text that
//! does not say (two toolkits, for some of their text) is read once and cut
//! at its line breaks: its lines follow one another in the rectangle of the
//! object. A field of one line is one piece in the rectangle of the field,
//! as Orca takes it.

use super::build::{soft, Found, Reading};
use super::model::{Kind, Piece};
use auri_ax::{AxError, AxResult, Outline, Provider, Rect, Role, State, TextSpan, TextState, TextUnit, OBJECT_CHAR};
use auri_text::{classify, Content};

/// Lines of one object's text that are looked at.
const MAX_LINES: usize = 400;
/// Characters of one piece.
const MAX_PIECE_CHARS: usize = 2000;
/// Characters read of a text that does not say where its lines are: the end
/// of it for a terminal (what the core's terminal support reads of one), the
/// start of it for anything else.
const MAX_UNPLACED_TEXT: i32 = 40_000;

/// What the text of an object gives.
pub(super) enum Lines {
    /// No text that may be read.
    None,
    /// Text that does not say where its lines are, with what it said of
    /// itself when it was asked: its length is not asked for a second time.
    Unplaced(TextState),
    Placed(Vec<Piece>),
}

/// A piece of text: `chars` are the characters `start..end` of the object, without the line break at their end.
fn text_piece(o: &Outline, start: i32, end: i32, chars: &[char], rect: Rect, row: u32, exact: bool) -> Piece {
    Piece {
        node: o.node.clone(),
        role: o.role,
        kind: Kind::Text { start, end },
        chars: chars.iter().take(MAX_PIECE_CHARS).copied().collect(),
        rect,
        row,
        exact,
    }
}

fn without_break(chars: &[char]) -> &[char] {
    let end = chars.iter().rposition(|c| !matches!(c, '\n' | '\r')).map_or(0, |i| i + 1);
    &chars[..end]
}

/// True for a field that hides what is typed into it, whatever it says it is.
fn hides(o: &Outline, text: &str) -> bool {
    o.states.contains(State::Editable) && matches!(classify(text, false), Content::Masked(_))
}

/// The lines of an object's text that are inside what is visible of it, each
/// where the application says it is. `Unplaced` when the application does
/// not say, or does not get past the first line.
pub(super) async fn visible_lines<P: Provider>(reading: &mut Reading<'_, P>, found: &Found) -> Result<Lines, AxError> {
    let (o, provider) = (&found.outline, reading.provider);
    let Some(state) = soft(provider.text_state(&o.node).await)? else { return Ok(Lines::None) };
    if state.length <= 0 {
        return Ok(Lines::None);
    }
    let shown = o.rect.and_then(|r| r.intersection(&found.clip));
    let Some(visible) = shown.or_else(|| o.rect.is_none().then_some(found.clip)) else { return Ok(Lines::None) };
    if o.states.contains(State::Editable) && !o.states.contains(State::MultiLine) && o.role != Role::Terminal {
        // A field of one line: all of it, where the field is.
        let (Some(rect), Some(text)) = (shown, soft(provider.text_range(&o.node, 0, state.length.min(MAX_PIECE_CHARS as i32)).await)?) else {
            return Ok(Lines::None);
        };
        if hides(o, &text) {
            return Ok(Lines::None);
        }
        let chars: Vec<char> = text.chars().collect();
        return Ok(Lines::Placed(vec![text_piece(o, 0, state.length, without_break(&chars), rect, 0, false)]));
    }
    let (mut pieces, mut offset, mut row, mut jumped) = (Vec::new(), 0i32, 0u32, false);
    // The line after the one at hand, when it was asked for already: where it was asked for, and the answer.
    let mut ahead: Option<(i32, AxResult<TextSpan>)> = None;
    while offset < state.length {
        if row as usize >= MAX_LINES || reading.late() {
            reading.partial = true;
            break;
        }
        let line = match ahead.take() {
            Some((at, line)) if at == offset => line,
            _ => provider.text_unit(&o.node, offset, TextUnit::Line).await,
        };
        let Some(line) = soft(line)? else { return Ok(Lines::Unplaced(state)) };
        if line.end <= offset {
            return Ok(Lines::Unplaced(state));
        }
        let extents = provider.range_extents(&o.node, line.start, line.end);
        // Where a line is and what the next line says do not wait for one
        // another: they are asked together, and a line is one round trip to
        // the application and not two. Not at the first line, whose place
        // says whether the lines are asked for at all, and not where no line
        // follows that is looked at.
        let follows = row > 0 && (row as usize + 1) < MAX_LINES && line.end < state.length;
        let place = if follows {
            let (place, next) = tokio::join!(extents, provider.text_unit(&o.node, line.end, TextUnit::Line));
            ahead = Some((line.end, next));
            place
        } else {
            extents.await
        };
        let place = soft(place)?.filter(|r| r.height > 0 && r.width >= 0);
        (offset, row) = (line.end, row + 1);
        let Some(place) = place else {
            if row == 1 {
                return Ok(Lines::Unplaced(state));
            }
            continue;
        };
        // An empty line has a height and no width.
        let place = Rect { width: place.width.max(1), ..place };
        if place.bottom() <= visible.y {
            // Above what is visible: go to what is at the top of it, once.
            if !std::mem::replace(&mut jumped, true) {
                let top = soft(provider.offset_at_point(&o.node, visible.x + 1, visible.y + 1).await)?;
                offset = top.filter(|at| *at > offset && *at < state.length).unwrap_or(offset);
            }
            continue;
        }
        if place.y >= visible.bottom() {
            break;
        }
        let chars: Vec<char> = line.text.chars().collect();
        let chars = without_break(&chars);
        if !chars.contains(&OBJECT_CHAR) {
            pieces.extend(place.intersection(&visible).map(|rect| text_piece(o, line.start, line.end, chars, rect, row, true)));
            continue;
        }
        // Objects stand in the line: the runs of text between them are pieces of their own.
        let mut from = 0;
        while from < chars.len() {
            let Some(first) = chars[from..].iter().position(|c| *c != OBJECT_CHAR).map(|i| from + i) else { break };
            let end = chars[first..].iter().position(|c| *c == OBJECT_CHAR).map_or(chars.len(), |i| first + i);
            let (start_offset, end_offset) = (line.start + first as i32, line.start + end as i32);
            let run = soft(provider.range_extents(&o.node, start_offset, end_offset).await)?.filter(Rect::has_area).unwrap_or(place);
            pieces.extend(run.intersection(&visible).map(|rect| text_piece(o, start_offset, end_offset, &chars[first..end], rect, row, true)));
            from = end;
        }
    }
    Ok(Lines::Placed(pieces))
}

/// The text of an object cut at its line breaks, the lines one under the
/// other in the rectangle of the object: for text that does not say where
/// its lines are. `state` is what the text said of itself when its lines
/// were asked for.
pub(super) async fn lines_by_break<P: Provider>(reading: &mut Reading<'_, P>, found: &Found, state: TextState) -> Result<Lines, AxError> {
    let (o, provider) = (&found.outline, reading.provider);
    let Some(rect) = o.rect.and_then(|r| r.intersection(&found.clip)) else { return Ok(Lines::None) };
    let terminal = o.role == Role::Terminal;
    let start = if terminal { (state.length - MAX_UNPLACED_TEXT).max(0) } else { 0 };
    let end = state.length.min(start.saturating_add(MAX_UNPLACED_TEXT));
    reading.partial |= end < state.length;
    let Some(text) = soft(provider.text_range(&o.node, start, end).await)? else { return Ok(Lines::None) };
    if text.is_empty() || hides(o, &text) {
        return Ok(Lines::None);
    }
    let chars: Vec<char> = text.chars().collect();
    // Each line as its place in the text, with its line break.
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut from = 0;
    while from < chars.len() {
        let end = chars[from..].iter().position(|c| *c == '\n').map_or(chars.len(), |i| from + i + 1);
        lines.push((from, end));
        from = end;
    }
    if lines.len() > MAX_LINES {
        // A terminal writes at its end; anything else is read from its start.
        if terminal {
            lines.drain(..lines.len() - MAX_LINES);
        } else {
            lines.truncate(MAX_LINES);
            reading.partial = true;
        }
    }
    let count = lines.len() as i64;
    let band = ((i64::from(rect.height) / count.max(1)) as i32).max(1);
    let pieces = lines.iter().enumerate().map(|(i, (from, to))| {
        let place = Rect::new(rect.x, rect.y + (i64::from(rect.height) * i as i64 / count.max(1)) as i32, rect.width, band);
        text_piece(o, start + *from as i32, start + *to as i32, without_break(&chars[*from..*to]), place, i as u32, false)
    });
    Ok(Lines::Placed(pieces.collect()))
}
