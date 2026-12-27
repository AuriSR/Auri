//! Commands about the system and Auri itself that NVDA has among its global
//! commands: the time and the date (NVDA+F12), sleep mode (NVDA+Shift+S),
//! and input help (NVDA+1).
//!
//! Sleep mode is NVDA's `sleepMode` of an application, for one that speaks
//! by itself: while focus is in it, Auri says nothing of it, takes none of
//! its keys (browse mode, flat review's keypad), and runs no command but the
//! one that ends it. Waking it, what has focus is said afresh, as NVDA's
//! `gainFocus` says it. It lasts until Auri exits.
//!
//! Input help is NVDA's: while it is on, the whole keyboard is Auri's, and
//! each key is said by its name, with what the command on it does where it
//! was pressed (NVDA's `_handleInputHelp`: the key, then the description of
//! its script); nothing runs, and nothing reaches an application. Auri+1
//! again turns it off.

use super::*;

impl<P: Provider> Core<P> {
    /// Whether the event `kind` is of an application in sleep mode, and is
    /// not read: where focus went in it is only noted.
    pub(super) fn asleep_event(&mut self, kind: &EventKind) -> bool {
        if let EventKind::FocusGained(node) = kind {
            self.reported_focus = Some(node.clone());
            // Into one that sleeps, or out of it: its keys are its own, or Auri's again.
            self.apply_layers();
        }
        let Some(node) = control::event_node(kind) else { return false };
        if !self.asleep.contains(&node.app) {
            return false;
        }
        self.skip("an application in sleep mode", Some(node));
        true
    }

    /// Whether focus is in an application in sleep mode.
    pub(super) fn focus_asleep(&self) -> bool {
        self.reported_focus.as_ref().is_some_and(|f| self.asleep.contains(&f.app))
    }

    /// Auri+1: input help on and off (NVDA's `script_toggleInputHelp`).
    pub(super) fn toggle_input_help(&mut self, at: Instant) {
        // An add-on that holds the keys gives them back when this is run otherwise than by its key.
        self.addon_release_keys();
        let on = !self.helping;
        let switched = self.input_help.as_ref().is_some_and(|switch| switch(on));
        if on && !switched {
            return self.say_result(&self.msg(Message::KeyboardUnavailable), Some(at));
        }
        self.helping = on;
        let gesture = auri_i18n::gesture_display(self.cfg.language, "auri+1");
        self.say_result(&self.msg(Message::InputHelp { on, gesture: &gesture }), Some(at));
    }

    /// In input help, `gesture` was pressed, and `command` is what it runs
    /// there: said by the key's name, then what the command does. Auri+1
    /// turns input help off instead, as NVDA's own key does.
    pub(super) fn input_help_key(&mut self, gesture: &str, command: Option<&str>, at: Instant) {
        if self.addon_holds_key(gesture) || !self.helping {
            return;
        }
        if command == Some("help.input") {
            return self.toggle_input_help(at);
        }
        let mut words = vec![auri_i18n::gesture_display(self.cfg.language, gesture)];
        if let Some(spec) = command.and_then(crate::lookup_command) {
            words.push(auri_i18n::command_description(self.cfg.language, spec.id, spec.description));
        } else if let Some(profile) = command.and_then(crate::profile_of) {
            words.push(auri_i18n::profile_command_description(self.cfg.language, profile));
        } else if let Some(words_of_it) = command.and_then(|id| self.addon_command_words(id)) {
            words.push(words_of_it);
        }
        // Input help speaks whatever the speech mode, as NVDA's does on demand.
        self.on_demand = true;
        self.say_result(&words.join(". "), Some(at));
        self.on_demand = false;
    }

    /// Auri+Shift+S (laptop: Auri+Shift+Z): sleep mode on and off for the
    /// application focus is in (NVDA's `script_toggleCurrentAppSleepMode`).
    pub(super) async fn toggle_sleep(&mut self, at: Instant) {
        let Some(focus) = self.reported_focus.clone().or_else(|| self.tracker.focus.clone()) else {
            return self.say_result(&self.msg(Message::NoFocus), Some(at));
        };
        if self.asleep.remove(&focus.app) {
            self.apply_layers();
            self.say_result(&self.msg(Message::SleepMode { on: false }), Some(at));
            // What has focus is said afresh, as if it had just come there.
            self.on_focus(focus, Instant::now(), true).await;
        } else {
            self.stop_reading();
            self.asleep.insert(focus.app.clone());
            self.apply_layers();
            self.say_result(&self.msg(Message::SleepMode { on: true }), Some(at));
        }
    }

    /// Auri+F12: the time; pressed twice, the date (NVDA's `script_dateTime`),
    /// as the system's clock and zone have them.
    pub(super) fn read_time(&mut self, repeat: u8, at: Instant) {
        let now = jiff::ZonedDateTime::now();
        let text = self.msg(clock_message(&now, repeat));
        self.say_result(&text, Some(at));
    }
}

/// What Auri+F12 says at `now`, pressed `repeat` times.
pub(super) fn clock_message(now: &jiff::ZonedDateTime, repeat: u8) -> Message<'static> {
    let number = |n: i8| u8::try_from(n).unwrap_or(0);
    if repeat <= 1 {
        Message::Time { hour: number(now.hour()), minute: number(now.minute()) }
    } else {
        Message::Date { weekday: number(now.weekday().to_monday_zero_offset()), day: number(now.day()), month: number(now.month()), year: now.year() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_once_and_the_date_twice_as_windows_writes_them_in_each_language() {
        let at: jiff::ZonedDateTime = "2026-11-21T14:05:09[Europe/Istanbul]".parse().unwrap();
        let say = |language, repeat| auri_i18n::text(language, &clock_message(&at, repeat));
        assert_eq!(say(auri_i18n::Language::Turkish, 1), "14:05");
        assert_eq!(say(auri_i18n::Language::English, 1), "2:05 PM");
        assert_eq!(say(auri_i18n::Language::Turkish, 2), "21 Kasım 2026 Cumartesi");
        assert_eq!(say(auri_i18n::Language::English, 2), "Saturday, November 21, 2026");
        let midnight: jiff::ZonedDateTime = "2026-01-04T00:07:00[UTC]".parse().unwrap();
        assert_eq!(auri_i18n::text(auri_i18n::Language::English, &clock_message(&midnight, 1)), "12:07 AM");
        assert_eq!(auri_i18n::text(auri_i18n::Language::Turkish, &clock_message(&midnight, 2)), "4 Ocak 2026 Pazar");
    }
}
