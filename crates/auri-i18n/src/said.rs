//! The words for going back through what Auri said: what its commands say,
//! the title of its window, and its settings, which are among those of
//! speech.

use crate::catalog::get;
use crate::settings::{words, Words};
use crate::Language;

/// Something Auri says of what it said before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// The text was copied.
    Copied,
    /// What Auri says is recorded from now on.
    RecordingStarted,
    AlreadyRecording,
    NotRecording,
    /// The recording ended, and is on the clipboard.
    RecordingCopied,
    /// The title of the window that shows all of it.
    Title,
    /// The last line of that window, when there is more than it shows.
    Older,
}

/// The words for `what` in `language`.
pub fn said_text(language: Language, what: Said) -> &'static str {
    let fixed = |text| get(language, text);
    match what {
        Said::Copied => fixed("Copied"),
        Said::RecordingStarted => fixed("Started recording speech"),
        Said::AlreadyRecording => fixed("Already recording speech"),
        Said::NotRecording => fixed("Not currently recording speech"),
        Said::RecordingCopied => fixed("Recorded speech copied to clipboard"),
        // Translators: The title of a window that lists what Auri has said, the newest first
        Said::Title => fixed("What Auri said"),
        Said::Older => fixed("Older announcements do not fit here"),
    }
}

pub(crate) const SETTINGS: &[Words] = &[
    words("speech.announcements_kept", "speech", "Number of announcements to keep for going back"),
    words("speech.after_copying", "speech", "After copying an announcement"),
    words("speech.trim_start_when_copying", "speech", "Trim whitespace from start when copying an announcement"),
    words("speech.trim_end_when_copying", "speech", "Trim whitespace from end when copying an announcement"),
];

pub(crate) const CHOICES: &[(&str, &str, &str)] = &[
    ("speech.after_copying", "nothing", "Do nothing"),
    ("speech.after_copying", "beep", "Beep"),
    ("speech.after_copying", "speak", "Speak"),
    ("speech.after_copying", "both", "Speak and beep"),
];
