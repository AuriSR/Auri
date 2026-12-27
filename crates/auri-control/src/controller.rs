//! What of a game controller stops speech, and how far its sticks are pushed first.

/// What of a game controller stops speech.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControllerInterrupt {
    #[default]
    Off,
    /// Its buttons and D-pad.
    Buttons,
    /// Those, and its sticks and triggers pushed past the dead zone.
    ButtonsAndSticks,
}

/// Speech stopped by a game controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControllerSettings {
    pub mode: ControllerInterrupt,
    /// How far, in percent, a stick is pushed before it stops speech.
    pub dead_zone: u8,
}

impl Default for ControllerSettings {
    fn default() -> Self {
        ControllerSettings { mode: ControllerInterrupt::Off, dead_zone: 25 }
    }
}
