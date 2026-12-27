//! The real input devices: `/dev/input/event*` and `/dev/uinput`, through
//! the `evdev` crate, which hides the kernel's interface behind code that
//! needs no `unsafe` here.
//!
//! This layer is kept thin on purpose: it cannot be tested without a
//! keyboard to take, so it decides as little as it can. What it must get
//! right by itself is the moment a keyboard is taken (see `grab`).

use super::{classify, made_by_a_program, seat_in, virtual_keyboard_has, DeviceEvent, Devices, Facts};
use crate::admission::SEAT;
use crate::core::{DeviceId, GrabOutcome, Kind};
use auri_inputd_proto::{keys, KeyValue, VIRTUAL_NAME};
use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, BusType, Device, EventStream, EventType, InputEvent, InputId, KeyCode, LedCode};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::time::{Interval, MissedTickBehavior};
use tracing::{debug, info, warn};

/// Where the kernel puts its input devices.
const NODES: &str = "/dev/input";
/// Where the device manager writes down what it knows of each device, the
/// seat it gave it among that.
const UDEV_DATA: &str = "/run/udev/data";
/// How often the devices are looked for again: a keyboard that is plugged
/// in is found within this time.
const RESCAN: Duration = Duration::from_secs(2);
/// The most that is read from one keyboard before the others get their
/// turn.
const READ_AT_ONCE: usize = 32;
/// The kernel's error for a device that is gone.
const ENODEV: i32 = 19;
/// The identity of the virtual keyboard among input devices: "AU", "RI".
const VIRTUAL_ID: (u16, u16, u16) = (0x4155, 0x5249, 1);

/// Num, Caps, Scroll.
type Lights = (bool, bool, bool);

struct Keyboard {
    id: DeviceId,
    node: PathBuf,
    name: String,
    stream: EventStream,
    grabbed: bool,
    lights: Lights,
}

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
    virtual_keyboard: Option<VirtualDevice>,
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
            virtual_keyboard: None,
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
        let mut nodes: Vec<PathBuf> = match std::fs::read_dir(NODES) {
            Ok(entries) => entries.flatten().map(|e| e.path()).filter(|p| is_event_node(p)).collect(),
            Err(e) => {
                warn!("cannot list {NODES}: {e}");
                return;
            }
        };
        nodes.sort();
        // A node whose device changed is a node that went and came.
        let gone: Vec<PathBuf> =
            self.seen.iter().filter(|(node, seen)| !nodes.contains(node) || input_of(node) != seen.input).map(|(node, _)| node.clone()).collect();
        for node in gone {
            self.forget(&node);
        }
        for node in nodes {
            if !self.seen.contains_key(&node) {
                self.look_at(node);
            }
        }
        self.tell_lights(true);
    }

    fn forget(&mut self, node: &Path) {
        self.closed_to_us.remove(node);
        if let Some(Seen { told: Some(device), .. }) = self.seen.remove(node) {
            self.keyboards.retain(|k| k.id != device);
            self.ready.push_back(DeviceEvent::Vanished { device });
        }
    }

    fn look_at(&mut self, node: PathBuf) {
        let sysfs = std::fs::canonicalize(Path::new("/sys/class/input").join(node.file_name().unwrap_or_default()));
        let input = input_of(&node);
        let own = input.is_some() && input == self.own_input;
        let Some(seat) = seat_of(&node) else {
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
        let name = device.name().unwrap_or("").to_owned();
        let facts = Facts {
            typing_keys: device.supported_keys().is_some_and(|k| (1..=31).all(|code| k.contains(KeyCode::new(code)))),
            buttons: device.supported_keys().is_some_and(|k| k.iter().any(|key| key.code() != 0 && !virtual_keyboard_has(key.code()))),
            axes: device.supported_events().contains(EventType::RELATIVE) || device.supported_events().contains(EventType::ABSOLUTE),
            switches: device.supported_events().contains(EventType::SWITCH),
            // Without its place in the device tree nothing says that it is
            // real: it is left alone.
            made_by_a_program: sysfs.as_deref().map_or(true, made_by_a_program),
            own: own || (name == VIRTUAL_NAME && sysfs.as_deref().is_ok_and(made_by_a_program)),
            other_seat: seat != SEAT,
        };
        let told = match classify(facts) {
            None => None,
            Some(Kind::Ignored) => {
                let id = self.next_id();
                info!("left alone: {name} ({})", node.display());
                self.ready.push_back(DeviceEvent::Appeared { device: id, name, kind: Kind::Ignored });
                Some(id)
            }
            Some(Kind::Keyboard) => {
                let lights = lights_of(&device);
                match device.into_event_stream() {
                    Ok(stream) => {
                        let id = self.next_id();
                        info!("a keyboard: {name} ({})", node.display());
                        self.ready.push_back(DeviceEvent::Appeared { device: id, name: name.clone(), kind: Kind::Keyboard });
                        self.keyboards.push(Keyboard { id, node: node.clone(), name, stream, grabbed: false, lights });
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
        let lights = self.keyboards.iter().fold((false, false, false), |all, k| (all.0 | k.lights.0, all.1 | k.lights.1, all.2 | k.lights.2));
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
            for _ in 0..READ_AT_ONCE {
                match keyboard.stream.poll_event(cx) {
                    Poll::Pending => break,
                    Poll::Ready(Ok(event)) => {
                        if let Some(event) = translate(keyboard, event) {
                            self.ready.push_back(event);
                        }
                    }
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
}

impl Devices for Seat {
    fn poll_event(&mut self, cx: &mut Context<'_>) -> Poll<DeviceEvent> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Poll::Ready(event);
            }
            let Some(rescan) = &mut self.rescan else { return Poll::Pending };
            if rescan.poll_tick(cx).is_ready() {
                self.scan();
                continue;
            }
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
        self.rescan = None;
    }

    fn grab(&mut self, device: DeviceId) -> GrabOutcome {
        let Some(keyboard) = self.keyboards.iter_mut().find(|k| k.id == device) else { return GrabOutcome::Gone };
        let outcome = take(keyboard);
        if outcome == GrabOutcome::Gone {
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
        keyboard.grabbed = false;
        info!("given back: {}", keyboard.name);
        if let Err(e) = keyboard.stream.device_mut().ungrab() {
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
        let mut all = AttributeSet::<KeyCode>::new();
        for code in (0..=keys::MAX).filter(|code| virtual_keyboard_has(*code)) {
            all.insert(KeyCode::new(code));
        }
        let (vendor, product, version) = VIRTUAL_ID;
        let id = InputId::new(BusType::BUS_VIRTUAL, vendor, product, version);
        let mut made = VirtualDevice::builder()?.name(VIRTUAL_NAME).input_id(id).with_keys(&all)?.build()?;
        // By this name it is told from the keyboards of the seat. If the
        // kernel does not say it, its name and its place still give it away.
        self.own_input = made.get_syspath().ok().and_then(|p| p.file_name().map(OsString::from));
        self.virtual_keyboard = Some(made);
        info!("the virtual keyboard is made");
        Ok(())
    }

    fn drop_virtual(&mut self) {
        if self.virtual_keyboard.take().is_some() {
            info!("the virtual keyboard is taken away");
        }
        self.own_input = None;
    }

    fn write_key(&mut self, code: u16, pressed: bool) -> io::Result<()> {
        let Some(keyboard) = &mut self.virtual_keyboard else {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "there is no virtual keyboard"));
        };
        // The crate ends what it writes with the report that makes the
        // kernel pass it on.
        keyboard.emit(&[InputEvent::new(EventType::KEY.0, code, i32::from(pressed))])
    }
}

/// `/dev/input/event12`, and not `mouse0`, `mice`, `by-id`.
fn is_event_node(node: &Path) -> bool {
    let name = node.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.strip_prefix("event").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The kernel's name for the device behind a node, from the device tree:
/// `/sys/class/input/event12` leads to `…/input27/event12`.
/// The seat of the device behind an event node; `None` while the device
/// manager has not yet written down what it knows of it. Where no device
/// manager runs, every device is the one seat's.
fn seat_of(node: &Path) -> Option<String> {
    if !Path::new(UDEV_DATA).is_dir() {
        return Some(SEAT.to_owned());
    }
    let number = std::fs::read_to_string(Path::new("/sys/class/input").join(node.file_name()?).join("dev")).ok()?;
    let record = std::fs::read_to_string(Path::new(UDEV_DATA).join(format!("c{}", number.trim()))).ok()?;
    Some(seat_in(&record).to_owned())
}

fn input_of(node: &Path) -> Option<OsString> {
    let sysfs = std::fs::canonicalize(Path::new("/sys/class/input").join(node.file_name()?)).ok()?;
    sysfs.parent()?.file_name().map(OsString::from)
}

/// Takes a keyboard that is not held yet, when none of its keys is down.
fn take(keyboard: &mut Keyboard) -> GrabOutcome {
    if keyboard.grabbed {
        return GrabOutcome::Grabbed;
    }
    // The keyboard is taken on a handle of its own, opened now: the
    // kernel queues for a handle only what happens after it is opened,
    // so nothing that the desktop read as well is read from it later
    // and typed a second time.
    // Were it another device by now, behind the same node, the next scan
    // finds that out, and it is not this keyboard that is taken.
    let mut fresh = match Device::open(&keyboard.node) {
        Ok(fresh) if fresh.name().unwrap_or("") == keyboard.name => fresh,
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
                warn!("cannot take {}: {e}", keyboard.name);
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
            keyboard.stream = stream;
            keyboard.grabbed = true;
            keyboard.lights = lights;
            info!("taken: {}", keyboard.name);
            GrabOutcome::Grabbed
        }
        Err(e) => {
            warn!("cannot read {}: {e}", keyboard.name);
            GrabOutcome::Gone
        }
    }
}

fn any_key_down(device: &Device) -> io::Result<bool> {
    Ok(device.get_key_state()?.iter().next().is_some())
}

fn lights_of(device: &Device) -> Lights {
    match device.get_led_state() {
        Ok(on) => (on.contains(LedCode::LED_NUML), on.contains(LedCode::LED_CAPSL), on.contains(LedCode::LED_SCROLLL)),
        Err(_) => (false, false, false),
    }
}

/// What the server is told of something read from a keyboard: its keys,
/// and nothing else. The lights are kept account of on the way.
fn translate(keyboard: &mut Keyboard, event: InputEvent) -> Option<DeviceEvent> {
    match event.event_type() {
        EventType::KEY => {
            let value = match event.value() {
                0 => KeyValue::Release,
                1 => KeyValue::Press,
                2 => KeyValue::Repeat,
                _ => return None,
            };
            Some(DeviceEvent::Key { device: keyboard.id, code: event.code(), value })
        }
        EventType::LED => {
            let on = event.value() != 0;
            match LedCode(event.code()) {
                LedCode::LED_NUML => keyboard.lights.0 = on,
                LedCode::LED_CAPSL => keyboard.lights.1 = on,
                LedCode::LED_SCROLLL => keyboard.lights.2 = on,
                _ => {}
            }
            None
        }
        _ => None,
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
                    DeviceEvent::Vanished { .. } | DeviceEvent::Key { .. } => {}
                }
            }
        };
        let _ = tokio::time::timeout(Duration::from_millis(500), look).await;
        println!("{} keyboards are open, {} device nodes could not be opened", seat.keyboards.len(), seat.closed_to_us.len());
        seat.unwatch();
        assert!(seat.keyboards.is_empty() && seat.rescan.is_none());
    }
}
