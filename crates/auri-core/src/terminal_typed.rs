//! What the user typed, told from what a terminal shows.
//!
//! A terminal shows what is typed and what a command writes in the same
//! way, and is looked at after both came: several keys pressed almost at
//! once, the end of a command and what it wrote, what was typed ahead while
//! it was writing. Of what stands where the caret was, as many characters
//! as keys were pressed are typed; the rest is looked at as if these had
//! been there before.

use super::screen::{gone_of, line_around, row_of};
use super::*;
use auri_text::Range;

/// Characters compared at most while looking for how far a terminal scrolled.
const MOST_COMPARED: usize = 200_000;

/// Where in `new` the place is that the caret had in `old`, at `was`: the
/// same place, or further up where the lines above it went up with it. Of
/// a line wider than the terminal the first rows may have gone up alone.
fn place_of(old: &[char], was: usize, new: &[char]) -> Option<usize> {
    let was = was.min(old.len());
    let mut left = MOST_COMPARED;
    let mut from = 0;
    let top = &new[..line_around(new, 0).end];
    loop {
        let kept = &old[from..was];
        let alike = kept.iter().zip(new).take_while(|(a, b)| a == b).count();
        if alike == kept.len() {
            return Some(kept.len());
        }
        left = left.checked_sub(alike + 1)?;
        if let Some(gone) = gone_of(top, &old[from..line_around(old, from).end]).filter(|gone| from + gone <= was) {
            let kept = &old[from + gone..was];
            if kept.contains(&'\n') && new.starts_with(kept) {
                return Some(kept.len());
            }
            left = left.checked_sub(kept.len())?;
        }
        from += kept.iter().position(|c| *c == '\n')? + 1;
        // The line of the caret alone (a prompt) is no sign of where it went.
        old[from..was].contains(&'\n').then_some(())?;
    }
}

/// What was typed past the edge of a terminal of so many `columns`: the row
/// that had the caret in `old`, at `was`, is full, and what was typed goes on
/// in the next one, up to the caret of `new`, at `now`. The text of a
/// terminal leaves out the blanks a row ends in, and these are typed too.
fn past_the_edge((old, was): (&[char], usize), (new, now): (&[char], usize), columns: usize) -> Option<String> {
    let cells = |text: &[char]| auri_terminal::row_of_text(&text.iter().collect::<String>()).width();
    let written = &old[line_around(old, was).start..was];
    let row = line_around(new, now).start;
    let above = line_around(new, row.checked_sub(1)?);
    let mut above = new[above.start..above.end].to_vec();
    above.extend(std::iter::repeat_n(' ', columns.saturating_sub(cells(&above))));
    Some(above.strip_prefix(written)?.iter().chain(&new[row..now]).collect())
}

/// Where the command that was entered stood in `old`, whose line `stood` had
/// the caret, and where it stands in `new`, when the shell drew it anew:
/// after a search of the history, without what it suggested, with a shorter
/// prompt. It begins with the `prompt`, or ends as the command did that
/// stood there. One longer than the terminal is wide stands on several rows.
fn drawn_anew(prompt: &str, columns: usize, (old, mut stood): (&[char], Range), new: &[char]) -> Option<(Range, Range)> {
    // Blanks are not compared: the text of a terminal leaves out those a row ends in.
    let dense = |of: &[char]| of.iter().filter(|c| !c.is_whitespace()).collect::<String>();
    // A row that goes on in the next one, which may begin after such a blank.
    let full = |of: &[char], row: &Range| auri_terminal::row_of_text(&of[row.start..row.end].iter().collect::<String>()).width() + 1 >= columns;
    let begins = |of: &[char], at: usize| of[at..].iter().copied().take(prompt.chars().count()).eq(prompt.chars());
    if prompt.is_empty() || dense(&old[stood.start..stood.end]).is_empty() {
        return None;
    }
    let mut last = stood;
    while last.end < old.len() && full(old, &last) {
        last = line_around(old, last.end + 1);
    }
    // Up to the row with the prompt, and no further: a full row above it is no part of the command.
    let start = loop {
        // Of a row below the first nothing may be found: what stands above it was drawn anew too.
        if let Some(at) = place_of(old, stood.start, new).filter(|at| *at <= new.len() && (begins(old, stood.start) || begins(new, *at))) {
            break at;
        }
        let above = line_around(old, stood.start.checked_sub(1)?);
        if !full(old, &above) {
            return None;
        }
        stood.start = above.start;
    };
    stood.end = last.end;
    let was = &old[stood.start..stood.end];
    if new[start..].starts_with(was) && new.get(start + was.len()).is_none_or(|c| *c == '\n') {
        return None;
    }
    let (prompt, was) = (dense(&prompt.chars().collect::<Vec<_>>()), dense(was));
    // Nothing stood at the prompt (one that asks for a password): what stands there now is an answer.
    if was == prompt {
        return None;
    }
    let command = was.strip_prefix(prompt.as_str()).filter(|command| !command.is_empty());
    let (mut stands, mut row) = (line_around(new, start), line_around(new, start));
    loop {
        let is = dense(&new[stands.start..stands.end]);
        let after = is.strip_prefix(prompt.as_str()).filter(|after| !after.is_empty());
        if command.is_some_and(|command| is.ends_with(command)) || after.is_some_and(|after| was.ends_with(after)) {
            return Some((stood, stands));
        }
        if stands.end >= new.len() || !full(new, &row) {
            return after.is_some().then_some((stood, stands));
        }
        row = line_around(new, stands.end + 1);
        stands.end = row.end;
    }
}

/// Where the text before `at` ends that is more than empty rows.
fn written_to(text: &[char], at: usize) -> usize {
    text[..at.min(text.len())].iter().rposition(|c| *c != '\n').map_or(0, |last| last + 1)
}

impl<P: Provider> Core<P> {
    /// A key went to the application. One that types is counted, unless it
    /// types into a line of a terminal that is not shown.
    pub(in crate::core) fn typing_key(&mut self, cause: KeyCause, at: Instant) {
        let hides = self.terminal.as_mut().is_some_and(|terminal| {
            terminal.hides &= cause != KeyCause::Enter;
            terminal.hides
        });
        if cause == KeyCause::Typing && !hides {
            self.typed_keys.press(at);
        }
    }

    /// Echo what was typed since the last look, and put it into `old`, which
    /// is then compared as if it had been seen before. True when that was
    /// all there is to say: the caret stands right after what was typed.
    pub(super) fn terminal_typed(&mut self, node: &NodeId, old: &mut Vec<char>, old_caret: &mut i32, (new, caret): (&[char], i32)) -> bool {
        use KeyCause::{Enter, Move, Paste, Typing};
        let cause = self.terminal_cause();
        // A key that moves the caret brings a line of the history. The first key of all may not be heard of yet.
        if matches!(cause, Some(Move { .. } | Paste)) {
            return false;
        }
        let now = caret.max(0) as usize;
        let typing = cause == Some(Typing);
        if typing {
            self.prompt_never_told(node, old, old_caret, (new, now));
        }
        let was = ((*old_caret).max(0) as usize).min(old.len());
        if let Some(columns) = self.terminal.as_ref().and_then(|t| t.columns).filter(|_| typing && now <= new.len()) {
            // As the caret says, and where it is ahead of the text (see below) from where that ended.
            for (was, now) in [(was, now), (written_to(old, was), written_to(new, now))] {
                let typed = past_the_edge((old, was), (new, now), columns).unwrap_or_default();
                let count = typed.chars().count();
                let held = typed_keys::held(&typed) && !typed.trim().is_empty();
                if count > 0 && (held || self.typed_keys.typed_in_order(count, self.unheard(), Instant::now())) {
                    if self.cfg.echo_characters {
                        self.say_typed(node, &typed);
                    }
                    return true;
                }
            }
        }
        // A caret read a moment after the text is ahead of it, in the empty rows below: then from where the text ended.
        let ended = || {
            let written = written_to(old, was);
            place_of(old, written, new).map(|from| (written, from))
        };
        // An editor that says above where the caret is draws that anew with every key: then by the row and the column.
        let by_row =
            || (typing && row_of(new, now) == row_of(old, was)).then(|| (was, line_around(new, now).start + was - line_around(old, was).start));
        let found = place_of(old, was, new).map(|from| (was, from)).or_else(ended).or_else(by_row);
        let Some((was, from)) = found.filter(|(_, from)| *from <= new.len()) else { return false };
        let line = line_around(new, from);
        let end = if (from..=line.end).contains(&now) {
            now
        } else {
            // The caret went on (Enter): to the end of the line, or to what stood after the caret.
            let rest: String = old[was..line_around(old, was).end].iter().collect();
            let after = rest.trim_end().chars().count();
            let stays = after > 0 && new[from..line.end].iter().collect::<String>().ends_with(rest.trim_end());
            if stays {
                line.end - after
            } else {
                line.end
            }
        };
        let typed: String = new[from..end].iter().filter(|c| **c != '\n').collect();
        let count = typed.chars().count();
        // A key held down is not told again as the keyboard repeats it.
        let waiting = self.typed_keys.waiting(Instant::now());
        let by_keys = self.typed_keys.typed_in_order(count, self.unheard(), Instant::now());
        // Never what was typed: only how much.
        tracing::debug!(count, waiting, unheard = self.unheard(), by_keys, ?cause, from, now, end = line.end, "a terminal shows what was typed");
        if cause == Some(Enter) && now > line.end {
            // The line is done with, and so are the keys before it (a password shows none of them).
            self.typed_keys.forget();
        }
        if count == 0 || !(by_keys || (typing && typed_keys::held(&typed))) {
            return false;
        }
        // A key that only moved the caret over a blank wrote none.
        if self.cfg.echo_characters && !(old == new && typed.trim().is_empty()) {
            self.say_typed(node, &typed);
        }
        old.splice(was..was, new[from..end].iter().copied());
        *old_caret = (was + end - from) as i32;
        typing && now == end
    }

    /// One toolkit's terminal tells that its screen was cleared, and leaves
    /// out that the shell wrote its prompt there after that: the text it
    /// gives has empty rows alone until the next key. The prompt that comes
    /// with what that key typed is put into `old`, as it stood there before.
    fn prompt_never_told(&self, node: &NodeId, old: &mut Vec<char>, old_caret: &mut i32, (new, now): (&[char], usize)) {
        let line = line_around(new, now);
        if new[..line.start].iter().chain(old.iter()).any(|c| *c != '\n') {
            return;
        }
        let Some(mut prompt) = self.prompts.get(node).map(|p| p.chars().collect::<Vec<char>>()) else { return };
        let stands = &new[line.start..line.end];
        if stands.starts_with(&prompt) && old.len() >= line.start {
            // The prompt is known without the blank it ends in.
            prompt.extend(stands.get(prompt.len()).filter(|c| **c == ' '));
            *old_caret = (line.start + prompt.len()) as i32;
            old.splice(line.start..line.start, prompt);
        }
    }

    /// Enter was pressed, and the shell drew the line of the command anew as
    /// it started (see `drawn_anew`). The line is put into `old` as it is
    /// now, so that it is not read with what the command writes: nobody has
    /// to hear what they typed. Once for an Enter: what a command writes
    /// later may look like a prompt. A shell that only put a command there,
    /// for the user to go on with, leaves the caret on it: that one is news.
    /// `prompts`: the one known as Enter was pressed, and the one there now
    /// (`cd` changes it, and a long command found may be taken for one).
    pub(super) fn command_drawn_anew(&mut self, prompts: [Option<String>; 2], old: &mut Vec<char>, old_caret: &mut i32, (new, caret): (&[char], i32)) {
        let Some(terminal) = self.terminal.as_mut().filter(|terminal| terminal.entered) else { return };
        let stood = line_around(old, (*old_caret).max(0) as usize);
        let now = place_of(old, stood.start, new).filter(|at| *at <= new.len());
        if now.is_some_and(|at| caret.max(0) as usize <= line_around(new, at).end) {
            return;
        }
        terminal.entered = false;
        let columns = terminal.columns.unwrap_or(usize::MAX);
        let anew = prompts.iter().flatten().find_map(|prompt| drawn_anew(prompt.trim(), columns, (old, stood), new));
        if let Some((stood, stands)) = anew {
            old.splice(stood.start..stood.end, new[stands.start..stands.end].iter().copied());
            *old_caret = (stood.start + stands.end - stands.start) as i32;
        }
    }

    /// `text`, which a terminal wrote and which ends where the caret is,
    /// without what the user typed ahead after the prompt it ends in.
    pub(super) fn without_typed_ahead(&mut self, node: &NodeId, text: &str) -> Option<String> {
        let (above, last) = text.rsplit_once('\n')?;
        let prompt = self.prompts.get(node)?;
        let ahead = last.strip_prefix(prompt.as_str())?.to_string();
        let left = format!("{above}\n{prompt}");
        if !self.typed_keys.typed_in_order(ahead.chars().count(), self.unheard(), Instant::now()) {
            return None;
        }
        if self.cfg.echo_characters {
            self.say_typed(node, &ahead);
        }
        Some(left)
    }
}

#[cfg(test)]
mod tests {
    use super::{drawn_anew, line_around, place_of};

    /// What is taken for the command in `new`, entered at `prompt` with the caret of `old` at the `|`.
    fn anew(prompt: &str, columns: usize, old: &str, new: &str) -> Option<String> {
        let chars = |text: &str| text.chars().collect::<Vec<char>>();
        let caret = old.chars().position(|c| c == '|').unwrap();
        let (old, new) = (chars(&old.replacen('|', "", 1)), chars(new));
        let (_, stands) = drawn_anew(prompt, columns, (&old, line_around(&old, caret)), &new)?;
        Some(new[stands.start..stands.end].iter().collect())
    }

    #[test]
    fn a_command_drawn_anew_is_found_in_all_its_rows_and_no_others() {
        let found = |command: &str| Some(command.to_string());
        assert_eq!(anew("[~]$", 80, "(search)`cd': cd w|", "[~]$ cd w\n[w]$ "), found("[~]$ cd w"));
        assert_eq!(anew("~ ❯", 80, "a\n~ ❯ make|", "a\n❯ make\nbuilt\n~ ❯ "), found("❯ make"));
        // The caret in the first row of two, and nothing drawn anew, or all of it; a blank where the row ends.
        assert_eq!(anew("$", 10, "$ |echo abc\ndef", "$ echo abc\ndef\nout\n$ "), None);
        assert_eq!(anew("~ $", 10, "~ $ |ec ab\ncdef", "$ ec ab cd\nef\nout\n~ $ "), found("$ ec ab cd\nef"));
        assert_eq!(anew("$", 10, "(s)`e': ec\nho abc def|", "$ echo abc\ndef\nout\n$ "), found("$ echo abc\ndef"));
        assert_eq!(anew("$", 10, "(s)`e': ec\nho ab def|", "$ echo ab\ndef\nout\n$ "), found("$ echo ab\ndef"));
        // A line across the terminal above the prompt; a command exactly as wide as the terminal.
        assert_eq!(anew("~ ❯", 10, "──────────\n~ ❯ make|", "──────────\n❯ make\nbuilt\n~ ❯ "), found("❯ make"));
        assert_eq!(anew("~ $", 10, "~ $ abcdef|", "~ $ abcdef\nout\n~ $ "), None);
        assert_eq!(anew("$", 10, "(s)`a': abcdefgh|", "$ abcdefgh\nout\n$ "), found("$ abcdefgh"));
        assert_eq!(anew("$", 20, "(search)`ec': echo a\n long one|", "$ echo a long one he\nre\na long one here\n$ "), found("$ echo a long one he\nre"));
        assert_eq!(anew("secret:", 40, "$\nsecret: |", "$\nsecret: no\n$ "), None);
        // What was suggested is gone; an answer to a question, and a line of nothing, are no command.
        assert_eq!(anew("$", 80, "$ make| all", "$ make\nbuilt\n$ "), found("$ make"));
        assert_eq!(anew("#", 80, "Go on? y|", "Go on? y\n# Title\n# "), None);
        assert_eq!(anew("#", 80, "# cat f\n|", "# cat f\n# Title\n# "), None);
    }

    fn place(old: &str, new: &str) -> Option<usize> {
        let chars = |text: &str| text.chars().collect::<Vec<char>>();
        place_of(&chars(old), old.chars().count(), &chars(new))
    }

    #[test]
    fn the_place_of_the_caret_is_found_on_a_screen_that_scrolled() {
        assert_eq!(place("one\n$ l", "one\n$ ls"), Some(7));
        assert_eq!(place("one\ntwo\n$ l", "two\n$ ls\nmusic\n$ "), Some(7));
        // The first row of a long line scrolled away, and its rest did not.
        let long = format!("{}{}", "a".repeat(80), "the end");
        assert_eq!(place(&format!("zero\n{long}\n$ l"), "the end\n$ ls\nmusic\n$ "), Some(11));
        assert_eq!(place(&format!("{long}\n$ l"), "the end\n$ ls"), Some(11));
        // Nothing but the prompt is left, or not even that.
        assert_eq!(place("one\n$ ", "$ x"), None);
        assert_eq!(place("one\n$ l", "new\nscreen"), None);
        assert_eq!(place("", "$ "), Some(0));
    }

    #[test]
    fn thousands_of_alike_lines_are_soon_compared() {
        let started = std::time::Instant::now();
        assert_eq!(place(&"y\n".repeat(20_000), &format!("{}n\n", "y\n".repeat(9_000))), None);
        assert!(started.elapsed() < std::time::Duration::from_secs(1), "took {:?}", started.elapsed());
    }
}
