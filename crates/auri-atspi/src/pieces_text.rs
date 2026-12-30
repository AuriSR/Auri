//! The text of a piece put together from the objects in it: white space
//! made regular, the objects' places kept, offsets turned from one text to
//! the other.

use super::*;

/// Nothing to read: no character, or white space only (line breaks too,
/// though a piece of nothing else is blank lines).
pub(super) fn is_blank(chars: &[char]) -> bool {
    chars.iter().all(|c| c.is_whitespace())
}

/// Pictures of a font of icons and nothing else.
pub(super) fn are_icons(chars: &[char]) -> bool {
    auri_ax::only_icons(&chars.iter().collect::<String>())
}

/// Nothing in the text of an object but pictures without a word, those of a
/// font of icons among them, and the boxes around them.
pub(super) fn only_pictures(raw: &Raw) -> bool {
    let own: Vec<char> = raw.chars.iter().copied().filter(|c| *c != OBJECT_CHAR).collect();
    (is_blank(&own) || are_icons(&own))
        && raw.inside.iter().all(|(.., role, _)| role.is_some_and(|r| r == raw::IMAGE || picture_names::takes_its_words(r)))
}

/// An object inside a piece: where its text starts and ends in the text of
/// the piece, the object, its role when that was asked while the text was
/// put together, and how many objects are inside it: they come right after it.
pub(super) type Within = (usize, usize, NodeId, Option<u32>, usize);

/// What is asked of an object inside a piece to tell it: its role, its
/// states, and where it leads.
pub(super) type Told = (AxResult<u32>, AxResult<StateSet>);

/// Text before its white space is made regular.
#[derive(Default)]
pub(super) struct Raw {
    pub(super) chars: Vec<char>,
    /// The objects inside, in the order met; one may lie inside another.
    pub(super) inside: Vec<Within>,
    /// The page lays the object out as a block: the line ends around it.
    pub(super) block: bool,
    /// Where blocks inside start and end, in order.
    pub(super) edges: Vec<usize>,
    /// A bound was reached: there is more text than this.
    pub(super) cut: bool,
    /// How each character is written, when that was asked for (see `styles`).
    pub(super) styles: Vec<Arc<styles::Written>>,
    /// The role of the object this is the text of, when it was asked.
    pub(super) role: Option<u32>,
    /// What could not be had: the application did not answer for an object
    /// of the piece, or did not say how the piece is written. The piece is
    /// not told as if it were whole.
    pub(super) failed: Option<AxError>,
    /// What the attributes of objects inside said beyond role and states,
    /// by object.
    pub(super) facts: Vec<(NodeId, inline_names::Told)>,
}

/// Make white space regular: line breaks stay, with nothing blank around
/// them, every other run is one space, none at the ends. The line that a
/// break ends may hold nothing: that is a blank line, as in NVDA's buffer.
/// One break after all of the text only ends its last line, and is left out.
/// At each of `edges`, where a block inside starts or ends, the line ends as
/// at a break, unless it holds nothing.
/// Returns the text and, for each character of the input and for its end,
/// where it is in the text.
pub(super) fn regular(raw: &[char], edges: &[usize]) -> (Vec<char>, Vec<usize>) {
    let mut out: Vec<char> = Vec::with_capacity(raw.len());
    let mut map = Vec::with_capacity(raw.len() + 1);
    // Owed before the next character that is not white space: line breaks, or a space.
    let (mut breaks, mut space) = (0, false);
    let mut edges = edges.iter().copied().peekable();
    for (at, c) in raw.iter().enumerate() {
        while edges.next_if(|edge| *edge <= at).is_some() {
            if breaks == 0 && !out.is_empty() {
                breaks = 1;
            }
        }
        if *c == '\n' {
            map.push(out.len() + breaks);
            breaks += 1;
            continue;
        }
        if c.is_whitespace() || *c == '\u{a0}' {
            map.push(out.len() + breaks);
            space = true;
            continue;
        }
        if breaks > 0 {
            out.extend(std::iter::repeat_n('\n', breaks));
        } else if space && !out.is_empty() {
            out.push(' ');
        }
        (breaks, space) = (0, false);
        map.push(out.len());
        out.push(*c);
    }
    if out.is_empty() || breaks > 1 {
        out.extend(std::iter::repeat_n('\n', breaks));
    }
    map.push(out.len());
    // What was left out at the end is at the end.
    map.iter_mut().for_each(|at| *at = (*at).min(out.len()));
    (out, map)
}

/// The text of an object with the text of the objects inside it put where
/// their placeholders are. `inner` gives, placeholder by placeholder, the
/// object behind it and its text; `more` says that the text was longer than
/// what was read of it.
pub(super) fn assemble(text: &str, more: bool, inner: impl IntoIterator<Item = (Option<NodeId>, Option<Raw>)>) -> Raw {
    let mut out = Raw { cut: more, ..Raw::default() };
    let mut next = inner.into_iter();
    for c in text.chars() {
        if out.chars.len() >= MAX_PIECE_CHARS {
            out.cut = true;
            break;
        }
        if c != OBJECT_CHAR {
            out.chars.push(c);
            continue;
        }
        match next.next() {
            Some((Some(object), Some(inner))) => {
                let start = out.chars.len();
                out.inside.push((start, start + inner.chars.len(), object, inner.role, inner.inside.len()));
                out.inside.extend(inner.inside.into_iter().map(|(a, b, o, r, n)| (a + start, b + start, o, r, n)));
                out.facts.extend(inner.facts);
                if inner.block {
                    out.edges.push(start);
                }
                out.edges.extend(inner.edges.into_iter().map(|edge| edge + start));
                out.chars.extend(inner.chars);
                if inner.block {
                    out.edges.push(out.chars.len());
                }
                out.cut |= inner.cut;
                out.failed = out.failed.take().or(inner.failed);
            }
            // An object the application does not hand out: passed over.
            Some(_) => {}
            // More objects than are looked at: the text ends here,
            // rather than going on with holes in it.
            None => {
                out.cut = true;
                break;
            }
        }
    }
    out
}

/// Where the objects inside a piece are in its text after the white space
/// was made regular: those that are left with nothing are dropped, and no
/// more are told than the reader takes.
pub(super) fn placed(inside: Vec<Within>, map: &[usize], length: usize) -> Vec<Within> {
    inside.into_iter().map(|(a, b, o, r, n)| (map[a.min(length)], map[b.min(length)], o, r, n)).filter(|(a, b, ..)| b > a).take(MAX_INLINE).collect()
}

/// The character of the text before its white space was made regular
/// (`raw`, mapped by `map`) that the character `offset` of the regular text
/// comes from; for its end (`length`), just past the last that is in the
/// text: no white space, or the break of a blank line. Where a line ends around a block inside, no character stands for
/// it: the next one.
pub(super) fn raw_index(raw: &[char], map: &[usize], offset: usize, length: usize) -> usize {
    if offset >= length {
        let kept = |r: &usize| map[*r] < length && (raw[*r] == '\n' || (!raw[*r].is_whitespace() && raw[*r] != '\u{a0}'));
        return (0..raw.len()).rev().find(kept).map_or(0, |r| r + 1);
    }
    let found = (0..raw.len()).find(|r| map[*r] == offset && !raw[*r].is_whitespace() && raw[*r] != '\u{a0}');
    let found = found.or_else(|| (0..raw.len()).find(|r| map[*r] == offset && raw[*r] == '\n'));
    found.or_else(|| (0..raw.len()).find(|r| map[*r] >= offset)).unwrap_or(raw.len())
}

/// The object whose own text holds the character `at` of the text of
/// `piece` put together (`inside`: where the objects inside it are), and
/// the offset there: past each object inside it before `at`, which its own
/// text holds as one placeholder. `deep`: the innermost object holding it;
/// otherwise `piece`, where a character inside an object is at that object's
/// placeholder.
pub(super) fn own_offset(inside: &[Within], piece: &NodeId, at: usize, deep: bool, towards_end: bool) -> (NodeId, usize) {
    // The innermost object that holds `at` (its end belongs to what is around it).
    let holder = if deep { inside.iter().enumerate().filter(|(_, (a, b, ..))| *a <= at && at < *b).min_by_key(|(_, (a, b, ..))| b - a) } else { None };
    let (start, end, object, held) = match holder {
        Some((i, (a, b, o, _, n))) => (*a, *b, o.clone(), &inside[i + 1..=i + n]),
        None => (0, usize::MAX, piece.clone(), inside),
    };
    // The objects right inside it: inside it, and inside no other object inside it.
    let within = |(a, b, ..): &&Within| *a >= start && *b <= end && !(*a == start && *b == end);
    // An object and one inside it with the same text are one stretch.
    let mut candidates: Vec<(usize, usize)> = inside.iter().filter(within).map(|(a, b, ..)| (*a, *b)).collect();
    candidates.sort_unstable();
    candidates.dedup();
    let around = |(a, b): (usize, usize)| candidates.iter().any(|(oa, ob)| *oa <= a && b <= *ob && (ob - oa) > (b - a));
    let direct: Vec<(usize, usize)> = candidates.iter().copied().filter(|c| !around(*c)).collect();
    let mut own = at - start;
    for (a, b) in &direct {
        if *b <= at {
            own -= (b - a).saturating_sub(1);
        } else if *a < at {
            // Inside it, not deep: at its placeholder, or past it for the end of a range.
            own -= at - a;
            own += usize::from(towards_end);
        }
    }
    // One right inside it that reads as nothing is a character of its text
    // too. A range that ends where one stands does not take it in.
    let mut next = 0;
    while let Some((a, b, _, _, n)) = held.get(next) {
        own += usize::from(a == b && (*a < at || (*a == at && !towards_end)));
        next += 1 + n;
    }
    (object, own)
}

/// What is told of the objects inside a piece, from what was asked of each
/// (`told`, in the same order). An object the application no longer has is
/// left out; one it did not answer for leaves the piece unanswered: told
/// without it, the piece would say less than is there.
pub(super) fn inline_of(placed: Vec<Within>, told: Vec<Told>) -> AxResult<Vec<Inline>> {
    let mut out = Vec::with_capacity(placed.len());
    for ((start, end, node, ..), (role, states)) in placed.into_iter().zip(told) {
        let errors = [role.as_ref().err(), states.as_ref().err()];
        if errors.into_iter().flatten().any(|e| matches!(e, AxError::Unresponsive)) {
            return Err(AxError::Unresponsive);
        }
        let (Ok(role), Ok(states)) = (role, states) else { continue };
        let role = Role::from_atspi(role, states.contains(State::Editable)).with_states(states);
        out.push(Inline { start, end, node, role, states: states.normalized(role), current: None, details: None, description: None, math: None, level: None });
    }
    Ok(out)
}
