//! The keyboards: when they are taken, and what letting go of them means.
//!
//! Capture is wanted from `Start` to `Stop`. While it is wanted and may be
//! had (the session in front, the machine awake), the helper watches the
//! input devices, has its virtual keyboard, and takes every keyboard as soon
//! as none of its keys is down: a key that was down when its keyboard was
//! taken would never go up for the desktop, which read its press and would
//! not read its release.
//!
//! Whenever capture ends, for whatever reason, every input device is closed
//! again: the helper reads no key that it has no client for.

use super::keys::{Keys, Pending};
use super::pointer::Pointer;
use super::{send, Action, ConnId, DeviceId, GrabOutcome, Kind, Stroke, Timing, MAX_DEVICES};
use crate::axes::Turn;
use auri_inputd_proto::{DeviceState, Emitted, Features, HelperMessage, KeyValue, Point, Pointed, Released};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

/// How far capture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Not wanted.
    Idle,
    /// Wanted, and let go of for this reason: it comes back by itself.
    Paused(Released),
    /// The virtual keyboard is being made.
    Making,
    /// The desktop is given time, until then, to take the virtual keyboard
    /// up: a key typed on it before would be lost.
    Settling(Instant),
    /// Keyboards are taken as they fall idle.
    Capturing,
}

/// What the helper does with a keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hold {
    /// Nothing yet.
    Free,
    /// The device layer is asked to take it.
    Asked,
    /// It is held.
    Held,
    /// Another program holds it.
    Busy,
}

#[derive(Debug)]
struct Device {
    name: String,
    kind: Kind,
    hold: Hold,
    /// The keys that were read going down on it while it is not held.
    down: BTreeSet<u16>,
    /// When it is tried again, whatever was read from it.
    retry: Option<Instant>,
    /// What the client was last told of it.
    told: Option<DeviceState>,
}

/// The lock lights: Num, Caps, Scroll.
type Lights = (bool, bool, bool);

#[derive(Debug)]
pub(super) struct Capture {
    phase: Phase,
    /// Since when the virtual keyboard has been there.
    virtual_since: Option<Instant>,
    devices: BTreeMap<DeviceId, Device>,
    /// What the client was last told of the lights, since capture began.
    lights: Option<Lights>,
    keys: Keys,
    pointer: Pointer,
    /// What the client asked for.
    features: Features,
}

impl Capture {
    pub(super) fn new() -> Capture {
        Capture {
            phase: Phase::Idle,
            virtual_since: None,
            devices: BTreeMap::new(),
            lights: None,
            keys: Keys::new(),
            pointer: Pointer::new(),
            features: Features::NONE,
        }
    }

    /// A new client is served: nothing of the last one's is left.
    pub(super) fn reset(&mut self, features: Features) {
        self.keys = Keys::new();
        self.features = features;
    }

    fn active(&self) -> bool {
        matches!(self.phase, Phase::Making | Phase::Settling(_) | Phase::Capturing)
    }

    pub(super) fn holds_keyboards(&self) -> bool {
        self.devices.values().any(|d| matches!(d.hold, Hold::Held | Hold::Asked))
    }

    /// `Start`. `may`: the session is in front and the machine awake; if
    /// not, why not. `since`: see `Client::since`.
    pub(super) fn start(&mut self, conn: ConnId, may: Result<(), Released>, since: Instant, now: Instant, timing: &Timing, out: &mut Vec<Action>) {
        if self.phase != Phase::Idle {
            return;
        }
        match may {
            Ok(()) => self.begin(since, now, timing, out),
            // The client is told at once that it has to wait, and for what.
            Err(reason) => {
                self.phase = Phase::Paused(reason);
                send(out, conn, HelperMessage::Released { reason });
            }
        }
    }

    /// `Stop`: confirmed whether anything was held or not.
    pub(super) fn stop(&mut self, conn: ConnId, out: &mut Vec<Action>) {
        if self.active() {
            self.let_go(Some((conn, Released::Stopped)), Pending::Pass, out);
        } else {
            self.phase = Phase::Idle;
            send(out, conn, HelperMessage::Released { reason: Released::Stopped });
        }
    }

    /// The session left the front, or the machine is about to sleep.
    pub(super) fn pause(&mut self, conn: ConnId, reason: Released, out: &mut Vec<Action>) {
        if self.active() {
            self.let_go(Some((conn, reason)), Pending::Pass, out);
            self.phase = Phase::Paused(reason);
        }
    }

    /// The session is in front and the machine awake again.
    pub(super) fn resume(&mut self, since: Instant, now: Instant, timing: &Timing, out: &mut Vec<Action>) {
        if matches!(self.phase, Phase::Paused(_)) {
            self.begin(since, now, timing, out);
        }
    }

    /// The client is gone: everything is let go of, and nobody is told.
    pub(super) fn end(&mut self, out: &mut Vec<Action>) {
        let making = self.phase == Phase::Making;
        if self.active() {
            self.let_go(None, Pending::Pass, out);
        }
        self.phase = Phase::Idle;
        if self.virtual_since.take().is_some() || making {
            out.push(Action::DropVirtual);
        }
        self.pointer.end(out);
        self.keys = Keys::new();
    }

    fn begin(&mut self, since: Instant, now: Instant, timing: &Timing, out: &mut Vec<Action>) {
        out.push(Action::Watch);
        match self.virtual_since {
            // The desktop has to have had the virtual keyboard, and its own
            // input devices, for the whole of the settling time.
            Some(made) => {
                self.phase = Phase::Settling(made.max(since) + timing.settle);
                self.want_pointer(out);
                self.settle(now, out);
            }
            None => {
                self.phase = Phase::Making;
                out.push(Action::MakeVirtual);
            }
        }
    }

    /// The virtual keyboard was made, or is broken.
    pub(super) fn virtual_keyboard(&mut self, conn: ConnId, ready: bool, since: Instant, now: Instant, timing: &Timing, out: &mut Vec<Action>) {
        if ready {
            self.virtual_since = Some(now);
            if self.phase == Phase::Making {
                self.phase = Phase::Settling(now.max(since) + timing.settle);
                self.want_pointer(out);
                self.settle(now, out);
            }
            return;
        }
        let was_there = self.virtual_since.take().is_some();
        if self.active() {
            // Nothing can be typed on it any more, not even the releases.
            self.let_go(Some((conn, Released::VirtualKeyboard)), Pending::Lost, out);
        }
        if was_there {
            out.push(Action::DropVirtual);
        }
    }

    /// The pointing device is made while the desktop is given its time: no
    /// keyboard is held yet, and none waits for it.
    fn want_pointer(&mut self, out: &mut Vec<Action>) {
        if self.features.has(Features::POINTER) {
            self.pointer.want(out);
        }
    }

    /// The virtual pointing device was made, or is broken.
    pub(super) fn pointer(&mut self, ready: bool, now: Instant, out: &mut Vec<Action>) {
        self.pointer.made(ready, now, out);
    }

    fn settle(&mut self, now: Instant, out: &mut Vec<Action>) {
        if matches!(self.phase, Phase::Settling(until) if until <= now) {
            self.phase = Phase::Capturing;
            let idle: Vec<DeviceId> = self.devices.iter().filter(|(_, d)| d.down.is_empty()).map(|(id, _)| *id).collect();
            for device in idle {
                self.ask(device, out);
            }
        }
    }

    /// Asks for a keyboard, if it is one and nothing is done with it yet.
    fn ask(&mut self, device: DeviceId, out: &mut Vec<Action>) {
        if self.phase != Phase::Capturing {
            return;
        }
        if let Some(d) = self.devices.get_mut(&device) {
            if d.kind == Kind::Keyboard && matches!(d.hold, Hold::Free | Hold::Busy) {
                d.hold = Hold::Asked;
                d.retry = None;
                out.push(Action::Grab { device });
            }
        }
    }

    pub(super) fn appeared(&mut self, conn: ConnId, device: DeviceId, name: String, kind: Kind, out: &mut Vec<Action>) {
        if !self.active() || self.devices.len() >= MAX_DEVICES || self.devices.contains_key(&device) {
            return;
        }
        let told = match kind {
            Kind::Keyboard => None,
            Kind::Program if self.features.has(Features::PROGRAMS) => Some(DeviceState::Program),
            Kind::Program | Kind::Ignored => Some(DeviceState::Ignored),
        };
        if let Some(state) = told {
            send(out, conn, HelperMessage::Device { id: device, state, name: name.clone() });
        }
        self.devices.insert(device, Device { name, kind, hold: Hold::Free, down: BTreeSet::new(), retry: None, told });
        self.ask(device, out);
    }

    pub(super) fn vanished(&mut self, conn: ConnId, device: DeviceId, now: Instant, out: &mut Vec<Action>) {
        let Some(gone) = self.devices.remove(&device) else { return };
        if gone.hold == Hold::Held {
            self.keys.vanished(conn, device, now, out);
        }
        if gone.told.is_some() {
            send(out, conn, HelperMessage::Device { id: device, state: DeviceState::Gone, name: gone.name });
        }
    }

    pub(super) fn grabbed(&mut self, conn: ConnId, device: DeviceId, outcome: GrabOutcome, now: Instant, timing: &Timing, out: &mut Vec<Action>) {
        let capturing = self.phase == Phase::Capturing;
        let Some(d) = self.devices.get_mut(&device).filter(|d| d.hold == Hold::Asked && capturing) else {
            // Capture ended, or the keyboard went, while the answer was on
            // its way: what was taken goes back.
            if outcome == GrabOutcome::Grabbed {
                out.push(Action::Ungrab { device });
            }
            return;
        };
        let state = match outcome {
            GrabOutcome::Grabbed => {
                d.hold = Hold::Held;
                d.down.clear();
                Some(DeviceState::Held)
            }
            GrabOutcome::KeysDown => {
                d.hold = Hold::Free;
                d.retry = Some(now + timing.grab_retry);
                None
            }
            GrabOutcome::Busy => {
                d.hold = Hold::Busy;
                d.retry = Some(now + timing.busy_retry);
                Some(DeviceState::Busy)
            }
            GrabOutcome::Gone => {
                self.vanished(conn, device, now, out);
                return;
            }
        };
        if let Some(state) = state.filter(|s| d.told != Some(*s)) {
            d.told = Some(state);
            send(out, conn, HelperMessage::Device { id: device, state, name: d.name.clone() });
        }
    }

    pub(super) fn key(&mut self, conn: ConnId, stroke: Stroke, now: Instant, timing: &Timing, out: &mut Vec<Action>) {
        let Stroke { device, code, value } = stroke;
        let Some(d) = self.devices.get_mut(&device) else { return };
        if d.hold == Hold::Held {
            if self.keys.key(conn, stroke, now, timing, out) {
                // The emergency chord. Only a new `Start` captures again.
                self.let_go(Some((conn, Released::Emergency)), Pending::Drop, out);
            }
            return;
        }
        // A keyboard that is not held: its keys are the desktop's, and only
        // tell when it falls idle.
        match value {
            KeyValue::Press => {
                d.down.insert(code);
            }
            KeyValue::Release => {
                d.down.remove(&code);
                if d.down.is_empty() && d.hold == Hold::Free {
                    self.ask(device, out);
                }
            }
            KeyValue::Repeat => {}
        }
    }

    /// A wheel or a slider was turned: on a keyboard that is held the
    /// desktop hears of it only from here.
    pub(super) fn turned(&mut self, device: DeviceId, turns: Vec<Turn>, out: &mut Vec<Action>) {
        if self.devices.get(&device).is_some_and(|d| d.hold == Hold::Held) {
            out.push(Action::Turn { turns });
        }
    }

    pub(super) fn lights(&mut self, conn: ConnId, lights: Lights, out: &mut Vec<Action>) {
        if self.active() && self.lights != Some(lights) {
            self.lights = Some(lights);
            let (num, caps, scroll) = lights;
            send(out, conn, HelperMessage::Locks { num, caps, scroll });
        }
    }

    pub(super) fn verdict(&mut self, seq: u32, keep: bool, out: &mut Vec<Action>) {
        self.keys.verdict(seq, keep, out);
    }

    pub(super) fn emit(&mut self, code: u16, pressed: bool, now: Instant, out: &mut Vec<Action>) -> Emitted {
        if self.phase != Phase::Capturing {
            return Emitted::NotCapturing;
        }
        self.keys.emit(code, pressed, now, out)
    }

    pub(super) fn point(&mut self, act: Point, now: Instant, timing: &Timing, out: &mut Vec<Action>) -> Pointed {
        if self.phase != Phase::Capturing {
            return Pointed::NotCapturing;
        }
        self.pointer.act(act, now, timing.settle, out)
    }

    /// Time passed. `true`: the client left presses unanswered for too long.
    pub(super) fn tick(&mut self, conn: ConnId, now: Instant, timing: &Timing, out: &mut Vec<Action>) -> bool {
        self.settle(now, out);
        if self.phase == Phase::Capturing {
            let due: Vec<DeviceId> = self.devices.iter().filter(|(_, d)| d.retry.is_some_and(|at| at <= now)).map(|(id, _)| *id).collect();
            for device in due {
                self.ask(device, out);
            }
        }
        self.keys.tick(conn, now, timing, out)
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        let settle = match self.phase {
            Phase::Settling(until) => Some(until),
            _ => None,
        };
        let retry = self.devices.values().filter_map(|d| d.retry).min();
        [settle, retry, self.keys.deadline()].into_iter().flatten().min()
    }

    /// Lets go of everything. `tell`: the client, and the reason it is given.
    fn let_go(&mut self, tell: Option<(ConnId, Released)>, pending: Pending, out: &mut Vec<Action>) {
        // The keys first: giving a keyboard back takes the kernel a moment,
        // and a key left down meanwhile is repeated by the desktop.
        self.keys.let_go(pending, out);
        self.pointer.let_go(out);
        for (device, d) in &self.devices {
            if matches!(d.hold, Hold::Held | Hold::Asked) {
                out.push(Action::Ungrab { device: *device });
            }
        }
        if let Some((conn, reason)) = tell {
            for (device, d) in &self.devices {
                if d.told.is_some() {
                    send(out, conn, HelperMessage::Device { id: *device, state: DeviceState::Gone, name: d.name.clone() });
                }
            }
            send(out, conn, HelperMessage::Released { reason });
        }
        self.devices.clear();
        self.lights = None;
        self.phase = Phase::Idle;
        out.push(Action::Unwatch);
    }

    /// Whether a key is down on the virtual keyboard.
    #[cfg(test)]
    pub(super) fn is_out(&self, code: u16) -> bool {
        self.keys.is_out(code)
    }
}
