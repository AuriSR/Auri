//! How what Auri said is kept to go back through it, and copied.

/// The settings for going back through what Auri said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaidSettings {
    /// How many things said are kept.
    pub kept: usize,
    pub after_copying: AfterCopying,
    /// Blanks at the start of what is copied are left out, and those at its end.
    pub trim_start: bool,
    pub trim_end: bool,
}

impl Default for SaidSettings {
    fn default() -> Self {
        SaidSettings { kept: 500, after_copying: AfterCopying::Beep, trim_start: false, trim_end: false }
    }
}

/// What tells that something said was copied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AfterCopying {
    Nothing,
    #[default]
    Beep,
    Speak,
    Both,
}

impl AfterCopying {
    /// From the value of the setting; an unknown one beeps.
    pub fn from_key(key: &str) -> AfterCopying {
        match key {
            "nothing" => AfterCopying::Nothing,
            "speak" => AfterCopying::Speak,
            "both" => AfterCopying::Both,
            _ => AfterCopying::Beep,
        }
    }

    pub fn beeps(self) -> bool {
        matches!(self, AfterCopying::Beep | AfterCopying::Both)
    }

    pub fn speaks(self) -> bool {
        matches!(self, AfterCopying::Speak | AfterCopying::Both)
    }
}
