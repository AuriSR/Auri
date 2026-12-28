//! The settings of speech stopped by a game controller, in the Keyboard
//! category. NVDA has no such settings: the Turkish is Auri's own.

use crate::settings::Words;

const fn words(key: &'static str, label: &'static str) -> Words {
    Words { key, category: "keyboard", label }
}

const MODE: &str = "keyboard.controller_speech_interrupt";

pub(crate) const SETTINGS: &[Words] = &[
    words(MODE, "Speech interrupt for game controllers"),
    words("keyboard.controller_dead_zone", "Game controller stick dead zone (%)"),
];

pub(crate) const CHOICES: &[(&str, &str, &str)] = &[
    (MODE, "off", "Off"),
    (MODE, "buttons", "Buttons and D-pad"),
    (MODE, "buttons_and_sticks", "Buttons, D-pad, and analog sticks"),
];

#[cfg(test)]
mod tests {
    use crate::Language::{English, Turkish};
    use crate::{choice_label, setting_category, setting_label};

    #[test]
    fn the_controller_settings_are_in_the_keyboard_category_with_their_choices() {
        assert_eq!(setting_category(super::MODE), "keyboard");
        assert_eq!(setting_label(English, "keyboard.controller_dead_zone"), "Game controller stick dead zone (%)");
        assert_eq!(choice_label(English, super::MODE, "buttons"), "Buttons and D-pad");
        assert_eq!(choice_label(Turkish, super::MODE, "buttons_and_sticks"), "Düğmeler, yön tuşları ve analog çubuklar");
    }
}
