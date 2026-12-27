//! What Auri says of add-ons by itself. "Add-on" is NVDA's "eklenti".

use super::*;

pub(super) fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    match (*message, language) {
        (AddonNotRunning, English) => "The add-on of this command is not running".into(),
        (AddonNotRunning, Turkish) => "Bu komutun eklentisi çalışmıyor".into(),
        (AddonFailed { name, started: true }, English) => format!("The add-on {name} stopped working"),
        (AddonFailed { name, started: true }, Turkish) => format!("{name} eklentisi çalışmayı durdurdu"),
        (AddonFailed { name, started: false }, English) => format!("The add-on {name} could not be started"),
        (AddonFailed { name, started: false }, Turkish) => format!("{name} eklentisi başlatılamadı"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
