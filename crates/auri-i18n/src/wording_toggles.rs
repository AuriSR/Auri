//! The words of NVDA's toggles and reports that came with its global
//! commands: synthesizer settings, sleep mode, input help, the time and
//! date, symbol level, typing echo, progress bars, focus and caret
//! following, braille tethering, links' destinations, the battery, the
//! clipboard, the screen's review, characters' code points.

use super::*;
use crate::catalog::get;
use crate::{context, count, say};

pub(super) fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match *message {
        SymbolLevel { level } => {
            let level = match level {
                "none" => get(language, context!("symbol level", "none")),
                "most" => get(language, context!("symbol level", "most")),
                "all" => get(language, context!("symbol level", "all")),
                _ => get(language, context!("symbol level", "some")),
            };
            say!(language, "Symbol level {level}", level)
        }
        // NVDA's words for its toggleReportCLDR, and its Turkish catalog's.
        CldrReporting { on: true } => fixed("report CLDR characters on"),
        CldrReporting { on: false } => fixed("report CLDR characters off"),
        DelayedDescriptions { on: true } => fixed("delayed character descriptions on"),
        DelayedDescriptions { on: false } => fixed("delayed character descriptions off"),
        // NVDA's toggles of its global commands, in the words of its Turkish
        // catalog. Auri echoes typing only in edit controls: NVDA's "Only in edit controls".
        TypedCharacters { on: true } => {
            fixed("Speak typed characters Only in edit controls")
        }
        TypedCharacters { on: false } => fixed("Speak typed characters Off"),
        TypedWords { on: true } => fixed("Speak typed words Only in edit controls"),
        TypedWords { on: false } => fixed("Speak typed words Off"),
        SpeakCommandKeys { on: true } => fixed("speak command keys on"),
        SpeakCommandKeys { on: false } => fixed("speak command keys off"),
        DynamicContent { on: true } => fixed("report dynamic content changes on"),
        DynamicContent { on: false } => fixed("report dynamic content changes off"),
        ProgressBarOutput { speak: false, beep: false } => fixed("No progress bar updates"),
        ProgressBarOutput { speak: true, beep: false } => fixed("Speak progress bar updates"),
        ProgressBarOutput { speak: false, beep: true } => fixed("Beep for progress bar updates"),
        ProgressBarOutput { speak: true, beep: true } => {
            fixed("Beep and speak progress bar updates")
        }
        FollowCaret { on: true } => fixed("caret moves review cursor on"),
        FollowCaret { on: false } => fixed("caret moves review cursor off"),
        FollowFocus { on: true } => fixed("focus moves navigator object on"),
        FollowFocus { on: false } => fixed("focus moves navigator object off"),
        // NVDA's "Braille tethered %s" (NVDA+Control+T), in the words of its Turkish catalog.
        BrailleTethered { to: "focus" } => fixed("Braille tethered to focus"),
        BrailleTethered { to: "review" } => fixed("Braille tethered to review"),
        BrailleTethered { .. } => fixed("Braille tethered automatically"),
        SettingNow { name, value } => say!(language, "{name}: {value}", name, value),
        // NVDA's automatic scrolling of a braille display (NVDA+Alt+K, L and J).
        AutomaticScrolling { on: true } => fixed("Automatic scrolling enabled"),
        AutomaticScrolling { on: false } => fixed("Automatic scrolling disabled"),
        ScrollRate { cells } => say!(language, "Scroll rate {cells}", cells),
        // Auri's own.
        OrcaAlongside { switch: None } => fixed("Orca is running too, so both will speak."),
        OrcaAlongside { switch: Some(switch) } => say!(language, "Orca is running too, so both will speak. If Orca was turned on with {switch}, press it again to turn it off.", switch),
        // NVDA's report of a link's destination (NVDA+K), in the words of its Turkish catalog.
        NotALink => fixed("Not a link."),
        LinkNoDestination => fixed("Link has no apparent destination"),
        LinkDestinationUnavailable => fixed("Unable to get the destination of this link."),
        Graphic => fixed("Graphic"),
        LinkDestinationTitle { name } => say!(language, "Destination of: {name}", name),
        // NVDA's power status (winAPI._powerTracking), in the words of its Turkish catalog.
        PowerUnknown => fixed("Unknown power status"),
        NoSystemBattery => fixed("No system battery"),
        PluggedIn => fixed("Plugged in"),
        Unplugged => fixed("Unplugged"),
        BatteryLeft { hours: 0, minutes: 0 } => fixed("Less than 1 minute remaining"),
        BatteryLeft { hours, minutes } => {
            let hour_text = (hours > 0).then(|| count!(language, hours, "1 hour", "{count} hours"));
            let minute_text = (minutes > 0).then(|| count!(language, minutes, "1 minute", "{count} minutes"));
            match (hour_text, minute_text) {
                (Some(hours), Some(minutes)) => say!(language, "{hours} and {minutes} remaining", hours, minutes),
                (Some(time), None) | (None, Some(time)) => say!(language, "{time} remaining", time),
                (None, None) => String::new(),
            }
        }
        // NVDA's report of the clipboard (NVDA+C).
        NoClipboardText => fixed("There is no text on the clipboard"),
        ClipboardTooLong { length } => count!(
            language,
            length,
            "The clipboard contains a large amount of text. It is 1 character long",
            "The clipboard contains a large amount of text. It is {count} characters long"
        ),
        NothingToReview => fixed("Nothing to review"),
        ReviewPartial => fixed("Not all of the window could be read"),
        ReviewCopied => fixed("Copied contents to clipboard."),
        ReviewAppended => fixed("Appended contents to clipboard."),
        LocationUnchanged => fixed("Location unchanged"),
        Unicode { code } => say!(language, "Unicode {code}", code),
        NoSynthSettings => fixed("No settings"),
        SleepMode { on: true } => fixed("Sleep mode on"),
        InputHelp { on: true, gesture } => say!(language, "input help on. Press {gesture} again to turn it off.", gesture),
        InputHelp { on: false, .. } => fixed("input help off"),
        SleepMode { on: false } => fixed("Sleep mode off"),
        // As Windows writes them, which is what NVDA says: in Turkish the
        // 24-hour clock and "21 Kasım 2026 Cumartesi" (tr-TR), in English
        // "2:05 PM" and "Saturday, November 21, 2026" (en-US).
        Time { hour, minute } => {
            let hour12 = if hour % 12 == 0 { 12 } else { hour % 12 };
            let (hour24, minute) = (format!("{hour:02}"), format!("{minute:02}"));
            // Translators: The time. Write {hour24} in place of {hour12} for a clock of 24 hours, and leave AM and PM out then.
            match hour < 12 {
                true => say!(language, "{hour12}:{minute} AM", hour12, hour24, minute),
                false => say!(language, "{hour12}:{minute} PM", hour12, hour24, minute),
            }
        }
        Date { weekday, day, month, year } => {
            // Translators: A whole date, with the day of the week, as it is read aloud: Saturday, November 21, 2026.
            say!(
                language,
                "{weekday}, {month} {day}, {year}",
                weekday = weekday_name(language, weekday),
                month = month_name(language, month),
                day,
                year
            )
        }
        // As the settings window names the voice that is not set.
        DefaultVoice => fixed("Default"),
        // As the settings window names the variant that is not set.
        NoVariant => fixed("None"),
        // NVDA's words for a boolean setting of the ring (synthSettingsRing).
        OnOff { on: true } => fixed("on"),
        OnOff { on: false } => fixed("off"),
        _ => String::new(),
    }
}

/// A day of the week, from Monday, which is 0.
fn weekday_name(language: Language, day: u8) -> &'static str {
    match day {
        0 => get(language, context!("date", "Monday")),
        1 => get(language, context!("date", "Tuesday")),
        2 => get(language, context!("date", "Wednesday")),
        3 => get(language, context!("date", "Thursday")),
        4 => get(language, context!("date", "Friday")),
        5 => get(language, context!("date", "Saturday")),
        _ => get(language, context!("date", "Sunday")),
    }
}

/// A month as it stands in a date, from January, which is 1.
fn month_name(language: Language, month: u8) -> &'static str {
    match month {
        0 | 1 => get(language, context!("date", "January")),
        2 => get(language, context!("date", "February")),
        3 => get(language, context!("date", "March")),
        4 => get(language, context!("date", "April")),
        5 => get(language, context!("date", "May")),
        6 => get(language, context!("date", "June")),
        7 => get(language, context!("date", "July")),
        8 => get(language, context!("date", "August")),
        9 => get(language, context!("date", "September")),
        10 => get(language, context!("date", "October")),
        11 => get(language, context!("date", "November")),
        _ => get(language, context!("date", "December")),
    }
}
