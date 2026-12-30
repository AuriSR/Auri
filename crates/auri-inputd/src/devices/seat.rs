//! The real input devices: `/dev/input/event*`, through the `evdev` crate,
//! which hides the kernel's interface behind code that needs no `unsafe`
//! here, and the virtual ones (see `uinput`).
//!
//! This layer is kept thin on purpose: it cannot be tested without a
//! keyboard to take, so it decides as little as it can.

use super::keyboard::{lights_of, Keyboard, ENODEV};
use super::lamps::{together, Lamps, Lights};
use super::uinput::{pointed, turned, Virtual};
use super::{classify, made_by_a_program, nodes, virtual_keyboard_has, DeviceEvent, Devices, Facts};
use crate::admission::SEAT;
use crate::axes::{has_a_place, moves_a_pointer, Turn};
use crate::core::{DeviceId, GrabOutcome, Kind};
use auri_inputd_proto::{KeyValue, Point, POINTER_NAME, VIRTUAL_NAME};
use evdev::{Device, EventStream, EventType, KeyCode};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::time::{Interval, MissedTickBehavior};
use tracing::{debug, info, warn};

/// How often the devices are looked for again: a keyboard that is plugged
/// in is found within this time.
const RESCAN: Duration = Duration::from_secs(2);
/// How soon after the first look they are looked for again: the virtual
/// keyboard is made just before that, and the device manager needs a moment
/// before it can be opened. The desktop has its time meanwhile.
const SECOND_LOOK: Duration = Duration::from_millis(700);
/// How soon it is looked again when the kernel has a key up whose release
/// was not read: until then the desktop may be repeating it.
const DOUBT_LOOK: Duration = Duration::from_millis(100);
/// The most that is read from one keyboard before the others get their
/// turn.
const READ_AT_ONCE: usize = 32;

/// What a scan made of a device node.
struct Seen {
    /// The kernel's own name for the device behind the node ("input12"):
    /// a node's name is used again for the next device, this one never is.
    input: Option<OsString>,
    /// The number it was told of with, if it was.
    told: Option<DeviceId>,
}

/// The keyboards of the seat and the helper's virtual keyboard.
pub struct Seat {
    /// The timer of the scans, while the devices are watched.
    rescan: Option<Interval>,
    next_id: DeviceId,
    seen: BTreeMap<PathBuf, Seen>,
    /// The nodes that could not be opened, so that it is said once.
    closed_to_us: BTreeSet<PathBuf>,
    keyboards: Vec<Keyboard>,
    ready: VecDeque<DeviceEvent>,
    /// The lights as they were last told.
    lights: Option<Lights>,
    lamps: Lamps,
    /// The virtual keyboard as the others see it, for its lamps.
    own_keyboard: Option<EventStream>,
    virtual_keyboard: Option<Virtual>,
    virtual_pointer: Option<Virtual>,
    /// The kernel's name for the virtual keyboard ("input27").
    own_input: Option<OsString>,
}

impl Default for Seat {
    fn default() -> Self {
        Seat::new()
    }
}

impl Seat {
    /// No device is opened before [`Devices::watch`].
    pub fn new() -> Seat {
        Seat {
            rescan: None,
            next_id: 0,
            seen: BTreeMap::new(),
            closed_to_us: BTreeSet::new(),
            keyboards: Vec::new(),
            ready: VecDeque::new(),
            lights: None,
            lamps: Lamps::default(),
            own_keyboard: None,
            virtual_keyboard: None,
            virtual_pointer: None,
            own_input: None,
        }
    }

    fn next_id(&mut self) -> DeviceId {
        self.next_id = self.next_id.wrapping_add(1);
        self.next_id
    }

    /// Looks at every device node: what is new is opened and told of, what
    /// is gone is forgotten.
    fn scan(&mut self) {
        let nodes = match nodes::all() {
            Ok(nodes) => nodes,
            Err(e) => {
                warn!("cannot list {}: {e}", nodes::NODES);
                return;
            }
        };
        // A node whose device changed is a node that went and came.
        let gone: Vec<PathBuf> =
            self.seen.iter().filter(|(node, seen)| !nodes.contains(node) || nodes::input_of(node) != seen.input).map(|(node, _)| node.clone()).collect();
        for node in gone {
            self.forget(&node);
        }
        for node in nodes {
            if !self.seen.contains_key(&node) {
                self.look_at(node);
            }
        }
        self.let_go_of_missed();
        self.tell_lights(true);
    }

    /// Tells of the keys that went up without a word.
    fn let_go_of_missed(&mut self) {
        for keyboard in &mut self.keyboards {
            let missed = keyboard.missed();
            if !missed.is_empty() {
                // How many, and not which: that is nothing for a log.
                warn!("{} keys of {} went up and were not read going up: they are let go of now", missed.len(), keyboard.name);
            }
            let device = keyboard.id;
            self.ready.extend(missed.into_iter().map(|code| DeviceEvent::Key { device, code, value: KeyValue::Release }));
        }
        if let Some(rescan) = self.rescan.as_mut().filter(|_| self.keyboards.iter().any(Keyboard::in_doubt)) {
            rescan.reset_after(DOUBT_LOOK);
        }
    }

    fn forget(&mut self, node: &Path) {
        self.closed_to_us.remove(node);
        if let Some(Seen { told: Some(device), .. }) = self.seen.remove(node) {
            self.keyboards.retain(|k| k.id != device);
            self.ready.push_back(DeviceEvent::Vanished { device });
        }
    }

    fn look_at(&mut self, node: PathBuf) {
        let place = nodes::place_of(&node);
        let input = nodes::input_of(&node);
        let own = input.is_some() && input == self.own_input;
        let Some(seat) = nodes::seat_of(&node) else {
            // Not remembered: the device manager is still setting the
            // device up, and the next scan asks again.
            if self.closed_to_us.insert(node.clone()) {
                debug!("the seat of {} is not known yet", node.display());
            }
            return;
        };
        let device = match Device::open(&node) {
            Ok(device) => device,
            Err(e) => {
                // Not remembered: the device manager may still be setting
                // the node up, and the next scan tries again.
                if self.closed_to_us.insert(node.clone()) {
                    debug!("cannot open {}: {e}", node.display());
                }
                return;
            }
        };
        self.closed_to_us.remove(&node);
        if own {
            self.lamps = Lamps::opened(lights_of(&device).unwrap_or_default());
            self.own_keyboard = device.into_event_stream().inspect_err(|e| warn!("the lamps of the virtual keyboard cannot be read: {e}")).ok();
            self.seen.insert(node, Seen { input, told: None });
            return;
        }
        let name = device.name().unwrap_or("").to_owned();
        let facts = Facts {
            typing_keys: device.supported_keys().is_some_and(|k| (1..=31).all(|code| k.contains(KeyCode::new(code)))),
            buttons: device.supported_keys().is_some_and(|k| k.iter().any(|key| key.code() != 0 && !virtual_keyboard_has(key.code()))),
            pointer_axes: device.supported_relative_axes().is_some_and(|axes| axes.iter().any(|axis| moves_a_pointer(axis.0)))
                || device.supported_absolute_axes().is_some_and(|axes| has_a_place(&axes.iter().map(|axis| axis.0).collect::<Vec<_>>())),
            switches: device.supported_events().contains(EventType::SWITCH),
            // Without its place in the device tree nothing says that it is
            // real: it is left alone.
            made_by_a_program: place.as_deref().map_or(true, made_by_a_program),
            own: own || ([VIRTUAL_NAME, POINTER_NAME].contains(&name.as_str()) && place.as_deref().is_ok_and(made_by_a_program)),
            other_seat: seat != SEAT,
        };
        let told = match classify(facts) {
            None => None,
            Some(kind @ (Kind::Ignored | Kind::Program)) => {
                let id = self.next_id();
                info!("left alone: {name} ({})", node.display());
                self.ready.push_back(DeviceEvent::Appeared { device: id, name, kind });
                Some(id)
            }
            Some(Kind::Keyboard) => {
                let id = self.next_id();
                match Keyboard::new(id, node.clone(), name.clone(), device) {
                    Ok(keyboard) => {
                        info!("a keyboard: {name} ({})", node.display());
                        self.ready.push_back(DeviceEvent::Appeared { device: id, name, kind: Kind::Keyboard });
                        self.keyboards.push(keyboard);
                        Some(id)
                    }
                    Err(e) => {
                        warn!("cannot read {}: {e}", node.display());
                        None
                    }
                }
            }
        };
        self.seen.insert(node, Seen { input, told });
    }

    /// Tells the lights if they changed, or, `anyway`, if they were never
    /// told since the devices are watched.
    fn tell_lights(&mut self, anyway: bool) {
        let lights = self.lamps.lights(together(self.keyboards.iter().map(|k| k.lights)));
        if self.lights.map_or(anyway, |told| told != lights) {
            self.lights = Some(lights);
            let (num, caps, scroll) = lights;
            self.ready.push_back(DeviceEvent::Lights { num, caps, scroll });
        }
    }

    /// Reads what the keyboards have, each a few events at most.
    fn read(&mut self, cx: &mut Context<'_>) {
        let mut lost = Vec::new();
        for keyboard in &mut self.keyboards {
            for nth in 0..READ_AT_ONCE {
                if nth + 1 == READ_AT_ONCE {
                    // There may be more, and nothing else would say so: a
                    // slider that is never still fills all of it.
                    cx.waker().wake_by_ref();
                }
                match keyboard.poll_read(cx) {
                    Poll::Pending => break,
                    Poll::Ready(Ok(event)) => self.ready.extend(event),
                    Poll::Ready(Err(e)) => {
                        if e.raw_os_error() != Some(ENODEV) {
                            warn!("{} cannot be read any more: {e}", keyboard.name);
                        }
                        lost.push(keyboard.node.clone());
                        break;
                    }
                }
            }
        }
        for node in lost {
            info!("gone: {}", node.display());
            self.forget(&node);
        }
        self.tell_lights(false);
    }

    /// Reads what the desktop wrote to the lamps of the virtual keyboard.
    /// The keys typed on it come along, and are nobody's business here.
    fn read_lamps(&mut self, cx: &mut Context<'_>) {
        let Some(keyboard) = &mut self.own_keyboard else { return };
        let holding = self.keyboards.iter().any(|k| k.grabbed);
        let mut changed = false;
        for _ in 0..READ_AT_ONCE {
            match keyboard.poll_event(cx) {
                Poll::Ready(Ok(event)) if event.event_type() == EventType::LED => {
                    self.lamps.wrote(event.code(), event.value() != 0, holding);
                    changed = true;
                }
                Poll::Ready(Ok(_)) => {}
                Poll::Ready(Err(e)) => {
                    // Its lamps say nothing any more, and the keyboards' do.
                    warn!("the lamps of the virtual keyboard cannot be read: {e}");
                    self.own_keyboard = None;
                    self.lamps = Lamps::default();
                    return;
                }
                Poll::Pending => {
                    if changed {
                        self.show_lights();
                    }
                    return;
                }
            }
        }
        // There may be more, and nothing else would say so.
        cx.waker().wake_by_ref();
        if changed {
            self.show_lights();
        }
    }

    /// Has the lamps of the held keyboards show what the desktop wrote to
    /// the virtual one.
    fn show_lights(&mut self) {
        if let Some(lights) = self.lamps.to_show() {
            self.keyboards.iter_mut().filter(|k| k.grabbed).for_each(|k| k.show(lights));
        }
    }
}

impl Devices for Seat {
    fn poll_event(&mut self, cx: &mut Context<'_>) -> Poll<DeviceEvent> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Poll::Ready(event);
            }
            let Some(rescan) = &mut self.rescan else { return Poll::Pending };
            if rescan.poll_tick(cx).is_ready() {
                if self.lights.is_none() {
                    rescan.reset_after(SECOND_LOOK);
                }
                self.scan();
                continue;
            }
            self.read_lamps(cx);
            self.read(cx);
            if self.ready.is_empty() {
                return Poll::Pending;
            }
        }
    }

    fn watch(&mut self) {
        if self.rescan.is_none() {
            // Its first tick is due at once: the first scan is made when the
            // server next asks what happened.
            let mut rescan = tokio::time::interval(RESCAN);
            rescan.set_missed_tick_behavior(MissedTickBehavior::Delay);
            self.rescan = Some(rescan);
        }
    }

    fn unwatch(&mut self) {
        // Closing a device is what gives it back, whatever else failed.
        self.keyboards.clear();
        self.seen.clear();
        self.closed_to_us.clear();
        self.ready.clear();
        self.lights = None;
        self.lamps = Lamps::default();
        self.own_keyboard = None;
        self.rescan = None;
    }

    fn grab(&mut self, device: DeviceId) -> GrabOutcome {
        let Some(keyboard) = self.keyboards.iter_mut().find(|k| k.id == device) else { return GrabOutcome::Gone };
        let outcome = keyboard.take();
        if outcome == GrabOutcome::Grabbed {
            self.show_lights();
        } else if outcome == GrabOutcome::Gone {
            // The server forgets it on this answer, and so must this layer:
            // if it is still there after all, the next scan tells of it anew.
            let node = keyboard.node.clone();
            self.forget(&node);
        }
        outcome
    }

    fn ungrab(&mut self, device: DeviceId) {
        let Some(at) = self.keyboards.iter().position(|k| k.id == device && k.grabbed) else { return };
        let keyboard = &mut self.keyboards[at];
        if let Err(e) = keyboard.give_back() {
            // Closing it gives it back for certain; the next scan finds it
            // again, as a keyboard that went and came.
            warn!("{} is closed, it could not be given back otherwise: {e}", keyboard.name);
            let node = keyboard.node.clone();
            self.forget(&node);
        }
    }

    fn make_virtual(&mut self) -> io::Result<()> {
        if self.virtual_keyboard.is_some() {
            return Ok(());
        }
        let made = Virtual::keyboard(virtual_keyboard_has)?;
        // By this name it is told from the keyboards of the seat. If the
        // kernel does not say it, its name and its place still give it away.
        self.own_input = made.input();
        self.virtual_keyboard = Some(made);
        info!("the virtual keyboard is made");
        Ok(())
    }

    fn drop_virtual(&mut self) {
        if self.virtual_keyboard.take().is_some() {
            info!("the virtual keyboard is taken away");
        }
        self.own_input = None;
        self.own_keyboard = None;
        self.lamps = Lamps::default();
    }

    fn write_key(&mut self, code: u16, pressed: bool) -> io::Result<()> {
        write(&self.virtual_keyboard, &[(EventType::KEY, code, i32::from(pressed))])
    }

    fn turn(&mut self, turns: &[Turn]) -> io::Result<()> {
        write(&self.virtual_keyboard, &turned(turns))
    }

    fn make_pointer(&mut self) -> io::Result<()> {
        if self.virtual_pointer.is_none() {
            self.virtual_pointer = Some(Virtual::pointer()?);
            info!("the virtual pointing device is made");
        }
        Ok(())
    }

    fn drop_pointer(&mut self) {
        if self.virtual_pointer.take().is_some() {
            info!("the virtual pointing device is taken away");
        }
    }

    fn point(&mut self, act: Point) -> io::Result<()> {
        write(&self.virtual_pointer, &pointed(act))
    }
}

fn write(device: &Option<Virtual>, events: &[(EventType, u16, i32)]) -> io::Result<()> {
    match device {
        Some(device) => device.write(events),
        None => Err(io::Error::new(io::ErrorKind::NotConnected, "there is no virtual device")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks at the input devices of the machine the test runs on, and
    /// prints what the helper would make of each: which it would take, and
    /// which it would leave alone. It takes none and prints no key. For the
    /// person who checks the helper on a real machine: run it by hand, with
    /// `--ignored --nocapture`, as a user who may read the input devices.
    #[tokio::test]
    #[ignore = "looks at the real input devices: run it by hand"]
    async fn what_the_helper_makes_of_the_devices_of_this_machine() {
        let mut seat = Seat::new();
        seat.watch();
        let look = async {
            loop {
                match std::future::poll_fn(|cx| seat.poll_event(cx)).await {
                    DeviceEvent::Appeared { name, kind, .. } => println!("{kind:?}: {name}"),
                    DeviceEvent::Lights { num, caps, scroll } => println!("lights: Num {num}, Caps {caps}, Scroll {scroll}"),
                    DeviceEvent::Vanished { .. } | DeviceEvent::Key { .. } | DeviceEvent::Turned { .. } => {}
                }
            }
        };
        let _ = tokio::time::timeout(Duration::from_millis(500), look).await;
        println!("{} keyboards are open, {} device nodes could not be opened", seat.keyboards.len(), seat.closed_to_us.len());
        seat.unwatch();
        assert!(seat.keyboards.is_empty() && seat.rescan.is_none());
    }
}
