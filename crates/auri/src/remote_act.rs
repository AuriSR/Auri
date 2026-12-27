//! What the remote task does with what the session decides: tells the
//! state owner what to say and play, types keys, holds the keyboard, and
//! mirrors Auri's own speech and sounds to a controlling computer.
//!
//! What another computer causes may fill only part of what waits for the
//! state owner (its speech less still); the rest is room for Auri's own,
//! which is never dropped: past that room it is held, in order, until the
//! state owner has taken enough.

use super::Manager;
use auri_core::{RemoteOutput, REMOTE_OUTPUTS, REMOTE_SPEECH_WAITING};
use auri_i18n::RemoteMessage;
use auri_remote::{message, speech, Action, Notice};
use auri_rules::{Cue, RemoteSound};
use auri_speech::Mirrored;
use std::collections::VecDeque;
use std::sync::{Arc, PoisonError};
use tokio::sync::mpsc::{self, error::TrySendError, Permit};

/// The most of what another computer causes that may wait for the state owner.
const PEER_WAITING: usize = REMOTE_OUTPUTS * 3 / 4;
/// The most of Auri's own that is held; never reached, as it comes only as
/// often as the user acts or a connection is made or lost.
const MOST_HELD: usize = 1024;

/// Who caused what is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum By {
    /// The user, Auri, or the connection coming or going.
    Here,
    /// A message of another computer, or of the server.
    Peer,
}

/// What waits for the state owner: see the module's comment.
pub(super) struct Outputs {
    tx: mpsc::Sender<RemoteOutput>,
    held: VecDeque<RemoteOutput>,
}

impl Outputs {
    pub(super) fn new(tx: mpsc::Sender<RemoteOutput>) -> Outputs {
        Outputs { tx, held: VecDeque::new() }
    }

    /// Where held outputs go when there is room again.
    pub(super) fn sender(&self) -> mpsc::Sender<RemoteOutput> {
        self.tx.clone()
    }

    /// Whether some of Auri's own wait for room.
    pub(super) fn holding(&self) -> bool {
        !self.held.is_empty()
    }

    fn waiting(&self) -> usize {
        self.tx.max_capacity() - self.tx.capacity()
    }

    /// One of Auri's own: never dropped, but when the state owner is gone.
    pub(super) fn own(&mut self, output: RemoteOutput) {
        let output = if self.held.is_empty() {
            match self.tx.try_send(output) {
                Ok(()) | Err(TrySendError::Closed(_)) => return,
                Err(TrySendError::Full(output)) => output,
            }
        } else {
            output
        };
        // The same again right after it says nothing more.
        if self.held.back() == Some(&output) {
            return;
        }
        if self.held.len() >= MOST_HELD {
            tracing::warn!("remote access: the state owner takes nothing; a request is dropped");
            return;
        }
        self.held.push_back(output);
    }

    /// One another computer caused: left out while the state owner is behind.
    pub(super) fn peer(&mut self, output: RemoteOutput) {
        let most = if matches!(output, RemoteOutput::Speak { .. }) { REMOTE_SPEECH_WAITING } else { PEER_WAITING };
        if self.holding() || self.waiting() >= most || self.tx.try_send(output).is_err() {
            tracing::debug!("remote access: the state owner is behind; what another computer sent is left out");
        }
    }

    /// There is room: what is held goes, as much as fits.
    pub(super) fn flush(&mut self, permit: Permit<'_, RemoteOutput>) {
        let Some(first) = self.held.pop_front() else { return };
        permit.send(first);
        while let Some(output) = self.held.pop_front() {
            match self.tx.try_send(output) {
                Ok(()) => {}
                Err(TrySendError::Full(output)) => {
                    self.held.push_front(output);
                    return;
                }
                Err(TrySendError::Closed(_)) => self.held.clear(),
            }
        }
    }
}

impl Manager {
    /// Do what the user, Auri or the connection caused.
    pub(super) fn act(&mut self, actions: Vec<Action>) {
        self.act_by(actions, By::Here);
    }

    /// Do what the session decided, caused `by`.
    pub(super) fn act_by(&mut self, actions: Vec<Action>, by: By) {
        // The keyboard could not be held: "controlling the other computer" would not be true.
        let mut refused = false;
        for action in actions {
            match action {
                Action::Tell(Notice::ControllingRemote) if refused => {}
                Action::Tell(notice) => self.output(RemoteOutput::Tell(words(notice)), by),
                Action::Cue(cue) => {
                    self.output(RemoteOutput::Cue(Cue::Remote(sound(cue))), by);
                }
                Action::Speak { parts, interrupt } => {
                    self.outputs.peer(RemoteOutput::Speak { parts, interrupt });
                }
                Action::StopSpeech => {
                    self.output(RemoteOutput::Stop, by);
                }
                Action::Tone { hz, length, .. } => {
                    let cue = Cue::beep(hz, length);
                    self.outputs.peer(RemoteOutput::Cue(cue));
                }
                Action::Wave(file) => {
                    // NVDA's own sounds that Auri has one for; the others are passed by.
                    let name = file.rsplit(['\\', '/']).next().unwrap_or_default();
                    let cue = match name {
                        "browseMode.wav" => Some(Cue::BrowseMode),
                        "focusMode.wav" => Some(Cue::FocusMode),
                        _ => None,
                    };
                    if let Some(cue) = cue {
                        self.outputs.peer(RemoteOutput::Cue(cue));
                    }
                }
                Action::Type { evdev, pressed } => {
                    if !self.parts.keyboard.as_ref().is_some_and(|k| k.remote_type(evdev, pressed)) {
                        tracing::debug!("a key of the controlling computer could not be typed");
                    }
                }
                Action::SetClipboard(text) => {
                    if let Some(k) = &self.parts.keyboard {
                        k.clipboard_set(&text);
                    }
                }
                Action::Motd { text, force } => {
                    if force || self.store.motd_is_new(&text) {
                        self.output(RemoteOutput::Tell(RemoteMessage::FromServer(text)), by);
                    }
                }
                Action::KeyGenerated(_) => {}
                Action::Send(line) => {
                    if let Some(live) = &self.live {
                        live.connection.send(line);
                    }
                }
                Action::Forward(on) => self.forward(on),
                Action::BrailleSize(size) => {
                    self.output(RemoteOutput::BrailleSize(size), by);
                }
                Action::ShowBraille(cells) => {
                    self.output(RemoteOutput::Braille(cells), by);
                }
                Action::BrailleInput(gesture) => {
                    self.outputs.peer(RemoteOutput::BrailleInput(gesture));
                }
                Action::SendKeys(on) => {
                    let held = self.parts.keyboard.as_ref().is_some_and(|k| k.remote_keys(on));
                    // The display here shows the other computer's braille while the keys go there.
                    self.output(RemoteOutput::ReceivingBraille(on && held), By::Here);
                    if on && !held {
                        // The keyboard cannot be held: it stays here, and the session hears so.
                        refused = true;
                        let back = self.live.as_mut().map(|l| l.session.switch_control()).unwrap_or_default();
                        self.act(back.into_iter().filter(|a| !matches!(a, Action::Tell(_))).collect());
                        self.tell(RemoteMessage::KeyboardNotHeld);
                    }
                }
                Action::Close => {
                    if let Some(live) = self.live.take() {
                        live.connection.close();
                        if let Some(r) = &live.relay {
                            r.stop();
                        }
                    }
                    self.forward(false);
                }
            }
        }
    }

    /// Hand the state owner a request caused `by`; whether the session is
    /// connected, and where the braille display's cells come from, are Auri's
    /// own whoever caused them.
    pub(super) fn output(&mut self, output: RemoteOutput, by: By) {
        if by == By::Here || connection_state(&output) {
            self.outputs.own(output);
        } else {
            self.outputs.peer(output);
        }
    }

    /// Mirror what Auri says and plays to the session, or stop.
    pub(super) fn forward(&mut self, on: bool) {
        let sender = self.live.as_ref().filter(|_| on).map(|l| l.connection.sender());
        let Some(sender) = sender else {
            self.parts.speech.mirror(None);
            *self.parts.cues.write().unwrap_or_else(PoisonError::into_inner) = None;
            return;
        };
        let to = sender.clone();
        self.parts.speech.mirror(Some(Arc::new(move |m: Mirrored| match m {
            Mirrored::Speak { parts, interrupt } => {
                if interrupt {
                    let _ = to.send(message::cancel());
                }
                let _ = to.send(message::speak(speech::encode(&parts), 0));
            }
            Mirrored::Stop => {
                let _ = to.send(message::cancel());
            }
        })));
        *self.parts.cues.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(move |cue: Cue| {
            // NVDA's own sounds where it has one (it plays them from its folder), a beep otherwise.
            let line = match cue {
                Cue::BrowseMode => message::wave("waves\\browseMode.wav"),
                Cue::FocusMode => message::wave("waves\\focusMode.wav"),
                Cue::KeyTrapped => message::tone(500.0, 30, 50, 50),
                Cue::Misspelt => message::wave("waves\\textError.wav"),
                Cue::SpeechBeep => message::tone(10_000.0, 15, 50, 50),
                Cue::Beep { millihertz, ms, volume } => message::tone(f64::from(millihertz) / 1000.0, u32::from(ms), u32::from(volume), u32::from(volume)),
                Cue::ScreenCurtain(true) => message::wave("waves\\screenCurtainOn.wav"),
                Cue::ScreenCurtain(false) => message::wave("waves\\screenCurtainOff.wav"),
                Cue::Remote(_) => return,
            };
            let _ = sender.send(line);
        }));
    }
}

/// Whether `output` tells or shows whether the session is connected or in control.
fn connection_state(output: &RemoteOutput) -> bool {
    use RemoteMessage as M;
    match output {
        RemoteOutput::Tell(m) => matches!(m, M::Connected | M::ConnectedAsControlled | M::Disconnected | M::ControllingLocal | M::Refused(_) | M::VersionMismatch),
        RemoteOutput::Cue(Cue::Remote(s)) => matches!(s, RemoteSound::Connected | RemoteSound::Disconnected | RemoteSound::Controlled),
        RemoteOutput::ReceivingBraille(_) => true,
        _ => false,
    }
}

fn words(notice: Notice) -> RemoteMessage {
    match notice {
        Notice::Connected => RemoteMessage::Connected,
        Notice::ConnectedAsControlled => RemoteMessage::ConnectedAsControlled,
        Notice::Disconnected => RemoteMessage::Disconnected,
        Notice::ControllingRemote => RemoteMessage::ControllingRemote,
        Notice::ControllingLocal => RemoteMessage::ControllingLocal,
        Notice::NoControlledComputers => RemoteMessage::NoControlledComputers,
        Notice::NotConnected => RemoteMessage::NotConnected,
        Notice::NotControlling => RemoteMessage::NotControlling,
        Notice::VersionMismatch => RemoteMessage::VersionMismatch,
        Notice::Refused(why) => RemoteMessage::Refused(why),
        Notice::RemoteNotConnected => RemoteMessage::RemoteNotConnected,
        Notice::ClipboardReceived => RemoteMessage::ClipboardReceived,
        Notice::ClipboardSent => RemoteMessage::ClipboardSent,
        Notice::ClipboardUnavailable => RemoteMessage::ClipboardUnavailable,
        Notice::NoOneElse => RemoteMessage::NoOneElse,
        Notice::Muted => RemoteMessage::Muted,
        Notice::Unmuted => RemoteMessage::Unmuted,
        Notice::Retrying => RemoteMessage::Retrying,
    }
}

fn sound(cue: auri_remote::Cue) -> RemoteSound {
    match cue {
        auri_remote::Cue::Connected => RemoteSound::Connected,
        auri_remote::Cue::Disconnected => RemoteSound::Disconnected,
        auri_remote::Cue::Controlled => RemoteSound::Controlled,
        auri_remote::Cue::PeerJoined => RemoteSound::PeerJoined,
        auri_remote::Cue::PeerLeft => RemoteSound::PeerLeft,
        auri_remote::Cue::ClipboardSent => RemoteSound::ClipboardSent,
        auri_remote::Cue::ClipboardReceived => RemoteSound::ClipboardReceived,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech() -> RemoteOutput {
        RemoteOutput::Speak { parts: Vec::new(), interrupt: false }
    }

    #[test]
    fn what_another_computer_causes_fills_only_part_of_what_waits() {
        let (tx, mut rx) = mpsc::channel(REMOTE_OUTPUTS);
        let mut outputs = Outputs::new(tx);
        for _ in 0..1000 {
            outputs.peer(speech());
        }
        assert_eq!(outputs.waiting(), REMOTE_SPEECH_WAITING, "behind: speech is left out");
        for _ in 0..1000 {
            outputs.peer(RemoteOutput::Braille(vec![1]));
            outputs.peer(RemoteOutput::Cue(Cue::beep(440.0, 10)));
            outputs.peer(RemoteOutput::Stop);
        }
        assert_eq!(outputs.waiting(), PEER_WAITING, "tones, braille and the like are left out too");
        assert!(!outputs.holding());
        // Taken: room again.
        while rx.try_recv().is_ok() {}
        outputs.peer(speech());
        assert_eq!(outputs.waiting(), 1);
    }

    #[test]
    fn what_auri_tells_and_switches_always_gets_through_in_order() {
        let (tx, mut rx) = mpsc::channel(REMOTE_OUTPUTS);
        let mut outputs = Outputs::new(tx.clone());
        for _ in 0..1000 {
            outputs.peer(RemoteOutput::Braille(vec![1]));
        }
        // Auri's own, more of it than there is room for: none is dropped.
        let own: Vec<RemoteOutput> = (0..REMOTE_OUTPUTS)
            .map(|i| match i % 3 {
                0 => RemoteOutput::Tell(RemoteMessage::Disconnected),
                1 => RemoteOutput::ReceivingBraille(false),
                _ => RemoteOutput::Stop,
            })
            .collect();
        for o in &own {
            outputs.own(o.clone());
        }
        assert!(outputs.holding(), "past the room it is held");
        // Nothing of the other computer goes ahead of it.
        outputs.peer(RemoteOutput::Braille(vec![2]));
        let mut got = Vec::new();
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        while outputs.holding() || got.len() < PEER_WAITING + own.len() {
            let Ok(o) = rx.try_recv() else { break };
            got.push(o);
            if outputs.holding() {
                let sender = outputs.sender();
                let permit = runtime.block_on(sender.reserve()).unwrap();
                outputs.flush(permit);
            }
        }
        assert_eq!(got.len(), PEER_WAITING + own.len(), "nothing more, nothing less");
        assert!(got[..PEER_WAITING].iter().all(|o| *o == RemoteOutput::Braille(vec![1])));
        assert_eq!(got[PEER_WAITING..], own[..], "Auri's own, all of it, in order");
    }
}
