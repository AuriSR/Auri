//! How much of the text that comes to stand somewhere the user typed.
//!
//! The key layer says that a typing key was pressed, never which. Keys
//! pressed almost at once are reported by an application (and seen in a
//! terminal) as one change of several characters. Whether such a change is
//! typing, or text that something else put in (a completion, a paste), is
//! told by counting: as many characters as there were keys are typed.

use super::*;
use std::collections::VecDeque;

/// How long a key may take to show what it typed: an application may be slow.
const SHOWS_WITHIN: Duration = Duration::from_secs(3);
/// How long a terminal may take to show it, also one of another computer.
const ECHOES_WITHIN: Duration = Duration::from_secs(1);
/// The most keys kept: more are typed in that time by no one.
const MOST: usize = 256;

/// How soon after it took a word away an application puts the corrected one there.
const CORRECTS_WITHIN: Duration = Duration::from_millis(500);
/// How many characters a corrected word may be shorter by, and longer by. A suggestion that was taken is longer.
const MOST_SHORTER: usize = 2;
const MOST_LONGER: usize = 1;
/// Keys pressed so shortly before an application reported something may not be in it.
const STILL_COMING: Duration = Duration::from_millis(100);

/// The keys that type whose characters were not seen yet, oldest first.
#[derive(Default)]
pub(super) struct TypedKeys {
    pressed: VecDeque<Instant>,
    /// Where the application took text away while the user typed, how much, and when.
    taken: Option<(i32, usize, Instant)>,
    /// How many characters were seen before their keys were heard of, and when.
    ahead: Option<(usize, Instant)>,
}

impl TypedKeys {
    pub(super) fn press(&mut self, at: Instant) {
        // What it typed was seen before: a terminal is read as it is by then.
        if let Some((count, when)) = self.ahead.take().filter(|(_, when)| at.saturating_duration_since(*when) <= ECHOES_WITHIN) {
            self.ahead = Some((count - 1, when)).filter(|(left, _)| *left > 0);
            return;
        }
        if self.pressed.len() >= MOST {
            self.pressed.pop_front();
        }
        self.pressed.push_back(at);
    }

    /// How many of them there are at `now`.
    pub(super) fn waiting(&mut self, now: Instant) -> usize {
        while self.pressed.front().is_some_and(|at| now.saturating_duration_since(*at) > SHOWS_WITHIN) {
            self.pressed.pop_front();
        }
        self.pressed.len()
    }

    /// `count` characters came: true when so many keys were typed, which are
    /// then done with. `unheard`: how much of the keyboard waits to be heard of.
    pub(super) fn typed(&mut self, count: usize, unheard: usize, now: Instant) -> bool {
        let known = self.waiting(now).min(count);
        let all = count > 0 && count <= known + unheard;
        if all {
            self.pressed.drain(..known);
            self.ahead = Some((count - known, now)).filter(|(ahead, _)| *ahead > 0);
        }
        all
    }

    /// The same in a terminal, which shows what is typed in its order and at
    /// once: where it showed nothing of several keys for a while, it shows
    /// nothing of those after them either (a password).
    pub(super) fn typed_in_order(&mut self, count: usize, unheard: usize, now: Instant) -> bool {
        let late = self.pressed.iter().take_while(|at| now.saturating_duration_since(**at) > ECHOES_WITHIN).count();
        self.pressed.drain(..if late > 1 { self.pressed.len() } else { late });
        self.typed(count, unheard, now)
    }

    /// The application took `count` characters away at `start` while the user typed.
    pub(super) fn took_away(&mut self, start: i32, count: usize, now: Instant) {
        self.taken = Some((start, count, now));
    }

    /// Something came at `start`: how much was taken away there just before.
    pub(super) fn taken_at(&mut self, start: i32, now: Instant) -> Option<usize> {
        let (at, taken, when) = self.taken.take()?;
        (at == start && now.saturating_duration_since(when) <= CORRECTS_WITHIN).then_some(taken)
    }

    /// `text` came where `taken` characters had just been taken away: when it
    /// is these, corrected, with what was typed after them, how many of its
    /// characters, the last ones, were typed.
    pub(super) fn corrected(&mut self, taken: usize, text: &str, now: Instant) -> Option<usize> {
        let chars: Vec<char> = text.chars().collect();
        // What is typed after a word begins with what ends it. How much longer or shorter the word became says nothing of it.
        let most = self.waiting(now).min(chars.len());
        let typed = (1..=most).rev().find(|count| misspelt::ends_word(chars[chars.len() - count])).unwrap_or(0);
        let word = chars.len() - typed;
        let corrects = word + MOST_SHORTER >= taken && word <= taken + MOST_LONGER;
        if corrects {
            self.pressed.drain(..typed);
        }
        corrects.then_some(typed)
    }

    /// The application made more of the keys than they type (a completion): they have nothing else to show.
    pub(super) fn completed(&mut self, now: Instant) {
        self.pressed.pop_front();
        while self.pressed.front().is_some_and(|at| now.saturating_duration_since(*at) > STILL_COMING) {
            self.pressed.pop_front();
        }
    }

    /// The keys before now typed nothing that is still to come.
    pub(super) fn forget(&mut self) {
        self.pressed.clear();
    }
}

/// One character over and over: what a key that is held down types, which
/// the keyboard repeats without a word of it.
pub(super) fn held(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|first| chars.all(|c| c == first))
}

/// Holds what an input method made of the keys: fewer characters than keys,
/// and none of them what a key types. It is said whole.
pub(super) fn composed(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}'))
}

impl<P: Provider> Core<P> {
    /// How much of the keyboard was pressed and waits to be heard of: it may
    /// have typed already.
    pub(super) fn unheard(&self) -> usize {
        self.input.as_ref().map_or(0, |keys| keys.len())
    }

    /// What is said of `text`, typed at `start` of the text followed, by the
    /// setting for typing echo: its characters, and the words that end in
    /// it. The first `said` characters were said from the keyboard already.
    pub(in crate::core) async fn echo_typed(&mut self, node: &NodeId, start: i32, text: &str, said: usize, characters: bool, arrival: Instant) {
        let mut parts = Vec::new();
        for (index, c) in text.chars().enumerate() {
            let at = start.saturating_add(index as i32);
            let ends = misspelt::ends_word(c);
            if ends {
                self.word_typed(node, at);
            }
            if index < said {
                continue;
            }
            if ends && self.cfg.echo_words {
                parts.extend(self.word_before(at).await);
            }
            if characters && self.cfg.echo_characters && c != '\n' {
                parts.push(self.char_name(c));
            }
        }
        if !parts.is_empty() {
            self.say_echo(parts.join(", "), Some(arrival));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_characters_as_there_were_keys_are_typed() {
        let start = Instant::now();
        let mut keys = TypedKeys::default();
        (0..3).for_each(|n| keys.press(start + Duration::from_millis(n)));
        assert!(!keys.typed(4, 0, start) && !keys.typed(0, 0, start));
        assert!(keys.typed(2, 0, start));
        assert!(!keys.typed(2, 0, start) && keys.typed(1, 0, start));
        // A key that showed nothing for long will not.
        keys.press(start);
        keys.press(start + Duration::from_secs(4));
        assert_eq!(keys.waiting(start + Duration::from_secs(5)), 1);
        keys.forget();
        assert_eq!(keys.waiting(start), 0);
    }

    #[test]
    fn characters_seen_before_their_keys_were_heard_of_are_typed_once() {
        let now = Instant::now();
        let mut keys = TypedKeys::default();
        keys.press(now);
        // Three characters, of which two keys still wait to be heard of.
        assert!(!keys.typed(3, 1, now) && keys.typed(3, 2, now));
        keys.press(now);
        keys.press(now);
        assert_eq!(keys.waiting(now), 0, "they were seen");
        keys.press(now);
        assert_eq!(keys.waiting(now), 1);
        // What waited was no typing key after all: the next one, later, is one of its own.
        assert!(keys.typed(2, 1, now));
        keys.press(now + Duration::from_secs(2));
        assert_eq!(keys.waiting(now + Duration::from_secs(2)), 1);
    }

    #[test]
    fn what_comes_where_text_was_taken_away_is_that_text_corrected() {
        let now = Instant::now();
        let corrected = |keys: usize, taken: usize, came: (i32, &str), later: u64| {
            let mut typed = TypedKeys::default();
            (0..keys).for_each(|_| typed.press(now));
            typed.took_away(4, taken, now);
            let now = now + Duration::from_millis(later);
            let taken = typed.taken_at(came.0, now)?;
            typed.corrected(taken, came.1, now)
        };
        assert_eq!(corrected(1, 3, (4, "the "), 5), Some(1));
        assert_eq!(corrected(2, 3, (4, "the q"), 5), Some(2));
        // Shorter or longer than what was written, with the space that ended it.
        assert_eq!((corrected(1, 6, (4, "hello "), 5), corrected(1, 4, (4, "don't "), 5)), (Some(1), Some(1)));
        // The space was there before, or comes by itself.
        assert_eq!((corrected(0, 4, (4, "the "), 5), corrected(1, 3, (4, "the"), 5)), (Some(0), Some(0)));
        assert_eq!(corrected(1, 3, (4, "the machine"), 5), None, "a suggestion");
        assert_eq!(corrected(1, 30, (4, "the "), 5), None, "what was selected, written over");
        assert_eq!((corrected(1, 3, (5, "the "), 5), corrected(1, 3, (4, "the "), 900)), (None, None));
    }

    #[test]
    fn a_completion_leaves_no_key_for_what_comes_later() {
        let start = Instant::now();
        let mut keys = TypedKeys::default();
        (0..2).for_each(|_| keys.press(start));
        keys.press(start + Duration::from_millis(400));
        keys.completed(start + Duration::from_millis(410));
        assert_eq!(keys.waiting(start + Duration::from_millis(410)), 1, "pressed just now: it may still come");
    }

    #[test]
    fn one_character_over_and_over_is_a_key_held_down() {
        assert!(held("aaa") && held(" ") && !held("ab") && !held(""));
    }
}
