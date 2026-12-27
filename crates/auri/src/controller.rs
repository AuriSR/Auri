//! Speech stopped by a game controller: a button, the D-pad, and (when
//! chosen) a stick or trigger pushed past its dead zone stop what is being
//! said, as a key does, so that a game is played without waiting for
//! speech to end. NVDA has no such thing; the setting is off unless chosen.
//!
//! Game controllers are read where the desktop gives the user of the seat
//! leave to read them (`/dev/input/event*`, which logind opens to that user
//! for joysticks); never grabbed, so the game gets every event as before.
//! Keyboards and mice are never opened: a device is a controller when it has
//! a controller's buttons and not a keyboard's keys. Nothing that was
//! pressed is written anywhere; only that something was.

use auri_control::{ControllerInterrupt, ControllerSettings};
use auri_core::HostNews;
use evdev::raw_stream::RawDevice;
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
/// Sticks and triggers: X, Y, Z, RX, RY, RZ, gas, brake.
const AXES: [u16; 8] = [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x09, 0x0a];
const ABS_Z: u16 = 0x02;
const ABS_RX: u16 = 0x03;
const ABS_RY: u16 = 0x04;
const ABS_RZ: u16 = 0x05;
/// Gas and brake: pedals and triggers, which rest at one end.
const PEDALS: [u16; 2] = [0x09, 0x0a];
/// The hats: the D-pad of most controllers (-1 to 1), or analog triggers
/// (from 0), as the kernel's gamepad interface has them.
const HATS: std::ops::RangeInclusive<u16> = 0x10..=0x17;

/// How often devices come and go is looked at.
const RESCAN: Duration = Duration::from_secs(5);
/// How long the thread may take to notice it is to stop, or that the settings changed.
const LOOK: Duration = Duration::from_millis(250);
/// Presses closer together than this stop speech once.
const DEBOUNCE: Duration = Duration::from_millis(40);

/// A controller's buttons: BTN_JOYSTICK.., BTN_GAMEPAD.., BTN_DPAD_*, BTN_TRIGGER_HAPPY*.
pub fn is_button(code: u16) -> bool {
    matches!(code, 0x120..=0x12f | 0x130..=0x13e | 0x220..=0x223 | 0x2c0..=0x2e7)
}

/// How far an axis is pushed from where it rests, in percent.
pub fn deflection(value: i32, (minimum, maximum): (i32, i32), trigger: bool) -> u32 {
    if maximum <= minimum {
        return 0;
    }
    let (value, minimum, maximum) = (i64::from(value.clamp(minimum, maximum)), i64::from(minimum), i64::from(maximum));
    let percent = if trigger {
        (value - minimum) * 100 / (maximum - minimum)
    } else {
        let centre = (minimum + maximum) / 2;
        (value - centre).abs() * 100 / ((maximum - minimum) / 2).max(1)
    };
    u32::try_from(percent.min(100)).unwrap_or(100)
}

/// An axis: its range, and whether it rests at its lowest (a trigger or a
/// pedal) rather than in the middle (a stick).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub range: (i32, i32),
    pub trigger: bool,
}

/// The axes of a controller, of those the kernel gives (code, lowest,
/// highest), told sticks from triggers. Z and RZ are a gamepad's triggers
/// when its right stick is RX and RY (as Xbox and PlayStation pads have
/// them), else the right stick itself (as many other controllers have it);
/// gas and brake are triggers; a hat counting from 0 is an analog trigger.
/// What is left of the hats, the D-pad, is not an axis.
pub fn axes(info: &[(u16, i32, i32)]) -> BTreeMap<u16, Axis> {
    let has = |code: u16| info.iter().any(|(c, _, _)| *c == code);
    let right_stick = has(ABS_RX) && has(ABS_RY);
    info.iter()
        .filter_map(|&(code, minimum, maximum)| {
            let from_zero = minimum >= 0;
            let trigger = match code {
                ABS_Z | ABS_RZ => from_zero && right_stick,
                c if PEDALS.contains(&c) => from_zero,
                c if HATS.contains(&c) => {
                    if !from_zero || maximum <= 1 {
                        return None;
                    }
                    true
                }
                c if AXES.contains(&c) => false,
                _ => return None,
            };
            Some((code, Axis { range: (minimum, maximum), trigger }))
        })
        .collect()
}

/// One controller's buttons, hats and axes, as they were last.
#[derive(Default)]
pub struct Tracker {
    axes: BTreeMap<u16, Axis>,
    hats: BTreeMap<u16, i32>,
    pushed: BTreeSet<u16>,
}

impl Tracker {
    /// From where the hats and axes are now (code, value): one held as
    /// watching starts counts as pushed, so that letting it go stops nothing.
    pub fn new(axes: BTreeMap<u16, Axis>, now: impl IntoIterator<Item = (u16, i32)>, settings: ControllerSettings) -> Tracker {
        let dead = dead_zone(settings);
        let mut tracker = Tracker { axes, ..Tracker::default() };
        for (code, value) in now {
            match tracker.axes.get(&code) {
                Some(axis) if deflection(value, axis.range, axis.trigger) > dead => {
                    tracker.pushed.insert(code);
                }
                Some(_) => {}
                None if HATS.contains(&code) => {
                    tracker.hats.insert(code, value.signum());
                }
                None => {}
            }
        }
        tracker
    }

    /// Whether these events (type, code, value) stop speech: a button going
    /// down, a hat leaving the middle or turning, and (with sticks) an axis
    /// going past the dead zone; it counts again only once back within
    /// three quarters of it.
    pub fn stops(&mut self, events: impl IntoIterator<Item = (u16, u16, i32)>, settings: ControllerSettings) -> bool {
        let dead = dead_zone(settings);
        let back = (dead * 3 / 4).max(1);
        let mut stops = false;
        for (kind, code, value) in events {
            match kind {
                EV_KEY if is_button(code) => stops |= value == 1,
                EV_ABS if self.axes.contains_key(&code) => {
                    let axis = self.axes[&code];
                    let pushed = deflection(value, axis.range, axis.trigger);
                    if pushed > dead {
                        stops |= self.pushed.insert(code) && settings.mode == ControllerInterrupt::ButtonsAndSticks;
                    } else if pushed <= back {
                        self.pushed.remove(&code);
                    }
                }
                EV_ABS if HATS.contains(&code) => {
                    let now = value.signum();
                    let before = self.hats.insert(code, now).unwrap_or(0);
                    stops |= now != 0 && now != before;
                }
                _ => {}
            }
        }
        stops && settings.mode != ControllerInterrupt::Off
    }
}

fn dead_zone(settings: ControllerSettings) -> u32 {
    u32::from(settings.dead_zone.clamp(5, 90))
}

/// Bits of a sysfs capability mask ("1f 0 3fff", the highest word first).
pub fn mask(text: &str) -> BTreeSet<u32> {
    let mut bits = BTreeSet::new();
    for (word, hex) in text.split_whitespace().rev().enumerate() {
        let Ok(value) = u64::from_str_radix(hex, 16) else { return BTreeSet::new() };
        // Words are as wide as the kernel's long: 64 bits here.
        bits.extend((0..64).filter(|bit| value & (1 << bit) != 0).map(|bit| word as u32 * 64 + bit));
    }
    bits
}

/// Whether an input device is a game controller of this seat: one with key
/// events, a controller's buttons, and not the keys of a keyboard.
pub fn is_controller(events: &BTreeSet<u32>, keys: &BTreeSet<u32>, seat: Option<&str>) -> bool {
    if seat.is_some_and(|seat| seat != "seat0") || !events.contains(&u32::from(EV_KEY)) {
        return false;
    }
    // The keys a keyboard has (Escape to Space), which udev too looks for.
    if (1..=31).all(|key| keys.contains(&key)) {
        return false;
    }
    keys.iter().any(|key| u16::try_from(*key).is_ok_and(is_button))
}

/// The seat udev gave a device, when it gave one.
fn seat(sys: &Path, udev: &Path) -> Option<String> {
    let number = std::fs::read_to_string(sys.join("dev")).ok()?;
    let data = std::fs::read_to_string(udev.join(format!("c{}", number.trim()))).ok()?;
    data.lines().find_map(|line| line.strip_prefix("E:ID_SEAT=")).map(str::to_string)
}

/// The game controllers among `/dev/input/event*`, by the name of their node.
pub fn controllers(sys_input: &Path, udev: &Path) -> BTreeSet<String> {
    let Ok(entries) = std::fs::read_dir(sys_input) else { return BTreeSet::new() };
    let mut found = BTreeSet::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("event") {
            continue;
        }
        let capabilities = entry.path().join("device/capabilities");
        let read = |what: &str| std::fs::read_to_string(capabilities.join(what)).map(|text| mask(&text));
        let (Ok(events), Ok(keys)) = (read("ev"), read("key")) else { continue };
        if is_controller(&events, &keys, seat(&entry.path(), udev).as_deref()) {
            found.insert(name);
        }
    }
    found
}

/// The watcher of game controllers: started when chosen, stopped when not.
pub struct Controllers {
    news: UnboundedSender<HostNews>,
    running: Mutex<Option<Watching>>,
}

struct Watching {
    settings: Arc<Mutex<ControllerSettings>>,
    stop: Arc<AtomicBool>,
}

impl Controllers {
    pub fn new(news: UnboundedSender<HostNews>) -> Controllers {
        Controllers { news, running: Mutex::new(None) }
    }

    /// Watch, or stop watching, as the settings say.
    pub fn set(&self, settings: ControllerSettings) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if settings.mode == ControllerInterrupt::Off {
            if let Some(watching) = running.take() {
                watching.stop.store(true, Ordering::Relaxed);
            }
            return;
        }
        if let Some(watching) = running.as_ref() {
            *watching.settings.lock().unwrap_or_else(PoisonError::into_inner) = settings;
            return;
        }
        let watching = Watching { settings: Arc::new(Mutex::new(settings)), stop: Arc::new(AtomicBool::new(false)) };
        let (shared, stop, news) = (watching.settings.clone(), watching.stop.clone(), self.news.clone());
        let spawned = std::thread::Builder::new().name("auri-controllers".into()).spawn(move || watch(&shared, &stop, &news));
        match spawned {
            Ok(_) => *running = Some(watching),
            Err(e) => tracing::warn!(error = %e, "game controllers cannot be watched"),
        }
    }
}

impl Drop for Controllers {
    fn drop(&mut self) {
        if let Some(watching) = self.running.get_mut().unwrap_or_else(PoisonError::into_inner).take() {
            watching.stop.store(true, Ordering::Relaxed);
        }
    }
}

struct Open {
    device: RawDevice,
    tracker: Tracker,
}

fn open_device(node: &str, settings: ControllerSettings) -> std::io::Result<Open> {
    // Read only, and never grabbed: the game reads it as before.
    let file = std::fs::File::open(PathBuf::from("/dev/input").join(node))?;
    let device = RawDevice::try_from(file)?;
    let info: Vec<(u16, i32, i32, i32)> = device
        .get_absinfo()?
        .filter(|(axis, _)| AXES.contains(&axis.0) || HATS.contains(&axis.0))
        .map(|(axis, info)| (axis.0, info.minimum(), info.maximum(), info.value()))
        .collect();
    let ranges: Vec<(u16, i32, i32)> = info.iter().map(|&(code, minimum, maximum, _)| (code, minimum, maximum)).collect();
    let tracker = Tracker::new(axes(&ranges), info.iter().map(|&(code, _, _, value)| (code, value)), settings);
    Ok(Open { device, tracker })
}

fn watch(settings: &Mutex<ControllerSettings>, stop: &AtomicBool, news: &UnboundedSender<HostNews>) {
    let mut open: BTreeMap<String, Open> = BTreeMap::new();
    // Those that could not be opened, said once each; tried again at every
    // scan, as leave to read one may come after it is found.
    let mut refused = BTreeSet::new();
    let mut next_scan = Instant::now();
    let mut last = None::<Instant>;
    let step = Timespec { tv_sec: 0, tv_nsec: i64::try_from(LOOK.as_nanos()).unwrap_or(0) };
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() >= next_scan {
            let present = controllers(Path::new("/sys/class/input"), Path::new("/run/udev/data"));
            open.retain(|node, _| present.contains(node));
            refused.retain(|node| present.contains(node));
            let current = *settings.lock().unwrap_or_else(PoisonError::into_inner);
            for node in present {
                if open.contains_key(&node) {
                    continue;
                }
                match open_device(&node, current) {
                    Ok(device) => {
                        refused.remove(&node);
                        open.insert(node, device);
                    }
                    Err(e) => {
                        if !refused.contains(&node) {
                            tracing::debug!(node, error = %e, "a game controller cannot be read");
                        }
                        refused.insert(node);
                    }
                }
            }
            next_scan = Instant::now() + RESCAN;
        }
        if open.is_empty() {
            std::thread::sleep(LOOK);
            continue;
        }
        let nodes: Vec<String> = open.keys().cloned().collect();
        let ready: Vec<(String, bool)> = {
            let mut fds: Vec<PollFd> = open.values().map(|o| PollFd::new(&o.device, PollFlags::IN)).collect();
            if poll(&mut fds, Some(&step)).is_err() {
                continue;
            }
            nodes
                .iter()
                .cloned()
                .zip(fds.iter().map(|fd| fd.revents()))
                .filter(|(_, r)| !r.is_empty())
                .map(|(n, r)| (n, r.contains(PollFlags::IN)))
                .collect()
        };
        let current = *settings.lock().unwrap_or_else(PoisonError::into_inner);
        for (node, readable) in ready {
            let Some(o) = open.get_mut(&node) else { continue };
            let events: Option<Vec<(u16, u16, i32)>> = if readable {
                o.device.fetch_events().ok().map(|events| events.map(|e| (e.event_type().0, e.code(), e.value())).collect())
            } else {
                None
            };
            match events {
                Some(events) if !events.is_empty() => {
                    if o.tracker.stops(events, current) && last.is_none_or(|at: Instant| at.elapsed() >= DEBOUNCE) {
                        last = Some(Instant::now());
                        let _ = news.send(HostNews::ControllerInput);
                    }
                }
                // Unplugged: gone until it is found again.
                _ => {
                    open.remove(&node);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BTN_SOUTH: u16 = 0x130;
    const ABS_HAT0X: u16 = 0x10;
    const ABS_HAT2X: u16 = 0x14;
    const ABS_X: u16 = 0x00;
    const ABS_Y: u16 = 0x01;

    fn chosen(mode: ControllerInterrupt) -> ControllerSettings {
        ControllerSettings { mode, dead_zone: 25 }
    }

    #[test]
    fn a_button_going_down_and_the_d_pad_leaving_the_middle_stop_speech() {
        let mut pad = Tracker::default();
        let buttons = chosen(ControllerInterrupt::Buttons);
        assert!(pad.stops([(EV_KEY, BTN_SOUTH, 1)], buttons));
        assert!(!pad.stops([(EV_KEY, BTN_SOUTH, 0)], buttons), "let go");
        assert!(!pad.stops([(EV_KEY, BTN_SOUTH, 2)], buttons), "held, repeating");
        assert!(!pad.stops([(EV_KEY, 30, 1)], buttons), "a keyboard's key is not the controller's");
        assert!(pad.stops([(EV_ABS, ABS_HAT0X, -1)], buttons));
        assert!(!pad.stops([(EV_ABS, ABS_HAT0X, -1)], buttons), "still left");
        assert!(pad.stops([(EV_ABS, ABS_HAT0X, 1)], buttons), "turned right");
        assert!(!pad.stops([(EV_ABS, ABS_HAT0X, 0)], buttons), "back in the middle");
        assert!(!pad.stops([(EV_KEY, BTN_SOUTH, 1)], chosen(ControllerInterrupt::Off)));
    }

    #[test]
    fn a_stick_stops_speech_past_its_dead_zone_once_until_it_comes_back() {
        let sticks = chosen(ControllerInterrupt::ButtonsAndSticks);
        let pad_axes = axes(&[(ABS_X, -32768, 32767), (ABS_RX, -32768, 32767), (ABS_RY, -32768, 32767), (ABS_RZ, 0, 255)]);
        let mut pad = Tracker::new(pad_axes, [], sticks);
        assert!(!pad.stops([(EV_ABS, ABS_X, 6000)], sticks), "within the dead zone");
        assert!(pad.stops([(EV_ABS, ABS_X, 20000)], sticks));
        assert!(!pad.stops([(EV_ABS, ABS_X, 30000)], sticks), "pushed further");
        assert!(!pad.stops([(EV_ABS, ABS_X, 7000)], sticks), "back to 21 percent: not yet within three quarters of the zone");
        assert!(!pad.stops([(EV_ABS, ABS_X, 20000)], sticks));
        assert!(!pad.stops([(EV_ABS, ABS_X, 0)], sticks));
        assert!(pad.stops([(EV_ABS, ABS_X, -20000)], sticks), "pushed again, the other way");
        // A trigger rests at its lowest.
        assert!(!pad.stops([(EV_ABS, ABS_RZ, 40)], sticks));
        assert!(pad.stops([(EV_ABS, ABS_RZ, 200)], sticks));
        // Buttons only: a stick stops nothing, and is still followed.
        let mut pad = Tracker::new(axes(&[(ABS_X, -32768, 32767)]), [], sticks);
        assert!(!pad.stops([(EV_ABS, ABS_X, 20000)], chosen(ControllerInterrupt::Buttons)));
        assert!(!pad.stops([(EV_ABS, ABS_X, 25000)], chosen(ControllerInterrupt::ButtonsAndSticks)), "pushed already");
    }

    #[test]
    fn sticks_are_told_from_triggers_by_the_controller_s_other_axes() {
        let stick = |range| Some(Axis { range, trigger: false });
        let trigger = |range| Some(Axis { range, trigger: true });
        // A gamepad with its right stick on RX and RY: Z and RZ are its triggers.
        let pad = axes(&[(ABS_X, -32768, 32767), (ABS_Z, 0, 1023), (ABS_RX, -32768, 32767), (ABS_RY, -32768, 32767), (ABS_RZ, 0, 1023)]);
        assert_eq!(pad.get(&ABS_Z).copied(), trigger((0, 1023)));
        assert_eq!(pad.get(&ABS_RX).copied(), stick((-32768, 32767)));
        // Without them, Z and RZ are the right stick, from 0 too.
        let joystick = axes(&[(ABS_X, 0, 255), (ABS_Y, 0, 255), (ABS_Z, 0, 255), (ABS_RZ, 0, 255), (ABS_HAT0X, -1, 1), (ABS_HAT2X, 0, 255)]);
        assert_eq!(joystick.get(&ABS_RZ).copied(), stick((0, 255)));
        assert_eq!(joystick.get(&ABS_HAT2X).copied(), trigger((0, 255)), "an analog trigger on a hat");
        assert_eq!(joystick.get(&ABS_HAT0X), None, "the D-pad is no axis");
        // Resting in its middle stops nothing, and coming back lets it count again.
        let sticks = chosen(ControllerInterrupt::ButtonsAndSticks);
        let mut tracker = Tracker::new(joystick, [(ABS_RZ, 128), (ABS_HAT2X, 0)], sticks);
        assert!(!tracker.stops([(EV_ABS, ABS_RZ, 128)], sticks));
        assert!(tracker.stops([(EV_ABS, ABS_RZ, 250)], sticks));
        assert!(!tracker.stops([(EV_ABS, ABS_RZ, 130)], sticks));
        assert!(tracker.stops([(EV_ABS, ABS_RZ, 5)], sticks), "pushed again");
        assert!(tracker.stops([(EV_ABS, ABS_HAT2X, 200)], sticks), "the trigger on a hat, past its dead zone");
        assert!(!tracker.stops([(EV_ABS, ABS_HAT2X, 20)], chosen(ControllerInterrupt::Buttons)), "it is no D-pad");
    }

    #[test]
    fn what_is_held_as_watching_starts_stops_nothing_as_it_is_let_go() {
        let sticks = chosen(ControllerInterrupt::ButtonsAndSticks);
        let pad = axes(&[(ABS_X, -32768, 32767), (ABS_HAT0X, -1, 1)]);
        let mut tracker = Tracker::new(pad, [(ABS_X, 32767), (ABS_HAT0X, 1)], sticks);
        assert!(!tracker.stops([(EV_ABS, ABS_X, 16000)], sticks), "half way back");
        assert!(!tracker.stops([(EV_ABS, ABS_X, 0)], sticks));
        assert!(tracker.stops([(EV_ABS, ABS_X, 20000)], sticks), "pushed anew");
        assert!(!tracker.stops([(EV_ABS, ABS_HAT0X, 1)], sticks), "the D-pad still held");
    }

    #[test]
    fn deflection_is_from_the_middle_or_from_the_bottom() {
        assert_eq!(deflection(0, (-100, 100), false), 0);
        assert_eq!(deflection(-100, (-100, 100), false), 100);
        assert_eq!(deflection(500, (-100, 100), false), 100);
        assert_eq!(deflection(128, (0, 255), true), 50);
        assert_eq!(deflection(5, (5, 5), false), 0);
    }

    #[test]
    fn a_controller_is_told_from_a_keyboard_and_another_seat() {
        let events = mask("1b");
        let pad = mask("7fdb000000000000 0 0 0 0");
        assert!(pad.contains(&0x130) && events.contains(&1));
        assert!(is_controller(&events, &pad, None));
        assert!(is_controller(&events, &pad, Some("seat0")));
        assert!(!is_controller(&events, &pad, Some("seat1")));
        // A keyboard has Escape to Space (and a few of a pad's codes, as some do).
        let keyboard = mask("7fdb000000000000 0 0 0 fffffffe");
        assert!(!is_controller(&events, &keyboard, None));
        assert!(!is_controller(&mask("4"), &pad, None), "no key events");
        assert!(mask("zz").is_empty());
    }

    #[test]
    fn controllers_are_found_by_what_the_kernel_says_of_each_node() {
        let root = std::env::temp_dir().join(format!("auri-controllers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (sys, udev) = (root.join("sys"), root.join("udev"));
        let node = |name: &str, key: &str, dev: &str| {
            let caps = sys.join(name).join("device/capabilities");
            std::fs::create_dir_all(&caps).unwrap();
            std::fs::write(caps.join("ev"), "1b\n").unwrap();
            std::fs::write(caps.join("key"), format!("{key}\n")).unwrap();
            std::fs::write(sys.join(name).join("dev"), format!("{dev}\n")).unwrap();
        };
        node("event3", "7fdb000000000000 0 0 0 0", "13:67");
        node("event4", "0 0 0 0 fffffffe", "13:68");
        node("event5", "7fdb000000000000 0 0 0 0", "13:69");
        node("mouse0", "7fdb000000000000 0 0 0 0", "13:32");
        std::fs::create_dir_all(&udev).unwrap();
        std::fs::write(udev.join("c13:69"), "E:ID_INPUT_JOYSTICK=1\nE:ID_SEAT=seat1\n").unwrap();
        assert_eq!(controllers(&sys, &udev), BTreeSet::from(["event3".to_string()]));
        let _ = std::fs::remove_dir_all(&root);
    }
}
