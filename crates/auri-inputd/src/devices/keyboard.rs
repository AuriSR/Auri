//! One keyboard: how it is taken and given back, and what is read from it.
//!
//! What must be right here is the moment a keyboard is taken (see `take`):
//! it cannot be tested without a keyboard to take.

use super::down::Down;
use super::lamps::{self, Lights};
use super::DeviceEvent;
use crate::axes::{scaled, whole, Axis, Turn};
use crate::core::{DeviceId, GrabOutcome};
use auri_inputd_proto::KeyValue;
use evdev::{AbsoluteAxisCode, Device, EventStream, EventType, InputEvent, KeyCode, LedCode, SynchronizationCode};
use std::io;
use std::path::PathBuf;
use std::task::{Context, Poll};
use tracing::{info, warn};

/// The kernel's error for a device that is gone.
pub(super) const ENODEV: i32 = 19;

pub(super) struct Keyboard {
    pub(super) id: DeviceId,
    pub(super) node: PathBuf,
    pub(super) name: String,
    stream: EventStream,
    pub(super) grabbed: bool,
    /// The keys that are down on it while it is held.
    down: Down,
    /// A second handle, for asking the kernel which keys are down: for the
    /// handle that it is asked on it throws away the keys that wait to be
    /// read. Nothing comes to this one while the other holds the keyboard.
    asking: Option<Device>,
    /// What its lamps show; `None`, when it has none.
    pub(super) lights: Option<Lights>,
    /// The ends of its slider for the volume, if it has one.
    volume: (i32, i32),
    /// What was turned on it since the last report.
    turns: Vec<Turn>,
}

impl Keyboard {
    pub(super) fn new(id: DeviceId, node: PathBuf, name: String, device: Device) -> io::Result<Keyboard> {
        let lights = lights_of(&device);
        let volume = device
            .get_absinfo()
            .ok()
            .and_then(|mut axes| axes.find(|(axis, _)| *axis == AbsoluteAxisCode::ABS_VOLUME))
            .map_or((0, 0), |(_, info)| (info.minimum(), info.maximum()));
        let stream = device.into_event_stream()?;
        Ok(Keyboard { id, node, name, stream, grabbed: false, down: Down::default(), asking: None, lights, volume, turns: Vec::new() })
    }

    /// Takes it, when none of its keys is down.
    pub(super) fn take(&mut self) -> GrabOutcome {
        if self.grabbed {
            return GrabOutcome::Grabbed;
        }
        let asking = Device::open(&self.node).ok();
        // The keyboard is taken on a handle of its own, opened now: the
        // kernel queues for a handle only what happens after it is opened,
        // so nothing that the desktop read as well is read from it later
        // and typed a second time.
        // Were it another device by now, behind the same node, the next scan
        // finds that out, and it is not this keyboard that is taken.
        let mut fresh = match Device::open(&self.node) {
            Ok(fresh) if fresh.name().unwrap_or("") == self.name => fresh,
            Ok(_) | Err(_) => return GrabOutcome::Gone,
        };
        match any_key_down(&fresh) {
            Ok(false) => {}
            Ok(true) => return GrabOutcome::KeysDown,
            Err(_) => return GrabOutcome::Gone,
        }
        if let Err(e) = fresh.grab() {
            return match (e.kind(), e.raw_os_error()) {
                (io::ErrorKind::ResourceBusy, _) => GrabOutcome::Busy,
                (_, Some(ENODEV)) => GrabOutcome::Gone,
                _ => {
                    warn!("cannot take {}: {e}", self.name);
                    GrabOutcome::Busy
                }
            };
        }
        // A key that went down between the look and the grab was read by
        // the desktop going down, and would never go up for it: the
        // keyboard is given back (by closing the handle) and tried again.
        match any_key_down(&fresh) {
            Ok(false) => {}
            Ok(true) => return GrabOutcome::KeysDown,
            Err(_) => return GrabOutcome::Gone,
        }
        let lights = lights_of(&fresh);
        match fresh.into_event_stream() {
            Ok(stream) => {
                self.stream = stream;
                self.grabbed = true;
                self.down = Down::default();
                self.asking = asking;
                self.lights = lights;
                self.turns.clear();
                info!("taken: {}", self.name);
                GrabOutcome::Grabbed
            }
            Err(e) => {
                warn!("cannot read {}: {e}", self.name);
                GrabOutcome::Gone
            }
        }
    }

    /// Gives it back.
    pub(super) fn give_back(&mut self) -> io::Result<()> {
        self.grabbed = false;
        self.asking = None;
        info!("given back: {}", self.name);
        self.stream.device_mut().ungrab()
    }

    /// Has its lamps show these lights, if it has lamps and they do not.
    pub(super) fn show(&mut self, lights: Lights) {
        if self.lights.is_none_or(|shown| shown == lights) {
            return;
        }
        let lamp = |lamp: LedCode, on: bool| InputEvent::new(EventType::LED.0, lamp.0, i32::from(on));
        let events = [lamp(LedCode::LED_NUML, lights.0), lamp(LedCode::LED_CAPSL, lights.1), lamp(LedCode::LED_SCROLLL, lights.2)];
        // Said once and not again: a lamp that cannot be switched is no
        // reason to do anything about the keys.
        if let Err(e) = self.stream.device_mut().send_events(&events) {
            warn!("the lamps of {} cannot be switched: {e}", self.name);
        }
        self.lights = Some(lights);
    }

    /// The next thing read from it. `None`: something that the server is
    /// not told of. The lamps are kept account of on the way.
    pub(super) fn poll_read(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<Option<DeviceEvent>>> {
        let Poll::Ready(event) = self.stream.poll_event(cx) else {
            self.down.all_read();
            return Poll::Pending;
        };
        Poll::Ready(event.map(|event| self.translate(event)))
    }

    /// The keys that went up while it is held and whose release was lost on
    /// the way here (see `down`): asked for from time to time.
    pub(super) fn missed(&mut self) -> Vec<u16> {
        let Some(asking) = self.asking.as_ref().filter(|_| !self.down.is_empty()) else { return Vec::new() };
        // One that cannot be asked is gone, which reading it finds out.
        let Ok(state) = asking.get_key_state() else { return Vec::new() };
        self.down.missed(|code| state.contains(KeyCode::new(code)))
    }

    /// Whether to ask again soon.
    pub(super) fn in_doubt(&self) -> bool {
        self.asking.is_some() && self.down.in_doubt()
    }

    fn translate(&mut self, event: InputEvent) -> Option<DeviceEvent> {
        match event.event_type() {
            EventType::KEY => {
                let value = match event.value() {
                    0 => KeyValue::Release,
                    1 => KeyValue::Press,
                    2 => KeyValue::Repeat,
                    _ => return None,
                };
                self.down.read(event.code(), value);
                return Some(DeviceEvent::Key { device: self.id, code: event.code(), value });
            }
            EventType::LED => {
                if let Some(lights) = &mut self.lights {
                    lamps::set(lights, event.code(), event.value() != 0);
                }
            }
            EventType::RELATIVE => self.turns.extend(Axis::relative(event.code()).map(|axis| Turn { axis, value: event.value() })),
            EventType::ABSOLUTE => {
                let (low, high) = self.volume;
                self.turns.extend(Axis::absolute(event.code()).map(|axis| Turn { axis, value: scaled(event.value(), low, high) }));
            }
            // What was turned at one moment is passed on as one.
            EventType::SYNCHRONIZATION if event.code() == SynchronizationCode::SYN_REPORT.0 && !self.turns.is_empty() => {
                let turns = whole(std::mem::take(&mut self.turns));
                return Some(DeviceEvent::Turned { device: self.id, turns });
            }
            _ => {}
        }
        None
    }
}

fn any_key_down(device: &Device) -> io::Result<bool> {
    Ok(device.get_key_state()?.iter().next().is_some())
}

/// What the lamps of a device show; `None`, when it has none for the locks.
pub(super) fn lights_of(device: &Device) -> Option<Lights> {
    const LOCKS: [LedCode; 3] = [LedCode::LED_NUML, LedCode::LED_CAPSL, LedCode::LED_SCROLLL];
    let has = device.supported_leds().is_some_and(|lamps| LOCKS.iter().any(|lamp| lamps.contains(*lamp)));
    if !has {
        return None;
    }
    let on = device.get_led_state().ok()?;
    Some((on.contains(LOCKS[0]), on.contains(LOCKS[1]), on.contains(LOCKS[2])))
}
