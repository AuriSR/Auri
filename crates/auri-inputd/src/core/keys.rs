//! The keys of the keyboards that are held.
//!
//! A press is the client's to decide, and the client may take its time, up
//! to a bound. What the application gets must still be what was typed, in
//! the order it was typed. So presses wait in a queue, and one goes out on
//! the virtual keyboard only when every press before it is decided.
//!
//! Releases are where waiting would do harm: a key that the user has let go
//! of and that stays down for the desktop is repeated by it. So the release
//! of a key that is already out overtakes the queue. Only the release of a
//! modifier keeps its place, because letting Shift go before the letter
//! typed with it has gone out would change the letter.

use super::{send, Action, ConnId, DeviceId, Stroke, Timing, MAX_QUEUE};
use auri_inputd_proto::keys::{self, EMERGENCY, SYSRQ};
use auri_inputd_proto::{Emitted, HelperMessage, KeyValue, EMIT_BURST, EMIT_PER_SECOND};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Duration, Instant};

/// What waits in the queue, in the order read.
#[derive(Debug)]
enum Entry {
    Press {
        seq: u32,
        device: DeviceId,
        code: u16,
        /// When it is passed on unanswered.
        due: Instant,
        /// Keep (`true`) or pass, once decided. A decided press still waits
        /// behind an undecided one.
        keep: Option<bool>,
        /// The key was let go of while its press waited: it goes out as a
        /// press and a release together.
        tapped: bool,
    },
    /// The release of a modifier, behind the presses read before it.
    Release { device: DeviceId, code: u16 },
}

/// What is done with the presses that still wait when the helper lets go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pending {
    /// They are typed, each with its release: nothing typed is lost.
    Pass,
    /// They are dropped: the user asked for the keyboard back.
    Drop,
    /// The virtual keyboard is broken: nothing can be written at all.
    Lost,
}

/// The keys the client may have typed for it: `EMIT_BURST` at once, and
/// `EMIT_PER_SECOND` over time.
#[derive(Debug)]
struct Bucket {
    tokens: u64,
    /// The time up to which the tokens are counted.
    at: Option<Instant>,
}

impl Bucket {
    fn take(&mut self, now: Instant) -> bool {
        let at = *self.at.get_or_insert(now);
        let per_second = u128::from(EMIT_PER_SECOND);
        let gained = now.saturating_duration_since(at).as_micros() * per_second / 1_000_000;
        if gained > 0 {
            let gained = u64::try_from(gained).unwrap_or(u64::MAX);
            self.tokens = self.tokens.saturating_add(gained).min(u64::from(EMIT_BURST));
            // Only the time that made whole tokens is used up, so that the
            // rest of it counts towards the next one.
            let used = Duration::from_micros(gained.saturating_mul(1_000_000) / u64::from(EMIT_PER_SECOND));
            self.at = Some(if self.tokens == u64::from(EMIT_BURST) { now } else { (at + used).min(now) });
        }
        if self.tokens == 0 {
            return false;
        }
        self.tokens -= 1;
        true
    }
}

/// The keys of one client.
#[derive(Debug)]
pub(super) struct Keys {
    /// The number of the last `Key` sent.
    seq: u32,
    queue: VecDeque<Entry>,
    /// The keys that are down on the keyboards that are held.
    down: BTreeSet<(DeviceId, u16)>,
    /// The keys whose press has left the queue and whose release has not:
    /// `true` when the press was passed on, `false` when it was kept.
    fate: BTreeMap<(DeviceId, u16), bool>,
    /// The keys that are down on the virtual keyboard.
    out: BTreeSet<u16>,
    /// Print Screen went out while an Alt was down on the virtual keyboard:
    /// until that Alt is up, the kernel takes the next key as a command for
    /// the machine (reboot, kill, …). See `emit`.
    command_mode: bool,
    bucket: Bucket,
    /// When the first press of the current run of unanswered presses was
    /// passed on.
    unanswered: Option<Instant>,
}

impl Keys {
    pub(super) fn new() -> Keys {
        Keys {
            seq: 0,
            queue: VecDeque::new(),
            down: BTreeSet::new(),
            fate: BTreeMap::new(),
            out: BTreeSet::new(),
            command_mode: false,
            bucket: Bucket { tokens: u64::from(EMIT_BURST), at: None },
            unanswered: None,
        }
    }

    /// A key changed on a keyboard that is held. `true`: it completed the
    /// emergency chord, and nothing was done with it.
    pub(super) fn key(&mut self, conn: ConnId, stroke: Stroke, now: Instant, timing: &Timing, out: &mut Vec<Action>) -> bool {
        let Stroke { device, code, value } = stroke;
        if !keys::is_virtual_key(code) {
            return false;
        }
        match value {
            KeyValue::Press => {
                let new = self.down.insert((device, code));
                // Before anything else: the chord must work whatever state
                // the rest is in, and its last key is nobody's.
                if EMERGENCY.iter().all(|key| self.down.iter().any(|&(_, down)| down == *key)) {
                    return true;
                }
                if new {
                    self.make_room(conn, now, out);
                    let seq = self.next_seq();
                    send(out, conn, HelperMessage::Key { seq, device, code, value, asks: true });
                    self.queue.push_back(Entry::Press { seq, device, code, due: now + timing.verdict, keep: None, tapped: false });
                }
            }
            KeyValue::Repeat => {
                // Told, and not typed: the key is down on the virtual
                // keyboard if it was passed on, and the desktop repeats a
                // key that is down by itself.
                if self.down.contains(&(device, code)) {
                    let seq = self.next_seq();
                    send(out, conn, HelperMessage::Key { seq, device, code, value, asks: false });
                }
            }
            KeyValue::Release => {
                if self.down.remove(&(device, code)) {
                    let seq = self.next_seq();
                    send(out, conn, HelperMessage::Key { seq, device, code, value, asks: false });
                    self.release(conn, device, code, now, out);
                }
            }
        }
        false
    }

    /// The client's answer to a press. One that comes after the press was
    /// passed on at its bound, or for no press at all, changes nothing.
    pub(super) fn verdict(&mut self, seq: u32, keep: bool, out: &mut Vec<Action>) {
        let asked = self.queue.iter_mut().find_map(|entry| match entry {
            Entry::Press { seq: s, keep: k @ None, .. } if *s == seq => Some(k),
            _ => None,
        });
        if let Some(decided) = asked {
            *decided = Some(keep);
            self.unanswered = None;
            self.flush(out);
        }
    }

    /// Passes on the presses whose time is up. `true`: the client has left
    /// presses unanswered for too long.
    pub(super) fn tick(&mut self, conn: ConnId, now: Instant, timing: &Timing, out: &mut Vec<Action>) -> bool {
        let mut too_long = false;
        for entry in &mut self.queue {
            if let Entry::Press { seq, due, keep: keep @ None, .. } = entry {
                if *due <= now {
                    *keep = Some(false);
                    send(out, conn, HelperMessage::Expired { seq: *seq });
                    let first = *self.unanswered.get_or_insert(*due);
                    too_long |= due.saturating_duration_since(first) >= timing.unanswered;
                }
            }
        }
        self.flush(out);
        too_long
    }

    /// When the next press is due.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.queue
            .iter()
            .filter_map(|entry| match entry {
                Entry::Press { due, keep: None, .. } => Some(*due),
                _ => None,
            })
            .min()
    }

    /// The client asks for a key to be typed.
    pub(super) fn emit(&mut self, code: u16, pressed: bool, now: Instant, out: &mut Vec<Action>) -> Emitted {
        if !keys::may_be_typed(code) {
            return Emitted::RefusedKey;
        }
        // A key is down once: a second press of it would be a lie about the
        // keyboard, and a release of a key that is up is nothing.
        if pressed == self.out.contains(&code) {
            return Emitted::RefusedKey;
        }
        // In the kernel's command mode a letter is no letter: the client
        // must not be able to restart the machine because the user held
        // Alt and Print Screen.
        if pressed && self.command_mode {
            return Emitted::RefusedKey;
        }
        if !self.bucket.take(now) {
            return Emitted::TooMany;
        }
        if pressed {
            self.press_out(code, out);
        } else {
            self.release_out(code, out);
        }
        Emitted::Out
    }

    /// A keyboard that was held is gone: its keys are let go of, as if the
    /// user had lifted every finger.
    pub(super) fn vanished(&mut self, conn: ConnId, device: DeviceId, now: Instant, out: &mut Vec<Action>) {
        let down: Vec<u16> = self.down.iter().filter(|&&(d, _)| d == device).map(|&(_, code)| code).collect();
        for code in down {
            self.down.remove(&(device, code));
            self.release(conn, device, code, now, out);
        }
    }

    /// The helper lets go. The presses that still wait are typed first, in
    /// the order typed and with the modifiers that are down still down:
    /// Control held and C waiting must reach the application as Control+C,
    /// not as a C. Then every key that is down on the virtual keyboard goes
    /// up, and nothing is left to remember.
    pub(super) fn let_go(&mut self, pending: Pending, out: &mut Vec<Action>) {
        if pending == Pending::Pass {
            for entry in &mut self.queue {
                if let Entry::Press { code, keep, tapped, .. } = entry {
                    keep.get_or_insert(false);
                    // The keyboard is given back before the key's own
                    // release is read, so the release is typed with the
                    // press. A modifier is not let go of that soon: it stays
                    // down for the presses behind it, until its own release
                    // in the queue, or until everything goes up below.
                    *tapped |= !keys::is_modifier(*code);
                }
            }
            self.flush(out);
        }
        if pending != Pending::Lost {
            // The modifiers last, so that no key is seen without the
            // modifier it was typed with on its way up.
            let (modifiers, others): (Vec<u16>, Vec<u16>) = self.out.iter().copied().partition(|code| keys::is_modifier(*code));
            for code in others.into_iter().chain(modifiers) {
                out.push(Action::Write { code, pressed: false });
            }
        }
        self.queue.clear();
        self.down.clear();
        self.fate.clear();
        self.out.clear();
        self.command_mode = false;
        self.unanswered = None;
    }

    /// Whether a key is down on the virtual keyboard.
    #[cfg(test)]
    pub(super) fn is_out(&self, code: u16) -> bool {
        self.out.contains(&code)
    }

    fn next_seq(&mut self) -> u32 {
        // It never is 0: a client may use that for "no press".
        self.seq = self.seq.checked_add(1).unwrap_or(1);
        self.seq
    }

    /// A key that was down on a held keyboard went up.
    fn release(&mut self, conn: ConnId, device: DeviceId, code: u16, now: Instant, out: &mut Vec<Action>) {
        if keys::is_modifier(code) {
            if self.queue.is_empty() {
                self.lift(device, code, out);
            } else {
                self.make_room(conn, now, out);
                self.queue.push_back(Entry::Release { device, code });
                // Making room may have emptied the queue in front of it.
                self.flush(out);
            }
            return;
        }
        let waiting = self.queue.iter_mut().rev().find_map(|entry| match entry {
            Entry::Press { device: d, code: c, tapped: tapped @ false, .. } if (*d, *c) == (device, code) => Some(tapped),
            _ => None,
        });
        match waiting {
            Some(tapped) => *tapped = true,
            None => self.lift(device, code, out),
        }
    }

    /// The release of a key whose press has left the queue.
    fn lift(&mut self, device: DeviceId, code: u16, out: &mut Vec<Action>) {
        let passed = self.fate.remove(&(device, code)) == Some(true);
        // The same key may be down on two keyboards: it goes up with the last.
        let elsewhere = self.fate.iter().any(|(&(_, c), &passed)| c == code && passed);
        if passed && !elsewhere {
            self.release_out(code, out);
        }
    }

    /// Sends out what is decided at the head of the queue.
    fn flush(&mut self, out: &mut Vec<Action>) {
        while let Some(entry) = self.queue.front() {
            match *entry {
                Entry::Press { keep: None, .. } => break,
                Entry::Press { device, code, keep: Some(keep), tapped, .. } => {
                    self.queue.pop_front();
                    if !keep {
                        self.fate.insert((device, code), true);
                        self.press_out(code, out);
                    } else if !tapped {
                        self.fate.insert((device, code), false);
                    }
                    if tapped && !keep {
                        self.lift(device, code, out);
                    }
                }
                Entry::Release { device, code } => {
                    self.queue.pop_front();
                    self.lift(device, code, out);
                }
            }
        }
    }

    /// Keeps the queue within its bound: the oldest press is passed on as if
    /// its time were up, until there is room for one entry more.
    fn make_room(&mut self, conn: ConnId, now: Instant, out: &mut Vec<Action>) {
        while self.queue.len() >= MAX_QUEUE {
            // The head is always a press that waits; if it ever is not, it
            // is on its way out anyway.
            if let Some(Entry::Press { seq, keep: keep @ None, .. }) = self.queue.front_mut() {
                *keep = Some(false);
                send(out, conn, HelperMessage::Expired { seq: *seq });
                self.unanswered.get_or_insert(now);
            }
            let before = self.queue.len();
            self.flush(out);
            if self.queue.len() == before {
                break;
            }
        }
    }

    fn press_out(&mut self, code: u16, out: &mut Vec<Action>) {
        if self.out.insert(code) {
            out.push(Action::Write { code, pressed: true });
            if code == SYSRQ && self.out.iter().any(|c| keys::is_alt(*c)) {
                self.command_mode = true;
            }
        }
    }

    fn release_out(&mut self, code: u16, out: &mut Vec<Action>) {
        if self.out.remove(&code) {
            out.push(Action::Write { code, pressed: false });
            if !self.out.iter().any(|c| keys::is_alt(*c)) {
                self.command_mode = false;
            }
        }
    }
}
