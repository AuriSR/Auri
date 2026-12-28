//! What Auri says of add-ons by itself. "Add-on" is NVDA's "eklenti".

use super::*;
use crate::catalog::get;
use crate::say;

pub(super) fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    let fixed = |text| get(language, text).to_string();
    match *message {
        AddonNotRunning => fixed("The add-on of this command is not running"),
        AddonFailed { name, started: true } => say!(language, "The add-on {name} stopped working", name),
        AddonFailed { name, started: false } => say!(language, "The add-on {name} could not be started", name),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn an_add_on_that_stopped_and_one_that_never_started_are_told_apart_in_both_languages() {
        for language in [English, Turkish] {
            let stopped = text(language, &Message::AddonFailed { name: "Clock", started: true });
            let never = text(language, &Message::AddonFailed { name: "Clock", started: false });
            assert!(stopped.contains("Clock") && never.contains("Clock") && stopped != never, "{stopped} / {never}");
            assert!(!text(language, &Message::AddonNotRunning).is_empty());
        }
    }
}
