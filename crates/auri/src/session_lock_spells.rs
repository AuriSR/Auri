//! What the screen savers and logind said, and the decision whether a lock
//! screen is up, without any bus: time and the processes are passed in.
//!
//! A screen saver of this session that is active draws a lock screen only
//! with evidence that it locks, seen during its active spell: its unlock
//! dialog runs as its child (MATE's `mate-screensaver-dialog`); logind asked
//! for a lock within `LOCK_REQUEST_WINDOW` of its activation; or logind's
//! `LockedHint` became true while Auri listened. A blank screen of a saver
//! that does not lock is no lock screen: everything stays readable.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Each screen saver's bus name, which is also its interface, and its object's path.
pub(crate) const SCREEN_SAVERS: [(&str, &str); 3] = [
    ("org.mate.ScreenSaver", "/org/mate/ScreenSaver"),
    ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver"),
    ("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver"),
];

/// The bus name a screen saver's name only forwards, whose owner draws the
/// lock screen: GNOME Shell's, since its screen saver service became a proxy.
pub(crate) const SAVER_DRAWERS: [(&str, &str); 1] = [("org.gnome.ScreenSaver", "org.gnome.Shell.ScreenShield")];

/// Programs a screen saver runs as its child only to ask for the password of a locked screen.
const UNLOCK_DIALOGS: [&str; 1] = ["mate-screensaver-dialog"];

/// Between logind's Lock signal and the saver's activation, for the one to
/// carry out the other: the two come on different buses, in either order.
const LOCK_REQUEST_WINDOW: Duration = Duration::from_secs(10);

/// What one screen saver's bus name has said.
#[derive(Debug, Default, Clone)]
pub(crate) struct Saver {
    pub pid: u32,
    pub ours: bool,
    /// Whether it says it is active; `None` until it answered.
    pub active: Option<bool>,
    /// When it was seen to become active; `None` when it already was as listening began.
    pub active_since: Option<Instant>,
    /// Why its active spell is a lock, once there is evidence.
    evidence: Option<&'static str>,
    from_hint: bool,
    /// The process that draws its lock screen, when another than its own; 0 when none.
    pub drawer: u32,
    pub drawer_ours: bool,
}

impl Saver {
    pub fn new(pid: u32, ours: bool) -> Saver {
        Saver { pid, ours, ..Saver::default() }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Spells {
    savers: HashMap<&'static str, Saver>,
    lock_requested: Option<Instant>,
    hint_since: Option<Instant>,
}

impl Spells {
    /// Saver `name` is on the bus, as `saver` says.
    pub fn came(&mut self, name: &'static str, saver: Saver) {
        self.savers.insert(name, saver);
    }

    /// Saver `name` left the bus, or changed hands.
    pub fn gone(&mut self, name: &str) {
        self.savers.remove(name);
    }

    pub fn active_changed(&mut self, name: &str, active: bool, now: Instant) {
        let Some(saver) = self.savers.get_mut(name) else { return };
        if saver.active == Some(active) {
            return;
        }
        saver.active_since = active.then_some(now);
        saver.active = Some(active);
        if !active && saver.ours {
            // A lock request the saver carried out and ended is spent.
            self.lock_requested = None;
        }
        saver.evidence = None;
        saver.from_hint = false;
    }

    pub fn logind_lock(&mut self, now: Instant) {
        self.lock_requested = Some(now);
    }

    pub fn logind_unlock(&mut self) {
        self.lock_requested = None;
        self.hint_since = None;
        for saver in self.savers.values_mut() {
            saver.evidence = None;
            saver.from_hint = false;
        }
    }

    /// logind's `LockedHint` changed while Auri listened.
    pub fn hint(&mut self, on: bool, now: Instant) {
        if on {
            self.hint_since.get_or_insert(now);
            return;
        }
        self.hint_since = None;
        for saver in self.savers.values_mut().filter(|s| s.from_hint) {
            saver.evidence = None;
            saver.from_hint = false;
        }
    }

    /// The processes that draw a lock screen, when one is up; and whether a
    /// saver is active without evidence yet, for its dialog to be looked for
    /// again. `dialog(pid)`: whether an unlock dialog runs as a child of `pid`.
    pub fn decide(&mut self, dialog: impl Fn(u32) -> bool) -> (Option<HashSet<u32>>, bool) {
        let (requested, hint) = (self.lock_requested, self.hint_since);
        let mut lockers = HashSet::new();
        let (mut up, mut waiting) = (false, false);
        for saver in self.savers.values_mut().filter(|s| s.ours && s.active == Some(true)) {
            if saver.evidence.is_none() {
                saver.evidence = evidence(saver, requested, hint, &dialog);
            }
            if saver.evidence.is_none() {
                waiting = true;
                continue;
            }
            up = true;
            lockers.insert(saver.pid);
            if saver.drawer > 0 && saver.drawer_ours {
                lockers.insert(saver.drawer);
            }
        }
        lockers.remove(&0);
        (up.then_some(lockers), waiting)
    }
}

fn evidence(saver: &mut Saver, requested: Option<Instant>, hint: Option<Instant>, dialog: &impl Fn(u32) -> bool) -> Option<&'static str> {
    if saver.pid > 0 && dialog(saver.pid) {
        return Some("its unlock dialog runs");
    }
    let since = saver.active_since;
    if let (Some(since), Some(requested)) = (since, requested) {
        let apart = if requested > since { requested - since } else { since - requested };
        if apart <= LOCK_REQUEST_WINDOW {
            return Some("it became active as logind asked for a lock");
        }
    }
    let hint = hint?;
    if since.is_none_or(|since| since.checked_sub(LOCK_REQUEST_WINDOW).is_none_or(|from| hint >= from)) {
        saver.from_hint = true;
        return Some("logind's LockedHint was set while it was active");
    }
    None
}

/// Whether program `name` is an unlock dialog of a screen saver.
pub(crate) fn is_unlock_dialog(name: &str) -> bool {
    UNLOCK_DIALOGS.iter().any(|d| name.contains(d))
}

#[cfg(test)]
#[path = "session_lock_tests.rs"]
mod tests;
