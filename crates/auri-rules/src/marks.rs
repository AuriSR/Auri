//! Marks in the words of what is said: how a part of them is spoken.
//!
//! NVDA's speech is a sequence of words and commands (a change of the
//! pitch around a capital that is spelled, a beep, the end of an
//! utterance between two characters). Auri's words are text all the way
//! from where they are made to where they are spoken, joined and put into
//! sentences on the way; so its commands travel in the text, as marks.
//! They are characters Unicode keeps for a program's own use and that no
//! text holds (its noncharacters), and they are taken out, and made what
//! they stand for, where the words are handed to speech
//! ([`crate::Spoken::unmarked`]). Whatever shows the words instead takes
//! them out with [`unmarked`].

use crate::Spoken;
use std::ops::Range;

/// What follows is spoken with the pitch changed, by what the next character says; up to [`END`].
const PITCH: char = '\u{fdd0}';
const END: char = '\u{fdd1}';
/// A beep is played as speech comes here.
const BEEP: char = '\u{fdd2}';
/// What follows is spoken apart from what is before it, as an utterance of its own.
const APART: char = '\u{fdd3}';
/// The characters a change of the pitch is written with: one for each of -128 to 127.
const CHANGES: u32 = 0x2800;

/// `text`, spoken with the pitch of the voice changed by `change` of NVDA's
/// scale of 0 to 100 (its `PitchCommand`); as it is where nothing changes.
pub fn pitched(text: &str, change: i8) -> String {
    match char::from_u32(CHANGES + u32::from(change as u8)) {
        Some(written) if change != 0 && !text.is_empty() => format!("{PITCH}{written}{text}{END}"),
        _ => text.to_string(),
    }
}

/// A beep played as speech comes to where this is written (NVDA's `BeepCommand` for a capital).
pub fn beep() -> char {
    BEEP
}

/// What sets the words after it apart from those before it, each an
/// utterance of its own (NVDA's `EndUtteranceCommand` between two
/// characters that are spelled).
pub fn apart() -> char {
    APART
}

/// `text` without its marks, as it is shown: a part set apart comes after a space.
pub fn unmarked(text: &str) -> String {
    if !text.contains([PITCH, END, BEEP, APART]) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            PITCH => {
                chars.next();
            }
            END | BEEP => {}
            APART => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// What the marks of a text come to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// The text without them; a part set apart comes after two spaces, as a pause is written.
    pub text: String,
    pub pitches: Vec<(Range<usize>, i8)>,
    pub beeps: Vec<usize>,
    /// Where a part set apart starts.
    pub breaks: Vec<usize>,
    /// What was taken out or put in: where in the text as it was, how many
    /// bytes were there, and how many are there now.
    changed: Vec<(usize, usize, usize)>,
}

impl Taken {
    /// Where a place of the text as it was is in the text now.
    pub fn at(&self, old: usize) -> usize {
        let (mut taken, mut put) = (0, 0);
        for (at, was, is) in &self.changed {
            if *at >= old {
                break;
            }
            taken += was;
            put += is;
        }
        (old + put).saturating_sub(taken)
    }
}

/// The marks of `text` taken out of it. A change of the pitch that does
/// not end runs to the end of the text.
pub fn take(text: &str) -> Taken {
    let mut taken = Taken::default();
    if !text.contains([PITCH, END, BEEP, APART]) {
        taken.text = text.to_string();
        return taken;
    }
    let mut open: Vec<(usize, i8)> = Vec::new();
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            PITCH => {
                let value = chars.next();
                let change = value.map_or(0, |(_, v)| (v as u32).wrapping_sub(CHANGES) as u8 as i8);
                taken.changed.push((at, PITCH.len_utf8() + value.map_or(0, |(_, v)| v.len_utf8()), 0));
                open.push((taken.text.len(), change));
            }
            END => {
                taken.changed.push((at, END.len_utf8(), 0));
                if let Some((start, change)) = open.pop() {
                    if start < taken.text.len() && change != 0 {
                        taken.pitches.push((start..taken.text.len(), change));
                    }
                }
            }
            BEEP => {
                taken.changed.push((at, BEEP.len_utf8(), 0));
                taken.beeps.push(taken.text.len());
            }
            APART => {
                taken.changed.push((at, APART.len_utf8(), 2));
                taken.text.push_str("  ");
                taken.breaks.push(taken.text.len());
            }
            c => taken.text.push(c),
        }
    }
    for (start, change) in open {
        if start < taken.text.len() && change != 0 {
            taken.pitches.push((start..taken.text.len(), change));
        }
    }
    taken.pitches.sort_by_key(|(r, _)| r.start);
    taken
}

impl Spoken {
    /// What is said with the marks of its text taken out of it and made
    /// what they stand for: the stretches of another pitch, the beeps, and
    /// the parts set apart. The second is where a place of the text as it
    /// was is now (for what else points into the text).
    pub fn unmarked(self) -> (Spoken, Taken) {
        let taken = take(&self.text);
        let mut breaks: Vec<usize> = self.breaks.iter().map(|b| taken.at(*b)).chain(taken.breaks.iter().copied()).collect();
        breaks.sort_unstable();
        breaks.dedup();
        let spoken = Spoken {
            text: taken.text.clone(),
            languages: self.languages.into_iter().map(|(r, l)| (taken.at(r.start)..taken.at(r.end), l)).filter(|(r, _)| r.start < r.end).collect(),
            breaks,
            pitches: taken.pitches.clone(),
            beeps: taken.beeps.clone(),
        };
        (spoken, taken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_taken_out_of_the_words_and_made_what_they_stand_for() {
        // NVDA's spelling of "aB": a, the end of the utterance, a beep, the pitch up, B, the pitch back.
        let text = format!("a{}{}{}", apart(), beep(), pitched("B", 30));
        let taken = take(&text);
        assert_eq!((taken.text.as_str(), &taken.pitches, &taken.beeps, &taken.breaks), ("a  B", &vec![(3..4, 30)], &vec![3], &vec![3]));
        assert_eq!(unmarked(&text), "a B");
        // Words without marks are as they are; nothing changes where nothing would.
        assert_eq!(take("ğ, b"), Taken { text: "ğ, b".into(), ..Taken::default() });
        assert_eq!(pitched("B", 0), "B");
        assert_eq!(take(&pitched("B", -30)).pitches, [(0..1, -30)]);
        // A change that does not end runs to the end; an end without a beginning is nothing.
        let open: String = pitched("AB", 30).chars().filter(|c| *c != END).collect();
        assert_eq!(take(&format!("x{open}")).pitches, [(1..3, 30)]);
        assert_eq!(take(&format!("x{END}y")).text, "xy");
    }

    #[test]
    fn what_points_into_the_words_points_to_the_same_words_without_the_marks() {
        // "link, " in no language, then a capital of the page's language, then a pause Auri wrote itself.
        let marked = format!("link, {}  x", pitched("Ğ", 30));
        let start = "link, ".len();
        let end = marked.len() - "  x".len();
        let spoken = Spoken { text: marked.clone(), languages: vec![(start..end, "tr".into())], breaks: vec![marked.len() - 1], ..Spoken::default() };
        let (spoken, taken) = spoken.unmarked();
        assert_eq!(spoken.text, "link, Ğ  x");
        assert_eq!(spoken.languages, [(6..8, "tr".to_string())]);
        assert_eq!(spoken.breaks, [10]);
        assert_eq!(spoken.pitches, [(6..8, 30)]);
        assert_eq!(taken.at(marked.len()), spoken.text.len());
    }
}
