//! More to ask of Auri: windows that ask the user something, Auri's own
//! settings, how Auri is working now, and other ways to say things.

use crate::proto::{self, method, Dialog, DialogKind, SpeechRule, Status};
use crate::{Auri, Error};
use serde_json::{json, Value};

impl SpeechRule {
    fn new(pattern: &str, replacement: &str, kind: &str) -> SpeechRule {
        SpeechRule { pattern: pattern.to_string(), replacement: replacement.to_string(), case_sensitive: false, kind: kind.to_string() }
    }

    /// Say `replacement` wherever `pattern` stands.
    pub fn anywhere(pattern: &str, replacement: &str) -> SpeechRule {
        SpeechRule::new(pattern, replacement, "anywhere")
    }

    /// Say `replacement` where `pattern` stands as a whole word.
    pub fn word(pattern: &str, replacement: &str) -> SpeechRule {
        SpeechRule::new(pattern, replacement, "word")
    }

    /// Say `replacement` for what the regular expression `pattern`
    /// matches; `\1` in it is what the first group matched.
    pub fn regex(pattern: &str, replacement: &str) -> SpeechRule {
        SpeechRule::new(pattern, replacement, "regex")
    }

    /// Only where capital and small letters are as in the pattern.
    pub fn case_sensitive(mut self) -> SpeechRule {
        self.case_sensitive = true;
        self
    }
}

impl Auri {
    fn dialog(&self, tag: &str, title: &str, text: &str, kind: DialogKind) -> Result<bool, Error> {
        let ask = Dialog { tag: tag.to_string(), title: title.to_string(), text: text.to_string(), kind };
        self.ask::<proto::Done>(method::DIALOG, serde_json::to_value(ask).unwrap_or(Value::Null)).map(|done| done.done)
    }

    /// Ask the user a question in a window of Auri's, with a button for
    /// each of `buttons`. This does not wait: the answer comes to the
    /// handler given to `Addon::on_answer`, with `tag` to tell it from
    /// others. False when no window can be shown. NVDA's `gui.message.MessageDialog`.
    pub fn ask_question(&self, tag: &str, title: &str, text: &str, buttons: &[&str]) -> Result<bool, Error> {
        self.dialog(tag, title, text, DialogKind::Question { buttons: buttons.iter().map(|b| b.to_string()).collect() })
    }

    /// Ask the user for a line of text, which starts as `value`. The
    /// answer comes to the handler given to `Addon::on_answer`.
    pub fn ask_text(&self, tag: &str, title: &str, text: &str, value: &str) -> Result<bool, Error> {
        self.dialog(tag, title, text, DialogKind::Prompt { value: value.to_string(), secret: false })
    }

    /// [`Auri::ask_text`] for something to keep to oneself (a password, a
    /// key): what is typed is not shown and not spoken.
    pub fn ask_secret(&self, tag: &str, title: &str, text: &str) -> Result<bool, Error> {
        self.dialog(tag, title, text, DialogKind::Prompt { value: String::new(), secret: true })
    }

    /// Have the user choose one of `items` from a list. The answer comes
    /// to the handler given to `Addon::on_answer`.
    pub fn ask_choice(&self, tag: &str, title: &str, text: &str, items: &[&str]) -> Result<bool, Error> {
        self.dialog(tag, title, text, DialogKind::Choice { items: items.iter().map(|i| i.to_string()).collect() })
    }

    /// One of Auri's own settings, by the name the configuration file has
    /// for it (`speech.rate`, `keyboard.echo_characters`); `None` when
    /// there is none of that name. Needs the permission `settings`.
    pub fn auri_setting(&self, key: &str) -> Result<Option<Value>, Error> {
        let answer: proto::ConfigAnswer = self.ask(method::CONFIG_GET, json!({ "key": key }))?;
        Ok(Some(answer.value).filter(|value| !value.is_null()))
    }

    /// Change one of Auri's own settings, as the settings window would: it
    /// is in force at once and kept. False when Auri does not take the
    /// value. Needs the permission `settings`.
    pub fn set_auri_setting(&self, key: &str, value: impl Into<Value>) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::CONFIG_SET, json!({ "key": key, "value": value.into() })).map(|done| done.done)
    }

    /// How Auri is working now: browse mode, the speech mode, the braille display.
    pub fn status(&self) -> Result<Status, Error> {
        self.ask(method::STATUS, Value::Null)
    }

    /// Have Auri say things otherwise from now on: each rule replaces what
    /// its pattern matches in everything Auri says, before the user's own
    /// speech dictionaries. They replace the rules given before, last
    /// while the add-on runs, and an empty list takes them away. Needs the
    /// permission `speech`. For what a rule cannot do, see `Addon::on_speech`.
    pub fn set_speech_rules(&self, rules: &[SpeechRule]) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::SPEECH_RULES, json!({ "rules": rules })).map(|done| done.done)
    }
}
