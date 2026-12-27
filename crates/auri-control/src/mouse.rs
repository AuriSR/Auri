//! How the mouse is followed: NVDA's Mouse settings, as the state owner
//! works by them.

/// How much of the text under the pointer is said (NVDA's "Text unit resolution").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseTextUnit {
    Character,
    Word,
    Line,
    #[default]
    Paragraph,
}

impl MouseTextUnit {
    /// Every unit, in the order the command goes through them.
    pub const ALL: [MouseTextUnit; 4] = [MouseTextUnit::Character, MouseTextUnit::Word, MouseTextUnit::Line, MouseTextUnit::Paragraph];

    /// The value of the setting.
    pub fn key(self) -> &'static str {
        match self {
            MouseTextUnit::Character => "character",
            MouseTextUnit::Word => "word",
            MouseTextUnit::Line => "line",
            MouseTextUnit::Paragraph => "paragraph",
        }
    }

    /// The unit a value of the setting names; the default for any other.
    pub fn from_key(key: &str) -> MouseTextUnit {
        MouseTextUnit::ALL.into_iter().find(|u| u.key() == key).unwrap_or_default()
    }

    /// The unit after this one, the first after the last.
    pub fn next(self) -> MouseTextUnit {
        let at = MouseTextUnit::ALL.iter().position(|u| *u == self).unwrap_or(0);
        MouseTextUnit::ALL[(at + 1) % MouseTextUnit::ALL.len()]
    }
}

/// NVDA's Mouse settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseSettings {
    /// The pointer's new shape is said.
    pub report_shape: bool,
    /// What is under the pointer is said as it moves.
    pub tracking: bool,
    pub text_unit: MouseTextUnit,
    /// The object the pointer comes onto is said before its text.
    pub report_object: bool,
    /// Moves and clicks that programs send are left alone.
    pub ignore_injected: bool,
}

impl Default for MouseSettings {
    fn default() -> Self {
        MouseSettings { report_shape: false, tracking: true, text_unit: MouseTextUnit::Paragraph, report_object: false, ignore_injected: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_units_go_round_from_the_character_to_the_paragraph() {
        assert_eq!(MouseTextUnit::Character.next(), MouseTextUnit::Word);
        assert_eq!(MouseTextUnit::Paragraph.next(), MouseTextUnit::Character);
        assert_eq!(MouseTextUnit::from_key("line"), MouseTextUnit::Line);
        assert_eq!(MouseTextUnit::from_key("page"), MouseTextUnit::Paragraph);
        assert_eq!(MouseTextUnit::Word.key(), "word");
    }
}
