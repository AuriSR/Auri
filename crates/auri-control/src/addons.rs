//! Add-ons, as the state owner sees them: programs of their own that bring
//! commands, are told what happens, and ask Auri to speak.
//!
//! Whoever runs the add-ons is told through [`Addons`], each call answered
//! at once: nothing is waited for, least of all an add-on. What the add-ons
//! ask of the state owner comes to it as [`AddonAsk`], one at a time, in
//! between its other work.

use auri_addon::proto::{self, Action, Event, Object, SayPriority, SpeechRule, Status, TextAnswer, TextGet, Which};
use tokio::sync::oneshot;

/// How the command of an add-on begins: `addon:`, then the add-on, a colon,
/// and the command's name among the add-on's own. There is one for each
/// command of each add-on that runs; none is in Auri's list of commands.
pub const ADDON_COMMAND: &str = "addon:";

/// The command `command` of the add-on `addon`.
pub fn addon_command(addon: &str, command: &str) -> String {
    format!("{ADDON_COMMAND}{addon}:{command}")
}

/// The add-on and its command that the command `id` names, when it is one
/// of an add-on, named as they can be.
pub fn addon_command_parts(id: &str) -> Option<(&str, &str)> {
    let (addon, command) = id.strip_prefix(ADDON_COMMAND)?.split_once(':')?;
    (proto::is_identifier(addon) && proto::is_identifier(command)).then_some((addon, command))
}

/// What became of an add-on's command that was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddonRun {
    /// The add-on was told.
    Sent,
    /// It is a command of other applications than the one the focus is in.
    Elsewhere,
    /// Its add-on does not run (any more), or has no such command.
    NotRunning,
}

/// Who runs the add-ons, for the state owner.
pub trait Addons: Send + Sync + 'static {
    /// Whether any add-on runs. While none does, nothing is worked out for them.
    fn running(&self) -> bool;
    /// A number that is another one each time an add-on has started: one
    /// that came late has not been told what the others were.
    fn generation(&self) -> u64;
    /// The command `id` (see [`ADDON_COMMAND`]) was asked for, its key
    /// pressed `repeat` times, with the focus in `application`.
    fn command(&self, id: &str, repeat: u8, application: &str) -> AddonRun;
    /// What the command `id` is called and what it does, in the add-on's
    /// own words (untrusted); `None` when no add-on that runs has it.
    fn describe(&self, id: &str) -> Option<(String, String)>;
    /// Whether an add-on that runs wants to be told of events of `kind`
    /// (one of [`proto::event`]): what nobody wants is not worked out.
    fn listens(&self, kind: &str) -> bool;
    /// This happened, with the focus in `application`.
    fn event(&self, event: Event, application: &str);
    /// The key `gesture` was pressed while the add-on `addon` holds the
    /// keyboard. False when it does not run any more: the keyboard is the user's again.
    fn key(&self, _addon: &str, _gesture: &str) -> bool {
        false
    }
    /// Whether an add-on that runs is to be asked before something is said.
    fn filters(&self) -> bool {
        false
    }
    /// `text` is about to be said: what to say instead, an empty text to
    /// say nothing; `None` leaves it as it is. Waits for the add-ons, a
    /// moment at most.
    fn filter(&self, _text: &str) -> Option<String> {
        None
    }
}

impl std::fmt::Debug for dyn Addons {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Addons")
    }
}

/// What an add-on asks of the state owner. Where an answer is waited for,
/// a dropped sender means it cannot be given.
#[derive(Debug)]
pub enum AddonAsk {
    /// Say this.
    Say { text: String, priority: SayPriority },
    /// Show this on the braille display, as a message.
    Braille(String),
    /// Play a tone; `volume` of 100, where Auri's own beeps are at 50.
    Beep { hz: f64, ms: u32, volume: u8 },
    /// Stop speaking.
    StopSpeech,
    /// What has the focus.
    Focus(oneshot::Sender<Option<Object>>),
    /// The text on the clipboard.
    ClipboardGet(oneshot::Sender<Option<String>>),
    /// Put this text on the clipboard; false when it could not be.
    ClipboardSet { text: String, reply: oneshot::Sender<bool> },
    /// Run one of Auri's commands as its key would; false when there is none of that name.
    Run { id: String, repeat: u8, reply: oneshot::Sender<bool> },
    /// Show a text in a window to read at leisure; false when no window can be shown.
    Message { title: String, text: String, reply: oneshot::Sender<bool> },
    /// The add-on called `name` stopped working (`started`), or could not
    /// be started: the user is told once.
    Failed { name: String, started: bool },
    /// An object: the one meant by `which`, of the one `of` names where that is asked.
    Object { which: Which, of: u64, reply: oneshot::Sender<Option<Object>> },
    /// The objects the one `of` names holds, from the one numbered `from`
    /// on: as many as fit an answer, and whether more come after them.
    Children { of: u64, from: u32, reply: oneshot::Sender<(Vec<Object>, bool)> },
    /// Do this to the object `of` names; false when it could not be done.
    Act { of: u64, action: Action, reply: oneshot::Sender<bool> },
    /// A part of a text; `None` when there is no text, or it is hidden.
    Text { ask: TextGet, reply: oneshot::Sender<Option<TextAnswer>> },
    /// Put the caret before the character `offset` of the text `of` names (0: the one with the focus).
    SetCaret { of: u64, offset: i32, reply: oneshot::Sender<bool> },
    /// Write `text` into the text `of` names (0: the one with the focus), before the character `at` or at the caret.
    Insert { of: u64, text: String, at: Option<i32>, reply: oneshot::Sender<bool> },
    /// Press a key for the user (`control+shift+t`).
    SendKey { keys: String, reply: oneshot::Sender<bool> },
    /// Type a text for the user.
    Type { text: String, reply: oneshot::Sender<bool> },
    /// The add-on `addon` holds the keyboard from now on (`on`), or gives
    /// it back. Without a reply when the add-on ended.
    HoldKeys { addon: String, on: bool, reply: Option<oneshot::Sender<bool>> },
    /// Open a window of the interface that serves an add-on (`what` names
    /// it); false when none can be shown now.
    Open { what: &'static str, reply: oneshot::Sender<bool> },
    /// How Auri is working now.
    Status(oneshot::Sender<Status>),
    /// These are the ways the add-on `addon` has things said otherwise
    /// from now on; none when it ended. False when they are no rules.
    SpeechRules { addon: String, rules: Vec<SpeechRule>, reply: Option<oneshot::Sender<bool>> },

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_of_an_add_on_names_the_add_on_and_its_command() {
        let id = addon_command("clock", "say-time");
        assert_eq!(id, "addon:clock:say-time");
        assert_eq!(addon_command_parts(&id), Some(("clock", "say-time")));
        for no in ["addon:", "addon:clock", "addon:clock:", "addon::x", "addon:Clock:x", "addon:clock:a b", "addon:clock:a:b", "profile:x", "read.time"] {
            assert_eq!(addon_command_parts(no), None, "{no}");
        }
    }
}
