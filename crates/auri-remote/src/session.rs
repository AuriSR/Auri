//! What a computer in a session does with what it is sent, and what it
//! sends of its own: NVDA's leader and follower sessions, without the
//! network. Everything here is decided from the messages and the state of
//! the session; what Auri is to do is handed back as [`Action`]s.
//!
//! A follower forwards its speech only while a leader is in the channel,
//! and types the keys a leader sends; it releases the keys it typed when
//! the last leader leaves. A leader says what a follower speaks (unless
//! muted), and sends its keys while it controls the other computer: then
//! every key goes there, the release of a key only when its press did.
//! Different from NVDA, for a user who cannot see: a leader that has no
//! follower left, or loses the connection, gives the keyboard back to this
//! computer at once (NVDA keeps sending keys into a session nobody is in).
//!
//! Braille as NVDA shares it: a leader tells its followers its display's
//! cells; a follower writes for the smallest display of its leaders and
//! sends them what it shows; a leader that controls the other computer
//! shows that, and sends the keys of its display there.

use crate::braille::BrailleGesture;
use crate::keys::{self, Layout, WireKey};
use crate::message::{self, Incoming, Peer};
use crate::protocol::Mode;
use crate::speech::{self, Part};
use std::collections::{BTreeMap, BTreeSet};

/// What the user is told. Auri words it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// Joined as the controlling computer ("Connected").
    Connected,
    /// Joined as the controlled computer.
    ConnectedAsControlled,
    Disconnected,
    ControllingRemote,
    ControllingLocal,
    NoControlledComputers,
    NotConnected,
    NotControlling,
    /// The server speaks another version of the protocol.
    VersionMismatch,
    /// The server refused (`incorrect_password` for a wrong key).
    Refused(String),
    /// The other computer has no NVDA connected.
    RemoteNotConnected,
    ClipboardReceived,
    ClipboardSent,
    /// The clipboard holds no text to send.
    ClipboardUnavailable,
    NoOneElse,
    Muted,
    Unmuted,
    /// A try to connect failed; another is made.
    Retrying,
}

/// A sound of the session, as NVDA plays one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Connected,
    Disconnected,
    /// Joined as the controlled computer.
    Controlled,
    /// Another computer came into the session.
    PeerJoined,
    PeerLeft,
    ClipboardSent,
    ClipboardReceived,
}

/// What Auri is to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Tell(Notice),
    Cue(Cue),
    /// Say what the other computer said, cutting off what is being said when `interrupt`.
    Speak { parts: Vec<Part>, interrupt: bool },
    StopSpeech,
    Tone { hz: f64, length: u32, left: u32, right: u32 },
    /// One of NVDA's own sounds, by its file name ("browseMode.wav").
    Wave(String),
    /// Press or release a key here (evdev code).
    Type { evdev: u16, pressed: bool },
    SetClipboard(String),
    /// The server's message of the day; `force`: shown even when seen before.
    Motd { text: String, force: bool },
    /// A key the server made.
    KeyGenerated(String),
    /// Send this line.
    Send(Vec<u8>),
    /// Whether Auri's own speech and sounds go to the session now.
    Forward(bool),
    /// Whether this computer's keys go to the other one now (a leader); its
    /// braille display shows the other computer's then.
    SendKeys(bool),
    /// A follower writes braille for a display of so many cells in a row,
    /// and sends it; `None`: no leader has a display.
    BrailleSize(Option<u32>),
    /// A leader shows these cells of the other computer.
    ShowBraille(Vec<u8>),
    /// A follower runs a key of its leader's braille display.
    BrailleInput(BrailleGesture),
    /// Close the connection.
    Close,
}

/// One computer's side of a session.
#[derive(Debug)]
pub struct Session {
    pub mode: Mode,
    peers: BTreeMap<u64, Option<Mode>>,
    /// A leader: the speech of the other computer is not said.
    pub muted: bool,
    /// A leader: its keys go to the other computer.
    sending_keys: bool,
    /// A leader: the keys whose press was sent, and not yet their release.
    held: Vec<WireKey>,
    /// A follower: the keys it pressed for a leader, and has not released.
    typed: BTreeSet<u16>,
    joined: bool,
    /// A leader: its braille display, by its driver and its cells in a row.
    display: (String, u32),
    /// A follower: the cells of its leaders' displays, by leader.
    leader_cells: BTreeMap<u64, u32>,
    /// A follower: the sizes the server gathered, which stand for those of the leaders.
    server_sizes: Option<Vec<u32>>,
    /// A follower: the size it writes braille for, as last said.
    braille_size: Option<u32>,
    /// A leader: the cells the other computer showed last, for when this one takes control.
    remote_cells: Option<Vec<u8>>,
}

impl Session {
    pub fn new(mode: Mode) -> Session {
        Session {
            mode,
            peers: BTreeMap::new(),
            muted: false,
            sending_keys: false,
            held: Vec::new(),
            typed: BTreeSet::new(),
            joined: false,
            display: ("noBraille".into(), 0),
            leader_cells: BTreeMap::new(),
            server_sizes: None,
            braille_size: None,
            remote_cells: None,
        }
    }

    /// A leader's braille display (its driver, its cells in a row; "noBraille"
    /// and none without one): its followers are told when it changes.
    pub fn set_display(&mut self, name: &str, cells: u32) -> Vec<Action> {
        if self.display == (name.to_string(), cells) {
            return Vec::new();
        }
        self.display = (name.to_string(), cells);
        if self.mode == Mode::Leader && self.joined && self.count(Mode::Follower) > 0 {
            return vec![Action::Send(message::braille_info(name, cells))];
        }
        Vec::new()
    }

    /// The cells of the smallest display of the leaders; `None` when none has one.
    fn leaders_size(&self) -> Option<u32> {
        let sizes: Vec<u32> = match &self.server_sizes {
            Some(sizes) => sizes.clone(),
            None => self.leader_cells.values().copied().collect(),
        };
        // A size no display has is not written for: it would be that many cells.
        sizes.into_iter().filter(|s| (1..=message::MAX_CELLS as u32).contains(s)).min()
    }

    /// A follower tells Auri the size to write braille for, when it changed.
    fn braille_resized(&mut self) -> Option<Action> {
        let size = if self.mode == Mode::Follower && self.joined { self.leaders_size() } else { None };
        (size != self.braille_size).then(|| {
            self.braille_size = size;
            Action::BrailleSize(size)
        })
    }

    /// The line that sends what a follower shows to its leaders, when one has a display.
    pub fn display_line(&self, cells: &[u8]) -> Option<Vec<u8>> {
        self.braille_size.is_some().then(|| message::display(cells))
    }

    /// The line that sends a key of a leader's braille display, while it controls the other computer.
    pub fn braille_line(&self, gesture: &BrailleGesture) -> Option<Vec<u8>> {
        (self.mode == Mode::Leader && self.sending_keys).then(|| message::braille_input(gesture))
    }

    pub fn joined(&self) -> bool {
        self.joined
    }

    pub fn sending_keys(&self) -> bool {
        self.sending_keys
    }

    fn count(&self, mode: Mode) -> usize {
        self.peers.values().filter(|m| **m == Some(mode)).count()
    }

    /// A follower forwards its speech while a leader is there.
    pub fn forwarding(&self) -> bool {
        self.mode == Mode::Follower && self.count(Mode::Leader) > 0
    }

    /// What the session does with a message it was sent.
    pub fn receive(&mut self, incoming: Incoming, layout: &dyn Layout) -> Vec<Action> {
        let mut out = Vec::new();
        match incoming {
            Incoming::ChannelJoined { peers } => {
                self.joined = true;
                out.push(match self.mode {
                    Mode::Leader => Action::Tell(Notice::Connected),
                    Mode::Follower => Action::Tell(Notice::ConnectedAsControlled),
                });
                out.push(Action::Cue(if self.mode == Mode::Leader { Cue::Connected } else { Cue::Controlled }));
                for p in peers {
                    out.extend(self.peer_joined(p));
                }
            }
            Incoming::PeerJoined(p) => out.extend(self.peer_joined(p)),
            Incoming::PeerLeft(p) => out.extend(self.peer_left(p)),
            Incoming::KeyGenerated(key) => out.push(Action::KeyGenerated(key)),
            Incoming::Motd { text, force } => out.push(Action::Motd { text, force }),
            Incoming::VersionMismatch => out.extend([Action::Tell(Notice::VersionMismatch), Action::Close]),
            Incoming::Error(why) => out.extend([Action::Tell(Notice::Refused(why)), Action::Close]),
            Incoming::NotConnected if self.mode == Mode::Leader => out.extend([Action::StopSpeech, Action::Tell(Notice::RemoteNotConnected)]),
            Incoming::Key { vk, scan, extended, pressed } if self.mode == Mode::Follower => {
                let wire = WireKey { vk, scan: scan.unwrap_or(0), extended };
                if let Some(evdev) = keys::to_evdev(wire, layout) {
                    // A release of what was not pressed here is passed by (it would do nothing).
                    if pressed || self.typed.remove(&evdev) {
                        if pressed {
                            self.typed.insert(evdev);
                        }
                        out.push(Action::Type { evdev, pressed });
                    }
                }
            }
            Incoming::Speak { sequence, priority } if self.mode == Mode::Leader && !self.muted => {
                let parts = speech::decode(&sequence);
                if !parts.is_empty() {
                    out.push(Action::Speak { parts, interrupt: priority >= 2 });
                }
            }
            Incoming::Cancel if self.mode == Mode::Leader && !self.muted => out.push(Action::StopSpeech),
            Incoming::Tone { hz, length, left, right } if self.mode == Mode::Leader && !self.muted => out.push(Action::Tone { hz, length, left, right }),
            Incoming::Wave { file } if self.mode == Mode::Leader && !self.muted => out.push(Action::Wave(file)),
            Incoming::Clipboard(text) => out.extend([Action::SetClipboard(text), Action::Cue(Cue::ClipboardReceived), Action::Tell(Notice::ClipboardReceived)]),
            Incoming::BrailleInfo { origin, cells, .. } if self.mode == Mode::Follower => {
                self.leader_cells.insert(origin.unwrap_or(0), cells);
                out.extend(self.braille_resized());
            }
            Incoming::DisplaySizes(sizes) if self.mode == Mode::Follower => {
                self.server_sizes = Some(sizes);
                out.extend(self.braille_resized());
            }
            Incoming::Display(cells) if self.mode == Mode::Leader => {
                // Kept while this computer is not in control: the other one sends only what changes.
                if self.sending_keys {
                    out.push(Action::ShowBraille(cells.clone()));
                }
                self.remote_cells = Some(cells);
            }
            Incoming::BrailleInput(gesture) if self.mode == Mode::Follower => out.push(Action::BrailleInput(gesture)),
            _ => {}
        }
        out
    }

    fn peer_joined(&mut self, peer: Peer) -> Vec<Action> {
        let was_forwarding = self.forwarding();
        self.peers.insert(peer.id, peer.mode);
        // NVDA plays the sound for those already there too.
        let mut out = vec![Action::Cue(Cue::PeerJoined)];
        if self.mode == Mode::Leader && peer.mode == Some(Mode::Follower) {
            // NVDA tells a follower the braille display of its leader.
            out.push(Action::Send(message::braille_info(&self.display.0, self.display.1)));
        }
        if self.forwarding() && !was_forwarding {
            out.push(Action::Forward(true));
        }
        out
    }

    fn peer_left(&mut self, peer: Peer) -> Vec<Action> {
        let was_forwarding = self.forwarding();
        self.peers.remove(&peer.id);
        let mut out = vec![Action::Cue(Cue::PeerLeft)];
        if self.leader_cells.remove(&peer.id).is_some() {
            out.extend(self.braille_resized());
        }
        if was_forwarding && !self.forwarding() {
            out.push(Action::Forward(false));
            out.extend(self.release_typed());
        }
        if self.mode == Mode::Leader && self.count(Mode::Follower) == 0 {
            self.remote_cells = None;
            if self.sending_keys {
                out.extend(self.keys_home());
            }
        }
        out
    }

    /// The connection was lost (or closed): what was going on ends.
    pub fn lost(&mut self) -> Vec<Action> {
        let mut out = Vec::new();
        if self.forwarding() {
            out.push(Action::Forward(false));
        }
        out.extend(self.release_typed());
        if self.sending_keys {
            out.extend(self.keys_home());
        }
        if self.joined {
            out.extend([Action::Tell(Notice::Disconnected), Action::Cue(Cue::Disconnected)]);
        }
        self.peers.clear();
        self.joined = false;
        self.leader_cells.clear();
        self.server_sizes = None;
        self.remote_cells = None;
        out.extend(self.braille_resized());
        out
    }

    fn release_typed(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.typed).into_iter().rev().map(|evdev| Action::Type { evdev, pressed: false }).collect()
    }

    /// The key that switches control was pressed: the keyboard goes to the
    /// other computer, or comes back.
    pub fn switch_control(&mut self) -> Vec<Action> {
        if self.mode != Mode::Leader {
            return vec![Action::Tell(if self.joined { Notice::NotControlling } else { Notice::NotConnected })];
        }
        if self.sending_keys {
            return self.keys_home();
        }
        if !self.joined {
            return vec![Action::Tell(Notice::NotConnected)];
        }
        if self.count(Mode::Follower) == 0 {
            return vec![Action::Tell(Notice::NoControlledComputers)];
        }
        self.sending_keys = true;
        let mut out = vec![Action::SendKeys(true), Action::Tell(Notice::ControllingRemote)];
        // What the other computer shows already, which it sends again only once it changes.
        out.extend(self.remote_cells.clone().map(Action::ShowBraille));
        // NVDA hears the other computer when it controls it: muted, it is unmuted, and says so.
        if self.muted {
            self.muted = false;
            out.push(Action::Tell(Notice::Unmuted));
        }
        out
    }

    /// The keyboard is this computer's again: every key held there is released first.
    fn keys_home(&mut self) -> Vec<Action> {
        self.sending_keys = false;
        let mut out: Vec<Action> = self.release_keys().into_iter().map(Action::Send).collect();
        out.push(Action::SendKeys(false));
        out.push(Action::Tell(Notice::ControllingLocal));
        out
    }

    /// The lines that release every key whose press was sent, last pressed first.
    pub fn release_keys(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.held).into_iter().rev().map(|k| message::key(k.vk, Some(k.scan), k.extended, false)).collect()
    }

    /// A key of this computer, while its keys go to the other one: the line
    /// to send, if any. A release is sent only for a key whose press was.
    pub fn local_key(&mut self, evdev: u16, pressed: bool, num_lock: bool, layout: &dyn Layout) -> Option<Vec<u8>> {
        if !self.sending_keys {
            return None;
        }
        let key = keys::from_evdev(evdev, num_lock, layout);
        if pressed {
            if !self.held.contains(&key) {
                self.held.push(key);
            }
        } else {
            let at = self.held.iter().position(|k| k.scan == key.scan && k.extended == key.extended)?;
            let pressed_as = self.held.remove(at);
            // Released as it was pressed, whatever Num Lock or the layout did meanwhile.
            return Some(message::key(pressed_as.vk, Some(pressed_as.scan), pressed_as.extended, false));
        }
        Some(message::key(key.vk, Some(key.scan), key.extended, true))
    }

    /// Whether the other computer is muted here (a leader).
    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// Mute or unmute the other computer's speech and sounds (a leader).
    pub fn toggle_mute(&mut self) -> Vec<Action> {
        if !self.joined {
            return vec![Action::Tell(Notice::NotConnected)];
        }
        if self.mode != Mode::Leader {
            return vec![Action::Tell(Notice::NotControlling)];
        }
        self.muted = !self.muted;
        let mut out = vec![Action::Tell(if self.muted { Notice::Muted } else { Notice::Unmuted })];
        if self.muted {
            out.insert(0, Action::StopSpeech);
        }
        out
    }

    /// Send the text of the clipboard to the others.
    pub fn push_clipboard(&self, text: Option<String>) -> Vec<Action> {
        if !self.joined {
            return vec![Action::Tell(Notice::NotConnected)];
        }
        if self.peers.is_empty() {
            return vec![Action::Tell(Notice::NoOneElse)];
        }
        match text {
            Some(text) => vec![Action::Send(message::clipboard(&text)), Action::Cue(Cue::ClipboardSent), Action::Tell(Notice::ClipboardSent)],
            None => vec![Action::Tell(Notice::ClipboardUnavailable)],
        }
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
