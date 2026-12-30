//! Which program is in front in a terminal, and how it takes the keys: what
//! the system keeps of every terminal (`/proc`, and the settings of the
//! terminal's device). It is only asked: nothing runs in the terminal for
//! it, and nothing is written into it.
//!
//! One process may show many terminals (the windows and tabs of one
//! emulator). The one the user types in is told by its device, whose time of
//! access the system sets when a program reads a key from it: the one read
//! since the terminal got the focus. The system sets that time once in
//! eight seconds at most, so that often nothing is told by it; then it is
//! the device that was found for the terminal before, or the only one that
//! is no other terminal's. What is kept is the shell that leads the session
//! and not the number of the device: the next terminal gets the number of one
//! that was closed.

use auri_atspi::lock::children_of;
use auri_ax::NodeId;
use auri_core::{TerminalAsk, TerminalFront};
use auri_terminal::Front;
use rustix::fs::{Mode, OFlags};
use rustix::termios::{tcgetattr, tcgetwinsize, LocalModes};
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::time::{Duration, SystemTime};

/// Programs that wait for a command line.
const SHELLS: &[&str] = &[
    "bash", "zsh", "fish", "sh", "dash", "ash", "busybox", "ksh", "mksh", "oksh", "tcsh", "csh", "nu", "elvish", "xonsh", "pwsh", "osh", "ysh",
    "yash", "rc",
];
/// How deep below the emulator the shells are looked for (a helper may start them).
const DEPTH: usize = 3;
/// Terminals whose session is kept.
const MOST: usize = 64;

/// A session whose terminal is a device of its own: the shell of a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Session {
    leader: u32,
    /// The number of its device below `/dev/pts`.
    pts: u32,
    /// The group of processes in front.
    front: u32,
}

/// The fields of `/proc/<pid>/stat` a session is told by.
fn session(stat: &str, pid: u32) -> Option<Session> {
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    // After the name: state, parent, group, session, the terminal's device, the group in front.
    let leader: u32 = fields.get(3)?.parse().ok()?;
    let device: u32 = fields.get(4)?.parse::<i32>().ok()? as u32;
    let front: i32 = fields.get(5)?.parse().ok()?;
    let (major, minor) = ((device >> 8) & 0xfff, (device & 0xff) | ((device >> 12) & 0xfff00));
    // The devices of terminals of windows; each number holds 256 of them.
    if leader != pid || !(136..=143).contains(&major) {
        return None;
    }
    Some(Session { leader, pts: (major - 136) * 256 + minor, front: u32::try_from(front).ok()? })
}

fn sessions(process: u32) -> Vec<Session> {
    let mut found = Vec::new();
    let mut level = vec![process];
    for _ in 0..DEPTH {
        let mut next = Vec::new();
        for child in level.iter().flat_map(|pid| children_of(*pid)) {
            match std::fs::read_to_string(format!("/proc/{child}/stat")).ok().and_then(|stat| session(&stat, child)) {
                Some(one) => found.push(one),
                None => next.push(child),
            }
        }
        level = next;
    }
    found
}

/// When a program last read a key from the device.
fn read_at(pts: u32) -> Option<u64> {
    std::fs::metadata(format!("/dev/pts/{pts}")).ok().and_then(|m| u64::try_from(m.atime()).ok())
}

/// Of the devices, the one that was read after the second `came` (since
/// 1970), when it is the only one.
fn read_after(devices: &[(u32, Option<u64>)], came: u64) -> Option<u32> {
    let mut read = devices.iter().filter(|(_, at)| at.is_some_and(|at| at > came)).map(|(pts, _)| *pts);
    match (read.next(), read.next()) {
        (Some(one), None) => Some(one),
        _ => None,
    }
}

/// The program in front in the terminal of a session, and the terminal's settings.
fn front_of(session: Session) -> Option<TerminalFront> {
    let device =
        rustix::fs::open(format!("/dev/pts/{}", session.pts), OFlags::RDWR | OFlags::NOCTTY | OFlags::NONBLOCK | OFlags::CLOEXEC, Mode::empty())
            .ok()?;
    let settings = tcgetattr(&device).ok()?;
    let size = tcgetwinsize(&device).ok()?;
    let raw = !settings.local_modes.contains(LocalModes::ICANON);
    let echo = settings.local_modes.contains(LocalModes::ECHO);
    // The first of a row of programs may have ended: the group keeps its number.
    let name = std::fs::read_to_string(format!("/proc/{}/comm", session.front))
        .map_or_else(|_| format!("#{}", session.front), |name| name.trim().to_string());
    let shell = SHELLS.contains(&name.as_str()) && (raw || session.front == session.leader);
    Some(TerminalFront { front: Front { name, shell, raw, echo }, columns: size.ws_col, rows: size.ws_row })
}

/// The terminals asked for, and which session each shows: the process that leads it.
#[derive(Default)]
pub(crate) struct Terminals {
    known: HashMap<NodeId, u32>,
}

impl Terminals {
    /// The session of the terminal asked for. `None` when more than one may be it.
    fn find(&mut self, ask: &TerminalAsk, sessions: &[Session]) -> Option<Session> {
        self.known.retain(|node, leader| node.app != ask.node.app || sessions.iter().any(|s| s.leader == *leader));
        let came = ask.typed_in.and_then(|ago| SystemTime::now().checked_sub(ago)?.duration_since(SystemTime::UNIX_EPOCH).ok());
        let read = came.filter(|_| sessions.len() > 1).and_then(|came: Duration| {
            let devices: Vec<(u32, Option<u64>)> = sessions.iter().map(|s| (s.pts, read_at(s.pts))).collect();
            read_after(&devices, came.as_secs())
        });
        self.shown(&ask.node, sessions, read)
    }

    /// Which session the terminal `node` shows: the one whose device was
    /// `read` since it got the focus, the one found before, the only one that
    /// is no other terminal's.
    fn shown(&mut self, node: &NodeId, sessions: &[Session], read: Option<u32>) -> Option<Session> {
        let free = || {
            let mut free = sessions.iter().filter(|s| !self.known.values().any(|known| *known == s.leader));
            free.next().filter(|_| free.next().is_none())
        };
        let before = || self.known.get(node).and_then(|leader| sessions.iter().find(|s| s.leader == *leader));
        let read = read.and_then(|pts| sessions.iter().find(|s| s.pts == pts));
        let found = *read.or_else(before).or_else(free)?;
        if self.known.get(node) != Some(&found.leader) {
            if self.known.len() >= MOST {
                self.known.clear();
            }
            // A session is one terminal's: another that was taken for it was not.
            self.known.retain(|_, other| *other != found.leader);
            self.known.insert(node.clone(), found.leader);
        }
        Some(found)
    }

    pub(crate) fn front(&mut self, ask: &TerminalAsk) -> Option<TerminalFront> {
        let sessions = sessions(ask.process);
        let session = self.find(ask, &sessions)?;
        front_of(session)
    }
}

#[cfg(test)]
#[path = "terminal_front_tests.rs"]
mod tests;
