//! What NVDA's speech viewer asks: a window of Auri's interface that shows
//! what Auri says, as it says it.

use serde::{Deserialize, Serialize};

/// `speech-viewer.get` parameters: what the window has already, so that
/// the answer waits for news.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeechViewerGet {
    /// What was said after this sequence number of the output log. `None`:
    /// what was said since the viewer was turned on.
    #[serde(default)]
    pub since: Option<u64>,
    /// Whether the window knows that a lock screen is up.
    #[serde(default)]
    pub locked: bool,
    /// The time the viewer was turned on that the window shows, as the
    /// last answer said; `None` before the first.
    #[serde(default)]
    pub generation: Option<u64>,
    /// How long to wait for news, in milliseconds (at most 30 seconds);
    /// 0 answers at once.
    #[serde(default)]
    pub wait_ms: u64,
}

/// `speech-viewer.get` result.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeechViewerPage {
    /// Whether the viewer is on: when it is not, its window closes.
    pub shown: bool,
    /// Whether a lock screen is up: as one comes, the window's text is
    /// cleared, and its check box cannot be changed while it is.
    pub locked: bool,
    /// How many times the viewer was turned on: another than the window
    /// shows means it was turned off and on again, and what it shows is of before.
    #[serde(default)]
    pub generation: u64,
    /// What was said, each utterance by itself, oldest first.
    pub said: Vec<String>,
    /// The sequence number to ask from next.
    pub last: u64,
}

/// `speech-viewer.set` parameters: the viewer turned on or off, as its
/// menu item does and closing its window does.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeechViewerSet {
    pub shown: bool,
}
