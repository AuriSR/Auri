//! The settings of the Resource Monitor.

/// How it is told that the computer was connected to a wireless network, or disconnected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WifiNotices {
    Off,
    Message,
    Sound,
    #[default]
    Both,
}

impl WifiNotices {
    /// From the value of the setting; anything else is the default.
    pub fn from_key(value: &str) -> WifiNotices {
        match value {
            "off" => WifiNotices::Off,
            "message" => WifiNotices::Message,
            "sound" => WifiNotices::Sound,
            _ => WifiNotices::Both,
        }
    }

    /// Whether it is said, where a sound can be heard.
    pub fn said(self) -> bool {
        matches!(self, WifiNotices::Message | WifiNotices::Both)
    }

    pub fn sounds(self) -> bool {
        matches!(self, WifiNotices::Sound | WifiNotices::Both)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceSettings {
    /// The keys of the Resource Monitor stay on from the first press of its
    /// command; else they go off after one report unless it is pressed twice.
    pub lock_at_once: bool,
    pub fahrenheit: bool,
    pub wifi_notices: WifiNotices,
    /// `traditional`, `alternative`, `verbose`, `iec` or `si`.
    pub size_notation: String,
}

impl Default for ResourceSettings {
    fn default() -> Self {
        ResourceSettings { lock_at_once: true, fahrenheit: false, wifi_notices: WifiNotices::Both, size_notation: "alternative".into() }
    }
}
