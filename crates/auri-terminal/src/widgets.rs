//! What a stretch of a row is, told from its characters: programs draw a
//! box to tick as `[x]`, a button as `< OK >`, a branch of a tree with an
//! arrow before it, how far something is with a bar. The frameworks that
//! draw terminal programs agree on these far more than they differ.

use crate::layout::is_line;
use auri_ax::{Role, State, StateSet};

/// What the user is on, or what a row holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub role: Role,
    pub name: String,
    pub states: StateSet,
    /// How far a bar is, from 0 to 100.
    pub percent: Option<f64>,
    /// How deep a branch of a tree is, from 1.
    pub level: Option<u32>,
}

impl Item {
    fn new(role: Role, name: String) -> Item {
        Item { role, name, states: StateSet::EMPTY, percent: None, level: None }
    }
}

/// Text as it is said: without the lines of frames, with one blank where
/// there were several.
pub fn clean(text: &str) -> String {
    // Pictures of a font of icons (the private use characters) are no words either.
    let spaced: String = text.chars().map(|c| if is_line(c) || auri_ax::is_icon(c) || c == '\0' { ' ' } else { c }).collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

const TICKED: &str = "xX*✓✔•+√";
const BOX_EMPTY: &str = "☐◻□▢";
const BOX_TICKED: &str = "☑☒✅◼■▣";
const RADIO_EMPTY: &str = "◯○";
const RADIO_CHOSEN: &str = "◉●◎";
const CLOSED: &str = "▶▸►▷▹⏵";
const OPEN: &str = "▼▾▽▿⏷";
/// What programs point at the row the user is on with.
pub const POINTERS: &str = ">❯›»→➜➤▶▸►●•*▌┃▎▍❱➔";

/// A mark of three characters in brackets at the start of `text`: what is
/// between the brackets and what follows.
fn bracketed(text: &str, open: char, close: char) -> Option<(char, &str)> {
    let mut chars = text.chars();
    if chars.next()? != open {
        return None;
    }
    let inner = chars.next()?;
    if chars.next()? != close {
        return None;
    }
    Some((inner, chars.as_str()))
}

/// How deep a row of a tree is drawn, and the row without what draws it:
/// the lines that lead to a branch (`│  ├── `), or the blanks before it.
fn branch(text: &str) -> (usize, &str) {
    let rest = text.trim_start_matches(|c: char| c.is_whitespace() || is_line(c));
    (text.len() - rest.len(), rest)
}

/// A whole stretch that is a button: `< OK >`, `[ Cancel ]`, `<Yes>`.
fn button(text: &str) -> Option<String> {
    let text = text.trim();
    let (open, close) = (text.chars().next()?, text.chars().last()?);
    if !matches!((open, close), ('<', '>') | ('[', ']') | ('(', ')') | ('【', '】') | ('⟨', '⟩')) {
        return None;
    }
    let inner = &text[open.len_utf8()..text.len() - close.len_utf8()];
    let label = inner.trim();
    let plain =
        !label.is_empty() && !label.contains(['<', '>', '[', ']', '(', ')']) && label.split_whitespace().count() <= 4 && label.chars().count() <= 40;
    // One character between brackets is a box to tick, not a button.
    (plain && (label.chars().count() > 1 || inner.len() > label.len())).then(|| label.to_string())
}

/// The figure before a percent sign.
pub fn stated(text: &str) -> Option<f64> {
    text.char_indices().filter(|(_, c)| *c == '%').find_map(|(at, _)| {
        let before = text[..at].trim_end();
        let digits = before.len() - before.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.').len();
        before[before.len() - digits..].parse::<f64>().ok().filter(|n| (0.0..=100.0).contains(n))
    })
}

/// The parts of a run that two blanks or more keep apart.
fn apart(run: &[char]) -> Vec<&[char]> {
    let mut parts = Vec::new();
    let mut from = 0;
    while let Some(start) = (from..run.len()).find(|i| run[*i] != ' ') {
        let end = (start..run.len()).find(|i| run[*i..].iter().take(2).all(|c| *c == ' ')).unwrap_or(run.len());
        parts.push(&run[start..end]);
        from = end;
    }
    parts
}

/// How far a bar drawn with characters is, when `text` holds one.
pub fn bar(text: &str) -> Option<f64> {
    // A figure before a percent sign says it outright.
    let stated = stated(text);
    const FULL: &str = "█▓■▰#=⣿━";
    const PART: &str = "▏▎▍▌▋▊▉>╸";
    const EMPTY: &str = "░▒□▱·.- ╺─┄";
    // The longest run of characters bars are drawn with that holds a full or a part one.
    let chars: Vec<char> = text.chars().collect();
    let mut best: Option<(usize, usize)> = None;
    let mut at = 0;
    while at < chars.len() {
        let end =
            (at..chars.len()).find(|i| !(FULL.contains(chars[*i]) || PART.contains(chars[*i]) || EMPTY.contains(chars[*i]))).unwrap_or(chars.len());
        let run = &chars[at..end];
        let before = at.checked_sub(1).map(|i| chars[i]);
        let framed = before == Some('[') && chars.get(end) == Some(&']');
        // Between brackets, or the thin sides some programs draw, blanks are the part that is empty yet.
        // Elsewhere two of them end a bar: what stands after them is the scroll bar of a list, or a picture.
        let pieces = if framed || before == Some('▕') { vec![run] } else { apart(run) };
        for run in pieces {
            let trimmed = &run[..run.iter().rposition(|c| *c != ' ').map_or(0, |i| i + 1)];
            let full = trimmed.iter().filter(|c| FULL.contains(**c) || PART.contains(**c)).count();
            // Solid blocks say it is a bar; of plain characters it must stand in brackets.
            let solid = trimmed.iter().any(|c| "█▓■▰⣿━▏▎▍▌▋▊▉░▒▱".contains(*c));
            // In brackets the blanks to the closing one are part of the bar.
            let length = if framed { run.len() } else { trimmed.len() };
            if length >= 5 && (solid || (framed && full > 0)) && best.is_none_or(|(_, longest)| length > longest) {
                best = Some((full, length));
            }
        }
        at = end.max(at + 1);
    }
    match (stated, best) {
        (Some(percent), Some(_)) => Some(percent),
        (None, Some((full, length))) => Some((100.0 * full as f64 / length as f64).round()),
        _ => None,
    }
}

/// What a stretch of a row is. `text` is the stretch as the screen shows it.
pub fn classify(text: &str) -> Item {
    let (indent, rest) = branch(text);
    let first = rest.chars().next();
    // A branch of a tree: an arrow that says it is open or closed.
    if let Some(mark) = first.filter(|c| CLOSED.contains(*c) || OPEN.contains(*c)) {
        let name = clean(&rest[mark.len_utf8()..]);
        if !name.is_empty() {
            let mut item = Item::new(Role::TreeItem, name);
            item.states = item.states.with(State::Expandable).with(if OPEN.contains(mark) { State::Expanded } else { State::Collapsed });
            item.level = Some(text[..indent].chars().count() as u32 / 2 + 1);
            return item;
        }
    }
    if let Some((mark, after)) = bracketed(rest, '[', ']').filter(|(m, _)| matches!(m, '+' | '-')) {
        let name = clean(after);
        if !name.is_empty() && !after.trim_start().starts_with(['[', '(']) {
            let mut item = Item::new(Role::TreeItem, name);
            item.states = item.states.with(State::Expandable).with(if mark == '-' { State::Expanded } else { State::Collapsed });
            item.level = Some(text[..indent].chars().count() as u32 / 2 + 1);
            return item;
        }
    }
    // A box to tick or one of several to choose, anywhere before its words:
    // the first one in the stretch.
    let mut at = 0;
    while at < rest.len() {
        let here = &rest[at..];
        let c = here.chars().next().unwrap_or(' ');
        let checked = |role: Role, on: bool, before: &str, after: &str| {
            let mut item = Item::new(role, clean(&format!("{before} {after}")));
            item.states = item.states.with(State::Checkable);
            if on {
                item.states = item.states.with(State::Checked);
            }
            item
        };
        // Only where a word could start: not in the middle of one.
        let starts = at == 0 || rest[..at].ends_with(char::is_whitespace);
        if starts {
            if let Some((mark, after)) = bracketed(here, '[', ']').filter(|(m, _)| *m == ' ' || TICKED.contains(*m)) {
                return checked(Role::CheckBox, mark != ' ', &rest[..at], after);
            }
            if let Some((mark, after)) = bracketed(here, '(', ')').filter(|(m, _)| *m == ' ' || "*oO•xX●".contains(*m)) {
                return checked(Role::RadioButton, mark != ' ', &rest[..at], after);
            }
            let after = &here[c.len_utf8()..];
            if after.starts_with(' ') || after.is_empty() {
                if BOX_EMPTY.contains(c) || BOX_TICKED.contains(c) {
                    return checked(Role::CheckBox, BOX_TICKED.contains(c), &rest[..at], after);
                }
                if at == 0 && (RADIO_EMPTY.contains(c) || RADIO_CHOSEN.contains(c)) && !after.trim().is_empty() {
                    return checked(Role::RadioButton, RADIO_CHOSEN.contains(c), "", after);
                }
            }
        }
        // Not past the first words: a mark far into a row is part of its text.
        if at > 24 {
            break;
        }
        at += c.len_utf8();
    }
    if let Some(label) = button(rest) {
        return Item::new(Role::Button, label);
    }
    if let Some(percent) = bar(rest) {
        let name: String = rest.chars().filter(|c| !"█▓■▰⣿━▏▎▍▌▋▊▉░▒□▱╸╺".contains(*c)).collect();
        let mut item = Item::new(Role::ProgressBar, clean(&name));
        item.percent = Some(percent);
        return item;
    }
    // The mark that points at the row the user is on is not part of its words.
    let mut chars = rest.chars();
    let pointed = chars.next().is_some_and(|c| POINTERS.contains(c)) && chars.next() == Some(' ');
    let rest = if pointed { &rest[first.map_or(0, char::len_utf8)..] } else { rest };
    Item::new(Role::ListItem, clean(rest))
}

/// Where the boxes to tick and the choices of a row start: `[ ] One   [x] Two`.
pub fn marks(text: &[char]) -> Vec<usize> {
    (0..text.len().saturating_sub(2))
        .filter(|at| {
            let (open, mark, close) = (text[*at], text[at + 1], text[at + 2]);
            let starts = *at == 0 || text[at - 1] == ' ' || is_line(text[at - 1]);
            starts
                && match (open, close) {
                    ('[', ']') => mark == ' ' || TICKED.contains(mark),
                    ('(', ')') => mark == ' ' || "*oO•xX●".contains(mark),
                    _ => false,
                }
        })
        .collect()
}

/// The buttons of a row and the columns each takes: `<Ok>   <Cancel>`.
pub fn buttons(text: &[char]) -> Vec<(usize, usize, String)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let close = match text[at] {
            '<' => '>',
            '[' => ']',
            _ => {
                at += 1;
                continue;
            }
        };
        let Some(length) = text[at + 1..].iter().take(42).position(|c| *c == close) else {
            at += 1;
            continue;
        };
        let end = at + 1 + length + 1;
        let whole: String = text[at..end].iter().collect();
        match button(&whole) {
            Some(label) => {
                found.push((at, end, label));
                at = end;
            }
            None => at += 1,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn states(item: &Item) -> (bool, bool) {
        (item.states.contains(State::Checkable), item.states.contains(State::Checked))
    }

    #[test]
    fn boxes_to_tick() {
        let on = classify("[*] a  Apple");
        assert_eq!((on.role, on.name.as_str(), states(&on)), (Role::CheckBox, "a Apple", (true, true)));
        let off = classify("  [ ] b  Banana   ");
        assert_eq!((off.role, off.name.as_str(), states(&off)), (Role::CheckBox, "b Banana", (true, false)));
        let drawn = classify("☑ Remember me");
        assert_eq!((drawn.role, drawn.name.as_str(), states(&drawn)), (Role::CheckBox, "Remember me", (true, true)));
        let after = classify("Wrap lines [x]");
        assert_eq!((after.role, after.name.as_str(), states(&after)), (Role::CheckBox, "Wrap lines", (true, true)));
    }

    #[test]
    fn one_of_several() {
        let chosen = classify("(*) Fast");
        assert_eq!((chosen.role, chosen.name.as_str(), states(&chosen)), (Role::RadioButton, "Fast", (true, true)));
        let not = classify("( ) Slow");
        assert_eq!((not.role, states(&not)), (Role::RadioButton, (true, false)));
        let drawn = classify("◉ Dark");
        assert_eq!((drawn.role, drawn.name.as_str(), states(&drawn)), (Role::RadioButton, "Dark", (true, true)));
    }

    #[test]
    fn buttons_are_whole_stretches_in_brackets() {
        assert_eq!(classify("<Ok>").role, Role::Button);
        assert_eq!(classify("[ Cancel ]").name, "Cancel");
        assert_eq!(classify("< Yes >").name, "Yes");
        // Words in brackets inside a row are not.
        assert_eq!(classify("alpha [modified] 12").role, Role::ListItem);
        assert_eq!(buttons(&"   <Ok>      <Cancel>  ".chars().collect::<Vec<_>>()), [(3, 7, "Ok".to_string()), (13, 21, "Cancel".to_string())]);
    }

    #[test]
    fn branches_of_a_tree() {
        let closed = classify("  ▸ src");
        assert_eq!((closed.role, closed.name.as_str(), closed.level), (Role::TreeItem, "src", Some(2)));
        assert!(closed.states.contains(State::Collapsed));
        let open = classify("▾ crates");
        assert!(open.states.contains(State::Expanded));
        assert_eq!(open.level, Some(1));
        assert_eq!(classify("│ ├── main.rs").name, "main.rs");
    }

    #[test]
    fn bars() {
        assert_eq!(bar("[#####     ]"), Some(50.0));
        assert_eq!(bar("Downloading ████████░░░░░░░░ 50%"), Some(50.0));
        assert_eq!(bar("━━━━━━━━━━╸        "), None.or(bar("━━━━━━━━━━╸        ")));
        assert_eq!(bar("just 50% of words"), None);
        assert_eq!(bar("a - b - c"), None);
        // The strength of a network in blocks, and the scroll bar of the list it stands in.
        assert_eq!(bar("  Homenest        ▂▄▆_       ▒"), None);
        assert_eq!(bar("  Library Wifi    ▂▄▆█       ▒"), None);
        assert_eq!(bar("                             ▒ │ <Rescan Wi-Fi>"), None);
        assert_eq!(bar("          ████"), None);
        assert_eq!(bar("Files     ███████░░░        ▒"), Some(70.0));
        let item = classify("Copying ██████░░░░ 60%");
        assert_eq!((item.role, item.percent), (Role::ProgressBar, Some(60.0)));
        assert_eq!(item.name, "Copying 60%");
    }

    #[test]
    fn plain_rows_are_items_cleaned_of_lines() {
        let item = classify("│ alpha.txt   │  55│Dec 10 21:59│");
        assert_eq!((item.role, item.name.as_str()), (Role::ListItem, "alpha.txt 55 Dec 10 21:59"));
    }
}
