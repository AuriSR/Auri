//! The words of Orca's notification presenter: the notifications said
//! before, and how long ago they came. In Orca's words, the Turkish of its
//! catalog.

use super::*;
use crate::catalog::get;
use crate::count;

pub(super) fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match *message {
        NoNotifications => fixed("No notification messages"),
        NotificationsTop => fixed("Top"),
        NotificationsBottom => fixed("Bottom"),
        Ago { seconds } => ago(language, seconds),
        NotificationsCount { count } => count!(language, count, "1 notification", "{count} notifications"),
        _ => String::new(),
    }
}

/// Orca's: seconds under a minute, then minutes under an hour, hours under
/// a day, then days; each rounded.
fn ago(language: Language, seconds: u64) -> String {
    let rounded = |unit: u64| (seconds + unit / 2) / unit;
    if seconds < 60 {
        count!(language, seconds, "1 second ago", "{count} seconds ago")
    } else if rounded(60) < 60 {
        count!(language, rounded(60), "1 minute ago", "{count} minutes ago")
    } else if rounded(3600) < 24 {
        count!(language, rounded(3600), "1 hour ago", "{count} hours ago")
    } else {
        count!(language, rounded(86_400), "1 day ago", "{count} days ago")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn how_long_ago_is_said_in_the_largest_unit_rounded_as_orca_does() {
        assert_eq!(ago(English, 1), "1 second ago");
        assert_eq!(ago(English, 59), "59 seconds ago");
        assert_eq!(ago(English, 89), "1 minute ago");
        assert_eq!(ago(English, 90), "2 minutes ago");
        // 59.5 minutes is an hour.
        assert_eq!(ago(English, 3570), "1 hour ago");
        assert_eq!(ago(English, 23 * 3600), "23 hours ago");
        assert_eq!(ago(English, 86_400 * 3), "3 days ago");
        assert_eq!(ago(Turkish, 120), "2 dakika önce");
    }
}
