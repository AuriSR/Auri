//! The words of Orca's notification presenter: the notifications said
//! before, and how long ago they came. In Orca's words, the Turkish of its
//! catalog.

use super::*;

pub(super) fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match *message {
        NoNotifications => fixed("No notification messages", "Bildirim iletisi yok"),
        NotificationsTop => fixed("Top", "Üst"),
        NotificationsBottom => fixed("Bottom", "Alt"),
        Ago { seconds } => ago(language, seconds),
        NotificationsCount { count } => match (language, count) {
            (English, 1) => "1 notification".into(),
            (English, n) => format!("{n} notifications"),
            (Turkish, n) => format!("{n} bildirim"),
        },
        _ => String::new(),
    }
}

/// Orca's: seconds under a minute, then minutes under an hour, hours under
/// a day, then days; each rounded.
fn ago(language: Language, seconds: u64) -> String {
    let rounded = |unit: u64| (seconds + unit / 2) / unit;
    let (count, unit) = if seconds < 60 {
        (seconds, 0)
    } else if rounded(60) < 60 {
        (rounded(60), 1)
    } else if rounded(3600) < 24 {
        (rounded(3600), 2)
    } else {
        (rounded(86_400), 3)
    };
    let (one, many, turkish) =
        [("second", "seconds", "saniye"), ("minute", "minutes", "dakika"), ("hour", "hours", "saat"), ("day", "days", "gün")][unit];
    match language {
        English => format!("{count} {} ago", if count == 1 { one } else { many }),
        Turkish => format!("{count} {turkish} önce"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
