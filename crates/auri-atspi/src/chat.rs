//! New messages of a chat program, and that somebody is typing to the user,
//! as they come into the history of a conversation.
//!
//! Nothing on the accessibility bus says that such a history is live. It is
//! told by what it is: a text of many lines that cannot be edited, in a
//! scroll pane (Orca's `is_chat_room_message`), and in a page tab, which the
//! program's other texts (its log viewer) are not. So it is done for the
//! programs known to be built so, and only while they are what the user is in.
//!
//! Pidgin writes that somebody is typing at the end of the same history, on
//! a line of its own and in a lighter font than any message, puts a blank
//! line in its place while they pause, and takes it away when the message
//! comes. Insertions that follow one another may be reported as one: the
//! font tells where the message ends and the notice starts, read from what
//! the history still holds of what was put in.
//!
//! Konversation is built with Qt: the history of a channel is a page of text
//! that is only read, in no page tab that says so. Qt reports a change of the
//! formatting as text taken out and put in again, and when old lines go at the
//! top, a new one still at the place it had before. So only what stands after
//! all that was there is a message, and only of the channel that is shown.

use super::document::raw;
use super::*;

/// How a program shows its conversations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Built {
    LikePidgin,
    LikeKonversation,
}

/// The names of the programs whose conversations are told so.
const PROGRAMS: [(&str, Built); 2] = [("pidgin", Built::LikePidgin), ("konversation", Built::LikeKonversation)];
/// How long a notice that somebody is typing is not said again in one conversation without a message between.
const NOTICE_AGAIN: Duration = Duration::from_secs(10);
/// Texts remembered as being a history or none.
const MAX_REMEMBERED: usize = 200;
/// How long a text found to be no history is not asked about again: one may be written into before it is put in its window.
const ASKED_AGAIN: Duration = Duration::from_secs(5);
/// Objects above a history looked at for its page tab.
const MAX_DEPTH: usize = 16;
/// Characters of old lines that may have gone from the top of a channel between a message and Auri's look at it.
const LINES_GONE: i32 = 4000;
/// Characters kept of what was told of a channel.
const MOST_TOLD: usize = 4000;
/// The weight of the font of messages; that of a notice is lighter.
const NORMAL_WEIGHT: i32 = 400;
/// Objects of a new window looked at for its history.
const MAX_SEARCHED: usize = 120;

/// A text something was put into.
struct Known {
    is_history: bool,
    asked: tokio::time::Instant,
    /// When a notice was said last.
    noticed: Option<tokio::time::Instant>,
    /// How far the history of Konversation was told: where the message said last ends, and what was told up to there.
    told_to: i32,
    told: String,
}

impl Known {
    fn is_settled(&self) -> bool {
        self.is_history || self.asked.elapsed() < ASKED_AGAIN
    }
}

/// What the reader of changes knows of the conversations.
#[derive(Default)]
pub(super) struct Conversations {
    texts: HashMap<NodeId, Known>,
}

/// The part of `inserted` that the history still holds, `now` being what
/// stands there: all of it while nothing changed since; the lines after a
/// notice that was taken away; or those before one written over.
fn still_there(inserted: &[char], now: &[char]) -> std::ops::Range<usize> {
    if inserted == now {
        return 0..inserted.len();
    }
    let lines: Vec<usize> = inserted.iter().enumerate().filter(|(_, c)| **c == '\n').map(|(i, _)| i).collect();
    let after = lines.iter().copied().find(|i| now.starts_with(&inserted[*i..])).unwrap_or(inserted.len());
    let before = lines.iter().rev().copied().find(|i| now.starts_with(&inserted[..*i])).unwrap_or(0);
    if inserted.len() - after >= before {
        after..inserted.len()
    } else {
        0..before
    }
}

/// Where `text` ends, in characters, the last time it stands in `now`. Qt
/// ends a paragraph with a sign of its own in what it reports, and with a
/// line break in the text.
fn end_of_last(now: &str, text: &str) -> Option<i32> {
    let plain = |text: &str| text.replace(['\u{2028}', '\u{2029}'], "\n");
    let (now, text) = (plain(now), plain(text));
    // The line break before it is gone with the line it ended.
    let text = text.trim_start_matches('\n');
    let at = now.rfind(text)?;
    i32::try_from(now[..at + text.len()].chars().count()).ok()
}

/// `text` was told after `told`, of which no more is kept than the longest line may need.
fn add_told(told: &mut String, text: &str) {
    told.push_str(text);
    let gone = told.chars().count().saturating_sub(MOST_TOLD);
    told.drain(..told.char_indices().nth(gone).map_or(0, |(at, _)| at));
}

/// Where a message of Konversation reported as `length` characters put in at
/// `start` stands in a history that has `count` now and was told up to
/// `told_to`, `told` being whether what was told up to there ends with the same
/// words. None of what is no message at its end: a line that is formatted anew.
fn message_at(told_to: i32, start: i32, length: i32, count: i32, told: bool) -> Option<i32> {
    // Lines went at the top, or all of it did, and this came after them: there is less text than was told, or this
    // stands at the end though it was put in before the place that was told. In a history that is as long as it was,
    // that may be the last line formatted anew.
    let at_the_end = start + length == count && (count > told_to || !told);
    let told_to = if count < told_to || at_the_end { (count - length).max(0) } else { told_to };
    if start < told_to {
        return None;
    }
    // Past the end: at the place it had before the lines at the top went.
    Some(start.min(count - length)).filter(|start| *start >= 0)
}

fn is_notice_font(attributes: &HashMap<String, String>) -> bool {
    attributes.get("weight").and_then(|w| w.parse::<i32>().ok()).is_some_and(|w| w < NORMAL_WEIGHT)
}

impl AtspiProvider {
    /// True when the application `bus` is a chat program known here.
    pub(crate) fn is_chat_program(&self, bus: &str) -> bool {
        self.chat_built(bus).is_some()
    }

    fn chat_built(&self, bus: &str) -> Option<Built> {
        let apps = self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let name = &apps.get(bus)?.name;
        PROGRAMS.iter().find(|(program, _)| name.eq_ignore_ascii_case(program)).map(|(_, built)| *built)
    }

    async fn is_history(&self, n: &NodeId) -> AxResult<bool> {
        let states = self.states(n).await?;
        if self.chat_built(&n.app) == Some(Built::LikeKonversation) {
            let read = states.contains(State::ReadOnly) && states.contains(State::MultiLine) && states.contains(State::Focusable);
            return Ok(read && !states.contains(State::Editable) && matches!(self.raw_role(n).await?, raw::LABEL | raw::TEXT));
        }
        if states.contains(State::Editable) || !states.contains(State::MultiLine) || self.raw_role(n).await? != raw::TEXT {
            return Ok(false);
        }
        let Some(pane) = self.parent_of(n).await? else { return Ok(false) };
        if self.raw_role(&pane).await? != raw::SCROLL_PANE {
            return Ok(false);
        }
        let mut current = pane;
        for _ in 0..MAX_DEPTH {
            let Some(parent) = self.parent_of(&current).await?.filter(|p| &*p.path != ROOT_PATH) else { return Ok(false) };
            if self.raw_role(&parent).await? == raw::PAGE_TAB {
                return Ok(true);
            }
            current = parent;
        }
        Ok(false)
    }

    /// Whether the history is the one the user has before them. Pidgin has one in each of its windows.
    async fn is_shown_history(&self, n: &NodeId) -> bool {
        self.chat_built(&n.app) != Some(Built::LikeKonversation) || self.states(n).await.is_ok_and(|states| states.contains(State::Showing))
    }

    /// The message and the notice in `text`, put into the history `n` at `start`.
    async fn message_and_notice(&self, n: &NodeId, start: i32, text: &str) -> AxResult<(String, String)> {
        let inserted: Vec<char> = text.chars().collect();
        let length = i32::try_from(inserted.len()).map_err(|_| AxError::Gone)?;
        let range = |from: i32, to: i32| async move { self.caller.call::<_, String>(&n.app, &n.path, IFACE_TEXT, "GetText", &(from, to)).await };
        let now: Vec<char> = range(start, start.saturating_add(length)).await?.chars().collect();
        let kept = still_there(&inserted, &now);
        let kept = &inserted[kept];
        if kept.iter().all(|c| c.is_whitespace()) {
            return Ok(Default::default());
        }
        let all = |part: &[char]| part.iter().collect::<String>();
        let last = start.saturating_add(i32::try_from(kept.len()).unwrap_or(length)) - 1;
        let (attributes, run, _): (HashMap<String, String>, i32, i32) =
            self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetAttributeRun", &(last, true)).await?;
        // Light text somebody wrote comes after their name; a notice begins its line.
        if !is_notice_font(&attributes) || !(run <= 0 || range(run - 1, run + 1).await?.contains('\n')) {
            return Ok((all(kept), String::new()));
        }
        let split = usize::try_from(run.saturating_sub(start)).unwrap_or(0).min(kept.len());
        Ok((all(&kept[..split]), all(&kept[split..])))
    }

    /// What is said of the new window `window` of a chat program: the last
    /// line of the history in it. The message that begins a conversation is
    /// in its window as that comes, and is not reported as put in.
    pub(super) async fn conversation_opened(&self, window: &NodeId) -> Option<String> {
        let mut waiting = std::collections::VecDeque::from([window.clone()]);
        for _ in 0..MAX_SEARCHED {
            let at = waiting.pop_front()?;
            // Asked of every text of the window, the one a message is typed into among them.
            // A window of Konversation holds the histories of all channels, and only one of them is shown.
            if self.is_history(&at).await.unwrap_or(false) && self.is_shown_history(&at).await {
                let text: String = self.caller.call(&at.app, &at.path, IFACE_TEXT, "GetText", &(0i32, -1i32)).await.ok()?;
                let last = text.lines().map(str::trim).rfind(|line| !line.is_empty())?;
                return Some(last.chars().take(live::MAX_CHARS).collect());
            }
            waiting.extend(self.children(&at).await.unwrap_or_default());
        }
        None
    }

    /// What is said for `text`, put into an object of a chat program at `start`.
    pub(super) async fn chat_said(&self, known: &mut Conversations, n: &NodeId, start: i32, text: &str) -> Option<String> {
        if text.trim().is_empty() {
            return None;
        }
        if !known.texts.get(n).is_some_and(Known::is_settled) {
            let is_history = self.is_history(n).await.ok()?;
            if known.texts.len() >= MAX_REMEMBERED {
                known.texts.clear();
            }
            known.texts.insert(n.clone(), Known { is_history, asked: tokio::time::Instant::now(), noticed: None, told_to: 0, told: String::new() });
        }
        if self.chat_built(&n.app) == Some(Built::LikeKonversation) {
            return self.channel_said(known.texts.get_mut(n).filter(|k| k.is_history)?, n, start, text).await;
        }
        let noticed = &mut known.texts.get_mut(n).filter(|k| k.is_history)?.noticed;
        let (message, notice) = self.message_and_notice(n, start, text).await.ok()?;
        let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (message, notice) = (words(&message), words(&notice));
        if !message.is_empty() {
            *noticed = None;
        }
        let notice = if notice.is_empty() || noticed.is_some_and(|at| at.elapsed() < NOTICE_AGAIN) {
            String::new()
        } else {
            *noticed = Some(tokio::time::Instant::now());
            notice
        };
        let said = [message, notice].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        Some(said.chars().take(live::MAX_CHARS).collect()).filter(|s: &String| !s.is_empty())
    }

    /// What is said for `text`, put into the history `n` of a channel of Konversation at `start`.
    async fn channel_said(&self, known: &mut Known, n: &NodeId, start: i32, text: &str) -> Option<String> {
        let length = i32::try_from(text.chars().count()).ok()?;
        let count = self.int_property(n, "CharacterCount").await.ok()?;
        let start = message_at(known.told_to, start, length, count, known.told.ends_with(text))?;
        // Lines that went since are missing before it: it is looked for as far back as they may have been long.
        let from = (start - LINES_GONE).max(0);
        let now: String = self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetText", &(from, start + length)).await.ok()?;
        let end = end_of_last(&now, text)?;
        known.told_to = from + end;
        // One message may come in several pieces, and be formatted anew as a whole.
        add_told(&mut known.told, text);
        if !self.is_shown_history(n).await {
            return None;
        }
        let said = text.split_whitespace().collect::<Vec<_>>().join(" ");
        Some(said.chars().take(live::MAX_CHARS).collect()).filter(|s: &String| !s.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(inserted: &str, now: &str) -> String {
        let (inserted, now): (Vec<char>, Vec<char>) = (inserted.chars().collect(), now.chars().collect());
        inserted[still_there(&inserted, &now)].iter().collect()
    }

    #[test]
    fn what_was_taken_away_again_is_not_said() {
        assert_eq!(kept("\nAda: hi", "\nAda: hi"), "\nAda: hi");
        // The notice went before it was read; the message put in with it stays.
        assert_eq!(kept("\nAda: hi\nAda is typing", "\nAda: hi\nBob: ho"), "\nAda: hi");
        assert_eq!(kept("\n \nAda: hi", "\nAda: hi"), "\nAda: hi");
        assert_eq!(kept("\nAda is typing", ""), "");
        assert_eq!(kept("\nAda is typing", "\nBob: hello"), "");
    }

    #[tokio::test(start_paused = true)]
    async fn a_text_that_was_no_history_is_asked_about_again_later() {
        let known = |is_history| Known { is_history, asked: tokio::time::Instant::now(), noticed: None, told_to: 0, told: String::new() };
        let (history, other) = (known(true), known(false));
        assert!(history.is_settled() && other.is_settled());
        tokio::time::advance(ASKED_AGAIN).await;
        assert!(history.is_settled() && !other.is_settled());
    }

    #[test]
    fn a_message_of_a_channel_stands_after_all_that_was_told() {
        // The first one, and the next.
        assert_eq!(message_at(0, 0, 20, 20, false), Some(0));
        assert_eq!(message_at(20, 20, 10, 30, false), Some(20));
        // Two came before the first was looked at.
        assert_eq!(message_at(20, 20, 10, 45, false), Some(20));
        // A line above is formatted anew, or the last one, or a part of it.
        assert_eq!(message_at(30, 5, 10, 30, false), None);
        assert_eq!(message_at(30, 20, 10, 30, true), None);
        assert_eq!(message_at(30, 25, 5, 30, true), None);
        // Lines went at the top: it is reported where it was put in, or where it stands.
        assert_eq!(message_at(500, 500, 60, 520, false), Some(460));
        assert_eq!(message_at(500, 500, 40, 480, false), Some(440));
        assert_eq!(message_at(500, 440, 40, 480, false), Some(440));
        // They went, and the history is longer than before all the same, or as long.
        assert_eq!(message_at(500, 460, 60, 520, false), Some(460));
        assert_eq!(message_at(500, 460, 60, 520, true), Some(460), "someone wrote the same again");
        assert_eq!(message_at(500, 460, 40, 500, false), Some(460));
        // A message that came in two pieces is formatted anew as one.
        let mut told = String::new();
        for piece in ["\u{2029}Bob: ho", "\u{2029}Ada: ", "hi there"] {
            add_told(&mut told, piece);
        }
        assert_eq!(message_at(30, 17, 13, 30, told.ends_with("Ada: hi there")), None);
        // Not all of a long history is kept.
        add_told(&mut told, &"ı".repeat(MOST_TOLD + 5));
        assert_eq!(told, "ı".repeat(MOST_TOLD));
        // The channel was cleared.
        assert_eq!(message_at(500, 0, 30, 30, false), Some(0));
        // More than there is.
        assert_eq!(message_at(0, 0, 50, 20, false), None);
        // Looked for where the lines that went have left it.
        assert_eq!(end_of_last("ı hi\nyou\n", "\u{2029}you"), Some(8));
        assert_eq!(end_of_last("you\nand me", "\u{2029}you"), Some(3));
        assert_eq!(end_of_last("hi\nyou", "me"), None);
    }

    #[test]
    fn a_notice_is_in_a_lighter_font() {
        let of = |weight: &str| HashMap::from([("weight".to_string(), weight.to_string())]);
        assert!(is_notice_font(&of("300")));
        assert!(!is_notice_font(&of("400")) && !is_notice_font(&of("700")) && !is_notice_font(&of("")) && !is_notice_font(&HashMap::new()));
    }
}
