//! NVDA's line indentation (`speech.splitTextIndentation`,
//! `getIndentationSpeech`): the white space a line begins with, the runs of
//! one character it is made of, and the pitch of the tone that tells how
//! deep it is.
//!
//! What is said of it, and when, is the core's; here are only the measures.

use std::borrow::Cow;

/// The character that stands for an object in a line of text.
const OBJECT: char = '\u{fffc}';

/// NVDA's tone for no indentation: one octave below middle A.
pub const BASE_HZ: f64 = 220.0;

/// The deepest indentation a tone tells, in quarter tones (NVDA's
/// `IDT_MAX_SPACES`: 72 spaces, 18 tabs). Deeper is said in words.
pub const MAX_QUARTER_TONES: usize = 72;

/// Whether `c` is indentation: white space as Python's `\s` has it
/// (Unicode's, and U+001C to U+001F), but neither a line break (CR, LF)
/// nor a form feed or vertical tab, which are content (NVDA's
/// `[^\S\r\n\f\v]`).
pub fn is_indentation(c: char) -> bool {
    (c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)) && !matches!(c, '\r' | '\n' | '\u{b}' | '\u{c}')
}

/// The indentation of `line`: the white space it begins with, as it is
/// written (NBSP stays NBSP: a change from one to a space is a change).
/// An object in it (U+FFFC) does not end it: NVDA joins the white space
/// on both sides of an inline field.
pub fn indentation(line: &str) -> Cow<'_, str> {
    let end = line.find(|c: char| !is_indentation(c) && c != OBJECT).unwrap_or(line.len());
    let lead = &line[..end];
    if lead.contains(OBJECT) {
        Cow::Owned(lead.chars().filter(|c| *c != OBJECT).collect())
    } else {
        Cow::Borrowed(lead)
    }
}

/// Whether `line` is blank for "ignore blank lines": it holds only line
/// breaks (CR, LF) and objects, or nothing. A line of spaces or tabs is
/// not blank in this sense (NVDA's `LINE_END_CHARS` test).
pub fn is_blank_line(line: &str) -> bool {
    line.chars().all(|c| matches!(c, '\r' | '\n' | OBJECT))
}

/// The runs of one repeated character `indentation` is made of, in order,
/// with their lengths; NBSP is a space here (NVDA's `RE_INDENTATION_CONVERT`
/// after it turns NBSP into a space): `"  \t  "` is a space twice, a tab, a space twice.
pub fn runs(indentation: &str) -> Vec<(char, usize)> {
    let mut runs: Vec<(char, usize)> = Vec::new();
    for c in indentation.chars().map(|c| if c == '\u{a0}' { ' ' } else { c }) {
        match runs.last_mut() {
            Some((last, count)) if *last == c => *count += 1,
            _ => runs.push((c, 1)),
        }
    }
    runs
}

/// How deep `indentation` is, in quarter tones: a tab is four, any other
/// character one.
pub fn quarter_tones(indentation: &str) -> usize {
    indentation.chars().map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

/// The pitch of the tone for an indentation `quarter_tones` deep: a quarter
/// tone above 220 Hz for each (220 · 2^(n/24)). None deeper than 72: no tone.
pub fn pitch(quarter_tones: usize) -> Option<f64> {
    (quarter_tones <= MAX_QUARTER_TONES).then(|| BASE_HZ * 2f64.powf(quarter_tones as f64 / 24.0))
}

#[cfg(test)]
#[path = "indent_tests.rs"]
mod tests;
