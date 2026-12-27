//! Speech without pauses, as NVDA's say all speaks (its
//! speechWithoutPauses): the lines read are joined and spoken up to the last
//! end of a sentence in them, so that a sentence that runs on to the next
//! line is not cut where the line ends. What comes after that end waits for
//! the lines after it; at most ten lines wait. A mark at the start of each
//! line tells when it is reached, and the reading follows it there.

use auri_rules::{Cue, Spoken};
use auri_speech::{Fate, Mark, SpeechEvent};
use std::collections::VecDeque;

/// The most lines that wait for the end of a sentence (NVDA's MAX_BUFFERED_LINES).
const MOST_WAITING: usize = 10;

/// A line of a reading: its mark, what it is to the reading, and its sounds,
/// played as it is reached (the tones of its indentation).
pub(super) struct Line<T> {
    pub(super) mark: u32,
    pub(super) what: T,
    pub(super) cues: Vec<Cue>,
}

/// Lines to speak now, joined: the text, the marks in it, and the lines whose
/// beginning is in it.
pub(super) struct Ready<T> {
    pub(super) spoken: Spoken,
    pub(super) marks: Vec<Mark>,
    pub(super) lines: Vec<Line<T>>,
}

/// What a speech event comes to for a reading.
pub(super) enum Heard<T> {
    /// Speech reached a line.
    Reached(T, Vec<Cue>),
    /// One of its utterances was spoken to its end.
    Spoken,
    /// One of them was not: the reading ends.
    Stopped,
    Nothing,
}

/// A reading's speech: the lines that wait for the end of a sentence, and
/// those handed to speech that it has not passed yet.
pub(super) struct Saying<T> {
    /// The lines that wait, joined.
    waiting: Spoken,
    waiting_marks: Vec<Mark>,
    waiting_lines: Vec<Line<T>>,
    /// The mark of the next line.
    next_mark: u32,
    /// Utterances handed to speech and not ended, in order; each with the
    /// mark of the line it begins with, where one does.
    handed: VecDeque<(u64, Option<u32>)>,
    /// The lines handed, by the utterance they begin in, and not passed yet.
    lines: VecDeque<(u64, Line<T>)>,
    /// The line reached last.
    reached: Option<(u64, u32)>,
}

impl<T> Default for Saying<T> {
    fn default() -> Self {
        Saying {
            waiting: Spoken::default(),
            waiting_marks: Vec::new(),
            waiting_lines: Vec::new(),
            next_mark: 0,
            handed: VecDeque::new(),
            lines: VecDeque::new(),
            reached: None,
        }
    }
}

impl<T: Clone> Saying<T> {
    /// A line read, as it is spoken: what is ready to be spoken now, if
    /// anything. A line that comes to no words is left out.
    pub(super) fn add(&mut self, line: Spoken, what: T, cues: Vec<Cue>) -> Option<Ready<T>> {
        if line.text.trim().is_empty() {
            return None;
        }
        if !self.waiting.text.is_empty() && !self.waiting.text.ends_with(char::is_whitespace) {
            self.waiting.text.push(' ');
        }
        let mark = self.next_mark;
        self.next_mark = self.next_mark.wrapping_add(1);
        self.waiting_marks.push((self.waiting.text.len(), mark));
        push(&mut self.waiting, line);
        self.waiting_lines.push(Line { mark, what, cues });
        if self.waiting_lines.len() >= MOST_WAITING {
            return self.flush();
        }
        let cut = last_pause(&self.waiting.text)?;
        Some(self.take(cut))
    }

    /// All that waits, to be spoken now: the reading has no more lines (or reads no more for now).
    pub(super) fn flush(&mut self) -> Option<Ready<T>> {
        if self.waiting.text.trim().is_empty() {
            self.waiting = Spoken::default();
            self.waiting_marks.clear();
            return None;
        }
        Some(self.take(self.waiting.text.len()))
    }

    /// What waits up to `cut` (a byte offset in it); the rest goes on waiting, where it has words.
    fn take(&mut self, cut: usize) -> Ready<T> {
        let cut = if self.waiting.text[cut..].trim().is_empty() { self.waiting.text.len() } else { cut };
        let (mut spoken, rest) = split(std::mem::take(&mut self.waiting), cut);
        self.waiting = rest;
        // The blanks after the end of its last sentence are not spoken.
        let end = spoken.text.trim_end().len();
        spoken.text.truncate(end);
        spoken.languages.retain_mut(|(range, _)| {
            range.end = range.end.min(end);
            range.start < range.end
        });
        spoken.breaks.retain(|b| *b < end);
        let (marks, rest): (Vec<Mark>, Vec<Mark>) = self.waiting_marks.drain(..).partition(|(at, _)| *at < cut);
        self.waiting_marks = rest.into_iter().map(|(at, m)| (at - cut, m)).collect();
        let (lines, rest): (Vec<Line<T>>, Vec<Line<T>>) = self.waiting_lines.drain(..).partition(|l| marks.iter().any(|(_, m)| *m == l.mark));
        self.waiting_lines = rest;
        Ready { spoken, marks, lines }
    }

    /// `ready` was handed to speech as the utterance `id`.
    pub(super) fn handed(&mut self, id: u64, ready: Ready<T>) {
        let first = ready.marks.first().filter(|(at, _)| *at == 0).map(|(_, m)| *m);
        self.handed.push_back((id, first));
        self.lines.extend(ready.lines.into_iter().map(|l| (id, l)));
    }

    /// The utterances handed to speech and not ended.
    pub(super) fn ids(&self) -> Vec<u64> {
        self.handed.iter().map(|(id, _)| *id).collect()
    }

    /// How many utterances are handed to speech and not ended.
    pub(super) fn ahead(&self) -> usize {
        self.handed.len()
    }

    /// Nothing handed to speech is left to end, and nothing waits.
    pub(super) fn is_idle(&self) -> bool {
        self.handed.is_empty() && self.waiting_lines.is_empty() && self.waiting.text.trim().is_empty()
    }

    /// What a speech event comes to: a line reached as its mark is (or as
    /// the utterance it begins begins, where no mark comes), the end of an
    /// utterance of the reading.
    pub(super) fn heard(&mut self, ev: &SpeechEvent) -> Heard<T> {
        let (id, mark) = match *ev {
            SpeechEvent::Began { id, .. } => match self.handed.iter().find(|(handed, _)| *handed == id) {
                Some(&(_, Some(first))) => (id, first),
                _ => return Heard::Nothing,
            },
            SpeechEvent::Mark { id, mark, .. } => (id, mark),
            SpeechEvent::Finished { id, fate, .. } => {
                let Some(position) = self.handed.iter().position(|(handed, _)| *handed == id) else { return Heard::Nothing };
                if fate != Fate::Spoken {
                    return Heard::Stopped;
                }
                let ended: Vec<u64> = self.handed.drain(..=position).map(|(id, _)| id).collect();
                self.lines.retain(|(id, _)| !ended.contains(id));
                return Heard::Spoken;
            }
            SpeechEvent::Sent { .. } => return Heard::Nothing,
        };
        if self.reached == Some((id, mark)) {
            return Heard::Nothing;
        }
        let Some(position) = self.lines.iter().position(|(handed, line)| *handed == id && line.mark == mark) else { return Heard::Nothing };
        self.reached = Some((id, mark));
        // The lines before it were passed (their marks may come no more).
        self.lines.drain(..position);
        let (_, line) = &mut self.lines[0];
        Heard::Reached(line.what.clone(), std::mem::take(&mut line.cues))
    }
}

/// `more` after `to`.
fn push(to: &mut Spoken, more: Spoken) {
    let at = to.text.len();
    to.text.push_str(&more.text);
    to.languages.extend(more.languages.into_iter().map(|(r, l)| (r.start + at..r.end + at, l)));
    to.breaks.extend(more.breaks.into_iter().map(|b| b + at));
}

/// `s` cut in two at `at` (a byte offset on a character).
fn split(s: Spoken, at: usize) -> (Spoken, Spoken) {
    let mut before = Spoken { text: s.text[..at].to_string(), ..Spoken::default() };
    let mut after = Spoken { text: s.text[at..].to_string(), ..Spoken::default() };
    for (range, language) in s.languages {
        if range.start < at {
            before.languages.push((range.start..range.end.min(at), language.clone()));
        }
        if range.end > at {
            after.languages.push((range.start.max(at) - at..range.end - at, language));
        }
    }
    before.breaks = s.breaks.iter().copied().filter(|b| *b < at).collect();
    after.breaks = s.breaks.iter().copied().filter(|b| *b > at).map(|b| b - at).collect();
    (before, after)
}

/// Where the text after the last end of a sentence in `text` starts, as
/// NVDA finds it: `.`, `!` or `?` after something else than a blank or
/// another of them, a closing quote or bracket perhaps, then blanks or the
/// end of the text.
fn last_pause(text: &str) -> Option<usize> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let ends = |c: char| matches!(c, '.' | '!' | '?');
    (1..chars.len()).rev().find_map(|i| {
        let (_, c) = chars[i];
        let (_, before) = chars[i - 1];
        if !ends(c) || before.is_whitespace() || ends(before) {
            return None;
        }
        let mut j = i + 1;
        if chars.get(j).is_some_and(|(_, q)| matches!(q, '"' | '\'' | '”' | '’' | ')')) {
            j += 1;
        }
        match chars.get(j) {
            None => Some(text.len()),
            Some((_, blank)) if blank.is_whitespace() => {
                let k = (j..chars.len()).find(|k| !chars[*k].1.is_whitespace());
                Some(k.map_or(text.len(), |k| chars[k].0))
            }
            Some(_) => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Spoken {
        Spoken { text: text.into(), ..Spoken::default() }
    }

    #[test]
    fn a_sentence_ends_where_nvda_finds_its_end() {
        assert_eq!(last_pause("one. two"), Some(5));
        assert_eq!(last_pause("one. two! three"), Some(10));
        assert_eq!(last_pause("he said \"yes.\" then"), Some(15));
        assert_eq!(last_pause("ends."), Some(5));
        // Not after a blank or another end, nor inside a word.
        assert_eq!(last_pause("wait ... more"), None);
        assert_eq!(last_pause("example.com is"), None);
        assert_eq!(last_pause(". x"), None);
    }

    #[test]
    fn lines_are_spoken_up_to_the_last_end_of_a_sentence_in_them_each_with_its_mark() {
        let mut s: Saying<u32> = Saying::default();
        assert!(s.add(line("A sentence that"), 1, Vec::new()).is_none());
        let ready = s.add(line("goes on. And another"), 2, Vec::new()).expect("a sentence ended");
        assert_eq!(ready.spoken.text, "A sentence that goes on.");
        assert_eq!(ready.marks, [(0, 0), (16, 1)]);
        assert_eq!(ready.lines.iter().map(|l| l.what).collect::<Vec<_>>(), [1, 2]);
        s.handed(7, ready);
        // The rest waits; a line that is blank is left out.
        assert!(s.add(line("  "), 3, Vec::new()).is_none());
        let ready = s.add(line("one."), 4, Vec::new()).expect("ended");
        assert_eq!(ready.spoken.text, "And another one.");
        assert_eq!(ready.marks, [(12, 2)]);
        s.handed(8, ready);
        assert!(s.flush().is_none());
        // Speech reaches the lines; one reached at its utterance's start, once.
        assert!(matches!(s.heard(&SpeechEvent::Began { id: 7, at: std::time::Instant::now() }), Heard::Reached(1, _)));
        assert!(matches!(s.heard(&SpeechEvent::Mark { id: 7, mark: 0, at: std::time::Instant::now() }), Heard::Nothing));
        assert!(matches!(s.heard(&SpeechEvent::Mark { id: 7, mark: 1, at: std::time::Instant::now() }), Heard::Reached(2, _)));
        assert!(matches!(s.heard(&SpeechEvent::Began { id: 8, at: std::time::Instant::now() }), Heard::Nothing));
        assert!(matches!(s.heard(&SpeechEvent::Mark { id: 8, mark: 2, at: std::time::Instant::now() }), Heard::Reached(4, _)));
        assert_eq!(s.ids(), [7, 8]);
    }

    #[test]
    fn at_most_ten_lines_wait_and_languages_and_breaks_are_kept_where_they_are() {
        let mut s: Saying<usize> = Saying::default();
        for i in 0..9 {
            assert!(s.add(line("word"), i, Vec::new()).is_none());
        }
        let ready = s.add(line("word"), 9, Vec::new()).expect("ten lines");
        assert_eq!(ready.lines.len(), 10);
        let mut s: Saying<u8> = Saying::default();
        let turkish = Spoken { text: "Merhaba. dünya".into(), languages: vec![(0..15, "tr".into())], breaks: vec![9], ..Spoken::default() };
        let ready = s.add(turkish, 0, Vec::new()).expect("ended");
        assert_eq!(ready.spoken, Spoken { text: "Merhaba.".into(), languages: vec![(0..8, "tr".into())], breaks: Vec::new(), ..Spoken::default() });
        let rest = s.flush().expect("the rest");
        assert_eq!(rest.spoken, Spoken { text: "dünya".into(), languages: vec![(0..6, "tr".into())], breaks: Vec::new(), ..Spoken::default() });
        assert!(rest.marks.is_empty() && rest.lines.is_empty());
    }
}
