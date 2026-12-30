//! Remote Access in the state owner. The session itself, and the
//! connection, are kept by a task of their own (in the `auri` program); the
//! state owner hands it the commands of Remote Access and the keys that go
//! to the other computer, and says what that task asks it to: what the
//! other computer said, and what Remote Access tells the user. Said here, it
//! is in the output log as everything else Auri says.

use super::*;
use auri_i18n::{remote_text, RemoteMessage};
use auri_remote::speech::Part;

/// What the state owner asks of the remote session.
#[derive(Clone, Debug, PartialEq)]
pub enum RemoteRequest {
    /// A command of Remote Access (`remote.switch-control`, …).
    Command(String),
    /// A key of this computer, while every key goes to the other one.
    Key { code: u16, pressed: bool, num_lock: bool, first_level: Option<char> },
    /// The emergency chord gave every key back: the keyboard is this computer's.
    KeyboardReleased,
    /// The braille display here: its driver ("noBraille" for none) and its cells in a row.
    Display { name: String, cells: u32 },
    /// What the display here shows, for the computers controlling this one.
    Braille(Vec<u8>),
    /// A key of the display here, for the computer this one controls.
    BrailleKey(auri_remote::BrailleGesture),
}

/// What the remote session asks of the state owner.
#[derive(Clone, Debug, PartialEq)]
pub enum RemoteOutput {
    /// Say what the other computer said; cutting off what is being said when `interrupt`.
    Speak { parts: Vec<Part>, interrupt: bool },
    /// Stop speaking.
    Stop,
    /// Tell the user.
    Tell(RemoteMessage),
    /// Play a sound.
    Cue(Cue),
    /// Open one of Auri's windows (the Connect dialog, a question).
    Open(String),
    /// Controlled: write braille for a display of so many cells, and send it; `None`: for none.
    BrailleSize(Option<u32>),
    /// Controlling: whether the other computer's braille is shown here now.
    ReceivingBraille(bool),
    /// Controlling: the cells the other computer shows.
    Braille(Vec<u8>),
    /// Controlled: a key of the controlling computer's braille display.
    BrailleInput(auri_remote::BrailleGesture),
}

/// How many requests of the remote session may wait for the state owner...
pub const REMOTE_OUTPUTS: usize = 128;
/// ...and how many of them at most when another computer's speech is to be
/// added: speech past them is not said, so that no computer can pile up
/// work for the state owner, and what Remote Access tells the user still
/// has room.
pub const REMOTE_SPEECH_WAITING: usize = 32;

impl<P: Provider> Core<P> {
    /// Attach the remote session: where its requests go, and where what it asks comes from.
    pub fn with_remote(mut self, requests: mpsc::UnboundedSender<RemoteRequest>, outputs: mpsc::Receiver<RemoteOutput>) -> Self {
        self.remote = Some(requests);
        self.remote_outputs = Some(outputs);
        self
    }

    /// A command of Remote Access, for the session.
    pub(super) fn remote_command(&mut self, id: &str, at: Instant) {
        match &self.remote {
            Some(tx) if tx.send(RemoteRequest::Command(id.to_string())).is_ok() => {}
            _ => self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)),
        }
    }

    /// A key of this computer while its keys go to the other one.
    pub(super) fn remote_key(&mut self, code: u16, pressed: bool, num_lock: bool, first_level: Option<char>) {
        if let Some(tx) = &self.remote {
            let _ = tx.send(RemoteRequest::Key { code, pressed, num_lock, first_level });
        }
    }

    /// The emergency chord: if keys went to the other computer, they come home.
    pub(super) fn remote_keyboard_released(&mut self) {
        if let Some(tx) = &self.remote {
            let _ = tx.send(RemoteRequest::KeyboardReleased);
        }
    }

    /// What the remote session asks for.
    /// What the session asks: false when a key of a display controlling this computer stops Auri.
    pub(super) async fn on_remote(&mut self, output: RemoteOutput) -> bool {
        match output {
            RemoteOutput::Speak { parts, interrupt } => self.say_remote(parts, interrupt),
            RemoteOutput::Stop => self.speech.cancel_all(),
            RemoteOutput::Tell(message) => {
                let text = remote_text(self.cfg.language, &message);
                self.say_message(&text, Priority::Normal, false);
            }
            RemoteOutput::Cue(cue) => {
                let mut sound = Presentation { fragments: vec![auri_rules::Fragment::Cue(cue)] };
                self.play_cues(&mut sound, None, None);
            }
            RemoteOutput::Open(what) => {
                if !self.interface.as_ref().is_some_and(|open| open(&what)) {
                    tracing::warn!(what, "a window of Remote Access could not be opened");
                }
            }
            braille => return self.on_braille_remote(braille).await,
        }
        true
    }

    /// Say the other computer's speech: its parts in their languages, what
    /// is to be spelled spelled. In the output log like anything said. Of
    /// what is to be spelled, only so much is: each character becomes a word.
    fn say_remote(&mut self, parts: Vec<Part>, interrupt: bool) {
        let mut text = String::new();
        let mut languages = Vec::new();
        let mut spell_left = auri_remote::speech::MAX_SPELLED;
        for part in parts {
            let words = if part.spell {
                let spelled: String = part.text.chars().take(spell_left).collect();
                spell_left -= spelled.chars().count();
                self.spelled(&spelled)
            } else {
                part.text
            };
            if !text.is_empty() {
                text.push(' ');
            }
            let start = text.len();
            text.push_str(&words);
            if let Some(language) = part.language {
                languages.push((start..text.len(), language));
            }
        }
        // What was spelled holds the marks of how it is spoken: they become what they stand for.
        let (auri_rules::Spoken { text, languages, breaks, pitches, .. }, _) = auri_rules::Spoken { text, languages, ..Default::default() }.unmarked();
        if text.trim().is_empty() || !self.speaks() {
            return;
        }
        let id = self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).say(text.clone(), None, None);
        let spoken = auri_rules::Spoken { text, languages, breaks, pitches, beeps: Vec::new() };
        self.said.heard(&spoken, None, self.cfg.said.kept);
        let auri_rules::Spoken { text, languages, breaks, pitches, .. } = spoken;
        let priority = if interrupt { Priority::Interrupt } else { Priority::Normal };
        if self.speech.speak(Utterance { id, text, priority, group: None, must_finish: false, languages, breaks, symbol_level: None, marks: Vec::new(), pitches }) {
            self.speech_in_flight.generated(id);
        } else {
            self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).finished(id, Fate::Failed);
        }
    }
}

/// The next request of the remote session; never, without one.
pub(super) async fn next_remote(outputs: &mut Option<mpsc::Receiver<RemoteOutput>>) -> RemoteOutput {
    match outputs {
        Some(rx) => match rx.recv().await {
            Some(output) => output,
            None => {
                *outputs = None;
                std::future::pending().await
            }
        },
        None => std::future::pending().await,
    }
}
