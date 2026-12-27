//! Orca's notification presenter: the notifications Auri said are kept, the
//! last 55, to be said again (the last one, or the one before or after the
//! one said last, each with how long ago it came) or listed in a window of
//! their own (the newest first, with Clear and Close). Nothing is kept
//! beyond the run.

use super::*;
use auri_protocol::{NotificationRow, NotificationsDescription};
use auri_rules::Fragment;
use std::collections::VecDeque;
use std::time::SystemTime;

/// How many notifications are kept, as Orca keeps.
pub const MAX_KEPT: usize = 55;
/// What the list of them may take on a line of the control protocol, as
/// written there: the oldest that do not fit are left out of it.
const MAX_LISTED_BYTES: usize = auri_protocol::MAX_LINE / 2;

#[derive(Default)]
pub(super) struct History {
    /// The oldest first: what was said, and when, by the clock of the
    /// computer (a time of the run would not count a suspend).
    kept: VecDeque<(String, SystemTime)>,
    /// The one the commands said last, counted from the newest, 0: Orca's
    /// index from the end of its list, which a new one does not change.
    from_newest: usize,
}

impl History {
    /// A notification was said.
    pub(super) fn keep(&mut self, text: String) {
        if self.kept.len() >= MAX_KEPT {
            self.kept.pop_front();
        }
        self.kept.push_back((text, SystemTime::now()));
    }

    fn clear(&mut self) {
        self.kept.clear();
        self.from_newest = 0;
    }

    /// The notification that many from the newest, and how many seconds ago it came.
    fn get(&self, from_newest: usize) -> Option<(&str, u64)> {
        let index = self.kept.len().checked_sub(from_newest + 1)?;
        let (text, came) = self.kept.get(index)?;
        Some((text, SystemTime::now().duration_since(*came).unwrap_or_default().as_secs()))
    }
}

/// What a row takes in JSON besides its two strings: `{"text":"","received":""},`.
const ROW_FRAME: usize = 27;

/// The bytes a string takes as a JSON string, at most: a quote or a
/// backslash is escaped, a control character written as `\u00XX`.
fn written_len(text: &str) -> usize {
    text.chars()
        .map(|c| {
            if c < ' ' {
                6
            } else if matches!(c, '"' | '\\') {
                2
            } else {
                c.len_utf8()
            }
        })
        .sum()
}

impl<P: Provider> Core<P> {
    /// A notification was said: it is kept.
    pub(super) fn keep_notification(&mut self, text: &str) {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.is_empty() {
            self.notifications.keep(text);
        }
    }

    /// Run a command of the notifications said before. False when `id` is none of those.
    pub(super) fn notification_command(&mut self, id: &str, at: Instant) -> bool {
        let history = &self.notifications;
        let (count, current) = (history.kept.len(), history.from_newest);
        if !id.starts_with("notifications.") {
            return false;
        }
        if count == 0 {
            self.say_result(&self.msg(Message::NoNotifications), Some(at));
            return true;
        }
        match id {
            "notifications.last" => self.say_notification(None, 0, at),
            // Orca's: at the oldest, "Top" and the oldest again; at the newest, "Bottom".
            "notifications.previous" if current + 1 >= count => self.say_notification(Some(Message::NotificationsTop), current, at),
            "notifications.previous" => self.say_notification(None, current + 1, at),
            "notifications.next" if current == 0 => self.say_notification(Some(Message::NotificationsBottom), 0, at),
            "notifications.next" => self.say_notification(None, current - 1, at),
            "notifications.list" => {
                if !(self.windows && self.interface.as_ref().is_some_and(|open| open("notifications"))) {
                    let failed = if self.interface.is_some() { Message::InterfaceNotStarted } else { Message::MenuNotAvailable };
                    self.say_result(&self.msg(failed), Some(at));
                }
            }
            _ => return false,
        }
        true
    }

    /// The notification that many from the newest, with how long ago it
    /// came; after `edge`, the word that there is none further.
    fn say_notification(&mut self, edge: Option<Message<'_>>, from_newest: usize, at: Instant) {
        let Some((text, seconds)) = self.notifications.get(from_newest) else { return };
        let said = format!("{text} {}", self.msg(Message::Ago { seconds }));
        self.notifications.from_newest = from_newest;
        self.braille_result(&said);
        let mut fragments: Vec<Fragment> = edge.map(|edge| Fragment::Message(self.msg(edge))).into_iter().collect();
        fragments.push(Fragment::Message(said));
        let keep = self.last_said.take();
        self.say(Presentation { fragments }, None, Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
        self.last_said = keep;
    }

    /// The window of the notifications asks what it lists, or has them forgotten.
    pub(super) fn on_notifications_request(&mut self, request: auri_control::CoreRequest) {
        use auri_control::CoreRequest;
        match request {
            CoreRequest::NotificationsDescribe(reply) => {
                let mut notifications = Vec::new();
                let mut budget = MAX_LISTED_BYTES;
                for (text, seconds) in (0..self.notifications.kept.len()).filter_map(|i| self.notifications.get(i)) {
                    let row = NotificationRow { text: text.to_string(), received: self.msg(Message::Ago { seconds }) };
                    let Some(left) = budget.checked_sub(written_len(&row.text) + written_len(&row.received) + ROW_FRAME) else { break };
                    budget = left;
                    notifications.push(row);
                }
                let title = self.msg(Message::NotificationsCount { count: notifications.len() });
                let _ = reply.send(NotificationsDescription { title, notifications });
            }
            CoreRequest::NotificationsClear(reply) => {
                // As Orca's: said, and the window closes.
                self.notifications.clear();
                let text = self.msg(Message::NoNotifications);
                self.say_result(&text, None);
                let _ = reply.send(());
            }
            _ => {}
        }
    }
}
