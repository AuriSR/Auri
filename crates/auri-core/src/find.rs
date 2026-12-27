//! Looking for text in a document, as the established Windows screen reader
//! does it (its cursor manager's `doFindText`, find next and find previous).
//!
//! The search starts one character past the reading going forward, so that
//! the place the reading is on is not found again; going backward it is in
//! the text before the reading. Found, the reading goes to the start of
//! what was found, nothing is selected, and the line is read from there.
//! Not found, a message says so: a window of Auri's interface where one can
//! be shown, spoken otherwise. The text and whether capitals counted are
//! remembered for finding again, and the texts looked for are kept, the
//! latest first, while Auri runs (when the search history is on).

use super::*;
use doc::At;
use modal::{fold, folded};

/// Pieces looked through for a text.
const MAX_PIECES_SEARCHED: usize = 2000;
/// How long looking for a text may take.
const FIND_BUDGET: Duration = Duration::from_secs(3);
/// Characters of the text looked for: as many as the window to look for text takes.
pub(super) const MAX_SEARCHED: usize = auri_protocol::MAX_FIND_CHARS;
/// Texts kept in the search history, as the established screen reader keeps them.
const MAX_HISTORY: usize = 20;

/// What is remembered of looking for text, besides the text itself.
#[derive(Default)]
pub(super) struct FindMemory {
    /// Capitals counted when the text was looked for last.
    pub(super) case_sensitive: bool,
    /// The texts looked for, the latest first.
    pub(super) history: Vec<String>,
}

impl FindMemory {
    /// Put `text` first in the history; another way of writing it with other
    /// capitals goes, the latest way stays. The oldest beyond the most kept go.
    pub(super) fn remember(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let same = folded(text);
        self.history.retain(|kept| folded(kept) != same);
        self.history.insert(0, text.to_string());
        self.history.truncate(MAX_HISTORY);
    }
}

/// The text as it is compared: as it is, or folded when capitals do not count.
pub(super) fn needle_of(text: &str, case_sensitive: bool) -> Vec<char> {
    if case_sensitive {
        text.chars().collect()
    } else {
        folded(text)
    }
}

/// Where `needle` occurs in `text` from `from` on, or last ending at or
/// before `before`. Without `case_sensitive` the needle is given folded and
/// the text is folded as it is compared: capitals, and which of the Turkish
/// letters i is written, do not count.
pub(super) fn occurrence_of(text: &[char], needle: &[char], from: usize, before: Option<usize>, case_sensitive: bool) -> Option<usize> {
    if needle.is_empty() || text.len() < needle.len() {
        return None;
    }
    let same = |c: &char, n: &char| if case_sensitive { c == n } else { fold(*c) == *n };
    let matches = |start: &usize| text[*start..*start + needle.len()].iter().zip(needle).all(|(c, n)| same(c, n));
    let last = text.len() - needle.len();
    match before {
        Some(before) => (0..=last.min(before.saturating_sub(needle.len()))).rev().find(matches).filter(|_| before >= needle.len()),
        None => (from..=last).find(matches),
    }
}

impl<P: Provider> Core<P> {
    /// Find next and find previous: the text looked for last, with the
    /// capitals counted as they were then. Nothing looked for yet: ask for it.
    pub(super) async fn find_again(&mut self, forward: bool, at: Instant) {
        match self.browse.searched.clone() {
            Some(text) => self.find_text(text, self.browse.find.case_sensitive, forward, at).await,
            None => self.open_find(forward, at),
        }
    }

    /// Look for `text` from the reading on (back from it, when not `forward`).
    pub(super) async fn find_text(&mut self, text: String, case_sensitive: bool, forward: bool, at: Instant) {
        let text: String = text.chars().take(MAX_SEARCHED).collect();
        if text.is_empty() {
            return;
        }
        let Some(document) = self.document_here() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        // Remembered whatever comes of it, as finding again needs it.
        self.browse.searched = Some(text.clone());
        self.browse.find.case_sensitive = case_sensitive;
        if self.cfg.browse.find_history {
            self.browse.find.remember(&text);
        }
        if self.browse.document.is_none() {
            return self.find_in_office(&text, case_sensitive, forward, at).await;
        }
        let from = match self.resolve(&document).await {
            Ok((from, _)) => from,
            Err(e) => return self.say_document_error(e, at),
        };
        let needle = needle_of(&text, case_sensitive);
        let deadline = Tick::now() + FIND_BUDGET;
        let mut piece = from.piece.clone();
        let mut found = if forward {
            occurrence_of(&piece.chars, &needle, from.offset + 1, None, case_sensitive)
        } else {
            occurrence_of(&piece.chars, &needle, 0, Some(from.offset), case_sensitive)
        }
        .map(|offset| At { piece: piece.clone(), offset });
        let mut looked = 0;
        let mut stopped = false;
        while found.is_none() {
            if looked >= MAX_PIECES_SEARCHED || Tick::now() >= deadline {
                stopped = true;
                break;
            }
            looked += 1;
            piece = match self.neighbour(&document, &piece.node, forward).await {
                Ok(Some(next)) => next,
                Ok(None) => break,
                Err(e) => {
                    self.browse.at = Some(from);
                    return self.say_document_error(e, at);
                }
            };
            let end = piece.len();
            found = if forward {
                occurrence_of(&piece.chars, &needle, 0, None, case_sensitive)
            } else {
                occurrence_of(&piece.chars, &needle, 0, Some(end), case_sensitive)
            }
            .map(|offset| At { piece: piece.clone(), offset });
        }
        match found {
            Some(to) => {
                // The place found is where the reading is now, and nothing is
                // selected: a selection there was is let go of without a word.
                self.browse.selection = None;
                // NVDA reports the line found as it reports moving the caret.
                self.read_line_at(Some(&from), to, doc::Came::Moving, at).await
            }
            None if stopped => self.search_stopped(piece, at).await,
            None => {
                self.browse.at = Some(from);
                self.tell_not_found(&document, &text, at)
            }
        }
    }

    /// The text was not found: a message window says so, or Auri does.
    pub(super) fn tell_not_found(&mut self, document: &NodeId, text: &str, at: Instant) {
        if !self.open_own_window(document.clone(), windows::Opened::Message) {
            self.say_result(&self.msg(Message::NotFound { text }), Some(at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    #[test]
    fn capitals_count_only_when_asked_to() {
        let text = chars("Typing is typing, TYPING too");
        assert_eq!(occurrence_of(&text, &needle_of("typing", false), 0, None, false), Some(0));
        assert_eq!(occurrence_of(&text, &needle_of("typing", true), 0, None, true), Some(10));
        assert_eq!(occurrence_of(&text, &needle_of("TYPING", true), 0, None, true), Some(18));
        assert_eq!(occurrence_of(&text, &needle_of("Typing", true), 1, None, true), None);
        // Backwards: what ends at or before the place.
        assert_eq!(occurrence_of(&text, &needle_of("typing", true), 0, Some(17), true), Some(10));
        assert_eq!(occurrence_of(&text, &needle_of("typing", true), 0, Some(15), true), None);
    }

    #[test]
    fn the_turkish_letters_i_are_one_letter_unless_capitals_count() {
        let text = chars("İstanbul, ıspanak, Istanbul");
        // Capitals do not count: İ, I, ı and i are the same letter.
        assert_eq!(occurrence_of(&text, &needle_of("istanbul", false), 0, None, false), Some(0));
        assert_eq!(occurrence_of(&text, &needle_of("ISPANAK", false), 0, None, false), Some(10));
        assert_eq!(occurrence_of(&text, &needle_of("istanbul", false), 1, None, false), Some(19));
        // They count: each is found only as it is written.
        assert_eq!(occurrence_of(&text, &needle_of("İstanbul", true), 0, None, true), Some(0));
        assert_eq!(occurrence_of(&text, &needle_of("Istanbul", true), 0, None, true), Some(19));
        assert_eq!(occurrence_of(&text, &needle_of("istanbul", true), 0, None, true), None);
        assert_eq!(occurrence_of(&text, &needle_of("ıspanak", true), 0, None, true), Some(10));
        assert_eq!(occurrence_of(&text, &needle_of("Ispanak", true), 0, None, true), None);
    }

    #[test]
    fn the_history_keeps_the_latest_first_once_whatever_its_capitals() {
        let mut memory = FindMemory::default();
        for text in ["one", "two", "One", "", "İki"] {
            memory.remember(text);
        }
        assert_eq!(memory.history, ["İki", "One", "two"], "the latest way of writing it stays; nothing empty");
        memory.remember("iki");
        assert_eq!(memory.history, ["iki", "One", "two"], "the Turkish letters i are one letter here too");
        for n in 0..30 {
            memory.remember(&format!("text {n}"));
        }
        assert_eq!(memory.history.len(), MAX_HISTORY);
        assert_eq!((memory.history[0].as_str(), memory.history[MAX_HISTORY - 1].as_str()), ("text 29", "text 10"));
    }
}
