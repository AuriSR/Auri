//! NVDA's global commands that switch a setting, each said in NVDA's words
//! and kept as the other commands that change a setting are: typed
//! characters (NVDA+2) and words (NVDA+3), dynamic content changes
//! (NVDA+5), the caret moving the review cursor (NVDA+6), the focus moving
//! the navigator object (NVDA+7), progress bar output (NVDA+U), and command
//! keys (NVDA+4), whose names are said here too.
//!
//! NVDA's typed characters and words go through three modes: off, only in
//! edit controls, always. Auri echoes typing only where text is edited
//! (it is never told which key was typed elsewhere), so its two are off and
//! only in edit controls.

use super::*;
use auri_control::SettingValue;

/// Whether the name of the key pressed last was said (NVDA's command keys).
/// The input layer sends a name just before the report of its key: until
/// another key is reported, what is said is queued after the name.
#[derive(Default)]
pub(super) struct KeyNamed {
    said: bool,
    /// A name came, and the report of its key not yet.
    pending: bool,
}

impl KeyNamed {
    fn named(&mut self, said: bool) {
        self.said = said;
        self.pending = true;
    }

    /// A key was reported (a key the application gets, an Auri command, a
    /// key that is no command): the report of the key named just before, or
    /// of a key not named, whose result speaks as it always did.
    pub(super) fn reported(&mut self) {
        if !std::mem::take(&mut self.pending) {
            self.said = false;
        }
    }

    pub(super) fn said(&self) -> bool {
        self.said
    }
}

impl<P: Provider> Core<P> {
    /// The value of `keyboard.echo` for what is echoed now.
    fn echo_value(&self) -> &'static str {
        match (self.cfg.echo_characters, self.cfg.echo_words) {
            (true, true) => "both",
            (true, false) => "characters",
            (false, true) => "words",
            (false, false) => "none",
        }
    }

    /// NVDA+2: typed characters on (only in edit controls) and off.
    pub(super) fn toggle_typed_characters(&mut self, at: Instant) {
        let on = !self.cfg.echo_characters;
        self.cfg.echo_characters = on;
        self.say_result(&self.msg(Message::TypedCharacters { on }), Some(at));
        self.keep_setting("keyboard.echo", SettingValue::Text(self.echo_value().into()));
    }

    /// NVDA+3: typed words on (only in edit controls) and off.
    pub(super) fn toggle_typed_words(&mut self, at: Instant) {
        let on = !self.cfg.echo_words;
        self.cfg.echo_words = on;
        self.say_result(&self.msg(Message::TypedWords { on }), Some(at));
        self.keep_setting("keyboard.echo", SettingValue::Text(self.echo_value().into()));
    }

    /// NVDA+5: the new text of terminals and the live regions of pages said, or not.
    pub(super) fn toggle_dynamic_content(&mut self, at: Instant) {
        let on = !self.cfg.dynamic_content;
        self.cfg.dynamic_content = on;
        self.say_result(&self.msg(Message::DynamicContent { on }), Some(at));
        self.keep_setting("presentation.dynamic_content", SettingValue::Bool(on));
    }

    /// NVDA+U: progress bars off, spoken, beeping, both, and off again.
    pub(super) fn cycle_progress_output(&mut self, at: Instant) {
        let next = self.cfg.progress_bars.next();
        self.cfg.progress_bars = next;
        self.say_result(&self.msg(Message::ProgressBarOutput { speak: next.speaks(), beep: next.beeps() }), Some(at));
        self.keep_setting("presentation.progress_bar_output", SettingValue::Text(next.key().into()));
    }

    /// NVDA+6: the Auri Cursor follows the caret, or not.
    pub(super) fn toggle_follow_caret(&mut self, at: Instant) {
        let on = !self.cfg.review_follow_caret;
        self.cfg.review_follow_caret = on;
        self.say_result(&self.msg(Message::FollowCaret { on }), Some(at));
        self.keep_setting("review.follow_caret", SettingValue::Bool(on));
    }

    /// NVDA+7: the Auri Cursor follows the focus, or not.
    pub(super) fn toggle_follow_focus(&mut self, at: Instant) {
        let on = !self.cfg.review_follow_focus;
        self.cfg.review_follow_focus = on;
        self.say_result(&self.msg(Message::FollowFocus { on }), Some(at));
        self.keep_setting("review.follow_focus", SettingValue::Bool(on));
    }

    /// NVDA+4: the names of command keys said, or not.
    pub(super) fn toggle_command_keys(&mut self, at: Instant) {
        let on = !self.cfg.speak_command_keys;
        self.cfg.speak_command_keys = on;
        self.say_result(&self.msg(Message::SpeakCommandKeys { on }), Some(at));
        self.keep_setting("keyboard.speak_command_keys", SettingValue::Bool(on));
    }

    /// A command key was pressed: its name, when command keys are spoken
    /// (not in input help, which says it itself, nor in an application in
    /// sleep mode, nor in a speech mode that says nothing by itself). The
    /// name cuts off what was being said, as NVDA's does, and is not what
    /// "repeat last" repeats.
    pub(super) fn say_command_key(&mut self, gesture: &str, at: Instant) {
        self.key_named = KeyNamed::default();
        let said = self.cfg.speak_command_keys && !self.helping && !self.focus_asleep() && {
            let last = self.last_said.take();
            let name = Presentation::message(auri_i18n::gesture_display(self.cfg.language, gesture));
            // Nor kept among what was said: the keys that go back through that are named too.
            self.said.aside = true;
            let id = self.say(name, None, Some(at), None, Priority::Interrupt, false);
            self.said.aside = false;
            self.last_said = last;
            id.is_some()
        };
        self.key_named.named(said);
    }
}
